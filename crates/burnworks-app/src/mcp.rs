//! Local MCP server: lets an AI agent on this computer (one the user sets up, such as Claude Code) work on the design
//! through the Model Context Protocol, over HTTP on 127.0.0.1 only, with a secret key.
//!
//! What an agent can do is fixed by `TOOLS` below: look at the design, add, change, combine and delete shapes and
//! text, trace a picture, change a layer's settings, import and export files and save the project. There is no tool that starts, frames, fires or
//! moves the laser, and the tools only ever touch the design (never the laser connection): a person always presses
//! Start. Every change goes through the editor's undo, so Ctrl+Z takes it back.
//!
//! The server is off until the user turns it on in Settings. It answers only requests that carry the key, refuses
//! requests from web pages (a browser sends an Origin header), and caps the size of what it reads.

use crate::chat_link::{self, Hub};
use crate::doc::*;
use crate::mcp_shapes;
use burnworks_core::checker::Pt;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

/// The port used unless the user picks another.
pub const PORT: u16 = 47801;
/// Largest request body read (bytes).
const MAX_BODY: usize = 2 * 1024 * 1024;
/// Most requests answered at the same time (one of them may be a waiting `chat`).
const MAX_AT_ONCE: usize = 16;
/// How many seconds a `chat` call may wait, from BurnWorks' own stdio bridge.
pub const WAIT_HEADER: &str = "x-burnworks-wait";
/// Protocol versions understood, newest first.
const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

/// The tools an agent can use. None of them reaches the laser.
pub const TOOLS: [&str; 23] = ["get_design", "add_rectangle", "add_ellipse", "add_path", "add_text", "move_shapes", "move_to_layer", "delete_shapes", "set_layer", "import_file", "save_project",
    // In mcp_shapes.rs:
    "change_shapes", "copy_shapes", "combine_shapes", "outline_shapes", "align_shapes", "group_shapes", "add_polygon", "change_text", "text_on_line", "trace_picture", "export_file", "undo_change"];

/// A tool call waiting for the design (answered on the screen's thread, where the design lives).
pub struct Call { pub tool: String, pub args: Value, pub reply: Sender<Result<Value, String>> }

/// A running server: stop it by dropping it (or `stop`).
pub struct Server { pub port: u16, stop: Arc<AtomicBool>, pub calls: Receiver<Call> }
impl Server {
    pub fn stop(&self) { self.stop.store(true, Ordering::Relaxed); }
}
impl Drop for Server { fn drop(&mut self) { self.stop(); } }

/// A new secret key: 32 hexadecimal characters from the system's random hashing keys and the time.
pub fn new_key() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut s = String::new();
    for k in 0..2u64 {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(k);
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        h.write_u32(std::process::id());
        s += &format!("{:016x}", h.finish());
    }
    s
}

/// Starts listening on 127.0.0.1:`port`. `wake` is called when a tool call arrives (to redraw the screen).
/// `hub` joins the `chat` tool to the AI chat bar.
pub fn start(port: u16, key: String, hub: Arc<Hub>, wake: impl Fn() + Send + Sync + 'static) -> Result<Server, String> {
    if key.len() < 16 { return Err("The secret key is missing.\nHow to fix it: press New key in the AI agents window.".into()); }
    let l = TcpListener::bind(("127.0.0.1", port)).map_err(|e| format!("Port {port} could not be used ({e}).\nHow to fix it: choose another port in the AI agents window, or close the program using it."))?;
    l.set_nonblocking(true).map_err(|e| e.to_string())?;
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = channel();
    let st = stop.clone();
    let shared = Arc::new((key, hub, wake));
    let at_once = Arc::new(AtomicUsize::new(0));
    std::thread::spawn(move || {
        while !st.load(Ordering::Relaxed) {
            match l.accept() {
                Ok((s, _)) => {
                    let _ = s.set_nonblocking(false);
                    if at_once.fetch_add(1, Ordering::Relaxed) >= MAX_AT_ONCE { at_once.fetch_sub(1, Ordering::Relaxed); continue; }
                    // Each request on its own thread: a chat call waiting for a question must not hold up the others.
                    let (sh, tx, st, n) = (shared.clone(), tx.clone(), st.clone(), at_once.clone());
                    std::thread::spawn(move || { serve(s, &sh.0, &tx, &sh.1, &st, &sh.2); n.fetch_sub(1, Ordering::Relaxed); });
                }
                Err(_) => std::thread::sleep(Duration::from_millis(50)),
            }
        }
    });
    Ok(Server { port, stop, calls: rx })
}

/// One HTTP request: checked, answered, closed.
fn serve(s: TcpStream, key: &str, tx: &Sender<Call>, hub: &Hub, stop: &AtomicBool, wake: &dyn Fn()) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(5)));
    let Ok(mut w) = s.try_clone() else { return };
    let Ok(line) = s.try_clone() else { return };
    let mut r = BufReader::new(s);
    // The question handed over by this request, in case it cannot be delivered.
    let mut handed: Option<String> = None;
    let (status, body) = match read_request(&mut r) {
        Err(code) => (code, String::new()),
        Ok(req) => {
            let usual = req.header(WAIT_HEADER).and_then(|v| v.parse().ok()).map(Duration::from_secs).unwrap_or(chat_link::WAIT);
            answer(&req, key, &mut |c: Call| {
                if c.tool == chat_link::TOOL {
                    let gone = || stop.load(Ordering::Relaxed) || hung_up(&line);
                    let got = hub.chat(c.args.get("reply").and_then(|v| v.as_str()), chat_link::wait_of(&c.args, usual), &gone, wake);
                    handed = got.as_ref().ok().cloned().flatten();
                    let _ = c.reply.send(got.map(|q| chat_link::answer(q.as_deref())));
                    return true;
                }
                let ok = tx.send(c).is_ok(); wake(); ok
            })
        }
    };
    let reason = match status { 200 => "OK", 202 => "Accepted", 400 => "Bad Request", 401 => "Unauthorized", 403 => "Forbidden", 404 => "Not Found", 405 => "Method Not Allowed", 413 => "Payload Too Large", _ => "Error" };
    let head = format!("HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n{}\r\n", body.len(), if status == 405 { "Allow: POST\r\n" } else { "" });
    let sent = w.write_all(head.as_bytes()).and_then(|_| w.write_all(body.as_bytes()));
    if let (Err(_), Some(q)) = (sent, handed) { hub.give_back(q); wake(); }
}

/// The agent has closed its end of the connection (it was stopped, or gave up waiting).
fn hung_up(s: &TcpStream) -> bool {
    if s.set_nonblocking(true).is_err() { return true; }
    let r = s.peek(&mut [0u8; 1]);
    let _ = s.set_nonblocking(false);
    match r { Ok(n) => n == 0, Err(e) => e.kind() != std::io::ErrorKind::WouldBlock }
}

/// What was asked: method, path, headers (names in lower case) and body.
pub struct Req { pub method: String, pub path: String, pub headers: Vec<(String, String)>, pub body: Vec<u8> }
impl Req { fn header(&self, n: &str) -> Option<&str> { self.headers.iter().find(|h| h.0 == n).map(|h| h.1.as_str()) } }

fn read_request(r: &mut impl BufRead) -> Result<Req, u16> {
    let mut line = String::new();
    let mut total = 0;
    let mut next = |r: &mut dyn BufRead, line: &mut String| -> Result<(), u16> { line.clear(); let n = r.take(8192).read_line(line).map_err(|_| 400u16)?; total += n; if n == 0 || total > 32 * 1024 { Err(400) } else { Ok(()) } };
    next(r, &mut line)?;
    let mut p = line.split_whitespace();
    let (method, path) = (p.next().unwrap_or("").to_string(), p.next().unwrap_or("").to_string());
    let mut headers = vec![];
    loop {
        next(r, &mut line)?;
        let l = line.trim_end();
        if l.is_empty() { break; }
        if let Some((k, v)) = l.split_once(':') { headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string())); }
        if headers.len() > 64 { return Err(400); }
    }
    let len: usize = headers.iter().find(|h| h.0 == "content-length").and_then(|h| h.1.parse().ok()).unwrap_or(0);
    if len > MAX_BODY { return Err(413); }
    let mut body = vec![0; len];
    r.read_exact(&mut body).map_err(|_| 400u16)?;
    Ok(Req { method, path, headers, body })
}

/// Same answer either way, so the key cannot be guessed a character at a time.
fn same(a: &str, b: &str) -> bool { a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0 }

/// The HTTP status and JSON body for a request. `call` hands a tool call to the design; false if nobody listens.
pub fn answer(req: &Req, key: &str, call: &mut dyn FnMut(Call) -> bool) -> (u16, String) {
    if req.path.split('?').next() != Some("/mcp") { return (404, String::new()); }
    // Web pages send an Origin; only programs on this computer (which do not) may use the server.
    if let Some(o) = req.header("origin") { if !(o.starts_with("http://127.0.0.1") || o.starts_with("http://localhost")) { return (403, String::new()); } }
    let token = req.header("authorization").and_then(|a| a.strip_prefix("Bearer ")).unwrap_or("");
    if !same(token.trim(), key) { return (401, json!({"error": "The secret key is missing or wrong. Copy it again from BurnWorks: Edit > Settings > AI agents."}).to_string()); }
    if req.method != "POST" { return (405, String::new()); }
    let Ok(msg) = serde_json::from_slice::<Value>(&req.body) else { return (400, rpc_error(Value::Null, -32700, "The request is not valid JSON.")) };
    if msg.is_array() { return (400, rpc_error(Value::Null, -32600, "Send one request at a time.")); }
    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("");
    // Notifications (no id) need no answer.
    let Some(id) = id else { return (202, String::new()) };
    let result = match method {
        "initialize" => {
            let asked = msg.pointer("/params/protocolVersion").and_then(|v| v.as_str()).unwrap_or("");
            let v = if VERSIONS.contains(&asked) { asked } else { VERSIONS[0] };
            json!({ "protocolVersion": v, "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": { "name": "BurnWorks", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "BurnWorks laser design. Units are millimetres; x goes right and y goes up from the bed's corner. These tools change the design only: they cannot start, frame or fire the laser. A person checks the design and presses Start in BurnWorks. If the user asks you to connect to the BurnWorks chat, call the chat tool and keep answering there." })
        }
        "ping" => json!({}),
        "tools/list" => { let mut t = tool_list(); if let Some(a) = t.as_array_mut() { a.push(chat_link::tool()); } json!({ "tools": t }) }
        "tools/call" => {
            let name = msg.pointer("/params/name").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if name != chat_link::TOOL && !TOOLS.contains(&name.as_str()) { return (200, rpc_error(id, -32602, &format!("There is no tool called {name:?}."))); }
            let args = msg.pointer("/params/arguments").cloned().unwrap_or(json!({}));
            let (tx, rx) = channel();
            if !call(Call { tool: name, args, reply: tx }) { return (200, rpc_error(id, -32603, "BurnWorks is closing.")); }
            match rx.recv_timeout(Duration::from_secs(20)) {
                Ok(Ok(mut v)) => {
                    // Pictures attached in the chat go to the agent as pictures, not as text.
                    let pics = v.as_object_mut().and_then(|o| o.remove("_images")).and_then(|i| i.as_array().cloned()).unwrap_or_default();
                    let mut content = vec![json!({ "type": "text", "text": v.to_string() })];
                    content.extend(pics.into_iter().map(|i| json!({ "type": "image", "data": i["data"], "mimeType": i["mimeType"] })));
                    json!({ "content": content, "structuredContent": v, "isError": false })
                }
                Ok(Err(e)) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
                Err(_) => json!({ "content": [{ "type": "text", "text": "BurnWorks did not answer in time (it may be busy or showing a message). Try again." }], "isError": true }),
            }
        }
        _ => return (200, rpc_error(id, -32601, &format!("Unknown method {method:?}."))),
    };
    (200, json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string())
}

fn rpc_error(id: Value, code: i64, msg: &str) -> String { json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": msg } }).to_string() }

/// The tools with what they take, for tools/list.
pub fn tool_list() -> Value {
    let num = |d: &str| json!({ "type": "number", "description": d });
    let layer = json!({ "type": "integer", "minimum": 0, "maximum": 29, "description": "Layer number (0 to 29). Leave out for the current layer." });
    let ids = json!({ "type": "array", "items": { "type": "integer" }, "description": "Shape ids from get_design" });
    let mut v = json!([
        { "name": "get_design", "description": "The design: every shape with its id, kind, layer and box (mm: left, bottom, right, top), text with its words, pictures with their names; which shapes the user has selected; the layers in use with their settings; and the bed size.", "inputSchema": { "type": "object", "properties": {} } },
        { "name": "add_rectangle", "description": "Adds a rectangle (mm), centred on centre_x, centre_y.", "inputSchema": { "type": "object", "properties": { "centre_x": num("Centre x, mm"), "centre_y": num("Centre y, mm"), "width": num("Width, mm"), "height": num("Height, mm"), "corner_radius": num("Rounded corners, mm (0: square)"), "layer": layer }, "required": ["centre_x", "centre_y", "width", "height"] } },
        { "name": "add_ellipse", "description": "Adds an ellipse or circle (mm), centred on centre_x, centre_y.", "inputSchema": { "type": "object", "properties": { "centre_x": num("Centre x, mm"), "centre_y": num("Centre y, mm"), "width": num("Width, mm"), "height": num("Height, mm"), "layer": layer }, "required": ["centre_x", "centre_y", "width", "height"] } },
        { "name": "add_path", "description": "Adds a line through points (mm), closed into a shape if closed is true.", "inputSchema": { "type": "object", "properties": { "points": { "type": "array", "items": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 }, "description": "[[x, y], ...] in mm" }, "closed": { "type": "boolean" }, "layer": layer }, "required": ["points"] } },
        { "name": "add_text", "description": "Adds text, its middle at x, y (mm).", "inputSchema": { "type": "object", "properties": { "text": { "type": "string" }, "x": num("mm"), "y": num("mm"), "height": num("Letter height, mm"), "font": { "type": "string", "description": "An installed font's name (leave out for the default)" }, "layer": layer }, "required": ["text", "x", "y"] } },
        { "name": "move_shapes", "description": "Moves shapes by dx, dy (mm).", "inputSchema": { "type": "object", "properties": { "ids": ids, "dx": num("mm"), "dy": num("mm") }, "required": ["ids", "dx", "dy"] } },
        { "name": "move_to_layer", "description": "Puts shapes on another layer, so they burn with that layer's settings (a layer's settings apply to every shape on it).", "inputSchema": { "type": "object", "properties": { "ids": ids, "layer": layer }, "required": ["ids", "layer"] } },
        { "name": "delete_shapes", "description": "Deletes shapes (Ctrl+Z in BurnWorks brings them back).", "inputSchema": { "type": "object", "properties": { "ids": ids }, "required": ["ids"] } },
        { "name": "set_layer", "description": "Changes a layer's settings for when a person burns the job: mode (line, fill, outline_fill, picture), speed (mm/min), power (percent of the laser's maximum) and passes.", "inputSchema": { "type": "object", "properties": { "layer": layer, "mode": { "type": "string", "enum": ["line", "fill", "outline_fill", "picture"] }, "speed": num("mm/min, 10 to 100000"), "power": num("0 to 100 percent"), "passes": { "type": "integer", "minimum": 1, "maximum": 100 } }, "required": ["layer"] } },
        { "name": "import_file", "description": "Imports a drawing or picture file from this computer (SVG, DXF, PDF, AI, HPGL, G-code, STL, PNG, JPG and more) into the design.", "inputSchema": { "type": "object", "properties": { "path": { "type": "string", "description": "Full path of the file" } }, "required": ["path"] } },
        { "name": "save_project", "description": "Saves the design as a BurnWorks project (.bcraft). A name without a folder goes in Documents. Will not replace an existing file unless overwrite is true.", "inputSchema": { "type": "object", "properties": { "path": { "type": "string", "description": "File name or full path, ending in .bcraft" }, "overwrite": { "type": "boolean" } }, "required": ["path"] } }
    ]);
    if let Some(a) = v.as_array_mut() { a.extend(mcp_shapes::list(&layer, &ids)); }
    v
}

pub(crate) fn f(a: &Value, k: &str) -> Option<f64> { a.get(k).and_then(|v| v.as_f64()).filter(|v| v.is_finite()) }
fn need(a: &Value, k: &str) -> Result<f64, String> { f(a, k).ok_or_else(|| format!("{k} is missing or not a number.")) }
pub(crate) fn size(a: &Value, k: &str) -> Result<f64, String> { let v = need(a, k)?; if (0.01..=100_000.0).contains(&v) { Ok(v) } else { Err(format!("{k} must be between 0.01 and 100000 mm.")) } }
pub(crate) fn place(a: &Value, k: &str) -> Result<f64, String> { let v = need(a, k)?; if v.abs() <= 1_000_000.0 { Ok(v) } else { Err(format!("{k} is too far away.")) } }
pub(crate) fn layer_of(a: &Value, current: usize) -> Result<usize, String> {
    match a.get("layer") { None | Some(Value::Null) => Ok(current), Some(v) => v.as_u64().filter(|l| *l < 30).map(|l| l as usize).ok_or_else(|| "layer must be 0 to 29.".into()) }
}
pub(crate) fn ids_of(ed: &Editor, a: &Value) -> Result<Vec<usize>, String> {
    let v = a.get("ids").and_then(|v| v.as_array()).ok_or("ids is missing (a list of shape ids from get_design).")?;
    let mut out = vec![];
    for x in v { let i = x.as_u64().map(|i| i as usize).filter(|&i| i < ed.doc.objs.len()).ok_or_else(|| format!("{x} is not a shape id (see get_design)."))?; if !out.contains(&i) { out.push(i); } }
    if out.is_empty() { return Err("ids is empty.".into()); }
    if out.iter().any(|&i| ed.doc.objs[i].locked) { return Err("A shape in ids is locked, so it cannot be changed.".into()); }
    Ok(out)
}
fn kind_name(k: &Kind) -> &'static str {
    match k { Kind::Rect { .. } => "rectangle", Kind::Ellipse { .. } => "ellipse", Kind::Polygon { .. } => "polygon", Kind::Star { .. } => "star", Kind::Path { .. } => "path", Kind::Multi { .. } => "shapes", Kind::Sketch { .. } => "sketch", Kind::Text { .. } => "text", Kind::Image { .. } => "picture" }
}
pub(crate) fn new_obj(kind: Kind, at: Mat, layer: usize) -> Obj { Obj { kind, at, layer, group: None, locked: false, opts: Default::default() } }

/// What get_design says about a shape: the usual facts, and the less usual ones only where they apply.
fn shape_note(i: usize, o: &Obj, b: [f64; 4]) -> Value {
    let mut v = json!({ "id": i, "kind": kind_name(&o.kind), "layer": o.layer, "box_mm": b.map(|x| (x * 1000.0).round() / 1000.0) });
    if o.locked { v["locked"] = json!(true); }
    if o.opts.hide { v["hidden"] = json!(true); }
    if let Some(g) = o.group { v["group"] = json!(g); }
    if !o.opts.name.is_empty() { v["name"] = json!(o.opts.name); }
    if is_open(o) { v["open_line"] = json!(true); }
    if let Kind::Text { style } = &o.kind {
        v["text"] = json!(style.text.chars().take(200).collect::<String>());
        v["font"] = json!(style.font);
        v["letter_height"] = json!(style.height);
        if style.bend != 0.0 { v["bend"] = json!(style.bend); }
    }
    v
}

/// Carries out one tool call on the design. `layer` is the current layer and `bed` the bed size (mm). Returns what
/// to tell the agent and a short line for the activity list.
pub fn run(ed: &mut Editor, tool: &str, a: &Value, layer: usize, bed: (f64, f64)) -> Result<(Value, String), String> {
    let (mut v, line) = carry_out(ed, tool, a, layer, bed)?;
    // Shapes on a Picture layer do not burn as lines: say so, or the agent would not know.
    if ["add_rectangle", "add_ellipse", "add_path", "add_text", "add_polygon", "outline_shapes", "move_to_layer"].contains(&tool) {
        if let Some(l) = ed.sel.iter().filter_map(|&i| ed.doc.objs.get(i)).find(|o| !matches!(o.kind, Kind::Image { .. }) && ed.doc.layers[o.layer].mode == burnworks_job::model::Mode::Image).map(|o| o.layer) {
            v["warning"] = json!(format!("Layer {l} is in picture mode, so these shapes will not be cut as lines or filled there. Use move_to_layer to put them on a layer in line or fill mode."));
        }
    }
    Ok((v, line))
}

fn carry_out(ed: &mut Editor, tool: &str, a: &Value, layer: usize, bed: (f64, f64)) -> Result<(Value, String), String> {
    let mode_name = |m: burnworks_job::model::Mode| match m { burnworks_job::model::Mode::Line => "line", burnworks_job::model::Mode::Fill => "fill", burnworks_job::model::Mode::OffsetFill => "outline_fill", burnworks_job::model::Mode::Image => "picture" };
    match tool {
        "get_design" => {
            let shapes: Vec<Value> = ed.doc.objs.iter().enumerate().take(2000).map(|(i, o)| { let b = o.bounds(); shape_note(i, o, b) }).collect();
            let mut used: Vec<usize> = ed.doc.objs.iter().map(|o| o.layer).collect();
            used.sort_unstable(); used.dedup();
            let layers: Vec<Value> = used.iter().filter_map(|&l| ed.doc.layers.get(l).map(|x| json!({ "layer": l, "mode": mode_name(x.mode), "speed_mm_min": x.speed, "power_percent": x.power.percent(), "passes": x.passes, "burns": x.output }))).collect();
            Ok((json!({ "bed_mm": [bed.0, bed.1], "current_layer": layer, "shape_count": ed.doc.objs.len(), "selected": ed.sel.iter().take(2000).collect::<Vec<_>>(), "shapes": shapes, "layers": layers }), String::new()))
        }
        "add_rectangle" | "add_ellipse" => {
            let (cx, cy, w, h, l) = (place(a, "centre_x")?, place(a, "centre_y")?, size(a, "width")?, size(a, "height")?, layer_of(a, layer)?);
            let kind = if tool == "add_rectangle" { Kind::Rect { w, h, r: f(a, "corner_radius").unwrap_or(0.0).clamp(0.0, w.min(h) / 2.0) } } else { Kind::Ellipse { rx: w / 2.0, ry: h / 2.0 } };
            ed.add(new_obj(kind, [1.0, 0.0, 0.0, 1.0, cx, cy], l));
            let id = ed.doc.objs.len() - 1;
            Ok((json!({ "id": id }), format!("added a {} {w} x {h} mm at {cx}, {cy} on layer {l:02}", if tool == "add_rectangle" { "rectangle" } else { "ellipse" })))
        }
        "add_path" => {
            let pts: Vec<Pt> = a.get("points").and_then(|p| p.as_array()).ok_or("points is missing.")?.iter().map(|q| { let q = q.as_array()?; Some((q.first()?.as_f64()?, q.get(1)?.as_f64()?)) }).collect::<Option<Vec<_>>>().ok_or("points must be [[x, y], ...] numbers.")?;
            if pts.len() < 2 || pts.len() > 100_000 { return Err("points needs 2 to 100000 points.".into()); }
            if pts.iter().any(|p| !p.0.is_finite() || !p.1.is_finite() || p.0.abs() > 1_000_000.0 || p.1.abs() > 1_000_000.0) { return Err("A point is not a sensible number.".into()); }
            let closed = a.get("closed").and_then(|v| v.as_bool()).unwrap_or(false) && pts.len() > 2;
            let l = layer_of(a, layer)?;
            let n = pts.len();
            ed.add(new_obj(Kind::Path { pts, closed }, ID, l));
            Ok((json!({ "id": ed.doc.objs.len() - 1 }), format!("added a {} line of {n} points on layer {l:02}", if closed { "closed" } else { "open" })))
        }
        "add_text" => {
            let text = a.get("text").and_then(|v| v.as_str()).ok_or("text is missing.")?.to_string();
            if text.trim().is_empty() || text.chars().count() > 2000 { return Err("text must have 1 to 2000 characters.".into()); }
            let (x, y, l) = (place(a, "x")?, place(a, "y")?, layer_of(a, layer)?);
            let mut style = crate::text::TextStyle { text: text.clone(), ..Default::default() };
            if let Some(hh) = f(a, "height") { style.height = hh.clamp(0.1, 2000.0); }
            if let Some(fo) = a.get("font").and_then(|v| v.as_str()) { if !fo.trim().is_empty() { style.font = mcp_shapes::font(fo)?; } }
            if !style.valid() { return Err("Those text settings are not usable.".into()); }
            ed.add(new_obj(Kind::Text { style }, [1.0, 0.0, 0.0, 1.0, x, y], l));
            Ok((json!({ "id": ed.doc.objs.len() - 1 }), format!("added text {:?} on layer {l:02}", text.chars().take(40).collect::<String>())))
        }
        "move_shapes" => {
            let ids = ids_of(ed, a)?;
            let (dx, dy) = (place(a, "dx")?, place(a, "dy")?);
            ed.sel = ids.clone();
            ed.keep();
            ed.transform(&[1.0, 0.0, 0.0, 1.0, dx, dy]);
            Ok((json!({ "moved": ids.len() }), format!("moved {} shape(s) by {dx}, {dy} mm", ids.len())))
        }
        "move_to_layer" => {
            let ids = ids_of(ed, a)?;
            if a.get("layer").is_none_or(|l| l.is_null()) { return Err("layer is missing (0 to 29).".into()); }
            let l = layer_of(a, layer)?;
            ed.sel = ids.clone();
            ed.keep();
            for &i in &ids { ed.doc.objs[i].layer = l; }
            ed.changed = true;
            Ok((json!({ "moved": ids.len(), "layer": l }), format!("put {} shape(s) on layer {l:02}", ids.len())))
        }
        "delete_shapes" => {
            let ids = ids_of(ed, a)?;
            ed.sel = ids.clone();
            ed.delete();
            Ok((json!({ "deleted": ids.len(), "note": "Shape ids after these have moved down; call get_design again." }), format!("deleted {} shape(s)", ids.len())))
        }
        "set_layer" => {
            let l = a.get("layer").and_then(|v| v.as_u64()).filter(|l| *l < 30).ok_or("layer must be 0 to 29.")? as usize;
            let mut x = ed.doc.layers[l].clone();
            if let Some(m) = a.get("mode").and_then(|v| v.as_str()) {
                x.mode = match m { "line" => burnworks_job::model::Mode::Line, "fill" => burnworks_job::model::Mode::Fill, "outline_fill" => burnworks_job::model::Mode::OffsetFill, "picture" => burnworks_job::model::Mode::Image, _ => return Err("mode must be line, fill, outline_fill or picture.".into()) };
            }
            if let Some(s) = f(a, "speed") { if !(10.0..=100_000.0).contains(&s) { return Err("speed must be 10 to 100000 mm/min.".into()); } x.speed = s; }
            if let Some(p) = f(a, "power") { x.power = burnworks_core::power::Power::new(p).ok_or("power must be 0 to 100 percent.")?; }
            if let Some(p) = a.get("passes") { let p = p.as_u64().filter(|p| (1..=100).contains(p)).ok_or("passes must be 1 to 100.")?; x.passes = p as u32; }
            ed.keep();
            ed.doc.layers[l] = x;
            ed.changed = true;
            let y = &ed.doc.layers[l];
            Ok((json!({ "layer": l, "mode": mode_name(y.mode), "speed_mm_min": y.speed, "power_percent": y.power.percent(), "passes": y.passes }), format!("set layer {l:02}: {}, {} mm/min, {}%, {} pass(es)", mode_name(y.mode), y.speed, y.power.percent(), y.passes)))
        }
        "import_file" => {
            let p = a.get("path").and_then(|v| v.as_str()).ok_or("path is missing.")?;
            let path = std::path::Path::new(p);
            if !path.is_file() { return Err(format!("There is no file at {p}.")); }
            let before = ed.doc.objs.len();
            let notes = crate::files::import_notes(ed, path, (bed.0 / 2.0, bed.1 / 2.0))?;
            let ids: Vec<usize> = (before..ed.doc.objs.len()).collect();
            Ok((json!({ "ids": ids, "notes": notes }), format!("imported {}", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())))
        }
        "save_project" => {
            let p = a.get("path").and_then(|v| v.as_str()).ok_or("path is missing.")?;
            let path = &mcp_shapes::target(p)?;
            if path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()) != Some("bcraft".into()) { return Err("path must end in .bcraft.".into()); }
            let p = path.display();
            if path.exists() && !a.get("overwrite").and_then(|v| v.as_bool()).unwrap_or(false) { return Err(format!("{p} already exists. Pass overwrite: true to replace it.")); }
            let data = crate::files::save_project(&ed.doc)?;
            crate::files::write(path, &data)?;
            Ok((json!({ "saved": p.to_string() }), format!("saved the project as {}", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())))
        }
        _ => mcp_shapes::run(ed, tool, a, layer, bed).unwrap_or_else(|| Err(format!("There is no tool called {tool:?}."))),
    }
}
