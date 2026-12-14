//! Watch from Phone: a small web page on the home network that shows how a job is going, with STOP (and Pause).
//!
//! Off unless turned on (Laser Tools > Watch from Phone). When on, a tiny web server listens on this PC's home
//! network address(es) and on this PC itself (127.0.0.1), never on a public address. A PIN is needed to see anything,
//! and wrong PINs are slowed down (see `Limiter`).
//!
//! The page can do two things only: STOP, which calls the very same stop as BurnWorks's own STOP and F9 (the
//! `OnStop` the window hands in), and Pause (a feed hold, asked of the window, which checks it is allowed). Nothing
//! here can start, resume, move, frame or fire the laser: the server is never given anything that could.
//!
//! Hand-written HTTP/1.1, one request per connection, with size limits and time limits. Pages are built into the
//! program; nothing is read from disk.

use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const DEFAULT_PORT: u16 = 8080;
/// Largest request head (request line and headers) and body accepted.
pub const MAX_HEAD: usize = 8 * 1024;
pub const MAX_BODY: usize = 256;
/// Most connections served at once; more are turned away.
const MAX_CONNS: usize = 12;
/// Time to send a whole request, and for each read and write.
const REQUEST_TIME: Duration = Duration::from_secs(10);
const IO_TIMEOUT: Duration = Duration::from_secs(5);
/// Wrong PINs allowed from one address before it has to wait; the wait doubles with each further wrong PIN.
pub const FREE_TRIES: u32 = 3;
const FIRST_WAIT: Duration = Duration::from_secs(30);
const LONGEST_WAIT: Duration = Duration::from_secs(15 * 60);
/// Wrong PINs allowed in an hour from all addresses together.
pub const TRIES_PER_HOUR: usize = 30;
const HOUR: Duration = Duration::from_secs(3600);
/// Most logged-in phones at once (the oldest is logged out first).
const MAX_SESSIONS: usize = 16;
const COOKIE: &str = "bwmon";

/// What a STOP press does (the same kind of action the STOP windows and F9 use).
pub type OnStop = Arc<dyn Fn() + Send + Sync>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

/// What the page shows, filled in by the window a few times a second.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Status {
    /// A laser is connected (practice or real).
    pub connected: bool,
    pub practice: bool,
    pub job: Option<String>,
    /// idle, running, paused, stopped, done or error.
    pub state: &'static str,
    /// Percent, seconds running (not counting pauses), seconds left, and the clock time it should be done.
    pub progress: Option<f64>,
    pub elapsed: Option<f64>,
    pub left: Option<f64>,
    pub finish: Option<String>,
    /// Where the head is (mm).
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// The layer being burned (worked out here from the preview).
    pub layer: Option<String>,
    /// Lines of the job burned so far (the preview colours what came before this line).
    pub line: Option<usize>,
    pub can_pause: bool,
    /// A live camera picture is available at /api/camera.jpg.
    pub camera: bool,
    /// Which preview /api/preview holds (0: none).
    pub preview: u64,
    /// A short note for the phone (what happened, what to do).
    pub note: Option<String>,
}

/// The design of the running job, ready for the page: points in tenths of a mm with the line each was burned by,
/// and the layer each part of the job belongs to.
#[derive(Debug, Default)]
pub struct Preview { pub id: u64, pub json: String, pub blocks: Vec<(usize, String)> }

impl Preview {
    /// The layer being burned at `line`.
    pub fn layer_at(&self, line: usize) -> Option<&str> {
        let k = self.blocks.partition_point(|b| b.0 <= line);
        self.blocks.get(k.checked_sub(1)?).map(|b| b.1.as_str())
    }
}

/// A layer as the job was made from it: name, speed (mm/min) and the S number of its power.
#[derive(Clone, Debug)]
pub struct LayerInfo { pub name: String, pub speed: f64, pub s: f64 }

/// Most points sent to the phone; finer detail is left out of big jobs.
const MAX_POINTS: usize = 60_000;

/// Builds the preview of a job (its G-code as made by BurnWorks). Jobs of more than two million lines get none.
pub fn build_preview(id: u64, gcode: &str, layers: &[LayerInfo]) -> Option<Preview> {
    if gcode.lines().count() > 2_000_000 { return None; }
    // Burn moves joined into lines that run on, each point with the line that burns up to it.
    let mut runs: Vec<Vec<(f64, f64, usize)>> = vec![];
    for (k, m) in crate::jobsim::moves_by_line(gcode, 6000.0) {
        if !m.burn { continue; }
        match runs.last_mut() {
            Some(r) if r.last().is_some_and(|p| (p.0 - m.a.0).abs() < 1e-6 && (p.1 - m.a.1).abs() < 1e-6) => r.push((m.b.0, m.b.1, k)),
            _ => runs.push(vec![(m.a.0, m.a.1, k), (m.b.0, m.b.1, k)]),
        }
    }
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for p in runs.iter().flatten() { b = [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]; }
    if runs.is_empty() { b = [0.0; 4]; }
    // Leave out points closer than `gap` to the last one kept, more of them until the job fits.
    let mut gap = 0.2;
    let thin = |gap: f64| -> Vec<Vec<(f64, f64, usize)>> {
        runs.iter().map(|r| {
            let mut out = vec![r[0]];
            for (i, p) in r.iter().enumerate().skip(1) {
                let q = out[out.len() - 1];
                if i + 1 == r.len() || (p.0 - q.0).hypot(p.1 - q.1) >= gap { out.push(*p); }
            }
            out
        }).collect()
    };
    let mut kept = thin(gap);
    while kept.iter().map(Vec::len).sum::<usize>() > MAX_POINTS && gap < 1000.0 { gap *= 2.0; kept = thin(gap); }
    let t = |v: f64| (v * 10.0).round() as i64;
    let mut json = format!("{{\"id\":{id},\"box\":[{},{},{},{}],\"paths\":[", t(b[0]), t(b[1]), t(b[2]), t(b[3]));
    for (i, r) in kept.iter().enumerate() {
        if i > 0 { json.push(','); }
        json.push('[');
        for (j, p) in r.iter().enumerate() { if j > 0 { json.push(','); } json += &format!("{},{},{}", t(p.0), t(p.1), p.2); }
        json.push(']');
    }
    json += "]}";
    Some(Preview { id, json, blocks: blocks(gcode, layers) })
}

/// Each layer pass of a BurnWorks job starts with "M3 S0" or "M4 S0" and then its speed ("F..."). Each part is
/// named after the layer with that speed (and the nearest power, when several share the speed).
fn blocks(gcode: &str, layers: &[LayerInfo]) -> Vec<(usize, String)> {
    let mut parts: Vec<(usize, f64, f64)> = vec![];
    for (k, l) in gcode.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';')).enumerate() {
        let up = l.to_ascii_uppercase();
        let word = |c: char| up.split_whitespace().find_map(|w| w.strip_prefix(c).and_then(|v| v.parse::<f64>().ok()));
        if matches!(up.split_whitespace().next(), Some("M3" | "M4" | "M03" | "M04")) && word('S') == Some(0.0) { parts.push((k, f64::NAN, 0.0)); continue; }
        let Some(p) = parts.last_mut() else { continue };
        if p.1.is_nan() { if let Some(f) = word('F') { p.1 = f; } }
        if let Some(s) = word('S') { p.2 = p.2.max(s); }
    }
    let mut out: Vec<(usize, String)> = vec![];
    let mut passes: HashMap<String, u32> = HashMap::new();
    for (k, f, s) in parts {
        let same: Vec<&LayerInfo> = layers.iter().filter(|l| (l.speed - f).abs() < 0.01).collect();
        let name = same.iter().min_by(|a, b| (a.s - s).abs().total_cmp(&(b.s - s).abs())).map(|l| l.name.clone()).unwrap_or_else(|| format!("{f:.0} mm/min"));
        let n = passes.entry(name.clone()).or_insert(0);
        *n += 1;
        out.push((k, if *n > 1 { format!("{name} (pass {n})") } else { name }));
    }
    out
}

/// A grey camera picture: number, width, height, pixels (top row first).
#[derive(Clone)]
struct Frame { seq: u64, w: usize, h: usize, px: Arc<Vec<u8>> }

/// Everything the server and the window share.
pub struct Hub {
    status: Mutex<Status>,
    preview: Mutex<Option<Arc<Preview>>>,
    camera: Mutex<Option<Frame>>,
    jpeg: Mutex<Option<(u64, Arc<Vec<u8>>)>>,
    stop: Mutex<Option<OnStop>>,
    pause_wanted: AtomicBool,
    pin: Mutex<String>,
    sessions: Mutex<VecDeque<String>>,
    limiter: Mutex<Limiter>,
    /// STOP presses from the phone page.
    pub stops: AtomicU64,
}

impl Hub {
    pub fn new(pin: &str) -> Arc<Hub> {
        Arc::new(Hub { status: Default::default(), preview: Default::default(), camera: Default::default(), jpeg: Default::default(), stop: Default::default(), pause_wanted: AtomicBool::new(false), pin: Mutex::new(pin.to_string()), sessions: Default::default(), limiter: Default::default(), stops: AtomicU64::new(0) })
    }
    pub fn set_status(&self, s: Status) { *lock(&self.status) = s; }
    pub fn status(&self) -> Status { lock(&self.status).clone() }
    pub fn set_preview(&self, p: Option<Preview>) { *lock(&self.preview) = p.map(Arc::new); }
    pub fn preview_id(&self) -> u64 { lock(&self.preview).as_ref().map_or(0, |p| p.id) }
    /// The newest camera picture (None: no live camera). The same picture again changes nothing.
    pub fn set_camera(&self, img: Option<(usize, usize, Arc<Vec<u8>>)>) {
        let mut c = lock(&self.camera);
        match img {
            None => *c = None,
            Some((w, h, px)) => {
                if c.as_ref().is_some_and(|f| Arc::ptr_eq(&f.px, &px)) { return; }
                let seq = c.as_ref().map_or(1, |f| f.seq + 1);
                *c = Some(Frame { seq, w, h, px });
            }
        }
    }
    /// What the page's STOP calls; None while no laser is connected.
    pub fn set_stop(&self, f: Option<OnStop>) { *lock(&self.stop) = f; }
    /// True once after the phone asked for Pause (the window checks Pause is allowed, then pauses).
    pub fn take_pause(&self) -> bool { self.pause_wanted.swap(false, Ordering::SeqCst) }
    /// A new PIN logs every phone out.
    pub fn set_pin(&self, pin: &str) { *lock(&self.pin) = pin.to_string(); lock(&self.sessions).clear(); }

    fn status_json(&self) -> String {
        let mut s = self.status();
        if let (Some(line), Some(p)) = (s.line, lock(&self.preview).clone()) {
            if p.id == s.preview { s.layer = p.layer_at(line).map(str::to_string); }
        }
        serde_json::to_string(&s).unwrap_or_else(|_| "{}".into())
    }

    fn camera_jpeg(&self) -> Option<Arc<Vec<u8>>> {
        let f = lock(&self.camera).clone()?;
        if let Some((seq, j)) = lock(&self.jpeg).as_ref() { if *seq == f.seq { return Some(j.clone()); } }
        let img = image::GrayImage::from_raw(f.w as u32, f.h as u32, f.px.to_vec())?;
        let img = if f.w > 960 { image::imageops::resize(&img, 960, ((f.h * 960) / f.w).max(1) as u32, image::imageops::FilterType::Triangle) } else { img };
        let mut out = std::io::Cursor::new(vec![]);
        image::DynamicImage::ImageLuma8(img).write_to(&mut out, image::ImageFormat::Jpeg).ok()?;
        let j = Arc::new(out.into_inner());
        *lock(&self.jpeg) = Some((f.seq, j.clone()));
        Some(j)
    }

    fn logged_in(&self, r: &Request) -> bool {
        let Some(t) = r.cookie(COOKIE) else { return false };
        lock(&self.sessions).iter().any(|s| same(s.as_bytes(), t.as_bytes()))
    }

    /// Answers one request. `peer` is who asked (for slowing down wrong PINs).
    pub fn handle(&self, r: &Request, peer: IpAddr, now: Instant) -> Response {
        // Only addresses typed as numbers (or localhost): a web site cannot point its own name at this PC and
        // talk to the page through your browser.
        let Some(host) = r.header("host").filter(|h| host_ok(h)) else { return Response::error(400, "Use the address shown in BurnWorks (numbers, like http://192.168.1.20:8080).") };
        match (r.method.as_str(), r.path.as_str()) {
            ("GET", "/") => Response::new(200, "text/html; charset=utf-8", PAGE.as_bytes().to_vec()),
            ("GET", "/api/status") => if self.logged_in(r) { Response::json(200, self.status_json()) } else { Response::error(401, "Type the PIN.") },
            ("GET", "/api/preview") => {
                if !self.logged_in(r) { return Response::error(401, "Type the PIN."); }
                match lock(&self.preview).clone() { Some(p) => Response::json(200, p.json.clone()), None => Response::error(404, "No preview for this job.") }
            }
            ("GET", "/api/camera.jpg") => {
                if !self.logged_in(r) { return Response::error(401, "Type the PIN."); }
                match self.camera_jpeg() { Some(j) => Response::new(200, "image/jpeg", j.to_vec()), None => Response::error(404, "No live camera in BurnWorks.") }
            }
            ("GET", _) => Response::error(404, "Not here."),
            ("POST", path) => {
                // Only from the page itself, never from another site open in the same browser.
                if r.header("origin").is_some_and(|o| !o.eq_ignore_ascii_case(&format!("http://{host}"))) { return Response::error(403, "Refused: this request did not come from the BurnWorks page."); }
                if r.header("sec-fetch-site").is_some_and(|s| s != "same-origin" && s != "none") { return Response::error(403, "Refused: this request did not come from the BurnWorks page."); }
                match path {
                    "/api/login" => self.login(r, peer, now),
                    "/api/logout" => { if let Some(t) = r.cookie(COOKIE) { lock(&self.sessions).retain(|s| s != t); } Response::json(200, "{\"ok\":true}".into()) }
                    "/api/stop" => {
                        if !self.logged_in(r) { return Response::error(401, "Type the PIN."); }
                        let f = lock(&self.stop).clone();
                        match f {
                            Some(f) => { f(); self.stops.fetch_add(1, Ordering::SeqCst); Response::json(200, "{\"ok\":true,\"message\":\"STOP sent to the laser.\"}".into()) }
                            None => Response::error(409, "No laser is connected in BurnWorks, so there is nothing to stop."),
                        }
                    }
                    "/api/pause" => {
                        if !self.logged_in(r) { return Response::error(401, "Type the PIN."); }
                        if !lock(&self.status).can_pause { return Response::error(409, "Nothing is running that can be paused."); }
                        self.pause_wanted.store(true, Ordering::SeqCst);
                        Response::json(200, "{\"ok\":true,\"message\":\"Pause sent. Resume it in BurnWorks on the PC.\"}".into())
                    }
                    // Anything else, start, resume, jog, frame, a command: refused. The page can only stop or pause.
                    _ => Response::error(403, "Refused: this page can only stop or pause the laser."),
                }
            }
            _ => Response::error(405, "Only GET and POST are used here."),
        }
    }

    fn login(&self, r: &Request, peer: IpAddr, now: Instant) -> Response {
        let mut lim = lock(&self.limiter);
        if let Some(w) = lim.wait(peer, now) { return Response::error(429, &format!("Too many wrong PINs. Try again in {} seconds.", w.as_secs().max(1))).retry(w.as_secs().max(1)); }
        let body = String::from_utf8_lossy(&r.body);
        let typed = body.split('&').find_map(|kv| kv.strip_prefix("pin=")).unwrap_or("").trim();
        let pin = lock(&self.pin).clone();
        if pin_ok(&pin) && typed.len() == pin.len() && same(typed.as_bytes(), pin.as_bytes()) {
            lim.succeeded(peer);
            let t = token();
            let mut s = lock(&self.sessions);
            s.push_back(t.clone());
            while s.len() > MAX_SESSIONS { s.pop_front(); }
            return Response::json(200, "{\"ok\":true}".into()).cookie(format!("{COOKIE}={t}; HttpOnly; SameSite=Strict; Path=/"));
        }
        lim.failed(peer, now);
        match lim.wait(peer, now) {
            Some(w) => Response::error(429, &format!("Wrong PIN. Too many tries: wait {} seconds.", w.as_secs().max(1))).retry(w.as_secs().max(1)),
            None => Response::error(401, "Wrong PIN."),
        }
    }
}

/// Compares without stopping at the first difference (so timing does not give the PIN away).
fn same(a: &[u8], b: &[u8]) -> bool { a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0 }

/// A Host header naming this PC by number (or localhost), with or without a port.
fn host_ok(h: &str) -> bool {
    let name = if let Some(rest) = h.strip_prefix('[') { rest.split(']').next().unwrap_or("") } else { h.rsplit_once(':').map_or(h, |(a, p)| if p.chars().all(|c| c.is_ascii_digit()) { a } else { h }) };
    name.parse::<IpAddr>().is_ok() || name.eq_ignore_ascii_case("localhost")
}

/// 4 to 8 digits.
pub fn pin_ok(p: &str) -> bool { (4..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()) }

/// A number nobody can guess: Rust's hasher with keys Windows makes at random, over the time and a counter.
fn random_u64() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    static N: AtomicU64 = AtomicU64::new(0);
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(N.fetch_add(1, Ordering::SeqCst));
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
    h.finish()
}
/// A new 6-digit PIN.
pub fn new_pin() -> String { format!("{:06}", random_u64() % 1_000_000) }
fn token() -> String { format!("{:016x}{:016x}", random_u64(), random_u64()) }

/// Slows down guessing the PIN: after `FREE_TRIES` wrong PINs an address waits 30 seconds, then twice as long after
/// each further wrong one (at most 15 minutes). And at most `TRIES_PER_HOUR` wrong PINs an hour from everyone together.
#[derive(Default)]
pub struct Limiter { ips: HashMap<IpAddr, (u32, Option<Instant>)>, recent: VecDeque<Instant> }

impl Limiter {
    /// How long `ip` must wait before trying again (None: it may try now).
    pub fn wait(&mut self, ip: IpAddr, now: Instant) -> Option<Duration> {
        while self.recent.front().is_some_and(|t| now.saturating_duration_since(*t) >= HOUR) { self.recent.pop_front(); }
        let mine = self.ips.get(&ip).and_then(|e| e.1).filter(|t| *t > now).map(|t| t - now);
        let all = (self.recent.len() >= TRIES_PER_HOUR).then(|| (self.recent[0] + HOUR).saturating_duration_since(now));
        match (mine, all) { (Some(a), Some(b)) => Some(a.max(b)), (a, b) => a.or(b) }
    }
    pub fn failed(&mut self, ip: IpAddr, now: Instant) {
        if self.ips.len() > 1000 { self.ips.retain(|_, e| e.1.is_some_and(|t| t > now)); }
        let e = self.ips.entry(ip).or_insert((0, None));
        e.0 += 1;
        if e.0 >= FREE_TRIES { e.1 = Some(now + (FIRST_WAIT * 2u32.pow((e.0 - FREE_TRIES).min(6))).min(LONGEST_WAIT)); }
        self.recent.push_back(now);
    }
    pub fn succeeded(&mut self, ip: IpAddr) { self.ips.remove(&ip); }
}

#[derive(Debug, PartialEq)]
pub enum HttpError { TooLarge, Bad, Unsupported }

#[derive(Debug, Default)]
pub struct Request { pub method: String, pub path: String, pub headers: Vec<(String, String)>, pub body: Vec<u8> }

impl Request {
    /// A header's value (names in any case).
    pub fn header(&self, name: &str) -> Option<&str> { self.headers.iter().find(|h| h.0.eq_ignore_ascii_case(name)).map(|h| h.1.as_str()) }
    pub fn cookie(&self, name: &str) -> Option<&str> {
        self.headers.iter().filter(|h| h.0.eq_ignore_ascii_case("cookie")).flat_map(|h| h.1.split(';')).find_map(|c| c.trim().strip_prefix(name).and_then(|v| v.strip_prefix('=')))
    }
}

fn find(h: &[u8], n: &[u8]) -> Option<usize> { h.windows(n.len()).position(|w| w == n) }

/// Reads a request from what has arrived so far. Ok(None): not all of it yet.
pub fn parse(buf: &[u8]) -> Result<Option<Request>, HttpError> {
    let Some(end) = find(&buf[..buf.len().min(MAX_HEAD + 4)], b"\r\n\r\n") else { return if buf.len() > MAX_HEAD { Err(HttpError::TooLarge) } else { Ok(None) } };
    let head = std::str::from_utf8(&buf[..end]).map_err(|_| HttpError::Bad)?;
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or("").split(' ');
    let (Some(method), Some(target), Some(version), None) = (first.next(), first.next(), first.next(), first.next()) else { return Err(HttpError::Bad) };
    if method.is_empty() || method.len() > 10 || !method.bytes().all(|b| b.is_ascii_uppercase()) { return Err(HttpError::Bad); }
    if version != "HTTP/1.1" && version != "HTTP/1.0" { return Err(HttpError::Bad); }
    if !target.starts_with('/') || target.len() > 512 || !target.bytes().all(|b| (0x21..0x7f).contains(&b)) { return Err(HttpError::Bad); }
    let mut headers = vec![];
    for l in lines {
        if headers.len() >= 50 { return Err(HttpError::TooLarge); }
        let (Some((k, v)), false) = (l.split_once(':'), l.starts_with([' ', '\t'])) else { return Err(HttpError::Bad) };
        if k.is_empty() || !k.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b)) { return Err(HttpError::Bad); }
        headers.push((k.to_string(), v.trim().to_string()));
    }
    let mut r = Request { method: method.into(), path: target.split('?').next().unwrap_or("/").into(), headers, body: vec![] };
    if r.header("transfer-encoding").is_some() { return Err(HttpError::Unsupported); }
    let lens: Vec<&str> = r.headers.iter().filter(|h| h.0.eq_ignore_ascii_case("content-length")).map(|h| h.1.as_str()).collect();
    // One length, in digits; two (even equal ones) are refused.
    let len = match lens.as_slice() {
        [] => 0,
        [n] if !n.is_empty() && n.len() <= 6 && n.bytes().all(|b| b.is_ascii_digit()) => n.parse::<usize>().map_err(|_| HttpError::Bad)?,
        _ => return Err(HttpError::Bad),
    };
    if len > MAX_BODY { return Err(HttpError::TooLarge); }
    let start = end + 4;
    if buf.len() < start + len { return Ok(None); }
    r.body = buf[start..start + len].to_vec();
    Ok(Some(r))
}

#[derive(Debug)]
pub struct Response { pub status: u16, pub ctype: &'static str, pub body: Vec<u8>, cookie: Option<String>, retry: Option<u64> }

impl Response {
    pub fn new(status: u16, ctype: &'static str, body: Vec<u8>) -> Response { Response { status, ctype, body, cookie: None, retry: None } }
    fn json(status: u16, body: String) -> Response { Response::new(status, "application/json", body.into_bytes()) }
    fn error(status: u16, msg: &str) -> Response { Response::json(status, serde_json::json!({ "error": msg }).to_string()) }
    fn cookie(mut self, c: String) -> Response { self.cookie = Some(c); self }
    fn retry(mut self, s: u64) -> Response { self.retry = Some(s); self }
    pub fn text(&self) -> String { String::from_utf8_lossy(&self.body).into_owned() }
    pub fn to_bytes(&self) -> Vec<u8> {
        let reason = match self.status { 200 => "OK", 400 => "Bad Request", 401 => "Unauthorized", 403 => "Forbidden", 404 => "Not Found", 405 => "Method Not Allowed", 408 => "Request Timeout", 409 => "Conflict", 413 => "Content Too Large", 429 => "Too Many Requests", 501 => "Not Implemented", 503 => "Service Unavailable", _ => "Error" };
        let mut h = format!("HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'self'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src 'self'; frame-ancestors 'none'\r\n", self.status, self.ctype, self.body.len());
        if let Some(c) = &self.cookie { h += &format!("Set-Cookie: {c}\r\n"); }
        if let Some(s) = self.retry { h += &format!("Retry-After: {s}\r\n"); }
        if self.status == 405 { h += "Allow: GET, POST\r\n"; }
        let mut out = (h + "\r\n").into_bytes();
        out.extend_from_slice(&self.body);
        out
    }
}

/// One connection: one request, one answer, then closed.
fn serve(hub: &Hub, mut s: TcpStream, peer: IpAddr) {
    let _ = s.set_read_timeout(Some(IO_TIMEOUT));
    let _ = s.set_write_timeout(Some(IO_TIMEOUT));
    let _ = s.set_nodelay(true);
    let deadline = Instant::now() + REQUEST_TIME;
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 2048];
    let resp = loop {
        match parse(&buf) {
            Ok(Some(r)) => break hub.handle(&r, peer, Instant::now()),
            Ok(None) => {}
            Err(HttpError::TooLarge) => break Response::error(413, "Request too large."),
            Err(HttpError::Unsupported) => break Response::error(501, "Not supported."),
            Err(HttpError::Bad) => break Response::error(400, "Bad request."),
        }
        if Instant::now() > deadline { break Response::error(408, "Too slow."); }
        match s.read(&mut chunk) { Ok(0) | Err(_) => return, Ok(n) => buf.extend_from_slice(&chunk[..n]) }
    };
    let _ = s.write_all(&resp.to_bytes());
    let _ = s.flush();
    // Done sending; read what is left for a moment so closing does not throw the answer away (Windows resets a
    // connection that is closed with unread bytes).
    let _ = s.shutdown(std::net::Shutdown::Write);
    let _ = s.set_read_timeout(Some(Duration::from_millis(300)));
    let mut left: usize = 64 * 1024;
    while left > 0 { match s.read(&mut chunk) { Ok(0) | Err(_) => break, Ok(n) => left = left.saturating_sub(n) } }
}

/// Counts a connection while it is served.
struct Busy(Arc<AtomicUsize>);
impl Drop for Busy { fn drop(&mut self) { self.0.fetch_sub(1, Ordering::SeqCst); } }

/// Home network addresses: 10.x, 172.16-31.x, 192.168.x and 169.254.x (never a public address).
pub fn is_home(ip: Ipv4Addr) -> bool { ip.is_private() || ip.is_link_local() }

/// This PC's own IPv4 addresses. Asks Windows which address it would use to reach a few typical places; a UDP
/// "connect" only looks up the route, nothing is sent.
pub fn own_addresses() -> Vec<Ipv4Addr> {
    let mut v = vec![];
    for to in ["8.8.8.8:80", "192.168.0.1:80", "192.168.1.1:80", "10.0.0.1:80", "172.16.0.1:80"] {
        let Ok(u) = UdpSocket::bind("0.0.0.0:0") else { continue };
        if u.connect(to).is_err() { continue; }
        if let Ok(SocketAddr::V4(a)) = u.local_addr() { let ip = *a.ip(); if !ip.is_unspecified() && !ip.is_loopback() && !v.contains(&ip) { v.push(ip); } }
    }
    v
}

/// The addresses to listen on: the home network ones. An error when there are none (only public ones, or no network).
pub fn home_addresses(found: &[Ipv4Addr]) -> Result<Vec<Ipv4Addr>, String> {
    let home: Vec<Ipv4Addr> = found.iter().copied().filter(|ip| is_home(*ip)).collect();
    if home.is_empty() {
        return Err(if found.is_empty() { "This PC is not on a network, so a phone cannot reach it.\n\nHow to fix it: connect the PC to your home Wi-Fi or router, then turn the phone page on again.".into() }
            else { format!("This PC's only network address ({}) is a public one, not a home network address. BurnWorks does not open the phone page there, because anyone on the internet could reach it.\n\nHow to fix it: connect the PC through a home router (addresses like 192.168.x.x or 10.x.x.x).", found.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(", ")) });
    }
    Ok(home)
}

/// The web server. Dropping it closes it.
pub struct Server { quit: Arc<AtomicBool>, threads: Vec<std::thread::JoinHandle<()>>, addrs: Vec<SocketAddr> }

impl Server {
    /// Listens on this PC's home network address(es) and 127.0.0.1, at `port`.
    pub fn start(hub: Arc<Hub>, port: u16) -> Result<Server, String> {
        let home = home_addresses(&own_addresses())?;
        let mut ips: Vec<IpAddr> = home.into_iter().map(IpAddr::V4).collect();
        ips.push(IpAddr::V4(Ipv4Addr::LOCALHOST));
        Server::start_on(hub, &ips, port)
    }

    /// Listens on exactly these addresses.
    pub fn start_on(hub: Arc<Hub>, ips: &[IpAddr], port: u16) -> Result<Server, String> {
        let quit = Arc::new(AtomicBool::new(false));
        let busy = Arc::new(AtomicUsize::new(0));
        let mut listeners = vec![];
        for ip in ips {
            match TcpListener::bind(SocketAddr::new(*ip, port)) {
                Ok(l) => listeners.push(l),
                Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => return Err(format!("Port {port} is already used by another program.\n\nHow to fix it: choose another port (for example {}), or close the other program.", if port == DEFAULT_PORT { 8081 } else { DEFAULT_PORT })),
                Err(e) => return Err(format!("The phone page could not open on {ip}:{port}: {e}.")),
            }
        }
        let mut addrs = vec![];
        let mut threads = vec![];
        for l in listeners {
            l.set_nonblocking(true).map_err(|e| e.to_string())?;
            addrs.push(l.local_addr().map_err(|e| e.to_string())?);
            let (hub, quit, busy) = (hub.clone(), quit.clone(), busy.clone());
            let t = std::thread::Builder::new().name("phone page".into()).spawn(move || {
                while !quit.load(Ordering::SeqCst) {
                    match l.accept() {
                        Ok((s, peer)) => {
                            let _ = s.set_nonblocking(false);
                            if busy.fetch_add(1, Ordering::SeqCst) >= MAX_CONNS {
                                busy.fetch_sub(1, Ordering::SeqCst);
                                let mut s = s;
                                let _ = s.set_write_timeout(Some(Duration::from_secs(1)));
                                let _ = s.write_all(&Response::error(503, "Busy. Try again.").to_bytes());
                                continue;
                            }
                            let (hub, guard) = (hub.clone(), Busy(busy.clone()));
                            let _ = std::thread::Builder::new().name("phone page request".into()).spawn(move || { let _g = guard; serve(&hub, s, peer.ip()); });
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(50)),
                        Err(_) => std::thread::sleep(Duration::from_millis(200)),
                    }
                }
            }).map_err(|e| e.to_string())?;
            threads.push(t);
        }
        Ok(Server { quit, threads, addrs })
    }

    pub fn addrs(&self) -> &[SocketAddr] { &self.addrs }
    /// The addresses to type on a phone (home network first; not 127.0.0.1).
    pub fn urls(&self) -> Vec<String> { self.addrs.iter().filter(|a| !a.ip().is_loopback()).map(|a| format!("http://{a}/")).collect() }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.quit.store(true, Ordering::SeqCst);
        for t in self.threads.drain(..) { let _ = t.join(); }
    }
}

/// The phone page. It asks for the PIN, then shows the job and polls /api/status every second.
const PAGE: &str = r##"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>BurnWorks laser</title>
<style>
body{margin:0;font-family:system-ui,Segoe UI,sans-serif;background:#16181c;color:#eee}
main{max-width:640px;margin:auto;padding:12px}
h1{font-size:1.15em;margin:.3em 0}
.card{background:#22252b;border-radius:10px;padding:12px;margin:10px 0}
#stop{display:block;width:100%;font-size:2.4em;font-weight:800;padding:.5em;border:4px solid #fff;border-radius:14px;background:#c8102e;color:#fff}
#pause{width:100%;font-size:1.2em;padding:.5em;margin-top:8px;border-radius:10px;border:0;background:#5a5f69;color:#fff}
button:disabled{opacity:.4}
.bar{height:14px;background:#3a3d44;border-radius:7px;overflow:hidden;margin:8px 0}.bar>div{height:100%;background:#f08a24;width:0}
.state{display:inline-block;padding:.2em .6em;border-radius:6px;font-weight:700;background:#555}
.running{background:#2e7d32}.paused{background:#b26a00}.stopped,.error{background:#c8102e}.done{background:#1565c0}
table{width:100%;border-collapse:collapse}td{padding:3px 0}td:last-child{text-align:right}
canvas,img{width:100%;background:#fff;border-radius:6px;display:block}
.small{font-size:.85em;color:#aab}
#login input{font-size:1.6em;width:7em;text-align:center;letter-spacing:.2em}
#login button{font-size:1.3em;padding:.3em 1em}
.hide{display:none}
#msg,#note{color:#ffb74d;min-height:1.2em;margin:.4em 0}
</style></head><body><main>
<h1>BurnWorks laser</h1>
<div id="login" class="card hide"><p>Type the PIN shown in BurnWorks on the PC (Laser Tools &gt; Watch from Phone).</p>
<form id="lf"><input id="pin" type="password" inputmode="numeric" autocomplete="off" maxlength="8"> <button>Open</button></form><p id="lmsg"></p></div>
<div id="mon" class="hide">
<div class="card"><button id="stop">STOP</button><button id="pause">Pause</button><div id="msg"></div>
<p class="small">This page can only STOP or pause the laser. It cannot start, resume, move or fire it. Wi-Fi and phones can drop out, so this is not an emergency stop: stay where you can reach the laser and its power switch.</p></div>
<div class="card"><div><span id="state" class="state">...</span> <span id="conn"></span></div>
<p id="job"></p><div class="bar"><div id="bar"></div></div><div id="note"></div>
<table><tr><td>Progress</td><td id="pct">-</td></tr><tr><td>Running for</td><td id="el">-</td></tr><tr><td>Time left</td><td id="left">-</td></tr><tr><td>Layer</td><td id="layer">-</td></tr><tr><td>Head position</td><td id="pos">-</td></tr></table></div>
<div class="card hide" id="pc"><canvas id="cv" width="600" height="400"></canvas><p class="small">The design: the part already burned is orange.</p></div>
<div class="card hide" id="camc"><img id="cam" alt="Camera picture"><p class="small">Live camera, a new picture every few seconds.</p></div>
<p class="small" id="seen"></p>
</div></main><script>
const $=i=>document.getElementById(i);
let prev=null,prevId=0,lastOk=Date.now(),camT=0;
function fmt(s){if(s==null)return'-';s=Math.max(0,Math.round(s));const h=Math.floor(s/3600),m=Math.floor(s%3600/60),x=s%60;return(h?h+'h ':'')+(h||m?m+'m ':'')+x+'s';}
async function post(p,b){const r=await fetch(p,{method:'POST',headers:{'Content-Type':'application/x-www-form-urlencoded'},body:b||'',cache:'no-store'});let j={};try{j=await r.json()}catch(e){}return[r.status,j];}
function show(l){$('login').classList.toggle('hide',!l);$('mon').classList.toggle('hide',l);}
$('lf').onsubmit=async e=>{e.preventDefault();try{const[s,j]=await post('/api/login','pin='+encodeURIComponent($('pin').value));$('pin').value='';if(s==200){$('lmsg').textContent='';tick();}else $('lmsg').textContent=j.error||('Error '+s);}catch(x){$('lmsg').textContent='No answer from BurnWorks.';}};
$('stop').onclick=async()=>{$('msg').textContent='Sending STOP...';try{const[s,j]=await post('/api/stop');$('msg').textContent=j.message||j.error||('Error '+s);if(s==401)show(true);}catch(e){$('msg').textContent='STOP did not reach BurnWorks. Use the laser\'s own stop or power switch.';}};
$('pause').onclick=async()=>{try{const[s,j]=await post('/api/pause');$('msg').textContent=j.message||j.error||('Error '+s);}catch(e){$('msg').textContent='Pause did not reach BurnWorks.';}};
function draw(line){const c=$('cv');$('pc').classList.toggle('hide',!prev);if(!prev)return;const g=c.getContext('2d'),b=prev.box,w=Math.max(b[2]-b[0],1),h=Math.max(b[3]-b[1],1);
c.width=600;c.height=Math.min(900,Math.max(150,Math.round(600*h/w)));const k=Math.min((c.width-20)/w,(c.height-20)/h),X=x=>10+(x-b[0])*k,Y=y=>c.height-10-(y-b[1])*k;
g.fillStyle='#fff';g.fillRect(0,0,c.width,c.height);
for(const d of[0,1]){g.strokeStyle=d?'#e8730c':'#b8bcc4';g.lineWidth=d?2:1;g.beginPath();
for(const p of prev.paths)for(let i=3;i<p.length;i+=3){if((line!=null&&p[i+2]<line)!=!!d)continue;g.moveTo(X(p[i-3]),Y(p[i-2]));g.lineTo(X(p[i]),Y(p[i+1]));}g.stroke();}}
async function tick(){try{const r=await fetch('/api/status',{cache:'no-store'});if(r.status==401){show(true);return;}const s=await r.json();show(false);lastOk=Date.now();
const st=$('state');st.textContent=s.state.toUpperCase();st.className='state '+s.state;
$('conn').textContent=s.connected?(s.practice?'Practice laser':'Laser connected'):'No laser connected';
$('job').textContent=s.job?('Job: '+s.job):'No job running';$('note').textContent=s.note||'';
$('pct').textContent=s.progress==null?'-':s.progress.toFixed(0)+'%';$('bar').style.width=(s.progress||0)+'%';
$('el').textContent=fmt(s.elapsed);$('left').textContent=s.left==null?'-':fmt(s.left)+(s.finish?' (done about '+s.finish+')':'');
$('layer').textContent=s.layer||'-';$('pos').textContent='X '+s.x.toFixed(1)+'  Y '+s.y.toFixed(1)+'  Z '+s.z.toFixed(1)+' mm';
$('pause').disabled=!s.can_pause;
if(s.preview!=prevId){prevId=s.preview;prev=null;if(prevId){const p=await fetch('/api/preview',{cache:'no-store'});if(p.ok)prev=await p.json();}}
draw(s.line);$('camc').classList.toggle('hide',!s.camera);
if(s.camera&&Date.now()-camT>2500){camT=Date.now();$('cam').src='/api/camera.jpg?t='+camT;}
$('seen').textContent='Updated '+new Date().toLocaleTimeString();
}catch(e){$('seen').textContent='No answer from BurnWorks since '+new Date(lastOk).toLocaleTimeString()+'. The PC may be asleep or off the network, or BurnWorks closed.';}}
setInterval(tick,1000);tick();
</script></body></html>"##;
