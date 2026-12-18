//! The AI chat bar's engine: talks to the AI service the user chose (Claude, an OpenAI-style service, or a model
//! running on this PC with Ollama) with the user's own key, and lets the model change the design through the same
//! fixed, design-only tools as AI agents (`mcp::TOOLS`, carried out by `mcp::run` on the screen thread, with undo).
//! Nothing here can start, frame or fire the laser, or move the head: a person checks the design and presses Start.
//!
//! The conversation runs on its own thread; each tool use is handed to the screen thread as an `mcp::Call` and its
//! answer goes back to the model.

use crate::mcp;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

/// Which service, its address and model, and the user's key (Settings; never in exported settings).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct AiPrefs {
    /// 0: not set up, 1: Claude, 2: OpenAI-style service, 3: Ollama on this PC, 4: the user's own Claude Code session
    /// (see `chat_link`; needs no model, address or key).
    pub provider: u8,
    pub model: String,
    /// The service's address (empty: the usual one).
    pub url: String,
    pub key: String,
    /// Where the user said Claude Code is, when it is not in the usual places (empty: look there).
    pub claude_path: String,
}

pub const PROVIDERS: [&str; 4] = ["Claude (Anthropic)", "OpenAI-style service", "Ollama on this PC", "Claude Code (your own session)"];
pub const CLAUDE_CODE: u8 = 4;
/// The model filled in when a service is chosen.
pub fn default_model(provider: u8) -> &'static str { match provider { 1 => "claude-sonnet-5-5", 3 => "llama3.1", _ => "" } }
pub fn default_url(provider: u8) -> &'static str { match provider { 1 => "https://api.anthropic.com", 2 => "https://api.openai.com/v1", _ => "http://localhost:11434" } }

impl AiPrefs {
    /// Ready to chat, or what is missing and how to fix it.
    pub fn ready(&self) -> Result<(), String> {
        if self.provider == CLAUDE_CODE { return Ok(()); }
        if !(1..=3).contains(&self.provider) { return Err("the AI chat is not set up yet. How to fix it: choose a service in the AI chat set-up".into()); }
        if self.model.trim().is_empty() { return Err("no model is chosen. How to fix it: type the model's name in the AI chat set-up".into()); }
        if self.provider != 3 && self.key.trim().is_empty() { return Err("no key is set. How to fix it: paste your key from the service's website into the AI chat set-up".into()); }
        let u = self.base();
        if !(u.starts_with("https://") || u.starts_with("http://localhost") || u.starts_with("http://127.0.0.1")) { return Err("the service's address must start with https:// (or be on this PC). How to fix it: check the address in the AI chat set-up".into()); }
        Ok(())
    }
    pub fn valid(&self) -> bool { self.provider <= CLAUDE_CODE && self.model.len() <= 200 && self.url.len() <= 500 && self.key.len() <= 1000 && self.claude_path.len() <= 1000 }
    fn base(&self) -> String { let u = if self.url.trim().is_empty() { default_url(self.provider) } else { self.url.trim() }; u.trim_end_matches('/').to_string() }
    fn claude(&self) -> bool { self.provider == 1 }
    /// Where requests go.
    pub fn endpoint(&self) -> String {
        let b = self.base();
        match self.provider { 1 => format!("{b}/v1/messages"), 3 if !b.ends_with("/v1") => format!("{b}/v1/chat/completions"), _ => format!("{b}/chat/completions") }
    }
}

/// Sends one request: the address, the headers and the JSON body; the answer's status and JSON body.
pub type Http = Arc<dyn Fn(&str, &[(String, String)], &Value) -> Result<(u16, Value), String> + Send + Sync>;

/// HTTPS through Windows' own TLS.
pub fn real_http() -> Http {
    Arc::new(|url: &str, headers: &[(String, String)], body: &Value| {
        let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
        let agent: ureq::Agent = ureq::Agent::config_builder().tls_config(tls).timeout_global(Some(Duration::from_secs(180))).http_status_as_error(false).build().into();
        let mut req = agent.post(url);
        for (k, v) in headers { req = req.header(k.as_str(), v.as_str()); }
        let mut r = req.send_json(body).map_err(|e| e.to_string())?;
        let status = r.status().as_u16();
        let text = r.body_mut().with_config().limit(8 * 1024 * 1024).read_to_string().map_err(|e| e.to_string())?;
        Ok((status, serde_json::from_str(&text).unwrap_or(json!({ "error": { "message": text.chars().take(300).collect::<String>() } }))))
    })
}

/// What the conversation thread tells the screen.
#[derive(Debug)]
pub enum Out {
    /// The model's words.
    Text(String),
    /// A design change it made (or was refused).
    Step(String),
    Problem(String),
    /// The turn is over: its messages, to send again with the next question.
    Done(Vec<Value>),
}

const SYSTEM: &str = "You are the AI helper inside BurnWorks, a laser cutting and engraving design program. You can look at and change the user's design only with the tools given. Units are millimetres; x goes right and y goes up from the bed's corner; keep shapes on the bed (get_design gives its size). When the user says this, it or these, they mean the shapes get_design lists as selected. Shape ids change when shapes are deleted or combined: call get_design again then. Export or save files only when the user asks. You cannot start, frame or fire the laser, or move its head: a person checks the design and presses Start in BurnWorks. Every change can be undone with Ctrl+Z. Keep answers short and plain.";
/// Most model requests for one question (each tool round is one).
pub const MAX_ROUNDS: usize = 20;
const MAX_RESULT: usize = 20_000;

/// The tools, in each service's shape.
fn tools(claude: bool) -> Value {
    let list = mcp::tool_list();
    Value::Array(list.as_array().cloned().unwrap_or_default().into_iter().map(|t| {
        let (n, d, s) = (t["name"].clone(), t["description"].clone(), t["inputSchema"].clone());
        if claude { json!({ "name": n, "description": d, "input_schema": s }) } else { json!({ "type": "function", "function": { "name": n, "description": d, "parameters": s } }) }
    }).collect())
}

/// The model's answer: its words, and the tools it wants used (id, name, arguments); and the message to keep.
fn read_answer(claude: bool, v: &Value) -> Result<(String, Vec<(String, String, Value)>, Value), String> {
    if claude {
        let content = v["content"].as_array().ok_or("the service's answer had no content")?;
        let text = content.iter().filter(|c| c["type"] == "text").filter_map(|c| c["text"].as_str()).collect::<Vec<_>>().join("\n");
        let calls = content.iter().filter(|c| c["type"] == "tool_use").map(|c| (c["id"].as_str().unwrap_or("").to_string(), c["name"].as_str().unwrap_or("").to_string(), c["input"].clone())).collect();
        Ok((text, calls, json!({ "role": "assistant", "content": content })))
    } else {
        let m = &v["choices"][0]["message"];
        if m.is_null() { return Err("the service's answer had no message".into()); }
        let text = m["content"].as_str().unwrap_or("").to_string();
        let calls = m["tool_calls"].as_array().cloned().unwrap_or_default().iter().map(|c| {
            let f = &c["function"];
            let args = match &f["arguments"] { Value::String(s) => serde_json::from_str(s).unwrap_or(json!({})), a => a.clone() };
            (c["id"].as_str().unwrap_or("").to_string(), f["name"].as_str().unwrap_or("").to_string(), args)
        }).collect();
        let mut keep = json!({ "role": "assistant", "content": text });
        if let Some(tc) = m.get("tool_calls").filter(|t| t.is_array()) { keep["tool_calls"] = tc.clone(); }
        Ok((text, calls, keep))
    }
}

/// A failed request, in plain words with how to fix it.
fn problem(p: &AiPrefs, status: u16, v: &Value) -> String {
    let said = v["error"]["message"].as_str().or_else(|| v["error"].as_str()).unwrap_or("").chars().take(200).collect::<String>();
    let fix = match status {
        401 | 403 => "check the key in the AI chat set-up".to_string(),
        404 => format!("check the model name ({}) and the address in the AI chat set-up", p.model),
        429 => "wait a minute and try again (the service is limiting requests), or check your account".into(),
        _ if status >= 500 => "try again in a little while".into(),
        _ => "check the AI chat set-up".into(),
    };
    format!("The AI service answered {status}{}. How to fix it: {fix}.", if said.is_empty() { String::new() } else { format!(" ({said})") })
}

/// One question: talks to the model until it answers without using a tool (or MAX_ROUNDS), handing each tool use to
/// the screen thread through `calls`. `history` is the earlier turns' messages.
pub fn ask(p: &AiPrefs, http: &Http, history: &[Value], question: &str, calls: &Sender<mcp::Call>, out: &Sender<Out>, cancel: &AtomicBool, wake: &(dyn Fn() + Send + Sync)) {
    let say = |o: Out| { let _ = out.send(o); wake(); };
    if let Err(e) = p.ready() { say(Out::Problem(format!("The AI chat cannot start: {e}."))); say(Out::Done(vec![])); return; }
    let claude = p.claude();
    let mut turn = vec![json!({ "role": "user", "content": question })];
    let mut headers = vec![("content-type".to_string(), "application/json".to_string())];
    if claude { headers.push(("x-api-key".into(), p.key.trim().into())); headers.push(("anthropic-version".into(), "2023-06-01".into())); }
    else if !p.key.trim().is_empty() { headers.push(("authorization".into(), format!("Bearer {}", p.key.trim()))); }
    for _ in 0..MAX_ROUNDS {
        if cancel.load(Ordering::Relaxed) { say(Out::Problem("Stopped.".into())); break; }
        let msgs: Vec<Value> = history.iter().chain(turn.iter()).cloned().collect();
        let body = if claude { json!({ "model": p.model.trim(), "max_tokens": 2048, "system": SYSTEM, "tools": tools(true), "messages": msgs }) }
            else { json!({ "model": p.model.trim(), "tools": tools(false), "messages": std::iter::once(json!({ "role": "system", "content": SYSTEM })).chain(msgs).collect::<Vec<_>>() }) };
        let (status, v) = match http(&p.endpoint(), &headers, &body) {
            Ok(r) => r,
            Err(e) => { say(Out::Problem(if p.provider == 3 { format!("Ollama did not answer ({e}). How to fix it: start Ollama on this PC and fetch the model (ollama pull {}).", p.model.trim()) } else { format!("The AI service could not be reached ({e}). How to fix it: check the internet connection and the address in the AI chat set-up.") })); break; }
        };
        if status != 200 { say(Out::Problem(problem(p, status, &v))); break; }
        let (text, used, keep) = match read_answer(claude, &v) { Ok(a) => a, Err(e) => { say(Out::Problem(format!("The AI service's answer could not be read: {e}."))); break } };
        turn.push(keep);
        if !text.trim().is_empty() { say(Out::Text(text.trim().to_string())); }
        if used.is_empty() { say(Out::Done(turn)); return; }
        let mut results = Vec::new();
        for (id, name, args) in used {
            let r: Result<Value, String> = if !mcp::TOOLS.contains(&name.as_str()) { Err(format!("There is no tool called {name:?}.")) } else {
                let (tx, rx) = std::sync::mpsc::channel();
                if calls.send(mcp::Call { tool: name.clone(), args, reply: tx }).is_err() { Err("BurnWorks is closing.".into()) }
                else { wake(); rx.recv_timeout(Duration::from_secs(30)).unwrap_or_else(|_| Err("BurnWorks did not answer in time.".into())) }
            };
            match &r { Ok(_) => say(Out::Step(format!("used {name}"))), Err(e) => say(Out::Step(format!("{name} was refused: {}", e.lines().next().unwrap_or("")))) }
            let (text, err) = match r { Ok(v) => (v.to_string(), false), Err(e) => (e, true) };
            let text: String = text.chars().take(MAX_RESULT).collect();
            results.push(if claude { json!({ "type": "tool_result", "tool_use_id": id, "content": text, "is_error": err }) } else { json!({ "role": "tool", "tool_call_id": id, "content": text }) });
        }
        if claude { turn.push(json!({ "role": "user", "content": results })); } else { turn.extend(results); }
    }
    // Stopped part way: the turn is not kept (a half-finished tool exchange cannot be sent again).
    say(Out::Done(vec![]));
}

/// Starts `ask` on its own thread; the screen reads `Out` from the returned receiver.
pub fn start(p: AiPrefs, http: Http, history: Vec<Value>, question: String, calls: Sender<mcp::Call>, cancel: Arc<AtomicBool>, wake: Arc<dyn Fn() + Send + Sync>) -> Receiver<Out> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || ask(&p, &http, &history, &question, &calls, &tx, &cancel, &*wake));
    rx
}
