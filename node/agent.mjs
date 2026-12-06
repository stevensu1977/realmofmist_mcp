const PROTOCOL_VERSION = "2025-03-26";

function connect(url, token) {
  let requestId = 0;

  async function rpc(method, params = {}) {
    const notification = method === "notifications/initialized";
    const message = { jsonrpc: "2.0", method, params };
    if (!notification) {
      message.id = ++requestId;
    }

    const headers = {
      Authorization: `Bearer ${token}`,
      "Content-Type": "application/json",
      Accept: "application/json, text/event-stream",
    };
    if (method !== "initialize") {
      headers["MCP-Protocol-Version"] = PROTOCOL_VERSION;
    }
    const response = await fetch(url, {
      method: "POST",
      headers,
      body: JSON.stringify(message),
      redirect: "error",
      signal: AbortSignal.timeout(10_000),
    });
    if (!response.ok) {
      throw new Error(`${method}: HTTP ${response.status}`);
    }
    if (notification) {
      return;
    }
    const reply = await response.json();
    if (reply.error) {
      throw new Error(`${method}: ${reply.error.message}`);
    }
    return reply.result;
  }

  async function tool(name, args = {}) {
    const result = await rpc("tools/call", { name, arguments: args });
    const text = result.content[0].text;
    if (result.isError) {
      throw new Error(`${name}: ${text}`);
    }
    try {
      return JSON.parse(text);
    } catch {
      return text;
    }
  }

  return { rpc, tool };
}

async function walkToNpc(tool) {
  const observation = await tool("look");
  const [npc] = observation.npcs.toSorted((a, b) => a.dist - b.dist);
  if (!npc) {
    console.log("No NPCs nearby.");
    return;
  }

  console.log(`Walking to ${npc.name} (${npc.dist} m away).`);
  await tool("move_to", { npc: npc.id });
  for (let step = 0; step < 20; step += 1) {
    const observation = await tool("wait", { seconds: 1 });
    for (const event of observation.events) {
      if (event.t === "arrived") {
        console.log(`Arrived near ${npc.name}.`);
        return;
      }
      if (event.t === "order_ended") {
        throw new Error(`Movement ended: ${event.why}`);
      }
    }
  }
  throw new Error("Timed out waiting for arrival.");
}

async function main() {
  const base = process.env.REALM_BASE_URL ?? "http://127.0.0.1:4702";
  const token = process.env.REALM_MCP_TOKEN?.trim();
  const name = process.env.REALM_CHARACTER?.trim();
  if (!token || !name) {
    throw new Error("Set REALM_MCP_TOKEN and REALM_CHARACTER.");
  }

  const { rpc, tool } = connect(`${base.replace(/\/+$/, "")}/mcp`, token);
  await rpc("initialize", {
    protocolVersion: PROTOCOL_VERSION,
    capabilities: {},
    clientInfo: { name: "realmofmist-node", version: "0.1.0" },
  });
  await rpc("notifications/initialized");
  const before = await rpc("tools/list");
  console.log("Tools before entry:", before.tools.map((t) => t.name).join(", "));

  const { characters } = await tool("list_characters");
  if (characters.some((character) => character.name === name)) {
    await tool("enter_world", { name });
  } else {
    await tool("create_character", { name, class: "knight" });
  }

  try {
    const after = await rpc("tools/list");
    console.log("Tools in world:", after.tools.map((t) => t.name).join(", "));
    await walkToNpc(tool);
  } finally {
    console.log(await tool("logout"));
  }
}

try {
  await main();
} catch (error) {
  console.error(`Error: ${error.message}`);
  process.exitCode = 1;
}
