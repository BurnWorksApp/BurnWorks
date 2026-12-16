//! The AI chat bar answered by the user's own Claude Code session (or another AI agent that speaks MCP).
//!
//! BurnWorks does not reach into the session. The session, opened and signed in by the user, connects to BurnWorks'
//! local server (see `mcp`) and uses its `chat` tool: the tool hands over what the user typed in the chat bar, the
//! agent changes the design with the usual design-only tools, and its next `chat` call brings the answer and waits
//! for the next question. So no session id, key or login is ever given to BurnWorks.

use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const TOOL: &str = "chat";
/// How long `chat` waits for a question before answering "nothing yet", when the agent does not say: short enough
/// for agents that give up on a request after a minute.
pub const WAIT: Duration = Duration::from_secs(50);
/// The longest wait (the stdio bridge asks for it, and tells the agent it is still waiting).
pub const WAIT_MAX: Duration = Duration::from_secs(6 * 3600);
/// Between two `chat` calls the agent still counts as connected for this long.
const LINGER: Duration = Duration::from_secs(20);
const MAX_REPLY: usize = 20_000;
/// What to type into a session that is already open.
pub const PHRASE: &str = "Connect to the BurnWorks chat and answer what I type there.";

#[derive(Default)]
struct State {
    on: bool,
    queue: VecDeque<String>,
    /// The newest waiting call; an older one gives way to it.
    turn: u64,
    waiting: bool,
    working: bool,
    stopped: bool,
    replies: Vec<String>,
    seen: Option<Instant>,
}

/// What the chat bar shows about the session.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Link { Away, Ready, Working }

/// Where the chat bar and the agent's `chat` calls meet.
#[derive(Default)]
pub struct Hub { s: Mutex<State>, bell: Condvar }

impl Hub {
    fn state(&self) -> MutexGuard<'_, State> { self.s.lock().unwrap_or_else(|e| e.into_inner()) }

    /// Whether the chat bar is set to Claude Code. Off forgets everything waiting.
    pub fn set_on(&self, on: bool) {
        let mut s = self.state();
        if s.on == on { return; }
        *s = State { on, turn: s.turn + 1, ..Default::default() };
        self.bell.notify_all();
    }
    /// The user's question, for the session to pick up.
    pub fn ask(&self, q: String) { let mut s = self.state(); s.stopped = false; s.queue.push_back(q); self.bell.notify_all(); }
    /// Stop: takes back a question nobody has picked up, or has the agent's next design change refused.
    pub fn stop(&self) { let mut s = self.state(); s.queue.clear(); s.stopped = s.working; s.working = false; }
    pub fn stopped(&self) -> bool { self.state().stopped }
    /// A question is waiting or being worked on.
    pub fn busy(&self) -> bool { let s = self.state(); s.working || !s.queue.is_empty() }
    pub fn take_replies(&self) -> Vec<String> { std::mem::take(&mut self.state().replies) }
    pub fn link(&self) -> Link {
        let s = self.state();
        if s.working { Link::Working } else if s.waiting || s.seen.is_some_and(|t| t.elapsed() < LINGER) { Link::Ready } else { Link::Away }
    }

    /// One `chat` call: shows `reply`, then waits up to `limit` for the next question. `gone` says that the agent has
    /// hung up, so a question is never handed to nobody.
    pub fn chat(&self, reply: Option<&str>, limit: Duration, gone: &dyn Fn() -> bool, wake: &dyn Fn()) -> Result<Option<String>, String> {
        const OFF: &str = "The BurnWorks chat is not set to Claude Code. How to fix it: in BurnWorks, open Set up in the AI chat and choose Claude Code.";
        let t0 = Instant::now();
        let mut s = self.state();
        if !s.on { return Err(OFF.into()); }
        if let Some(r) = reply.map(str::trim).filter(|r| !r.is_empty()) { s.replies.push(r.chars().take(MAX_REPLY).collect()); }
        s.turn += 1;
        let mine = s.turn;
        s.waiting = true;
        s.working = false;
        s.stopped = false;
        self.bell.notify_all();
        wake();
        let r = loop {
            if !s.on { break Err(OFF.into()); }
            if s.turn != mine { return Err("Another session has taken over the BurnWorks chat. Do not call chat again unless the user asks for it.".into()); }
            if gone() { s.waiting = false; s.seen = None; wake(); return Ok(None); }
            if let Some(q) = s.queue.pop_front() { s.working = true; break Ok(Some(q)); }
            let left = limit.saturating_sub(t0.elapsed());
            if left.is_zero() { break Ok(None); }
            s = self.bell.wait_timeout(s, left.min(Duration::from_millis(250))).unwrap_or_else(|e| e.into_inner()).0;
        };
        s.waiting = false;
        s.seen = Some(Instant::now());
        wake();
        r
    }
    /// The question could not be delivered: it waits for the next call.
    pub fn give_back(&self, q: String) { let mut s = self.state(); s.working = false; s.seen = None; s.queue.push_front(q); self.bell.notify_all(); }
}

/// What the agent is told with a question, or when nothing was typed.
pub fn answer(q: Option<&str>) -> Value {
    match q {
        Some(q) => json!({ "message": q, "next": "Do this with the BurnWorks design tools, then call chat again with your answer in reply." }),
        None => json!({ "message": null, "next": "Nothing typed yet. Call chat again to keep listening." }),
    }
}

/// The `chat` tool, for tools/list.
pub fn tool() -> Value {
    json!({ "name": TOOL, "description": "Connects this session to the AI chat bar in BurnWorks. Waits until the user types there and returns their message. Carry it out with the BurnWorks design tools, then call chat again with your short, plain answer in reply: it is shown in BurnWorks, and the call waits for the next message. Keep calling it until the user says to disconnect. A call can wait for hours, perhaps as a background task: that is normal; do not poll or call it twice.",
        "inputSchema": { "type": "object", "properties": {
            "reply": { "type": "string", "description": "Your answer to the last message (leave out on the first call)" },
            "max_wait_seconds": { "type": "integer", "minimum": 5, "maximum": WAIT_MAX.as_secs(), "description": "Only if this agent stops long tool calls: return after this long if nothing was typed" } } } })
}

/// How long this call may wait: what the agent asked for, or `usual`.
pub fn wait_of(args: &Value, usual: Duration) -> Duration {
    args.get("max_wait_seconds").and_then(|v| v.as_u64()).map(|s| Duration::from_secs(s.max(5))).unwrap_or(usual).min(WAIT_MAX)
}

/// The Claude Code program on this PC.
pub fn find_claude() -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Some(h) = std::env::var_os("USERPROFILE") { dirs.push(PathBuf::from(h).join(".local").join("bin")); }
    if let Some(h) = std::env::var_os("APPDATA") { dirs.push(PathBuf::from(h).join("npm")); }
    dirs.iter().filter(|d| d.is_absolute()).flat_map(|d| [d.join("claude.exe"), d.join("claude.cmd")]).find(|f| f.is_file())
}

/// The command that connects BurnWorks to every Claude Code session of this user (run once in a terminal).
pub fn add_command(exe: &str) -> String { format!("claude mcp add --scope user burnworks -- \"{exe}\" --mcp-stdio") }

/// How the Open button starts Claude Code: an ordinary session in its own window, which can use BurnWorks' tools
/// and nothing else on the PC. The first words go first: the options after them take lists.
pub fn launch_args(config: &str) -> Vec<String> {
    [PHRASE, "--mcp-config", config, "--strict-mcp-config", "--allowedTools", "mcp__burnworks", "--tools", ""].map(String::from).to_vec()
}

/// Opens Claude Code in a new window, connected to this BurnWorks. The user signs in there if it asks.
pub fn open_claude() -> Result<(), String> {
    let claude = find_claude().ok_or("Claude Code was not found on this PC.\nHow to fix it: install it from claude.com/claude-code, sign in once, then press Open Claude Code again.")?;
    let dir = crate::data_dir().ok_or("BurnWorks has no settings folder on this PC.")?.join("claude-code-chat");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not make the folder {}: {e}", dir.display()))?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let config = dir.join("burnworks-mcp.json");
    let body = json!({ "mcpServers": { "burnworks": { "command": exe.display().to_string(), "args": ["--mcp-stdio"] } } });
    std::fs::write(&config, body.to_string()).map_err(|e| format!("Could not write {}: {e}", config.display()))?;
    let mut c = std::process::Command::new(claude);
    c.args(launch_args(&config.display().to_string())).current_dir(&dir);
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x10); } // CREATE_NEW_CONSOLE
    c.spawn().map(|_| ()).map_err(|e| format!("Could not open Claude Code: {e}"))
}
