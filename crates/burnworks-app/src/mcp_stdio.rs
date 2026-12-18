//! `BurnWorks.exe --mcp-stdio`: an MCP server over stdin/stdout for AI agents that start their servers as programs.
//! It opens no window and does nothing itself: each message is handed to the BurnWorks that is already open (its
//! local MCP server, see `mcp`), using the port and secret key from BurnWorks' own settings, so the key need not be
//! written into the agent's settings. The open BurnWorks must have AI agents turned on (Edit > Settings > AI agents).
//! The same fixed list of design-only tools applies: nothing here can start, frame or fire the laser.

use serde_json::{json, Value};
use std::io::{BufRead, Read, Write};
use std::collections::HashMap;
use std::net::{Shutdown, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The port and key that BurnWorks' settings name, read afresh for every message (so a New key works at once).
pub fn settings() -> Option<(u16, String)> {
    let f = crate::data_dir()?.join("settings.json");
    let bytes = std::fs::read(f).ok()?;
    // A settings file saved by another program may start with a byte order mark.
    let v: Value = serde_json::from_slice(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes)).ok()?;
    let port = v.get("mcp_port").and_then(|p| p.as_u64()).and_then(|p| u16::try_from(p).ok()).unwrap_or(crate::mcp::PORT);
    Some((port, v.get("mcp_key")?.as_str()?.to_string()))
}

/// Runs the bridge on this program's stdin and stdout until the agent closes stdin.
pub fn main() -> i32 {
    let stdin = std::io::stdin();
    bridge(stdin.lock(), Arc::new(Mutex::new(std::io::stdout())), Arc::new(settings));
    0
}

const NOT_OPEN: &str = "BurnWorks is not open, or AI agents is off. How to fix it: open BurnWorks, turn on Edit > Settings > AI agents, then try again.";

/// The port and key to use, asked for afresh for every message.
type Cfg = Arc<dyn Fn() -> Option<(u16, String)> + Send + Sync>;
/// Chat calls that are waiting, by request id, so that a cancelled one can be hung up.
type Waiting = Arc<Mutex<HashMap<String, TcpStream>>>;

/// Hands each line (one JSON-RPC message) to BurnWorks and writes each answer as one line. A `chat` call waits for
/// the user, perhaps for hours, so it runs on its own thread and the other messages go on meanwhile.
pub fn bridge<W: Write + Send + 'static>(input: impl BufRead, out: Arc<Mutex<W>>, cfg: Cfg) {
    let waiting: Waiting = Default::default();
    for line in input.lines() {
        let Ok(line) = line else { break };
        let line = line.trim();
        if line.is_empty() { continue; }
        let msg: Value = serde_json::from_str(line).unwrap_or(Value::Null);
        if msg["method"] == "notifications/cancelled" {
            if let Some(s) = lock(&waiting).remove(&msg["params"]["requestId"].to_string()) { let _ = s.shutdown(Shutdown::Both); }
            continue;
        }
        if msg["method"] == "tools/call" && msg["params"]["name"] == crate::chat_link::TOOL && msg.get("id").is_some() {
            let (line, out, cfg, waiting) = (line.to_string(), out.clone(), cfg.clone(), waiting.clone());
            std::thread::spawn(move || chat(&line, &msg, &out, &cfg, &waiting));
            continue;
        }
        if let Some(answer) = forward(line, &*cfg) { if !say(&out, &answer) { break; } }
    }
    // The agent has gone: hang up, so that the next question is not handed to nobody.
    for (_, s) in lock(&waiting).drain() { let _ = s.shutdown(Shutdown::Both); }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
fn say<W: Write>(out: &Mutex<W>, line: &str) -> bool { let mut o = lock(out); writeln!(o, "{line}").and_then(|_| o.flush()).is_ok() }

/// One `chat` call. While it waits, an agent that asked for progress is told every minute that it is still waiting,
/// so it does not give up; otherwise the wait ends well before the half hour after which agents may.
fn chat<W: Write>(line: &str, msg: &Value, out: &Mutex<W>, cfg: &Cfg, waiting: &Waiting) {
    let id = msg["id"].clone();
    let Some((port, key)) = cfg() else { say(out, &rpc_error(id, NOT_OPEN)); return };
    let token = msg.pointer("/params/_meta/progressToken").cloned();
    let wait = if token.is_some() { crate::chat_link::WAIT_MAX } else { Duration::from_secs(25 * 60) };
    let name = id.to_string();
    let t0 = Instant::now();
    let mut connected = false;
    let got = send(port, &key, line, Some(wait)).and_then(|s| {
        lock(waiting).insert(name.clone(), s.try_clone()?);
        connected = true;
        receive(s, Duration::from_secs(60), &mut || {
            if let Some(t) = &token { say(out, &json!({ "jsonrpc": "2.0", "method": "notifications/progress", "params": { "progressToken": t, "progress": t0.elapsed().as_secs(), "message": "Waiting for the BurnWorks chat" } }).to_string()); }
            t0.elapsed() < wait + Duration::from_secs(60)
        })
    });
    // Cancelled: the agent expects no answer.
    if lock(waiting).remove(&name).is_none() && connected { return; }
    say(out, &match got { Ok((status, body)) => read_answer(id, status, &body), Err(_) => rpc_error(id, NOT_OPEN) });
}
fn rpc_error(id: Value, msg: &str) -> String { json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32000, "message": msg } }).to_string() }

/// How long the first message waits for BurnWorks to answer. BurnWorks opens Claude Code in the same moment it
/// turns AI agents on, so its server (and on a new PC its key) may come a moment after the agent starts; an agent
/// that is refused at the start marks BurnWorks as failed and never asks again (found on a laptop, 0.65.0).
pub const FIRST_WAIT: Duration = Duration::from_secs(20);

/// One message: the answer to write, or None for a notification (which needs none).
pub fn forward(line: &str, cfg: &dyn Fn() -> Option<(u16, String)>) -> Option<String> { forward_within(line, cfg, FIRST_WAIT) }

/// As `forward`; `initialize` keeps trying for up to `first` while BurnWorks is not there yet (or still has its old key).
pub fn forward_within(line: &str, cfg: &dyn Fn() -> Option<(u16, String)>, first: Duration) -> Option<String> {
    let Ok(msg) = serde_json::from_str::<Value>(line) else { return Some(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "The message is not valid JSON." } }).to_string()) };
    let id = msg.get("id").cloned();
    if msg["method"] == "initialize" {
        let t0 = Instant::now();
        loop {
            let tried = cfg().and_then(|(port, key)| post(port, &key, line).ok()).filter(|(s, _)| *s != 401);
            if let Some((status, body)) = tried { return Some(read_answer(id?, status, &body)); }
            if t0.elapsed() >= first { break; }
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    let Some((port, key)) = cfg() else { return id.map(|id| rpc_error(id, NOT_OPEN)) };
    let (status, body) = match post(port, &key, line) { Ok(r) => r, Err(_) => return id.map(|id| rpc_error(id, NOT_OPEN)) };
    Some(read_answer(id?, status, &body))
}

/// BurnWorks' answer to message `id`, or what went wrong and how to fix it.
fn read_answer(id: Value, status: u16, body: &str) -> String {
    match status {
        200 | 400 if !body.trim().is_empty() => body.trim().to_string(),
        401 => rpc_error(id, "BurnWorks refused the secret key in its settings. How to fix it: in BurnWorks, press New key in Edit > Settings > AI agents, then try again."),
        _ => rpc_error(id, &format!("BurnWorks answered {status}. How to fix it: update BurnWorks, or turn AI agents off and on again.")),
    }
}

/// POSTs one message to http://127.0.0.1:port/mcp; the status and body of the answer.
fn post(port: u16, key: &str, body: &str) -> std::io::Result<(u16, String)> {
    receive(send(port, key, body, None)?, Duration::from_secs(30), &mut || false)
}
fn send(port: u16, key: &str, body: &str, wait: Option<Duration>) -> std::io::Result<TcpStream> {
    let mut s = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs(2))?;
    let extra = wait.map(|w| format!("{}: {}\r\n", crate::mcp::WAIT_HEADER, w.as_secs())).unwrap_or_default();
    write!(s, "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nAccept: application/json\r\nAuthorization: Bearer {key}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())?;
    Ok(s)
}
/// Reads the whole answer. Each time nothing has come for `quiet`, `go_on` says whether to keep waiting.
fn receive(mut s: TcpStream, quiet: Duration, go_on: &mut dyn FnMut() -> bool) -> std::io::Result<(u16, String)> {
    use std::io::ErrorKind::{Interrupted, TimedOut, WouldBlock};
    s.set_read_timeout(Some(quiet))?;
    let mut got = Vec::new();
    let mut part = [0u8; 16 * 1024];
    while got.len() < 8 * 1024 * 1024 {
        match s.read(&mut part) {
            Ok(0) => break,
            Ok(n) => got.extend_from_slice(&part[..n]),
            Err(e) if e.kind() == Interrupted => {}
            Err(e) if matches!(e.kind(), WouldBlock | TimedOut) => if !go_on() { return Err(e); },
            Err(e) => return Err(e),
        }
    }
    if got.is_empty() { return Err(std::io::ErrorKind::UnexpectedEof.into()); }
    let text = String::from_utf8_lossy(&got);
    let (head, rest) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = head.split_whitespace().nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
    Ok((status, rest.to_string()))
}
