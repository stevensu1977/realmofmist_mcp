use serde_json::{json, Value};
use std::{env, error::Error, process::ExitCode, time::Duration};
use ureq::{config::Config, Agent};

const PROTOCOL_VERSION: &str = "2025-03-26";
type Result<T> = std::result::Result<T, Box<dyn Error>>;

struct Mcp {
    http: Agent,
    url: String,
    token: String,
    request_id: u32,
}

impl Mcp {
    fn rpc(&mut self, method: &str, params: Value) -> Result<Value> {
        let notification = method == "notifications/initialized";
        let mut message = json!({ "jsonrpc": "2.0", "method": method, "params": params });
        if !notification {
            self.request_id += 1;
            message["id"] = json!(self.request_id);
        }

        let mut request = self
            .http
            .post(&self.url)
            .header("Authorization", format!("Bearer {}", self.token))
            .header("Accept", "application/json, text/event-stream");
        if method != "initialize" {
            request = request.header("MCP-Protocol-Version", PROTOCOL_VERSION);
        }
        let mut response = request.send_json(&message)?;
        if notification {
            return Ok(Value::Null);
        }
        let mut reply: Value = response.body_mut().read_json()?;
        if let Some(error) = reply.get("error") {
            return Err(format!("{method}: {}", error["message"]).into());
        }
        Ok(reply["result"].take())
    }

    fn tool(&mut self, name: &str, arguments: Value) -> Result<Value> {
        let result = self.rpc(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        )?;
        let text = result["content"][0]["text"]
            .as_str()
            .ok_or("Missing tool result text.")?;
        if result["isError"] == true {
            return Err(format!("{name}: {text}").into());
        }
        Ok(serde_json::from_str(text).unwrap_or_else(|_| json!(text)))
    }

    fn list_tools(&mut self) -> Result<String> {
        let result = self.rpc("tools/list", json!({}))?;
        let tools = result["tools"].as_array().ok_or("Missing tool list.")?;
        Ok(tools
            .iter()
            .filter_map(|tool| tool["name"].as_str())
            .collect::<Vec<_>>()
            .join(", "))
    }
}

fn walk_to_npc(mcp: &mut Mcp) -> Result<()> {
    let observation = mcp.tool("look", json!({}))?;
    let npcs = observation["npcs"].as_array().ok_or("Missing NPC list.")?;
    let nearest = npcs
        .iter()
        .filter_map(|npc| Some((npc["dist"].as_f64()?, npc)))
        .min_by(|(a, _), (b, _)| a.total_cmp(b));
    let Some((distance, npc)) = nearest else {
        println!("No NPCs nearby.");
        return Ok(());
    };
    let name = npc["name"].as_str().ok_or("Missing NPC name.")?;

    println!("Walking to {name} ({distance} m away).");
    mcp.tool("move_to", json!({ "npc": npc["id"] }))?;
    for _ in 0..20 {
        let observation = mcp.tool("wait", json!({ "seconds": 1 }))?;
        let events = observation["events"].as_array().ok_or("Missing events.")?;
        for event in events {
            match event["t"].as_str() {
                Some("arrived") => {
                    println!("Arrived near {name}.");
                    return Ok(());
                }
                Some("order_ended") => {
                    return Err(format!("Movement ended: {}", event["why"]).into());
                }
                _ => {}
            }
        }
    }
    Err("Timed out waiting for arrival.".into())
}

fn run() -> Result<()> {
    let base = env::var("REALM_BASE_URL").unwrap_or_else(|_| "http://127.0.0.1:4702".into());
    let token = env::var("REALM_MCP_TOKEN").unwrap_or_default();
    let character = env::var("REALM_CHARACTER").unwrap_or_default();
    let name = character.trim();
    if token.trim().is_empty() || name.is_empty() {
        return Err("Set REALM_MCP_TOKEN and REALM_CHARACTER.".into());
    }

    let http = Config::builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .max_redirects(0)
        .build()
        .into();
    let mut mcp = Mcp {
        http,
        url: format!("{}/mcp", base.trim_end_matches('/')),
        token: token.trim().into(),
        request_id: 0,
    };
    mcp.rpc(
        "initialize",
        json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": {},
            "clientInfo": { "name": "realmofmist-rust", "version": "0.1.0" }
        }),
    )?;
    mcp.rpc("notifications/initialized", json!({}))?;
    println!("Tools before entry: {}", mcp.list_tools()?);

    let list = mcp.tool("list_characters", json!({}))?;
    let characters = list["characters"]
        .as_array()
        .ok_or("Missing character list.")?;
    if characters.iter().any(|character| character["name"] == name) {
        mcp.tool("enter_world", json!({ "name": name }))?;
    } else {
        mcp.tool(
            "create_character",
            json!({ "name": name, "class": "knight" }),
        )?;
    }

    let visit = (|| {
        println!("Tools in world: {}", mcp.list_tools()?);
        walk_to_npc(&mut mcp)
    })();
    let logout = mcp.tool("logout", json!({}));
    visit?;
    println!("{}", logout?.as_str().unwrap_or("Logged out."));
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error}");
            ExitCode::FAILURE
        }
    }
}
