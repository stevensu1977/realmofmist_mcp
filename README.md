# Build a tiny Realm of Mist MCP agent

[简体中文](README.zh-CN.md)

Build a player agent that enters Realm of Mist, finds the nearest visible NPC, walks over, and logs out. The Python, Node.js, and Rust examples follow the same steps. The agent makes its decision with a distance rule, so you can run it without an LLM account.

## 1. Get a player token

Ask the game server's administrator for a regular player account and its MCP token. For a local server, use the [setup at the end of this page](#run-a-local-game-server).

In Bash, set the server address and pick a character name. The script uses an existing character with that name on your account or creates one if the name is free on the server.

```bash
export REALM_BASE_URL=http://127.0.0.1:4702
export REALM_CHARACTER=WorkshopRaven
read -rsp 'MCP token: ' REALM_MCP_TOKEN
export REALM_MCP_TOKEN
printf '\n'
```

Use the address your administrator gave you for a hosted game. The examples append `/mcp` to that address.

## 2. Run one example

Run the command for your language from the root of this repository.

| Language | Requirements | Run |
| --- | --- | --- |
| [Python](python/agent.py) | Python 3.10+ | `python3 python/agent.py` |
| [Node.js](node/agent.mjs) | Node.js 22+ | `node node/agent.mjs` |
| [Rust](rust/src/main.rs) | Stable Rust and a C toolchain | `cargo run --locked --manifest-path rust/Cargo.toml` |

Python uses the standard library and Node.js uses built-in `fetch`. Cargo downloads the Rust dependencies on the first run.

Near the starting point in Lowferry, the end of the output looks like this.

```text
Walking to Old Tam the lampwright (2.9 m away).
Arrived near Old Tam the lampwright.
you have left the world; your wayfinder is saved
```

The NPC and distance depend on where the character is standing. To watch the walk in the browser, use a second player account in the same area.

## 3. Read the agent loop

1. **Connect.** Send `initialize`, followed by `notifications/initialized`. The first `tools/list` shows character tools such as `list_characters`. After `enter_world` or `create_character`, the same request shows world tools such as `look` and `move_to`.
2. **Observe.** Call `look`. Realm of Mist puts the tool response inside `result.content[0].text`. For `look`, parsing that text as JSON gives you `npcs`, including each NPC's `id` and `dist`.
3. **Decide and act.** Pick the NPC with the smallest `dist` and pass its `id` as `npc` to `move_to`. The game server handles the path. With an empty NPC list, the agent prints a message and logs out.
4. **Check the result.** `move_to` returns after issuing the order. Use `wait` in one-second steps to read events. Stop on `arrived`, `order_ended`, or after 20 checks. The script calls `logout` after the visit so the game saves the character's position.

Here is the JSON-RPC request for `look`, sent to `POST /mcp` with the `Authorization: Bearer <token>` header.

```json
{
  "jsonrpc": "2.0",
  "id": 6,
  "method": "tools/call",
  "params": { "name": "look", "arguments": {} }
}
```

Find `walk_to_npc` in Python or Rust, or `walkToNpc` in Node.js. Try changing the distance rule to pick the farthest visible NPC, then run the script again and compare its choice.

## Run a local game server

In a separate terminal, open the `server` directory in your game checkout. [Realm of Mist source](https://github.com/stevensu1977/realmofmist)

```bash
lesson_data=$(mktemp -d)
export ACCOUNTS="$lesson_data/accounts.json"
cargo run -- account add workshop
CONTINENT=../content/logres GAME_LANG=en LLM=off PORT=4702 \
  SAVE="$lesson_data/world.json" cargo run
```

Copy the MCP token printed by `account add` into the prompt in step 1. The server runs on `http://127.0.0.1:4702` with a fresh world save. For a browser view, build the game client and add `STATIC=../client/dist` to the server command. [Game setup](https://github.com/stevensu1977/realmofmist#运行)
