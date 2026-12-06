import json
import os
from urllib.request import Request, urlopen


PROTOCOL_VERSION = "2025-03-26"


def connect(url, token):
    request_id = 0

    def rpc(method, params=None):
        nonlocal request_id
        notification = method == "notifications/initialized"
        message = {"jsonrpc": "2.0", "method": method, "params": params or {}}
        if not notification:
            request_id += 1
            message["id"] = request_id

        request = Request(
            url,
            data=json.dumps(message).encode(),
            headers={
                "Content-Type": "application/json",
                "Accept": "application/json, text/event-stream",
            },
        )
        request.add_unredirected_header("Authorization", f"Bearer {token}")
        if method != "initialize":
            request.add_header("MCP-Protocol-Version", PROTOCOL_VERSION)

        with urlopen(request, timeout=10) as response:
            if notification:
                return None
            reply = json.load(response)
        if "error" in reply:
            raise RuntimeError(f"{method}: {reply['error']['message']}")
        return reply["result"]

    def tool(name, arguments=None):
        result = rpc("tools/call", {"name": name, "arguments": arguments or {}})
        text = result["content"][0]["text"]
        if result.get("isError"):
            raise RuntimeError(f"{name}: {text}")
        try:
            return json.loads(text)
        except json.JSONDecodeError:
            return text

    return rpc, tool


def walk_to_npc(tool):
    observation = tool("look")
    npc = min(observation["npcs"], key=lambda npc: npc["dist"], default=None)
    if npc is None:
        print("No NPCs nearby.")
        return

    print(f"Walking to {npc['name']} ({npc['dist']} m away).")
    tool("move_to", {"npc": npc["id"]})
    for _ in range(20):
        observation = tool("wait", {"seconds": 1})
        for event in observation["events"]:
            if event["t"] == "arrived":
                print(f"Arrived near {npc['name']}.")
                return
            if event["t"] == "order_ended":
                raise RuntimeError(f"Movement ended: {event['why']}")
    raise RuntimeError("Timed out waiting for arrival.")


def main():
    base = os.getenv("REALM_BASE_URL", "http://127.0.0.1:4702")
    token = os.getenv("REALM_MCP_TOKEN", "").strip()
    name = os.getenv("REALM_CHARACTER", "").strip()
    if not token or not name:
        raise RuntimeError("Set REALM_MCP_TOKEN and REALM_CHARACTER.")

    rpc, tool = connect(f"{base.rstrip('/')}/mcp", token)
    rpc("initialize", {
        "protocolVersion": PROTOCOL_VERSION,
        "capabilities": {},
        "clientInfo": {"name": "realmofmist-python", "version": "0.1.0"},
    })
    rpc("notifications/initialized")
    print("Tools before entry:", ", ".join(t["name"] for t in rpc("tools/list")["tools"]))

    characters = tool("list_characters")["characters"]
    if any(character["name"] == name for character in characters):
        tool("enter_world", {"name": name})
    else:
        tool("create_character", {"name": name, "class": "knight"})

    try:
        print("Tools in world:", ", ".join(t["name"] for t in rpc("tools/list")["tools"]))
        walk_to_npc(tool)
    finally:
        print(tool("logout"))


if __name__ == "__main__":
    try:
        main()
    except (RuntimeError, OSError, ValueError) as error:
        raise SystemExit(f"Error: {error}") from error
