//! PDF and Adobe Illustrator (.ai, which is PDF inside) import: the vector paths drawn on page 1, in millimetres,
//! with their stroke or fill colour (so they land on layers by colour, as SVG shapes do). Written from the PDF
//! file format's published description; it reads only what a laser needs (lines and curves) and says what it
//! left out (text that is not outlines, pictures, other pages).
//!
//! Nothing in a PDF is ever run: only drawing commands are read, and sizes and depths are capped so a damaged or
//! hostile file cannot hang BurnWorks or use up its memory.

use crate::doc::*;
use crate::files::Found;
use burnworks_core::checker::Pt;
use burnworks_job::geom;
use std::collections::HashMap;
use std::io::Read;

/// Largest a single stream may grow to when unpacked (bytes).
const MAX_STREAM: u64 = 256 << 20;
/// Most shapes taken from one file.
const MAX_SHAPES: usize = 200_000;
/// Most points in one shape.
const MAX_PTS: usize = 2_000_000;
/// Most points from the whole file, and most bytes unpacked in all (a part drawn many times counts each time).
const MAX_TOTAL_PTS: usize = 20_000_000;
const MAX_UNPACKED: u64 = 1 << 30;
/// How deep forms inside forms may go.
const MAX_DEPTH: usize = 24;
const MM: f64 = 25.4 / 72.0;

#[derive(Clone, Debug, PartialEq)]
enum O {
    Null,
    Bool(bool),
    Num(f64),
    Name(String),
    Str(Vec<u8>),
    Arr(Vec<O>),
    Dict(Vec<(String, O)>),
    Ref(u32),
    /// A dictionary and its raw (still packed) bytes.
    Stream(Vec<(String, O)>, Vec<u8>),
    /// A drawing command (content streams only).
    Op(String),
}

fn get<'a>(d: &'a [(String, O)], k: &str) -> Option<&'a O> { d.iter().find(|x| x.0 == k).map(|x| &x.1) }

fn is_ws(c: u8) -> bool { matches!(c, b' ' | b'\t' | b'\r' | b'\n' | b'\x0c' | 0) }
fn is_delim(c: u8) -> bool { matches!(c, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%') }

struct Lex<'a> { s: &'a [u8], i: usize, refs: bool }
impl<'a> Lex<'a> {
    fn ws(&mut self) {
        while self.i < self.s.len() {
            if is_ws(self.s[self.i]) { self.i += 1; }
            else if self.s[self.i] == b'%' { while self.i < self.s.len() && self.s[self.i] != b'\n' && self.s[self.i] != b'\r' { self.i += 1; } }
            else { break; }
        }
    }
    fn word(&mut self) -> &'a [u8] {
        let st = self.i;
        while self.i < self.s.len() && !is_ws(self.s[self.i]) && !is_delim(self.s[self.i]) { self.i += 1; }
        &self.s[st..self.i]
    }
    fn int_at(&mut self) -> Option<u32> {
        let st = self.i;
        let w = self.word();
        if !w.is_empty() && w.iter().all(|c| c.is_ascii_digit()) { if let Ok(v) = std::str::from_utf8(w).unwrap_or("x").parse() { return Some(v); } }
        self.i = st;
        None
    }
    /// The next object (or drawing command); None at the end. `deep` stops runaway nesting.
    fn obj(&mut self, deep: usize) -> Option<O> {
        if deep > 64 { return None; }
        self.ws();
        let c = *self.s.get(self.i)?;
        match c {
            b'<' if self.s.get(self.i + 1) == Some(&b'<') => {
                self.i += 2;
                let mut d = vec![];
                loop {
                    self.ws();
                    if self.i >= self.s.len() { break; }
                    if self.s[self.i] == b'>' { self.i += 2; break; }
                    let k = match self.obj(deep + 1)? { O::Name(n) => n, _ => continue };
                    let v = self.obj(deep + 1).unwrap_or(O::Null);
                    if d.len() < 4096 { d.push((k, v)); }
                }
                Some(O::Dict(d))
            }
            b'<' => {
                self.i += 1;
                let mut hex = vec![];
                while self.i < self.s.len() && self.s[self.i] != b'>' { let x = self.s[self.i]; if x.is_ascii_hexdigit() { hex.push(x); } self.i += 1; }
                self.i += 1;
                if hex.len() % 2 == 1 { hex.push(b'0'); }
                Some(O::Str(hex.chunks(2).map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap_or("00"), 16).unwrap_or(0)).collect()))
            }
            b'[' => {
                self.i += 1;
                let mut v = vec![];
                loop {
                    self.ws();
                    if self.i >= self.s.len() { break; }
                    if self.s[self.i] == b']' { self.i += 1; break; }
                    match self.obj(deep + 1) { Some(x) => if v.len() < 1_000_000 { v.push(x) }, None => break }
                }
                Some(O::Arr(v))
            }
            b'(' => {
                self.i += 1;
                let (mut depth, mut out) = (1, vec![]);
                while self.i < self.s.len() {
                    let x = self.s[self.i];
                    self.i += 1;
                    match x {
                        b'\\' => { if let Some(&n) = self.s.get(self.i) { self.i += 1; out.push(match n { b'n' => b'\n', b'r' => b'\r', b't' => b'\t', b'b' => 8, b'f' => 12, d if d.is_ascii_digit() => { let mut v = (d - b'0') as u32; for _ in 0..2 { match self.s.get(self.i) { Some(e) if e.is_ascii_digit() => { v = v * 8 + (e - b'0') as u32; self.i += 1; } _ => break } } v as u8 } o => o }); } }
                        b'(' => { depth += 1; out.push(x); }
                        b')' => { depth -= 1; if depth == 0 { break; } out.push(x); }
                        _ => out.push(x),
                    }
                }
                Some(O::Str(out))
            }
            b'/' => {
                self.i += 1;
                let w = self.word();
                let mut n = String::new();
                let mut k = 0;
                while k < w.len() { if w[k] == b'#' && k + 2 < w.len() { if let Ok(b) = u8::from_str_radix(std::str::from_utf8(&w[k + 1..k + 3]).unwrap_or("zz"), 16) { n.push(b as char); k += 3; continue; } } n.push(w[k] as char); k += 1; }
                Some(O::Name(n))
            }
            // A stray closing mark: step over it (an empty command, which does nothing).
            b'>' | b')' | b']' | b'}' | b'{' => { self.i += 1; Some(O::Op(String::new())) }
            _ => {
                let st = self.i;
                let w = self.word();
                if w.is_empty() { self.i += 1; return Some(O::Op(String::new())); }
                let t = std::str::from_utf8(w).unwrap_or("");
                if let Ok(v) = t.parse::<f64>() {
                    if !v.is_finite() { return Some(O::Num(0.0)); }
                    // "12 0 R" is a reference to object 12.
                    if self.refs && w.iter().all(|c| c.is_ascii_digit()) {
                        let back = self.i;
                        self.ws();
                        if self.int_at().is_some() { self.ws(); if self.s.get(self.i) == Some(&b'R') && self.s.get(self.i + 1).is_none_or(|c| is_ws(*c) || is_delim(*c)) { self.i += 1; return Some(O::Ref(t.parse().unwrap_or(0))); } }
                        self.i = back;
                    }
                    return Some(O::Num(v));
                }
                let _ = st;
                Some(match t { "true" => O::Bool(true), "false" => O::Bool(false), "null" => O::Null, _ => O::Op(t.to_string()) })
            }
        }
    }
}

/// Every object in the file, by number (later copies win, as in a file that was saved over).
struct Pdf { objs: HashMap<u32, O>, used: std::cell::Cell<u64> }

impl Pdf {
    fn read(data: &[u8]) -> Result<Pdf, String> {
        let mut objs: HashMap<u32, O> = HashMap::new();
        let mut i = 0;
        let find = |hay: &[u8], from: usize, what: &[u8]| hay.get(from..).and_then(|h| h.windows(what.len()).position(|w| w == what)).map(|p| p + from);
        while let Some(p) = find(data, i, b"obj") {
            i = p + 3;
            if data.get(p + 3).is_some_and(|c| !is_ws(*c) && !is_delim(*c)) { continue; }
            // Before "obj": number, generation.
            let mut k = p;
            let back_ws = |k: &mut usize| { let s = *k; while *k > 0 && is_ws(data[*k - 1]) { *k -= 1; } s != *k };
            let back_num = |k: &mut usize| { let s = *k; while *k > 0 && data[*k - 1].is_ascii_digit() { *k -= 1; } (s != *k).then(|| std::str::from_utf8(&data[*k..s]).ok().and_then(|t| t.parse::<u32>().ok())).flatten() };
            if !back_ws(&mut k) || back_num(&mut k).is_none() || !back_ws(&mut k) { continue; }
            let Some(num) = back_num(&mut k) else { continue };
            if k > 0 && !is_ws(data[k - 1]) && !is_delim(data[k - 1]) { continue; }
            let mut lx = Lex { s: data, i: p + 3, refs: true };
            let Some(o) = lx.obj(0) else { continue };
            let o = match o {
                O::Dict(d) => {
                    let mut l2 = Lex { s: data, i: lx.i, refs: false };
                    l2.ws();
                    if data.get(l2.i..l2.i + 6) == Some(b"stream") {
                        let mut s = l2.i + 6;
                        if data.get(s) == Some(&b'\r') { s += 1; }
                        if data.get(s) == Some(&b'\n') { s += 1; }
                        let direct = match get(&d, "Length") { Some(O::Num(n)) if *n >= 0.0 => Some(*n as usize), _ => None };
                        let good = direct.filter(|&n| s + n <= data.len() && { let mut e = s + n; while e < data.len() && is_ws(data[e]) { e += 1; } data.get(e..e + 9) == Some(b"endstream") });
                        let end = match good { Some(n) => s + n, None => match find(data, s, b"endstream") { Some(e) => { let mut e = e; while e > s && (data[e - 1] == b'\n' || data[e - 1] == b'\r') { e -= 1; } e } None => data.len() } };
                        i = end;
                        O::Stream(d, data[s..end].to_vec())
                    } else { i = lx.i; O::Dict(d) }
                }
                o => { i = lx.i; o }
            };
            objs.insert(num, o);
        }
        if objs.is_empty() { return Err("That file has no PDF content BurnWorks can read.".into()); }
        let mut pdf = Pdf { objs, used: Default::default() };
        // Objects packed inside object streams (newer PDFs).
        let packs: Vec<u32> = pdf.objs.iter().filter(|(_, o)| matches!(o, O::Stream(d, _) if matches!(get(d, "Type"), Some(O::Name(n)) if n == "ObjStm"))).map(|(k, _)| *k).collect();
        for k in packs {
            let Some(O::Stream(d, raw)) = pdf.objs.get(&k).cloned() else { continue };
            let Ok(body) = pdf.unpack(&d, &raw) else { continue };
            let n = pdf.num(get(&d, "N")).unwrap_or(0.0) as usize;
            let first = pdf.num(get(&d, "First")).unwrap_or(0.0) as usize;
            let mut lx = Lex { s: &body, i: 0, refs: false };
            let mut heads = vec![];
            for _ in 0..n.min(100_000) { match (lx.obj(0), lx.obj(0)) { (Some(O::Num(a)), Some(O::Num(b))) => heads.push((a as u32, b as usize)), _ => break } }
            for (num, off) in heads {
                if pdf.objs.contains_key(&num) { continue; }
                let mut l = Lex { s: &body, i: first + off, refs: true };
                if let Some(o) = l.obj(0) { pdf.objs.insert(num, o); }
            }
        }
        Ok(pdf)
    }
    fn get<'a>(&'a self, o: &'a O) -> &'a O {
        let mut o = o;
        for _ in 0..32 { match o { O::Ref(n) => o = self.objs.get(n).unwrap_or(&O::Null), _ => return o } }
        &O::Null
    }
    fn num(&self, o: Option<&O>) -> Option<f64> { match o.map(|x| self.get(x)) { Some(O::Num(v)) => Some(*v), _ => None } }
    fn dict<'a>(&'a self, o: Option<&'a O>) -> Option<&'a [(String, O)]> { match o.map(|x| self.get(x)) { Some(O::Dict(d)) | Some(O::Stream(d, _)) => Some(d), _ => None } }
    fn nums(&self, o: Option<&O>) -> Vec<f64> { match o.map(|x| self.get(x)) { Some(O::Arr(v)) => v.iter().filter_map(|x| self.num(Some(x))).collect(), _ => vec![] } }

    /// A stream's bytes, unpacked.
    fn unpack(&self, d: &[(String, O)], raw: &[u8]) -> Result<Vec<u8>, String> {
        let filters: Vec<String> = match get(d, "Filter").map(|x| self.get(x)) { Some(O::Name(n)) => vec![n.clone()], Some(O::Arr(v)) => v.iter().filter_map(|x| if let O::Name(n) = self.get(x) { Some(n.clone()) } else { None }).collect(), _ => vec![] };
        let parms: Vec<Option<&[(String, O)]>> = match get(d, "DecodeParms").map(|x| self.get(x)) { Some(O::Arr(v)) => v.iter().map(|x| self.dict(Some(x))).collect(), Some(O::Dict(p)) => vec![Some(p.as_slice())], _ => vec![] };
        let mut b = raw.to_vec();
        for (k, f) in filters.iter().enumerate() {
            b = match f.as_str() {
                "FlateDecode" | "Fl" => {
                    let mut out = vec![];
                    let ok = flate2::read::ZlibDecoder::new(&b[..]).take(MAX_STREAM).read_to_end(&mut out);
                    if ok.is_err() && out.is_empty() { out.clear(); flate2::read::DeflateDecoder::new(&b[..]).take(MAX_STREAM).read_to_end(&mut out).map_err(|_| "A part of that PDF is damaged (it could not be unpacked).".to_string())?; }
                    let pred = parms.get(k).copied().flatten().and_then(|p| self.num(get(p, "Predictor"))).unwrap_or(1.0);
                    if pred >= 10.0 { let cols = parms.get(k).copied().flatten().and_then(|p| self.num(get(p, "Columns"))).unwrap_or(1.0).max(1.0) as usize; png_unfilter(&out, cols)? } else if pred > 1.0 { return Err("That PDF uses a kind of packing BurnWorks does not read.".into()) } else { out }
                }
                "ASCIIHexDecode" | "AHx" => { let h: Vec<u8> = b.iter().copied().take_while(|c| *c != b'>').filter(|c| c.is_ascii_hexdigit()).collect(); h.chunks(2).map(|p| u8::from_str_radix(&format!("{:0<2}", String::from_utf8_lossy(p)), 16).unwrap_or(0)).collect() }
                "ASCII85Decode" | "A85" => a85(&b),
                _ => return Err(format!("That PDF uses \"{f}\" packing, which BurnWorks does not read.")),
            };
            if b.len() as u64 > MAX_STREAM { return Err("A part of that PDF is far too big.".into()); }
            self.used.set(self.used.get() + b.len() as u64);
            if self.used.get() > MAX_UNPACKED { return Err("That PDF is far too complicated to bring in (it unpacks to more than 1 GB).\n\nHow to fix it: simplify it in the program that made it, or export the drawing as SVG.".into()); }
        }
        Ok(b)
    }
}

fn png_unfilter(d: &[u8], cols: usize) -> Result<Vec<u8>, String> {
    let row = cols + 1;
    let mut out: Vec<u8> = Vec::with_capacity(d.len());
    let mut prev = vec![0u8; cols];
    for r in d.chunks(row) {
        if r.len() < row { break; }
        let mut cur = r[1..].to_vec();
        for x in 0..cols {
            let (a, b, c) = (if x > 0 { cur[x - 1] } else { 0 }, prev[x], if x > 0 { prev[x - 1] } else { 0 });
            cur[x] = cur[x].wrapping_add(match r[0] { 0 => 0, 1 => a, 2 => b, 3 => ((a as u16 + b as u16) / 2) as u8, 4 => { let p = a as i16 + b as i16 - c as i16; let (pa, pb, pc) = ((p - a as i16).abs(), (p - b as i16).abs(), (p - c as i16).abs()); if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c } } _ => return Err("A part of that PDF is damaged.".into()) });
        }
        out.extend(&cur);
        prev = cur;
    }
    Ok(out)
}
fn a85(b: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    let mut g: Vec<u32> = vec![];
    for &c in b {
        if c == b'~' { break; }
        if is_ws(c) { continue; }
        if c == b'z' && g.is_empty() { out.extend([0, 0, 0, 0]); continue; }
        if !(b'!'..=b'u').contains(&c) { continue; }
        g.push((c - b'!') as u32);
        if g.len() == 5 { let v = g.iter().fold(0u64, |a, x| a * 85 + *x as u64) as u32; out.extend(v.to_be_bytes()); g.clear(); }
    }
    if g.len() > 1 { let n = g.len(); while g.len() < 5 { g.push(84); } let v = g.iter().fold(0u64, |a, x| a * 85 + *x as u64) as u32; out.extend(&v.to_be_bytes()[..n - 1]); }
    out
}

/// What was in the file but not brought in.
#[derive(Default, Debug, PartialEq)]
pub struct Left { pub pages: usize, pub text: usize, pub pictures: usize }
impl Left {
    pub fn notes(&self) -> Vec<String> {
        let mut v = vec![];
        if self.pages > 1 { v.push(format!("This file has {} pages; page 1 was brought in.\n\nHow to fix it: to use another page, save that page on its own (as PDF or SVG) and import it.", self.pages)); }
        if self.text > 0 { v.push(format!("{} piece(s) of text were left out, because they are letters in a font rather than outlines.\n\nHow to fix it: in the program that made the file, turn the text into outlines (Illustrator: Type > Create Outlines; Inkscape: Path > Object to Path) and save again; or type the text again in BurnWorks.", self.text)); }
        if self.pictures > 0 { v.push(format!("{} picture(s) were left out (only lines and shapes are brought in from PDF).\n\nHow to fix it: import the picture on its own (PNG or JPG).", self.pictures)); }
        v
    }
}

#[derive(Clone)]
struct Gs { ctm: Mat, stroke: u32, fill: u32 }

/// `here`: points in the shape being drawn; `total`: points in the shapes already made.
struct Run<'a> { pdf: &'a Pdf, out: Vec<Found>, left: Left, path: Vec<(Vec<Pt>, bool)>, cur: Option<Pt>, start: Option<Pt>, here: usize, total: usize }

fn cmyk(c: f64, m: f64, y: f64, k: f64) -> u32 { let f = |x: f64| ((1.0 - x.clamp(0.0, 1.0)) * (1.0 - k.clamp(0.0, 1.0)) * 255.0).round() as u32; f(c) << 16 | f(m) << 8 | f(y) }
fn rgb(r: f64, g: f64, b: f64) -> u32 { let f = |x: f64| (x.clamp(0.0, 1.0) * 255.0).round() as u32; f(r) << 16 | f(g) << 8 | f(b) }
fn colour(v: &[f64]) -> Option<u32> { match v.len() { 1 => Some(rgb(v[0], v[0], v[0])), 3 => Some(rgb(v[0], v[1], v[2])), 4 => Some(cmyk(v[0], v[1], v[2], v[3])), _ => None } }

impl Run<'_> {
    fn paint(&mut self, gs: &Gs, stroke: bool, fill: bool) {
        let mut paths = std::mem::take(&mut self.path);
        self.cur = None;
        self.total += std::mem::take(&mut self.here);
        if !stroke && !fill { return; }
        paths.retain(|p| p.0.len() > 1);
        if paths.is_empty() || self.out.len() >= MAX_SHAPES { return; }
        for p in &mut paths { if p.1 && p.0.len() > 2 && geom::d(p.0[0], *p.0.last().unwrap()) < 1e-9 { p.0.pop(); } }
        let (color, filled) = if stroke { (gs.stroke, false) } else { (gs.fill, true) };
        let kind = if paths.len() == 1 { let (pts, closed) = paths.pop().unwrap(); Kind::Path { pts, closed } } else { Kind::Multi { paths } };
        self.out.push(Found { kind, color, filled, at: ID });
    }
    fn room(&self) -> bool { self.here < MAX_PTS && self.total + self.here < MAX_TOTAL_PTS }

    fn content(&mut self, bytes: &[u8], res: Option<&[(String, O)]>, gs0: Gs, deep: usize) {
        if deep > MAX_DEPTH { return; }
        let mut gs = gs0;
        let mut stack: Vec<Gs> = vec![];
        let mut ops: Vec<O> = vec![];
        let mut lx = Lex { s: bytes, i: 0, refs: false };
        let mut in_text = false;
        let mut text_seen = false;
        while let Some(o) = lx.obj(0) {
            let O::Op(op) = o else { if ops.len() < 64 { ops.push(o); } continue };
            let n: Vec<f64> = ops.iter().filter_map(|x| if let O::Num(v) = x { Some(*v) } else { None }).collect();
            let at = |k: usize| n.get(k).copied().unwrap_or(0.0);
            let t = |m: &Mat, x: f64, y: f64| ap(m, (x, y));
            match op.as_str() {
                "q" => if stack.len() < 256 { stack.push(gs.clone()) },
                "Q" => if let Some(g) = stack.pop() { gs = g },
                "cm" if n.len() == 6 => gs.ctm = mul(&gs.ctm, &[n[0], n[1], n[2], n[3], n[4], n[5]]),
                "m" if n.len() >= 2 => { let p = t(&gs.ctm, at(0), at(1)); if self.room() { self.path.push((vec![p], false)); self.here += 1; } self.cur = Some(p); self.start = Some(p); }
                "l" if n.len() >= 2 => { let p = t(&gs.ctm, at(0), at(1)); let room = self.room(); if let Some(l) = self.path.last_mut() { if room { l.0.push(p); self.here += 1; } } self.cur = Some(p); }
                "c" | "v" | "y" if n.len() >= 4 => {
                    let Some(p0) = self.cur else { ops.clear(); continue };
                    let (c1, c2, p3) = match op.as_str() {
                        "c" if n.len() >= 6 => (t(&gs.ctm, at(0), at(1)), t(&gs.ctm, at(2), at(3)), t(&gs.ctm, at(4), at(5))),
                        "v" => (p0, t(&gs.ctm, at(0), at(1)), t(&gs.ctm, at(2), at(3))),
                        "y" => { let e = t(&gs.ctm, at(2), at(3)); (t(&gs.ctm, at(0), at(1)), e, e) }
                        _ => { ops.clear(); continue }
                    };
                    if self.room() { if let Some(l) = self.path.last_mut() { let k = l.0.len(); geom::cubic(p0, c1, c2, p3, 0.01, &mut l.0); self.here += l.0.len() - k; } }
                    self.cur = Some(p3);
                }
                "h" => { if let Some(l) = self.path.last_mut() { l.1 = true; } self.cur = self.start; }
                "re" if n.len() >= 4 => {
                    let (x, y, w, h) = (at(0), at(1), at(2), at(3));
                    let v = vec![t(&gs.ctm, x, y), t(&gs.ctm, x + w, y), t(&gs.ctm, x + w, y + h), t(&gs.ctm, x, y + h)];
                    self.cur = Some(v[0]); self.start = Some(v[0]);
                    if self.room() { self.path.push((v, true)); self.here += 4; }
                }
                "S" => self.paint(&gs, true, false),
                "s" => { if let Some(l) = self.path.last_mut() { l.1 = true; } self.paint(&gs, true, false) }
                "f" | "F" | "f*" => self.paint(&gs, false, true),
                "B" | "B*" => self.paint(&gs, true, true),
                "b" | "b*" => { if let Some(l) = self.path.last_mut() { l.1 = true; } self.paint(&gs, true, true) }
                "n" => { self.path.clear(); self.cur = None; self.here = 0; }
                "RG" | "SC" | "SCN" | "K" | "G" => if let Some(c) = colour(&n) { gs.stroke = c },
                "rg" | "sc" | "scn" | "k" | "g" => if let Some(c) = colour(&n) { gs.fill = c },
                "CS" => gs.stroke = 0,
                "cs" => gs.fill = 0,
                "BT" => { in_text = true; text_seen = false; }
                "ET" => { if text_seen { self.left.text += 1; } in_text = false; }
                "Tj" | "TJ" | "'" | "\"" => if in_text { text_seen = true },
                "BI" => {
                    // A picture written right in the drawing: skip its bytes up to "EI".
                    let s = lx.s;
                    let mut k = lx.i;
                    while k + 2 < s.len() && !(s[k] == b'I' && s[k - 1] == b'D' && is_ws(s[k + 1])) { k += 1; }
                    k += 2;
                    while k + 2 < s.len() && !(is_ws(s[k - 1]) && s[k] == b'E' && s[k + 1] == b'I' && (k + 2 >= s.len() || is_ws(s[k + 2]))) { k += 1; }
                    lx.i = (k + 2).min(s.len());
                    self.left.pictures += 1;
                }
                "Do" => {
                    let Some(O::Name(name)) = ops.last() else { ops.clear(); continue };
                    let x = res.and_then(|r| self.pdf.dict(get(r, "XObject"))).and_then(|d| get(d, name)).map(|o| self.pdf.get(o).clone());
                    if let Some(O::Stream(d, raw)) = x {
                        match self.pdf.get(get(&d, "Subtype").unwrap_or(&O::Null)) {
                            O::Name(s) if s == "Form" => {
                                if let Ok(body) = self.pdf.unpack(&d, &raw) {
                                    let m = self.pdf.nums(get(&d, "Matrix"));
                                    let mut g2 = gs.clone();
                                    if m.len() == 6 { g2.ctm = mul(&gs.ctm, &[m[0], m[1], m[2], m[3], m[4], m[5]]); }
                                    let r2 = self.pdf.dict(get(&d, "Resources")).map(|r| r.to_vec());
                                    self.content(&body, r2.as_deref().or(res), g2, deep + 1);
                                }
                            }
                            _ => self.left.pictures += 1,
                        }
                    }
                }
                _ => {}
            }
            ops.clear();
        }
    }
}

/// The shapes on page 1 of a PDF (or PDF-compatible Illustrator file), in mm with y up, and what was left out.
pub fn load(data: &[u8]) -> Result<(Vec<Found>, Left), String> {
    if data.starts_with(b"%!PS") { return Err("That is an older Illustrator or PostScript file, which BurnWorks cannot read.\n\nHow to fix it: in Illustrator (or Inkscape), save it as SVG or PDF, then import that.".into()); }
    if !data.windows(5).take(1024).any(|w| w == b"%PDF-") { return Err("That file is not a PDF.\n\nHow to fix it: in the program that made it, save or export it as PDF or SVG, then import that.".into()); }
    let pdf = Pdf::read(data)?;
    if pdf.objs.values().any(|o| matches!(o, O::Dict(d) if get(d, "Filter").is_some_and(|f| matches!(f, O::Name(n) if n == "Standard")))) || data.windows(8).any(|w| w == b"/Encrypt") {
        return Err("That PDF is locked with a password (encrypted), so its drawing cannot be read.\n\nHow to fix it: open it in the program that made it and save a copy without a password, or export it as SVG.".into());
    }
    // The pages, in order: from the catalogue's page tree, with settings handed down from parent to child.
    let is = |o: &O, t: &str| matches!(o, O::Dict(d) if matches!(get(d, "Type"), Some(O::Name(n)) if n == t));
    let root = pdf.objs.values().find(|o| is(o, "Catalog"));
    let mut pages: Vec<(Vec<(String, O)>, Vec<(String, O)>)> = vec![];
    fn walk(pdf: &Pdf, o: &O, inherit: &[(String, O)], out: &mut Vec<(Vec<(String, O)>, Vec<(String, O)>)>, deep: usize) {
        if deep > 64 || out.len() > 10_000 { return; }
        let Some(d) = pdf.dict(Some(o)) else { return };
        let mut inh = inherit.to_vec();
        for k in ["Resources", "MediaBox", "CropBox", "Rotate"] { if let Some(v) = get(d, k) { inh.retain(|x| x.0 != k); inh.push((k.into(), v.clone())); } }
        match get(d, "Kids").map(|x| pdf.get(x)) {
            Some(O::Arr(kids)) => for k in kids { walk(pdf, k, &inh, out, deep + 1) },
            _ => out.push((d.to_vec(), inh)),
        }
    }
    if let Some(O::Dict(r)) = root { if let Some(p) = get(r, "Pages") { walk(&pdf, p, &[], &mut pages, 0); } }
    if pages.is_empty() { for o in pdf.objs.values() { if is(o, "Page") { if let O::Dict(d) = o { pages.push((d.clone(), d.clone())); } } } }
    let Some((page, inh)) = pages.first() else { return Err("That PDF has no pages.".into()) };
    let mut left = Left { pages: pages.len(), ..Default::default() };
    let boxx = { let b = pdf.nums(get(inh, "CropBox")); if b.len() == 4 { b } else { let m = pdf.nums(get(inh, "MediaBox")); if m.len() == 4 { m } else { vec![0.0, 0.0, 612.0, 792.0] } } };
    let (x0, y0, w, h) = (boxx[0].min(boxx[2]), boxx[1].min(boxx[3]), (boxx[2] - boxx[0]).abs(), (boxx[3] - boxx[1]).abs());
    // Points to mm, from the page's corner, turned the way the page is shown.
    let rot = (pdf.num(get(inh, "Rotate")).unwrap_or(0.0).round() as i64).rem_euclid(360);
    let turn: Mat = match rot { 90 => [0.0, -1.0, 1.0, 0.0, 0.0, w], 180 => [-1.0, 0.0, 0.0, -1.0, w, h], 270 => [0.0, 1.0, -1.0, 0.0, h, 0.0], _ => ID };
    let base = mul(&[MM, 0.0, 0.0, MM, 0.0, 0.0], &mul(&turn, &[1.0, 0.0, 0.0, 1.0, -x0, -y0]));
    let mut bytes = vec![];
    let contents = get(page, "Contents").map(|c| pdf.get(c).clone());
    let parts: Vec<O> = match contents { Some(O::Arr(v)) => v, Some(o) => vec![o], None => vec![] };
    for p in parts {
        if let O::Stream(d, raw) = pdf.get(&p) { bytes.extend(pdf.unpack(d, raw)?); bytes.push(b'\n'); }
    }
    let res = pdf.dict(get(inh, "Resources")).map(|r| r.to_vec());
    let mut run = Run { pdf: &pdf, out: vec![], left: Left::default(), path: vec![], cur: None, start: None, here: 0, total: 0 };
    run.content(&bytes, res.as_deref(), Gs { ctm: base, stroke: 0, fill: 0 }, 0);
    left.text = run.left.text;
    left.pictures = run.left.pictures;
    if run.out.is_empty() {
        let ai = data.windows(14).any(|w| w == b"Illustrator ") || data.windows(13).any(|w| w == b"AIPrivateData");
        return Err(if ai { "That Illustrator file was saved without the part other programs can read.\n\nHow to fix it: in Illustrator, File > Save As, and tick \"Create PDF Compatible File\"; or save it as SVG.".into() }
            else if left.text > 0 { "That PDF has only text in it, no lines or shapes.\n\nHow to fix it: turn the text into outlines in the program that made it, then save the PDF again.".into() }
            else { "There are no lines or shapes on page 1 of that PDF (it may be a scanned picture).\n\nHow to fix it: if it is a picture, save it as PNG or JPG and import that; otherwise export it from the program that made it as SVG.".into() });
    }
    Ok((run.out, left))
}
