# 编写一个最小的 Realm of Mist MCP Agent

[English](README.md)

写一个能进入《迷雾之境》、找到视野内最近的 NPC、走过去并退出的玩家 agent。Python、Node.js 和 Rust 三个版本走同样的流程。Agent 根据距离做选择，运行时无需模型账号。

## 1. 获取玩家令牌

向游戏服务器管理员索取一个普通玩家账号和它的 MCP 令牌。想自己开服，可以按[文末的本地启动步骤](#启动本地游戏服务器)操作。

在 Bash 中设置游戏地址和角色名。账号里有同名角色时，脚本会使用该角色。否则，脚本会在名字尚未被占用时创建角色。

```bash
export REALM_BASE_URL=http://127.0.0.1:4702
export REALM_CHARACTER=WorkshopRaven
read -rsp 'MCP 令牌：' REALM_MCP_TOKEN
export REALM_MCP_TOKEN
printf '\n'
```

如果连接别人搭建的游戏服，填管理员给你的地址。脚本会自动在地址末尾加上 `/mcp`。

## 2. 运行一个示例

在本仓库根目录运行对应语言的命令。

| 语言 | 环境 | 启动命令 |
| --- | --- | --- |
| [Python](python/agent.py) | Python 3.10+ | `python3 python/agent.py` |
| [Node.js](node/agent.mjs) | Node.js 22+ | `node node/agent.mjs` |
| [Rust](rust/src/main.rs) | 稳定版 Rust 和 C 工具链 | `cargo run --locked --manifest-path rust/Cargo.toml` |

Python 版使用标准库，Node.js 版使用内置的 `fetch`。Rust 版首次运行时由 Cargo 下载依赖。

在 Lowferry 的出生点附近，输出最后几行类似这样。

```text
Walking to Old Tam the lampwright (2.9 m away).
Arrived near Old Tam the lampwright.
you have left the world; your wayfinder is saved
```

NPC 和距离取决于角色所在位置。想在浏览器里看它走路，可以用第二个玩家账号进入同一区域。

## 3. 读懂 Agent 的循环

1. **连接。** 发送 `initialize`，再发 `notifications/initialized`。第一次 `tools/list` 会列出 `list_characters` 等角色工具。调用 `enter_world` 或 `create_character` 后，再列一次，就能看到 `look`、`move_to` 等游戏工具。
2. **观察。** 调用 `look`。Realm of Mist 把工具返回值放在 `result.content[0].text` 中。把 `look` 返回的文本解析为 JSON，就能读到 `npcs`，其中每个 NPC 都有 `id` 和距离 `dist`。
3. **决定并行动。** 选 `dist` 最小的 NPC，把它的 `id` 作为 `npc` 参数传给 `move_to`。游戏服务器负责寻路。附近没有 NPC 时，agent 会打印提示并退出。
4. **检查结果。** 下达走路指令后，`move_to` 就会返回。用 `wait` 每次等一秒并读取事件。收到 `arrived`、`order_ended`，或检查满 20 次后结束。脚本随后调用 `logout`，让游戏保存角色的位置。

下面是调用 `look` 时发往 `POST /mcp` 的 JSON-RPC 请求。HTTP 请求头带上 `Authorization: Bearer <token>`。

```json
{
  "jsonrpc": "2.0",
  "id": 6,
  "method": "tools/call",
  "params": { "name": "look", "arguments": {} }
}
```

在 Python 或 Rust 中找到 `walk_to_npc`，在 Node.js 中找到 `walkToNpc`。试着把距离规则改成选择视野内最远的 NPC，再运行脚本看看它选了谁。

## 启动本地游戏服务器

另开一个终端，进入游戏仓库的 `server` 目录。[Realm of Mist 源码](https://github.com/stevensu1977/realmofmist)

```bash
lesson_data=$(mktemp -d)
export ACCOUNTS="$lesson_data/accounts.json"
cargo run -- account add workshop
CONTINENT=../content/logres GAME_LANG=en LLM=off PORT=4702 \
  SAVE="$lesson_data/world.json" cargo run
```

把 `account add` 输出的 MCP 令牌填到第 1 步的提示框里。游戏会用一份新存档在 `http://127.0.0.1:4702` 上运行。如果想打开浏览器画面，先构建游戏客户端，再给启动命令加上 `STATIC=../client/dist`。[游戏启动文档](https://github.com/stevensu1977/realmofmist#运行)
