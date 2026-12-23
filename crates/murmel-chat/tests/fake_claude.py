"""A stand-in for `claude -p` with stream-json in and out, for the tests
of the Claude Code brain: it starts the MCP server named in --mcp-config,
lists its tools, and for each line you send calls view__fit through it
and answers with what came back. It talks to no service."""
import json
import subprocess
import sys

args = sys.argv[1:]
config = json.loads(args[args.index("--mcp-config") + 1])
server = config["mcpServers"]["murmel"]
mcp = subprocess.Popen([server["command"]] + server["args"],
                       stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
n = 0


def rpc(method, params):
    global n
    n += 1
    mcp.stdin.write(json.dumps({"jsonrpc": "2.0", "id": n, "method": method, "params": params}) + "\n")
    mcp.stdin.flush()
    return json.loads(mcp.stdout.readline())


def out(obj):
    sys.stdout.write(json.dumps(obj) + "\n")
    sys.stdout.flush()


rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "fake"}})
tools = rpc("tools/list", {})["result"]["tools"]
session = "fake-session" if "--resume" not in args else args[args.index("--resume") + 1]
out({"type": "system", "subtype": "init", "session_id": session})
for line in sys.stdin:
    msg = json.loads(line)
    text = msg["message"]["content"][0]["text"]
    if text == "whole":
        # an answer that is only in the result line
        out({"type": "result", "subtype": "success", "is_error": False, "result": "All at once.",
             "session_id": session, "usage": {"input_tokens": 1, "output_tokens": 1}})
        continue
    if args[args.index("--tools") + 1] == "WebSearch,WebFetch":
        assert "WebSearch,WebFetch" in args[args.index("--allowedTools") + 1]
        out({"type": "assistant", "parent_tool_use_id": None, "message": {"content": [
            {"type": "tool_use", "id": f"w{n}", "name": "WebSearch", "input": {"query": text}}]}})
        out({"type": "user", "parent_tool_use_id": None, "message": {"content": [
            {"type": "tool_result", "tool_use_id": f"w{n}", "content":
             'Web search results\n\nLinks: [{"title":"A","url":"https://a.org"}]\n\nREMINDER'}]}})
    names = [t["name"] for t in tools]
    r = rpc("tools/call", {"name": "view__fit", "arguments": {}})["result"]
    said = "fitted" if not r["isError"] else "refused: " + r["content"][0]["text"]
    for piece in ["You said ", text, ". ", said, f" ({len(names)} tools)"]:
        out({"type": "stream_event", "parent_tool_use_id": None,
             "event": {"type": "content_block_delta", "index": 0,
                       "delta": {"type": "text_delta", "text": piece}}})
    out({"type": "result", "subtype": "success", "is_error": False, "result": said,
         "session_id": session, "usage": {"input_tokens": 100, "output_tokens": 20}})
