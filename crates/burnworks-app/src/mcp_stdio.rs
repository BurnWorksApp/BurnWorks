//! `BurnWorks.exe --mcp-stdio`: an MCP server over stdin/stdout for AI agents that start their servers as programs.
//! It opens no window and does nothing itself: each message is handed to the BurnWorks that is already open (its
//! local MCP server, see `mcp`), using the port and secret key from BurnWorks' own settings, so the key need not be
//! written into the agent's settings. The open BurnWorks must have AI agents turned on (Edit > Settings > AI agents).
//! The same fixed list of design-only tools applies: nothing here can start, frame or fire the laser.

use serde_json::{json, Value};
use std::io::{BufRead, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

/// The port and key that BurnWorks' settings name, read afresh for every message (so a New key works at once).
pub fn settings() -> Option<(u16, String)> {
    let f = crate::data_dir()?.join("settings.json");
    let v: Value = serde_json::from_slice(&std::fs::read(f).ok()?).ok()?;
    let port = v.get("mcp_port").and_then(|p| p.as_u64()).and_then(|p| u16::try_from(p).ok()).unwrap_or(crate::mcp::PORT);
    Some((port, v.get("mcp_key")?.as_str()?.to_string()))
}

/// Runs the bridge on this program's stdin and stdout until the agent closes stdin.
pub fn main() -> i32 {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    bridge(stdin.lock(), &mut out, &settings);
    0
}

const NOT_OPEN: &str = "BurnWorks is not open, or AI agents is off. How to fix it: open BurnWorks, turn on Edit > Settings > AI agents, then try again.";

/// Hands each line (one JSON-RPC message) to BurnWorks and writes each answer as one line.
pub fn bridge(input: impl BufRead, out: &mut impl Write, cfg: &dyn Fn() -> Option<(u16, String)>) {
    for line in input.lines() {
        let Ok(line) = line else { break };
        let line = line.trim();
        if line.is_empty() { continue; }
        if let Some(answer) = forward(line, cfg) {
            if writeln!(out, "{answer}").and_then(|_| out.flush()).is_err() { break; }
        }
    }
}

fn rpc_error(id: Value, msg: &str) -> String { json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32000, "message": msg } }).to_string() }

/// One message: the answer to write, or None for a notification (which needs none).
pub fn forward(line: &str, cfg: &dyn Fn() -> Option<(u16, String)>) -> Option<String> {
    let Ok(msg) = serde_json::from_str::<Value>(line) else { return Some(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "The message is not valid JSON." } }).to_string()) };
    let id = msg.get("id").cloned();
    let Some((port, key)) = cfg() else { return id.map(|id| rpc_error(id, NOT_OPEN)) };
    let (status, body) = match post(port, &key, line) { Ok(r) => r, Err(_) => return id.map(|id| rpc_error(id, NOT_OPEN)) };
    let id = id?;
    match status {
        200 | 400 if !body.trim().is_empty() => Some(body.trim().to_string()),
        401 => Some(rpc_error(id, "BurnWorks refused the secret key in its settings. How to fix it: in BurnWorks, press New key in Edit > Settings > AI agents, then try again.")),
        _ => Some(rpc_error(id, &format!("BurnWorks answered {status}. How to fix it: update BurnWorks, or turn AI agents off and on again."))),
    }
}

/// POSTs one message to http://127.0.0.1:port/mcp; the status and body of the answer.
fn post(port: u16, key: &str, body: &str) -> std::io::Result<(u16, String)> {
    let mut s = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs(2))?;
    s.set_read_timeout(Some(Duration::from_secs(30)))?;
    write!(s, "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nAccept: application/json\r\nAuthorization: Bearer {key}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())?;
    let mut got = Vec::new();
    s.take(8 * 1024 * 1024).read_to_end(&mut got)?;
    let text = String::from_utf8_lossy(&got);
    let (head, rest) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = head.split_whitespace().nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
    Ok((status, rest.to_string()))
}
