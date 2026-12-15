//! Network cameras: a camera on your network, used just like a USB camera (lens correction, alignment and the
//! overlay all get the same grey pictures). Two kinds of address work:
//! * a picture (snapshot) address that answers with one JPEG or PNG each time it is asked (asked again at the
//!   chosen rate), and
//! * an MJPEG address that keeps sending pictures (multipart/x-mixed-replace).
//!
//! Which kind it is comes from the camera's answer, so both go in the same Address box. A user name and password
//! are sent with HTTP Basic or Digest, whichever the camera asks for. Only plain http:// is spoken (no TLS), and
//! RTSP video is not supported (it needs a video decoder); both are refused with a message saying what to use instead.
//!
//! Everything network happens on background threads, with time limits, a 20 MB limit on each picture, and
//! reconnecting (waiting longer each time) when a working camera drops out.

use eframe::egui;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The biggest picture taken from a camera (bytes as sent, before decoding).
pub const MAX_FRAME: usize = 20 * 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const READ_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a camera that worked may stay away before live view gives up.
const GIVE_UP: Duration = Duration::from_secs(120);

/// A grey picture: width, height, pixels (top row first), the same as the USB camera sends.
pub type Frame = (usize, usize, Vec<u8>);

/// A network camera as kept in netcams.json (in the settings folder, like the other settings).
#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct NetCam {
    pub name: String,
    /// http:// address of a picture or MJPEG stream.
    pub url: String,
    pub user: String,
    pub pass: String,
    /// Seconds between pictures.
    pub every: f32,
}
impl Default for NetCam { fn default() -> Self { NetCam { name: String::new(), url: String::new(), user: String::new(), pass: String::new(), every: 1.0 } } }
/// Never shows the password (so it cannot end up in a log).
impl std::fmt::Debug for NetCam {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NetCam").field("name", &self.name).field("url", &safe_url(&self.url)).field("user", &self.user).field("pass", &if self.pass.is_empty() { "" } else { "(hidden)" }).field("every", &self.every).finish()
    }
}
impl NetCam {
    /// The name shown in the camera list.
    pub fn label(&self) -> String {
        if !self.name.trim().is_empty() { return self.name.trim().to_string(); }
        parse_url(&self.url).map(|u| u.host).unwrap_or_else(|_| "network camera".into())
    }
    /// The user name and password to send, from the boxes or else from the address (http://user:pass@host/).
    fn login(&self, u: &Url) -> Option<(String, String)> {
        if !self.user.is_empty() { return Some((self.user.clone(), self.pass.clone())); }
        u.user.clone().map(|n| (n, u.pass.clone().unwrap_or_default()))
    }
}

/// An address with any user name and password taken out, for messages and logs.
pub fn safe_url(s: &str) -> String {
    let (scheme, rest) = s.split_once("://").map(|(a, b)| (format!("{a}://"), b)).unwrap_or((String::new(), s));
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    match rest[..end].rfind('@') { Some(i) => format!("{scheme}{}", &rest[i + 1..]), None => s.to_string() }
}

// ---------- What can go wrong ----------

#[derive(Debug, Clone, PartialEq)]
pub enum NetErr {
    BadAddress(String),
    Https,
    Rtsp,
    /// The name could not be looked up.
    NoSuchHost(String),
    Refused,
    TimedOut,
    Lost(String),
    NeedsLogin,
    WrongPassword,
    Forbidden,
    NoSuchPage(u16),
    NotPicture(String),
    TooBig,
    Http(u16),
    /// The camera ended the stream.
    Ended,
}
impl NetErr {
    /// Errors that trying again will not fix.
    pub fn fatal(&self) -> bool { !matches!(self, NetErr::NoSuchHost(_) | NetErr::Refused | NetErr::TimedOut | NetErr::Lost(_) | NetErr::Http(_) | NetErr::Ended) }
}
impl std::fmt::Display for NetErr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let addr = "How to fix it: check the address (it is usually shown in the camera's manual or on its own web page), and that the camera and this PC are on the same network.";
        match self {
            NetErr::BadAddress(why) => write!(f, "That camera address cannot be used: {why}.\n\nHow to fix it: type the whole address, such as http://192.168.1.50/snapshot.jpg"),
            NetErr::Https => write!(f, "BurnWorks reaches network cameras with plain http:// addresses only, not https://.\n\nHow to fix it: use the camera's http:// address (on your own network), or turn on plain HTTP in the camera's settings."),
            NetErr::Rtsp => write!(f, "RTSP video addresses (rtsp://) are not supported: they need a video decoder that BurnWorks does not include.\n\nHow to fix it: most network cameras also have a picture (snapshot) address or an MJPEG address, such as http://<camera>/snapshot.jpg or http://<camera>/video.mjpg. Look for it in the camera's manual or on its own web page, and use that."),
            NetErr::NoSuchHost(h) => write!(f, "No camera called \"{h}\" was found on the network (wrong address?).\n\n{addr}"),
            NetErr::Refused => write!(f, "Nothing answered at that address and port (wrong address or port?).\n\n{addr}"),
            NetErr::TimedOut => write!(f, "The camera did not answer in time (timed out).\n\nHow to fix it: check the camera is switched on and the address is right; a camera on Wi-Fi may need to be closer to the router."),
            NetErr::Lost(why) => write!(f, "The connection to the camera was lost: {why}.\n\nHow to fix it: check the camera is switched on and connected, then try again."),
            NetErr::NeedsLogin => write!(f, "The camera asks for a user name and password.\n\nHow to fix it: type the camera's user name and password (the ones for its own web page)."),
            NetErr::WrongPassword => write!(f, "The camera did not accept the user name or password (wrong password?).\n\nHow to fix it: check both, as typed on the camera's own web page (they are case sensitive)."),
            NetErr::Forbidden => write!(f, "The camera refused to send pictures to this user (403 Forbidden).\n\nHow to fix it: in the camera's settings, allow this user to view pictures, or use an administrator account."),
            NetErr::NoSuchPage(c) => write!(f, "The camera has no picture at that address (error {c}: wrong address?).\n\nHow to fix it: check the part of the address after the camera's number, such as /snapshot.jpg; the camera's manual lists it."),
            NetErr::NotPicture(what) => write!(f, "The camera answered, but not with a picture ({what}).\n\nHow to fix it: use the address of the picture itself (often ending in .jpg, .cgi or /snapshot), not the camera's web page."),
            NetErr::TooBig => write!(f, "The camera sent a picture bigger than {} MB, which is not used.\n\nHow to fix it: choose a smaller picture size in the camera's settings.", MAX_FRAME / 1024 / 1024),
            NetErr::Http(c) => write!(f, "The camera answered with error {c}.\n\nHow to fix it: restart the camera, or check its settings, then try again."),
            NetErr::Ended => write!(f, "The camera stopped sending pictures.\n\nHow to fix it: check the camera is switched on, then try again."),
        }
    }
}

fn io_err(e: std::io::Error) -> NetErr {
    use std::io::ErrorKind as K;
    match e.kind() { K::TimedOut | K::WouldBlock => NetErr::TimedOut, K::ConnectionRefused => NetErr::Refused, _ => NetErr::Lost(e.to_string()) }
}

// ---------- Addresses ----------

#[derive(Clone, Debug, PartialEq)]
pub struct Url { pub host: String, pub port: u16, pub path: String, pub user: Option<String>, pub pass: Option<String> }
impl Url {
    fn host_header(&self) -> String {
        let h = if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() };
        if self.port == 80 { h } else { format!("{h}:{}", self.port) }
    }
}

fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) { out.push(v); i += 3; continue; }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Reads an http:// address (the http:// may be left off). https and rtsp are refused with their own messages.
pub fn parse_url(s: &str) -> Result<Url, NetErr> {
    let s = s.trim();
    let lower = s.to_ascii_lowercase();
    if lower.starts_with("rtsp://") || lower.starts_with("rtsps://") { return Err(NetErr::Rtsp); }
    if lower.starts_with("https://") { return Err(NetErr::Https); }
    let rest = if lower.starts_with("http://") { &s[7..] } else if lower.contains("://") { return Err(NetErr::BadAddress("only http:// addresses work".into())); } else { s };
    if rest.is_empty() { return Err(NetErr::BadAddress("there is no address".into())); }
    if rest.chars().any(|c| c.is_control()) { return Err(NetErr::BadAddress("it has a line break or other hidden character".into())); }
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let (hostpart, path) = (&rest[..end], &rest[end..]);
    let path = if path.is_empty() { "/".to_string() } else if path.starts_with('?') { format!("/{path}") } else { path.to_string() };
    let path = path.replace(' ', "%20");
    let (userinfo, hostport) = match hostpart.rfind('@') { Some(i) => (Some(&hostpart[..i]), &hostpart[i + 1..]), None => (None, hostpart) };
    let (user, pass) = match userinfo {
        Some(ui) => match ui.split_once(':') { Some((u, p)) => (Some(pct_decode(u)), Some(pct_decode(p))), None => (Some(pct_decode(ui)), None) },
        None => (None, None),
    };
    let bad_port = || NetErr::BadAddress("the port number (after the colon) is not a number from 1 to 65535".into());
    let (host, port) = if let Some(r) = hostport.strip_prefix('[') {
        let (h, after) = r.split_once(']').ok_or_else(|| NetErr::BadAddress("a [ has no matching ]".into()))?;
        let port = match after.strip_prefix(':') { Some(p) => p.parse::<u16>().ok().filter(|&p| p > 0).ok_or_else(bad_port)?, None if after.is_empty() => 80, None => return Err(bad_port()) };
        (h.to_string(), port)
    } else {
        match hostport.split_once(':') {
            Some((h, p)) => (h.to_string(), p.parse::<u16>().ok().filter(|&p| p > 0).ok_or_else(bad_port)?),
            None => (hostport.to_string(), 80),
        }
    };
    if host.is_empty() { return Err(NetErr::BadAddress("there is no camera number or name".into())); }
    if host.contains(char::is_whitespace) { return Err(NetErr::BadAddress("it has a space in it".into())); }
    Ok(Url { host, port, path, user, pass })
}

// ---------- Hashes and Base64 (for logging in) ----------

/// MD5 (RFC 1321), as HTTP Digest needs.
pub fn md5(data: &[u8]) -> [u8; 16] {
    const S: [u32; 16] = [7, 12, 17, 22, 5, 9, 14, 20, 4, 11, 16, 23, 6, 10, 15, 21];
    let k: Vec<u32> = (0..64).map(|i| (((i + 1) as f64).sin().abs() * 4294967296.0) as u32).collect();
    let (mut a0, mut b0, mut c0, mut d0) = (0x67452301u32, 0xefcdab89u32, 0x98badcfeu32, 0x10325476u32);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 { msg.push(0); }
    msg.extend_from_slice(&((data.len() as u64).wrapping_mul(8)).to_le_bytes());
    for chunk in msg.chunks_exact(64) {
        let m: Vec<u32> = chunk.chunks_exact(4).map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]])).collect();
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f = f.wrapping_add(a).wrapping_add(k[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(S[(i / 16) * 4 + i % 4]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut out = [0u8; 16];
    for (i, v) in [a0, b0, c0, d0].iter().enumerate() { out[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes()); }
    out
}

/// SHA-256 (FIPS 180-4), for Digest with algorithm=SHA-256 (RFC 7616).
pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 { msg.push(0); }
    msg.extend_from_slice(&((data.len() as u64).wrapping_mul(8)).to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, b) in chunk.chunks_exact(4).enumerate() { w[i] = u32::from_be_bytes([b[0], b[1], b[2], b[3]]); }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for i in 0..8 { h[i] = h[i].wrapping_add(v[i]); }
    }
    let mut out = [0u8; 32];
    for (i, x) in h.iter().enumerate() { out[i * 4..i * 4 + 4].copy_from_slice(&x.to_be_bytes()); }
    out
}

fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }

pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 { out.push(if k <= c.len() { T[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' }); }
    }
    out
}

// ---------- HTTP Digest (RFC 2617 / RFC 7616) ----------

/// What the camera said when it asked for a password with Digest.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Challenge { pub realm: String, pub nonce: String, pub opaque: Option<String>, pub qop: Option<String>, pub algorithm: String }

/// `key=value, key="quoted, value"` pairs.
fn auth_params(s: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    let mut it = s.chars().peekable();
    loop {
        while it.peek().is_some_and(|c| *c == ',' || c.is_whitespace()) { it.next(); }
        let mut key = String::new();
        while let Some(&c) = it.peek() { if c == '=' || c == ',' { break; } key.push(c); it.next(); }
        if key.is_empty() && it.peek().is_none() { break; }
        let mut val = String::new();
        if it.peek() == Some(&'=') {
            it.next();
            while it.peek().is_some_and(|c| c.is_whitespace()) { it.next(); }
            if it.peek() == Some(&'"') {
                it.next();
                while let Some(c) = it.next() { match c { '\\' => { if let Some(n) = it.next() { val.push(n); } } '"' => break, c => val.push(c) } }
            } else {
                while let Some(&c) = it.peek() { if c == ',' { break; } val.push(c); it.next(); }
            }
        }
        if !key.trim().is_empty() { out.push((key.trim().to_ascii_lowercase(), val.trim_end().to_string())); }
        if it.peek().is_none() { break; }
    }
    out
}

/// The Digest challenge and whether Basic is offered, from the WWW-Authenticate headers.
fn challenges(values: &[&str]) -> (Option<Challenge>, bool) {
    let (mut digest, mut basic) = (None, false);
    for v in values {
        let v = v.trim();
        let (scheme, rest) = v.split_once(char::is_whitespace).unwrap_or((v, ""));
        if scheme.eq_ignore_ascii_case("basic") { basic = true; }
        if scheme.eq_ignore_ascii_case("digest") && digest.is_none() {
            let p = auth_params(rest);
            let get = |k: &str| p.iter().find(|(a, _)| a == k).map(|(_, b)| b.clone());
            let algorithm = get("algorithm").unwrap_or_else(|| "MD5".into());
            if !["md5", "md5-sess", "sha-256", "sha-256-sess"].contains(&algorithm.to_ascii_lowercase().as_str()) { continue; }
            let qop = get("qop").map(|q| { let opts: Vec<String> = q.split(',').map(|s| s.trim().to_ascii_lowercase()).collect(); if opts.iter().any(|o| o == "auth") || opts.iter().all(|o| o != "auth-int") { "auth".to_string() } else { "auth-int".to_string() } });
            digest = Some(Challenge { realm: get("realm").unwrap_or_default(), nonce: get("nonce").unwrap_or_default(), opaque: get("opaque"), qop, algorithm });
        }
    }
    (digest, basic)
}

/// The Digest `response` value (lowercase hex).
#[allow(clippy::too_many_arguments)]
pub fn digest_response(algorithm: &str, user: &str, realm: &str, pass: &str, method: &str, uri: &str, nonce: &str, nc: &str, cnonce: &str, qop: Option<&str>) -> String {
    let alg = algorithm.to_ascii_lowercase();
    let h = |s: String| if alg.starts_with("sha-256") { hex(&sha256(s.as_bytes())) } else { hex(&md5(s.as_bytes())) };
    let mut ha1 = h(format!("{user}:{realm}:{pass}"));
    if alg.ends_with("-sess") { ha1 = h(format!("{ha1}:{nonce}:{cnonce}")); }
    let ha2 = if qop == Some("auth-int") { h(format!("{method}:{uri}:{}", h(String::new()))) } else { h(format!("{method}:{uri}")) };
    match qop { Some(q) => h(format!("{ha1}:{nonce}:{nc}:{cnonce}:{q}:{ha2}")), None => h(format!("{ha1}:{nonce}:{ha2}")) }
}

fn quote(s: &str) -> String { s.replace('\\', "\\\\").replace('"', "\\\"") }

fn digest_header(c: &Challenge, user: &str, pass: &str, uri: &str, nc: u32, cnonce: &str) -> String {
    let nc = format!("{nc:08x}");
    let r = digest_response(&c.algorithm, user, &c.realm, pass, "GET", uri, &c.nonce, &nc, cnonce, c.qop.as_deref());
    let mut s = format!("Digest username=\"{}\", realm=\"{}\", nonce=\"{}\", uri=\"{}\", algorithm={}, response=\"{r}\"", quote(user), quote(&c.realm), quote(&c.nonce), quote(uri), c.algorithm);
    if let Some(o) = &c.opaque { s += &format!(", opaque=\"{}\"", quote(o)); }
    if let Some(q) = &c.qop { s += &format!(", qop={q}, nc={nc}, cnonce=\"{cnonce}\""); }
    s
}

fn cnonce() -> String {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    hex(&md5(format!("{t}:{}:{}", N.fetch_add(1, Ordering::Relaxed), std::process::id()).as_bytes()))[..16].to_string()
}

/// How this camera wants the password sent; kept between pictures so each one needs one request only.
#[derive(Default)]
struct Auth { digest: Option<Challenge>, basic: bool, nc: u32 }
impl Auth {
    fn header(&mut self, login: Option<&(String, String)>, uri: &str) -> Option<String> {
        let (u, p) = login?;
        if let Some(c) = &self.digest { self.nc += 1; return Some(digest_header(c, u, p, uri, self.nc, &cnonce())); }
        if self.basic { return Some(format!("Basic {}", base64(format!("{u}:{p}").as_bytes()))); }
        None
    }
}

// ---------- A small HTTP client ----------

/// Bytes from the camera, with what has been read but not used yet.
struct Src<R> { r: R, buf: Vec<u8>, tmp: Vec<u8> }
impl<R: Read> Src<R> {
    fn new(r: R) -> Self { Src { r, buf: vec![], tmp: vec![0; 64 * 1024] } }
    fn fill(&mut self) -> Result<usize, NetErr> {
        let n = loop { match self.r.read(&mut self.tmp) { Ok(n) => break n, Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue, Err(e) => return Err(io_err(e)) } };
        self.buf.extend_from_slice(&self.tmp[..n]);
        Ok(n)
    }
    fn line(&mut self, cap: usize) -> Result<String, NetErr> {
        loop {
            if let Some(i) = self.buf.iter().position(|&b| b == b'\n') {
                let l: Vec<u8> = self.buf.drain(..=i).collect();
                return Ok(String::from_utf8_lossy(&l).trim_end_matches(['\r', '\n']).to_string());
            }
            if self.buf.len() > cap { return Err(NetErr::NotPicture("a very long line, not a camera answer".into())); }
            if self.fill()? == 0 { return Err(NetErr::Lost("the camera closed the connection".into())); }
        }
    }
    fn take(&mut self, n: usize) -> Result<Vec<u8>, NetErr> {
        while self.buf.len() < n { if self.fill()? == 0 { return Err(NetErr::Lost("the camera closed the connection part way through a picture".into())); } }
        Ok(self.buf.drain(..n).collect())
    }
    fn rest(&mut self, cap: usize) -> Result<Vec<u8>, NetErr> {
        while self.fill()? > 0 { if self.buf.len() > cap { return Err(NetErr::TooBig); } }
        Ok(std::mem::take(&mut self.buf))
    }
    fn some(&mut self) -> Result<Vec<u8>, NetErr> {
        if self.buf.is_empty() && self.fill()? == 0 { return Err(NetErr::Ended); }
        Ok(std::mem::take(&mut self.buf))
    }
}

struct Head { status: u16, headers: Vec<(String, String)> }
impl Head {
    fn get(&self, k: &str) -> Option<&str> { self.headers.iter().find(|(a, _)| a.eq_ignore_ascii_case(k)).map(|(_, b)| b.as_str()) }
    fn all(&self, k: &str) -> Vec<&str> { self.headers.iter().filter(|(a, _)| a.eq_ignore_ascii_case(k)).map(|(_, b)| b.as_str()).collect() }
    fn chunked(&self) -> bool { self.get("transfer-encoding").is_some_and(|v| v.to_ascii_lowercase().contains("chunked")) }
}

fn read_head<R: Read>(src: &mut Src<R>) -> Result<Head, NetErr> {
    let first = src.line(8 * 1024)?;
    let mut parts = first.split_whitespace();
    let (proto, code) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    if !proto.starts_with("HTTP/") { return Err(NetErr::NotPicture("the address did not answer like a web camera".into())); }
    let status = code.parse::<u16>().map_err(|_| NetErr::NotPicture("an answer without a status number".into()))?;
    let (mut headers, mut total) = (vec![], 0usize);
    loop {
        let l = src.line(16 * 1024)?;
        if l.is_empty() { break; }
        total += l.len();
        if total > 64 * 1024 || headers.len() > 200 { return Err(NetErr::NotPicture("an answer with too many headers".into())); }
        if let Some((k, v)) = l.split_once(':') { headers.push((k.trim().to_string(), v.trim().to_string())); }
    }
    Ok(Head { status, headers })
}

fn chunk_len<R: Read>(src: &mut Src<R>) -> Result<usize, NetErr> {
    let l = src.line(1024)?;
    let l = if l.is_empty() { src.line(1024)? } else { l };
    usize::from_str_radix(l.split(';').next().unwrap_or("").trim(), 16).map_err(|_| NetErr::Lost("the camera sent a broken chunk".into()))
}

fn read_body<R: Read>(src: &mut Src<R>, head: &Head, max: usize) -> Result<Vec<u8>, NetErr> {
    if head.chunked() {
        let mut out = vec![];
        loop {
            let n = chunk_len(src)?;
            if n == 0 { return Ok(out); }
            if out.len() + n > max { return Err(NetErr::TooBig); }
            out.extend(src.take(n)?);
        }
    }
    match head.get("content-length").and_then(|v| v.trim().parse::<u64>().ok()) {
        Some(n) if n > max as u64 => Err(NetErr::TooBig),
        Some(n) => src.take(n as usize),
        None => src.rest(max),
    }
}

fn connect(u: &Url) -> Result<TcpStream, NetErr> {
    let addrs: Vec<_> = (u.host.as_str(), u.port).to_socket_addrs().map_err(|_| NetErr::NoSuchHost(u.host.clone()))?.collect();
    if addrs.is_empty() { return Err(NetErr::NoSuchHost(u.host.clone())); }
    let mut last = NetErr::Refused;
    for a in addrs {
        match TcpStream::connect_timeout(&a, CONNECT_TIMEOUT) {
            Ok(s) => {
                s.set_read_timeout(Some(READ_TIMEOUT)).map_err(io_err)?;
                s.set_write_timeout(Some(READ_TIMEOUT)).map_err(io_err)?;
                let _ = s.set_nodelay(true);
                return Ok(s);
            }
            Err(e) => last = io_err(e),
        }
    }
    Err(last)
}

fn request(u: &Url, auth: Option<&str>) -> Result<(Src<TcpStream>, Head), NetErr> {
    let s = connect(u)?;
    let mut req = format!("GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: BurnWorks\r\nAccept: image/jpeg, image/png, multipart/x-mixed-replace, */*\r\nConnection: close\r\n", u.path, u.host_header());
    if let Some(a) = auth { req += &format!("Authorization: {a}\r\n"); }
    req += "\r\n";
    (&s).write_all(req.as_bytes()).map_err(io_err)?;
    let mut src = Src::new(s);
    let head = read_head(&mut src)?;
    Ok((src, head))
}

/// What the address gave: one picture, or a stream that keeps sending them.
enum Opened { Picture(Vec<u8>), Stream { src: Src<TcpStream>, boundary: Option<String>, chunked: bool } }

fn boundary_of(content_type: &str) -> Option<String> {
    content_type.split(';').skip(1).find_map(|p| { let (k, v) = p.split_once('=')?; k.trim().eq_ignore_ascii_case("boundary").then(|| v.trim().trim_matches('"').to_string()) }).filter(|b| !b.is_empty())
}

fn open(cam: &NetCam, auth: &mut Auth, max: usize) -> Result<Opened, NetErr> {
    let mut url = parse_url(&cam.url)?;
    let login = cam.login(&url);
    let (mut fresh, mut hops) = (false, 0);
    for _ in 0..8 {
        let hdr = auth.header(login.as_ref(), &url.path);
        let (mut src, head) = request(&url, hdr.as_deref())?;
        match head.status {
            200..=299 => {
                let ct = head.get("content-type").unwrap_or("").to_ascii_lowercase();
                if ct.starts_with("multipart/") { return Ok(Opened::Stream { boundary: boundary_of(head.get("content-type").unwrap_or("")), chunked: head.chunked(), src }); }
                if ct.starts_with("text/") { return Err(NetErr::NotPicture(format!("a {} page", ct.split(';').next().unwrap_or("text")))); }
                return Ok(Opened::Picture(read_body(&mut src, &head, max)?));
            }
            401 => {
                if login.is_none() { return Err(NetErr::NeedsLogin); }
                if fresh { return Err(NetErr::WrongPassword); }
                let (d, b) = challenges(&head.all("www-authenticate"));
                if d.is_none() && !b { return Err(NetErr::WrongPassword); }
                *auth = Auth { basic: b, digest: d, nc: 0 };
                fresh = true;
            }
            301 | 302 | 303 | 307 | 308 => {
                hops += 1;
                let loc = head.get("location").unwrap_or("").trim().to_string();
                if hops > 3 || loc.is_empty() { return Err(NetErr::Http(head.status)); }
                url = if loc.contains("://") { let mut n = parse_url(&loc)?; if n.user.is_none() { n.user = url.user.clone(); n.pass = url.pass.clone(); } n }
                    else if loc.starts_with('/') { Url { path: loc, ..url.clone() } }
                    else { let base = url.path.split('?').next().unwrap_or("/"); let dir = &base[..base.rfind('/').map(|i| i + 1).unwrap_or(0)]; Url { path: format!("{dir}{loc}"), ..url.clone() } };
                fresh = false;
            }
            403 => return Err(NetErr::Forbidden),
            404 | 410 => return Err(NetErr::NoSuchPage(head.status)),
            c => return Err(NetErr::Http(c)),
        }
    }
    Err(NetErr::WrongPassword)
}

/// A JPEG or PNG (or other picture) to grey, the same way the USB camera does it.
pub fn decode(bytes: &[u8]) -> Result<Frame, NetErr> {
    let mut r = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| NetErr::NotPicture(e.to_string()))?;
    if r.format().is_none() { return Err(NetErr::NotPicture(if bytes.is_empty() { "nothing".into() } else { "something that is not a JPEG or PNG".into() })); }
    let mut lim = image::Limits::default();
    lim.max_image_width = Some(12_000);
    lim.max_image_height = Some(12_000);
    lim.max_alloc = Some(1024 * 1024 * 1024);
    r.limits(lim);
    let img = r.decode().map_err(|e| NetErr::NotPicture(format!("a picture that could not be read: {e}")))?.to_rgb8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    let grey = img.into_raw().chunks_exact(3).map(|p| ((p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000) as u8).collect();
    Ok((w, h, grey))
}

// ---------- MJPEG (multipart/x-mixed-replace) ----------

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() { return None; }
    hay.windows(needle.len()).position(|w| w == needle)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum St { Seek, Head, Body(Option<usize>), Done }

/// Splits an MJPEG stream into pictures. Bytes go in with `push` in any sized pieces; `next` gives each whole
/// picture. Copes with parts with or without Content-Length, rubbish before or between parts, and a boundary
/// that is missing from the header (the first `--` line is used).
pub struct Mjpeg { buf: Vec<u8>, delim: Vec<u8>, st: St, scan: usize, max: usize }
impl Mjpeg {
    pub fn new(boundary: Option<&str>, max: usize) -> Self {
        let delim = boundary.map(|b| { let b = b.trim().trim_matches('"'); format!("--{}", b.strip_prefix("--").unwrap_or(b)).into_bytes() }).unwrap_or_default();
        Mjpeg { buf: vec![], delim, st: St::Seek, scan: 0, max }
    }
    pub fn push(&mut self, d: &[u8]) { if self.st != St::Done { self.buf.extend_from_slice(d); } }
    /// The camera sent the closing boundary.
    pub fn done(&self) -> bool { self.st == St::Done }
    pub fn next(&mut self) -> Result<Option<Vec<u8>>, NetErr> {
        loop {
            match self.st {
                St::Done => return Ok(None),
                St::Seek => {
                    if self.delim.is_empty() {
                        // No boundary given: learn it from the first line starting with "--".
                        let mut at = 0;
                        loop {
                            let Some(nl) = self.buf[at..].iter().position(|&b| b == b'\n') else {
                                if self.buf.len() - at > 64 * 1024 { self.buf.clear(); } else { self.buf.drain(..at); }
                                return Ok(None);
                            };
                            let line = self.buf[at..at + nl].strip_suffix(b"\r").unwrap_or(&self.buf[at..at + nl]);
                            if line.len() > 2 && line.len() <= 200 && line.starts_with(b"--") { self.delim = line.to_vec(); break; }
                            at += nl + 1;
                        }
                    }
                    let Some(i) = find(&self.buf, &self.delim) else {
                        let keep = self.delim.len();
                        if self.buf.len() > keep { let n = self.buf.len() - keep; self.buf.drain(..n); }
                        return Ok(None);
                    };
                    let after = i + self.delim.len();
                    let Some(nl) = self.buf[after..].iter().position(|&b| b == b'\n') else {
                        self.buf.drain(..i);
                        if self.buf.len() > 4096 { self.buf.drain(..1); continue; }
                        // Closing boundary at the very end of the stream, without a line end yet.
                        if self.buf[self.delim.len()..].starts_with(b"--") { self.st = St::Done; self.buf.clear(); }
                        return Ok(None);
                    };
                    if self.buf[after..].starts_with(b"--") { self.st = St::Done; self.buf.clear(); return Ok(None); }
                    self.buf.drain(..after + nl + 1);
                    self.st = St::Head;
                }
                St::Head => {
                    let (mut at, mut len, mut end) = (0, None, false);
                    while let Some(nl) = self.buf[at..].iter().position(|&b| b == b'\n') {
                        let line = self.buf[at..at + nl].strip_suffix(b"\r").unwrap_or(&self.buf[at..at + nl]);
                        let text = String::from_utf8_lossy(line).to_string();
                        at += nl + 1;
                        if text.trim().is_empty() { end = true; break; }
                        if let Some((k, v)) = text.split_once(':') { if k.trim().eq_ignore_ascii_case("content-length") { len = v.trim().parse::<u64>().ok(); } }
                    }
                    if !end {
                        // Part headers this long are rubbish: look for the next boundary.
                        if self.buf.len() > 16 * 1024 { self.st = St::Seek; continue; }
                        return Ok(None);
                    }
                    if len.is_some_and(|n| n > self.max as u64) { return Err(NetErr::TooBig); }
                    self.buf.drain(..at);
                    self.st = St::Body(len.map(|n| n as usize));
                    self.scan = 0;
                }
                St::Body(Some(n)) => {
                    if self.buf.len() < n { return Ok(None); }
                    let f: Vec<u8> = self.buf.drain(..n).collect();
                    self.st = St::Seek;
                    return Ok(Some(f));
                }
                St::Body(None) => {
                    let from = self.scan.saturating_sub(self.delim.len());
                    match find(&self.buf[from..], &self.delim) {
                        Some(i) => {
                            let i = from + i;
                            let mut f: Vec<u8> = self.buf.drain(..i).collect();
                            if f.ends_with(b"\n") { f.pop(); }
                            if f.ends_with(b"\r") { f.pop(); }
                            self.st = St::Seek;
                            if !f.is_empty() { return Ok(Some(f)); }
                        }
                        None => {
                            if self.buf.len() > self.max { return Err(NetErr::TooBig); }
                            self.scan = self.buf.len();
                            return Ok(None);
                        }
                    }
                }
            }
        }
    }
}

/// The next bytes of a stream, taking chunked transfer apart when the camera uses it.
fn piece(src: &mut Src<TcpStream>, chunked: bool) -> Result<Vec<u8>, NetErr> {
    if !chunked { return src.some(); }
    let n = chunk_len(src)?;
    if n == 0 { return Err(NetErr::Ended); }
    if n > MAX_FRAME { return Err(NetErr::TooBig); }
    src.take(n)
}

/// Waits up to `d`, waking early when asked to stop.
fn nap(stop: &AtomicBool, d: Duration) {
    let t = Instant::now();
    while t.elapsed() < d && !stop.load(Ordering::SeqCst) { std::thread::sleep(Duration::from_millis(50).min(d.saturating_sub(t.elapsed()))); }
}

/// One connection: a picture (then a wait), or a stream until it ends or `stop`. Pictures go to `out`.
fn session(cam: &NetCam, auth: &mut Auth, stop: &AtomicBool, every: Duration, out: &mut dyn FnMut(Frame)) -> Result<(), NetErr> {
    match open(cam, auth, MAX_FRAME)? {
        Opened::Picture(b) => { out(decode(&b)?); nap(stop, every); Ok(()) }
        Opened::Stream { mut src, boundary, chunked } => {
            let mut p = Mjpeg::new(boundary.as_deref(), MAX_FRAME);
            if !chunked { p.push(&std::mem::take(&mut src.buf)); }
            let mut last: Option<Instant> = None;
            while !stop.load(Ordering::SeqCst) {
                while let Some(f) = p.next()? {
                    if last.is_none_or(|t| t.elapsed() >= every) { out(decode(&f)?); last = Some(Instant::now()); }
                    if stop.load(Ordering::SeqCst) { return Ok(()); }
                }
                if p.done() { return Err(NetErr::Ended); }
                p.push(&piece(&mut src, chunked)?);
            }
            Ok(())
        }
    }
}

/// One picture from the camera (the Test camera button).
pub fn grab_one(cam: &NetCam) -> Result<Frame, NetErr> {
    let stop = AtomicBool::new(false);
    let mut got = None;
    let mut auth = Auth::default();
    let r = {
        let mut out = |f: Frame| { got = Some(f); stop.store(true, Ordering::SeqCst); };
        session(cam, &mut auth, &stop, Duration::ZERO, &mut out)
    };
    match (got, r) { (Some(f), _) => Ok(f), (None, Err(e)) => Err(e), (None, Ok(())) => Err(NetErr::Ended) }
}

/// Starts live view from a network camera. Pictures arrive just like a USB camera's.
pub fn start(cam: NetCam) -> crate::livecam::Live {
    let (tx, rx) = sync_channel(1);
    let stop = Arc::new(AtomicBool::new(false));
    let s2 = stop.clone();
    let name = cam.label();
    std::thread::Builder::new().name("network camera".into()).spawn(move || run(cam, &s2, &tx)).expect("network camera thread");
    crate::livecam::Live::new(rx, stop, name)
}

fn run(cam: NetCam, stop: &AtomicBool, tx: &SyncSender<Result<Frame, String>>) {
    let every = Duration::from_secs_f32(if cam.every.is_finite() { cam.every.clamp(0.1, 60.0) } else { 1.0 });
    let mut auth = Auth::default();
    let (mut worked, mut failing, mut wait): (bool, Option<Instant>, Duration) = (false, None, Duration::from_secs(1));
    while !stop.load(Ordering::SeqCst) {
        let mut sent = 0usize;
        let r = {
            let mut out = |f: Frame| { sent += 1; let _ = tx.try_send(Ok(f)); };
            session(&cam, &mut auth, stop, every, &mut out)
        };
        if sent > 0 { worked = true; failing = None; wait = Duration::from_secs(1); }
        let Err(e) = r else { continue };
        if stop.load(Ordering::SeqCst) { return; }
        if e.fatal() || !worked { let _ = tx.send(Err(e.to_string())); return; }
        let since = *failing.get_or_insert_with(Instant::now);
        if since.elapsed() > GIVE_UP { let _ = tx.send(Err(format!("{e}\n\n(BurnWorks kept trying for {} minutes.)", GIVE_UP.as_secs() / 60))); return; }
        log::warn!("network camera {}: {}; trying again in {} s", cam.label(), e.to_string().lines().next().unwrap_or(""), wait.as_secs());
        nap(stop, wait);
        wait = (wait * 2).min(Duration::from_secs(30));
    }
}

// ---------- The Network cameras part of the Cameras panel ----------

fn load_cams() -> Vec<NetCam> {
    if cfg!(test) { return vec![]; }
    crate::data_dir().and_then(|d| std::fs::read(d.join("netcams.json")).ok()).and_then(|d| serde_json::from_slice(d.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&d)).ok()).unwrap_or_default()
}
fn save_cams(v: &[NetCam]) {
    if cfg!(test) { return; }
    if let (Some(d), Ok(j)) = (crate::data_dir(), serde_json::to_vec_pretty(v)) { let _ = std::fs::create_dir_all(&d); let _ = crate::files::write(&d.join("netcams.json"), &j); }
}

/// The network cameras you added, and the Add / Edit form with its Test camera button.
pub struct NetUi {
    pub cams: Vec<NetCam>,
    form: Option<(Option<usize>, NetCam)>,
    test: Option<Receiver<Result<Frame, String>>>,
    test_msg: Option<Result<String, String>>,
    test_tex: Option<egui::TextureHandle>,
}
impl Default for NetUi { fn default() -> Self { NetUi { cams: load_cams(), form: None, test: None, test_msg: None, test_tex: None } } }

impl NetUi {
    pub fn panel(&mut self, ui: &mut egui::Ui) {
        ui.collapsing("Network cameras", |ui| {
            ui.weak("A camera on your network, by the address of its picture (such as http://192.168.1.50/snapshot.jpg) or of its MJPEG stream. Network cameras appear in the camera list above.");
            let mut remove = None;
            for (i, c) in self.cams.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(c.label());
                    if ui.small_button("Edit").clicked() { self.form = Some((Some(i), c.clone())); self.test_msg = None; self.test_tex = None; }
                    if ui.small_button("Remove").clicked() { remove = Some(i); }
                });
            }
            if let Some(i) = remove { self.cams.remove(i); save_cams(&self.cams); if self.form.as_ref().is_some_and(|f| f.0 == Some(i)) { self.form = None; } }
            if self.form.is_none() && ui.button("Add network camera...").clicked() { self.form = Some((None, NetCam::default())); self.test_msg = None; self.test_tex = None; }
            self.form_ui(ui);
        });
    }

    fn form_ui(&mut self, ui: &mut egui::Ui) {
        let Some((at, f)) = &mut self.form else { return };
        let (mut save, mut cancel, mut test) = (false, false, false);
        ui.group(|ui| {
            egui::Grid::new("netcam form").num_columns(2).show(ui, |ui| {
                ui.label("Name");
                ui.text_edit_singleline(&mut f.name);
                ui.end_row();
                ui.label("Address");
                ui.add(egui::TextEdit::singleline(&mut f.url).hint_text("http://192.168.1.50/snapshot.jpg"));
                ui.end_row();
                ui.label("User name");
                ui.add(egui::TextEdit::singleline(&mut f.user).hint_text("if the camera asks"));
                ui.end_row();
                ui.label("Password");
                ui.add(egui::TextEdit::singleline(&mut f.pass).password(true));
                ui.end_row();
                ui.label("A picture every");
                crate::ui::feel::num(ui, egui::DragValue::new(&mut f.every).range(0.1..=60.0).speed(0.1).suffix(" s"));
                ui.end_row();
            });
            ui.horizontal(|ui| {
                test = ui.add_enabled(self.test.is_none() && !f.url.trim().is_empty(), egui::Button::new("Test camera")).clicked();
                save = ui.add_enabled(!f.url.trim().is_empty(), egui::Button::new("Save")).clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        let f = f.clone();
        let at = *at;
        if test {
            self.test_msg = None;
            self.test_tex = None;
            let (tx, rx) = sync_channel(1);
            let cam = f.clone();
            let _ = std::thread::Builder::new().name("network camera test".into()).spawn(move || { let _ = tx.send(grab_one(&cam).map_err(|e| e.to_string())); });
            self.test = Some(rx);
        }
        if let Some(rx) = &self.test {
            match rx.try_recv() {
                Ok(Ok((w, h, px))) => {
                    self.test_tex = Some(ui.ctx().load_texture("netcam test", egui::ColorImage::from_gray([w, h], &px), Default::default()));
                    self.test_msg = Some(Ok(format!("It works: a picture of {w} x {h} pixels.")));
                    self.test = None;
                }
                Ok(Err(e)) => { self.test_msg = Some(Err(e)); self.test = None; }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => { self.test_msg = Some(Err("The test stopped without an answer.".into())); self.test = None; }
                Err(std::sync::mpsc::TryRecvError::Empty) => { ui.horizontal(|ui| { ui.spinner(); ui.label("Asking the camera for a picture..."); }); ui.ctx().request_repaint_after(Duration::from_millis(100)); }
            }
        }
        match &self.test_msg {
            Some(Ok(m)) => { ui.label(egui::RichText::new(m).color(egui::Color32::LIGHT_GREEN)); }
            Some(Err(m)) => { ui.label(egui::RichText::new(m).color(egui::Color32::from_rgb(255, 120, 100))); }
            None => {}
        }
        if let Some(t) = &self.test_tex {
            let s = t.resolution_vec2();
            let k = (320.0 / s.x).min(240.0 / s.y).min(1.0);
            ui.add(egui::Image::new((t.id(), s * k)));
        }
        if save {
            match parse_url(&f.url) {
                Err(e) => self.test_msg = Some(Err(e.to_string())),
                Ok(_) => {
                    match at { Some(i) if i < self.cams.len() => self.cams[i] = f, _ => self.cams.push(f) }
                    save_cams(&self.cams);
                    self.form = None;
                    self.test_tex = None;
                    self.test_msg = None;
                }
            }
        }
        if cancel { self.form = None; self.test_tex = None; self.test_msg = None; }
    }
}
