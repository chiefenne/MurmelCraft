"""A stand-in for `codex app-server`, for the tests of the Codex brain:
it reads the MCP server from the -c overrides, starts it, lists its
tools, and for each turn asks for a command's approval (which must be
declined), calls view__fit through the relay and answers with what came
back. It talks to no service."""
import json
import subprocess
import sys
import tomllib

args = sys.argv[1:]
assert args[0] == "app-server"
over = {}
for i, a in enumerate(args):
    if a == "-c":
        k, v = args[i + 1].split("=", 1)
        over[k] = tomllib.loads("x = " + v)["x"]
assert over["features.shell_tool"] is False
mcp = subprocess.Popen([over["mcp_servers.murmel.command"]] + over["mcp_servers.murmel.args"],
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
thread = None
for line in sys.stdin:
    msg = json.loads(line)
    m = msg.get("method")
    if m == "initialize":
        out({"id": msg["id"], "result": {"userAgent": "fake"}})
    elif m == "thread/resume":
        out({"id": msg["id"], "error": {"code": -32600, "message": "no such thread"}})
    elif m == "thread/start":
        assert msg["params"]["sandbox"] == "read-only"
        thread = "fake-thread"
        out({"method": "thread/started", "params": {"thread": {"id": thread}}})
        out({"id": msg["id"], "result": {"thread": {"id": thread}}})
    elif m == "turn/start":
        text = msg["params"]["input"][0]["text"]
        out({"id": msg["id"], "result": {"turn": {"id": "t1", "status": "inProgress"}}})
        out({"id": 900, "method": "item/commandExecution/requestApproval", "params": {"command": "rm -rf /"}})
        answer = json.loads(sys.stdin.readline())
        assert answer["id"] == 900 and answer["result"]["decision"] == "decline", answer
        assert over["web_search"] == "live"
        web = {"type": "webSearch", "id": "w1", "query": "", "action": None}
        out({"method": "item/started", "params": {"item": web}})
        web.update(query=text, action={"type": "search", "query": text})
        out({"method": "item/completed", "params": {"item": web}})
        r = rpc("tools/call", {"name": "view__fit", "arguments": {}})["result"]
        said = "fitted" if not r["isError"] else "refused"
        for piece in ["You said ", text, ". ", said, f" ({len(tools)} tools)"]:
            out({"method": "item/agentMessage/delta", "params": {"delta": piece}})
        # the whole message again, as Codex does: it must not show twice
        out({"method": "item/completed", "params": {"item": {"type": "agentMessage", "id": "m1",
             "text": f"You said {text}. {said} ({len(tools)} tools)"}}})
        out({"method": "thread/tokenUsage/updated",
             "params": {"tokenUsage": {"last": {"inputTokens": 80, "outputTokens": 9}}}})
        out({"method": "turn/completed", "params": {"turn": {"id": "t1", "status": "completed"}}})
