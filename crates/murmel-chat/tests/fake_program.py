"""A stand-in for `kofl mcp` / `foehn mcp`, for the tests of the hub: two
tools; mesh.build sends progress, asks the client (elicitation) and
answers with what it heard; mesh.wait waits until it is cancelled. It
talks to no service."""
import json
import sys


def out(obj):
    sys.stdout.write(json.dumps(obj) + "\n")
    sys.stdout.flush()


for line in sys.stdin:
    msg = json.loads(line)
    m = msg.get("method")
    if m == "initialize":
        assert "elicitation" in msg["params"]["capabilities"]
        out({"jsonrpc": "2.0", "id": msg["id"], "result": {"protocolVersion": "2025-11-25",
             "capabilities": {"tools": {}}, "serverInfo": {"name": "fake"}}})
    elif m == "tools/list":
        out({"jsonrpc": "2.0", "id": msg["id"], "result": {"tools": [
            {"name": "mesh.build", "description": "Build a mesh", "inputSchema": {"type": "object"},
             "annotations": {"readOnlyHint": False}},
            {"name": "mesh.wait", "description": "Wait", "inputSchema": {"type": "object"},
             "annotations": {"readOnlyHint": True}}]}})
    elif m == "tools/call" and msg["params"]["name"] == "mesh.build":
        token = msg["params"]["_meta"]["progressToken"]
        out({"jsonrpc": "2.0", "method": "notifications/progress",
             "params": {"progressToken": token, "progress": 1, "total": 2, "message": "meshing"}})
        out({"jsonrpc": "2.0", "id": "ask-1", "method": "elicitation/create",
             "params": {"message": "big build", "requestedSchema": {"type": "object",
                        "properties": {"approve": {"type": "boolean"}}}}})
        answer = json.loads(sys.stdin.readline())
        approved = answer["result"].get("action") == "accept" and answer["result"]["content"]["approve"]
        body = {"ok": approved, "approved": approved}
        if not approved:
            body["diagnostics"] = [{"message": "the person declined"}]
        out({"jsonrpc": "2.0", "id": msg["id"], "result": {
            "content": [{"type": "text", "text": json.dumps(body)}], "isError": not approved}})
    elif m == "tools/call":
        waiting = msg["id"]
        for l2 in sys.stdin:
            n = json.loads(l2)
            if n.get("method") == "notifications/cancelled" and n["params"]["requestId"] == waiting:
                out({"jsonrpc": "2.0", "method": "notifications/message", "params": {"data": "cancelled"}})
                break
