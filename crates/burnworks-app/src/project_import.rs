//! Project files (.lbrn, .lbrn2) import: the shapes, pictures and layer settings of a laser project saved as XML by
//! another laser program. Written from what such files contain; it reads only what BurnWorks can use (rectangles,
//! ellipses, paths with curves, groups, pictures, text that was saved with its outline, and each layer's settings)
//! and says what it left out.
//!
//! Nothing in the file is ever run, and no other file it names is opened. Sizes, counts and depths are capped so a
//! damaged or hostile file cannot hang BurnWorks or use up its memory. Power is never set above 100%.
//!
//! The file's units are millimetres with y up, like the BurnWorks bed. Each shape has a 2D matrix ("a b c d e f",
//! x' = a·x + c·y + e, y' = b·x + d·y + f), the same as BurnWorks' own `Mat`; groups pass theirs on to what is inside.

use crate::doc::*;
use crate::files;
use burnworks_core::checker::Pt;
use burnworks_core::power::Power;
use burnworks_job::geom;
use burnworks_job::model::{Dither, Layer, Mode};
use std::collections::HashMap;
use std::sync::Arc;

/// Most shapes taken from one file.
const MAX_SHAPES: usize = 200_000;
/// Most points from the whole file (shapes that share one outline count each time).
const MAX_TOTAL_PTS: usize = 5_000_000;
/// Most corner points in one outline list.
const MAX_VERTS: usize = 2_000_000;
/// How deep groups inside groups may go.
const MAX_DEPTH: usize = 64;
/// Most XML pieces (elements, text) in the file.
const MAX_NODES: u32 = 4_000_000;
/// Most picture pixels from the whole file.
const MAX_PIXELS: u64 = 150_000_000;
/// Most layer settings read.
const MAX_CUTS: usize = 1000;
/// Shapes further than this from the origin (mm) are taken as damaged.
const FAR: f64 = 1e6;

const DAMAGED: &str = "How to fix it: open it in the program that made it and save it again, or export the design as SVG and import that.";
const TOO_BIG: &str = "That project file is too complicated (too many shapes, points or pictures, or groups inside groups too deep).\n\nHow to fix it: in the program that made it, simplify the design or split it into smaller files, then import again.";

/// One layer's settings from the file. `image`: the settings for pictures on that layer (the file can keep line and
/// picture settings for the same layer number). Values the file did not give are None and keep BurnWorks' own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cut {
    pub index: usize,
    pub image: bool,
    pub name: String,
    pub mode: Option<Mode>,
    /// The file's "fill and then outline" mode: brought in as Fill plus an outline (see `Both`).
    pub fill_and_line: bool,
    /// mm per minute.
    pub speed: Option<f64>,
    /// Percent, as in the file (may be over 100; capped when used).
    pub max_power: Option<f64>,
    pub min_power: Option<f64>,
    pub passes: Option<u32>,
    pub interval: Option<f64>,
    pub angle: Option<f64>,
    pub cross_hatch: Option<bool>,
    pub bidirectional: Option<bool>,
    pub priority: Option<i32>,
    pub output: Option<bool>,
    pub dither: Option<Dither>,
}

/// A shape from the file, on the file's layer number `index`. `group`: numbered within the file from 1.
pub struct Item { pub kind: Kind, pub at: Mat, pub index: usize, pub group: Option<u32> }

/// What the file had that was not brought in.
#[derive(Default, Debug)]
pub struct Left { pub text: usize, pub linked_pictures: usize, pub bad_pictures: usize, pub damaged: usize, pub unknown: Vec<(String, usize)> }

impl Left {
    fn unknown(&mut self, what: &str) {
        let what: String = what.chars().filter(|c| !c.is_control()).take(40).collect();
        match self.unknown.iter_mut().find(|u| u.0 == what) { Some(u) => u.1 += 1, None => if self.unknown.len() < 30 { self.unknown.push((what, 1)) } }
    }
    pub fn notes(&self) -> Vec<String> {
        let mut v = vec![];
        if self.text > 0 { v.push(format!("{} piece(s) of text were left out, because the file has only their letters, not their outlines.\n\nHow to fix it: in the program that made it, convert the text to a path (outlines) and save again; or type the text again in BurnWorks.", self.text)); }
        if self.linked_pictures > 0 { v.push(format!("{} picture(s) were left out, because the file only names them instead of holding them.\n\nHow to fix it: import those pictures on their own (File > Import), or save the project with its pictures inside.", self.linked_pictures)); }
        if self.bad_pictures > 0 { v.push(format!("{} picture(s) in the file could not be read and were left out.\n\nHow to fix it: import the original pictures on their own (File > Import).", self.bad_pictures)); }
        if self.damaged > 0 { v.push(format!("{} shape(s) were damaged (missing points, or placed impossibly far away) and were left out.\n\n{DAMAGED}", self.damaged)); }
        if !self.unknown.is_empty() {
            let list: Vec<String> = self.unknown.iter().map(|(n, k)| if *k > 1 { format!("{n} ({k})") } else { n.clone() }).collect();
            v.push(format!("Some parts of the file are not used by BurnWorks and were left out: {}.\n\nHow to fix it: if something is missing, convert it to a path in the program that made the file, or export the design as SVG and import that.", list.join(", ")));
        }
        v
    }
}

pub struct Loaded { pub items: Vec<Item>, pub cuts: Vec<Cut>, pub left: Left }

/// Is this path a project file of this kind (by its ending)?
pub fn is_project(p: &std::path::Path) -> bool { p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("lbrn") || e.eq_ignore_ascii_case("lbrn2")) }

fn num(s: &str) -> Option<f64> { s.trim().parse::<f64>().ok().filter(|v| v.is_finite()) }
fn attr(n: roxmltree::Node, k: &str) -> Option<f64> { n.attribute(k).and_then(num) }
fn child<'a, 'i>(n: roxmltree::Node<'a, 'i>, name: &str) -> Option<roxmltree::Node<'a, 'i>> { n.children().find(|c| c.is_element() && c.tag_name().name() == name) }

/// Reads the file. Errors say what is wrong and how to fix it; anything merely unused goes into `left`.
pub fn load(data: &[u8]) -> Result<Loaded, String> {
    let data = data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(data);
    let text = std::str::from_utf8(data).map_err(|_| format!("That project file is damaged (it is not readable text).\n\n{DAMAGED}"))?;
    let opt = roxmltree::ParsingOptions { allow_dtd: false, nodes_limit: MAX_NODES, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(text, opt).map_err(|e| match e {
        roxmltree::Error::NodesLimitReached => TOO_BIG.to_string(),
        e => format!("That project file is damaged ({e}).\n\n{DAMAGED}"),
    })?;
    let root = doc.root_element();
    let mut w = Walk { items: vec![], left: Left::default(), verts: HashMap::new(), prims: HashMap::new(), pts: 0, pixels: 0, groups: 0 };
    let mut cuts: Vec<Cut> = vec![];
    for n in root.children().filter(|n| n.is_element()) {
        match n.tag_name().name() {
            "CutSetting" | "CutSetting_Img" => if cuts.len() < MAX_CUTS {
                let c = cut(n);
                if !cuts.iter().any(|x| x.index == c.index && x.image == c.image) { cuts.push(c); }
            },
            "Shape" => w.shape(n, &ID, None, 0)?,
            // Settings of the other program that have nothing to burn.
            "VariableText" | "UIPrefs" | "Notes" | "Thumbnail" => {}
            other => w.left.unknown(other),
        }
    }
    if w.items.is_empty() {
        let mut why = String::from("There are no shapes BurnWorks can read in that project file.");
        for n in w.left.notes() { why += "\n\n"; why += &n; }
        if w.left.notes().is_empty() { why += "\n\nHow to fix it: open it in the program that made it, check it has shapes, and save it again; or export the design as SVG and import that."; }
        return Err(why);
    }
    Ok(Loaded { items: w.items, cuts, left: w.left })
}

/// A layer's settings. Each setting is a child element with a Value attribute.
fn cut(n: roxmltree::Node) -> Cut {
    let v = |k: &str| child(n, k).and_then(|c| c.attribute("Value"));
    let f = |k: &str| v(k).and_then(num);
    let b = |k: &str| v(k).map(|s| { let s = s.trim(); s == "1" || s.eq_ignore_ascii_case("true") });
    let kind: String = n.attribute("type").unwrap_or("").chars().filter(|c| !c.is_whitespace() && *c != '_' && *c != '-').collect::<String>().to_ascii_lowercase();
    let image = n.tag_name().name() == "CutSetting_Img" || kind == "image";
    let mode = match kind.as_str() { "cut" | "line" => Some(Mode::Line), "scan" | "fill" | "scan+cut" => Some(Mode::Fill), "offsetfill" => Some(Mode::OffsetFill), "image" => Some(Mode::Image), _ => None };
    let mode = if image { Some(Mode::Image) } else { mode };
    let dither = v("ditherMode").and_then(|d| match d.trim().to_ascii_lowercase().as_str() {
        "threshold" => Some(Dither::Threshold), "ordered" => Some(Dither::Ordered), "atkinson" => Some(Dither::Atkinson), "dither" | "floyd" | "floydsteinberg" => Some(Dither::Floyd),
        "stucki" => Some(Dither::Stucki), "jarvis" => Some(Dither::Jarvis), "newsprint" => Some(Dither::Newsprint), "halftone" => Some(Dither::Halftone),
        "sketch" => Some(Dither::Sketch), "grayscale" | "greyscale" => Some(Dither::Grayscale), "3dslice" | "3d" => Some(Dither::Sliced), _ => None,
    });
    Cut {
        index: f("index").filter(|i| *i >= 0.0 && *i < 1e6).map(|i| i as usize).unwrap_or(0),
        image,
        name: v("name").unwrap_or("").chars().filter(|c| !c.is_control()).take(60).collect::<String>().trim().to_string(),
        mode,
        fill_and_line: kind == "scan+cut",
        // The file keeps speed in mm per second; BurnWorks uses mm per minute.
        speed: f("speed").map(|s| s * 60.0).filter(|s| (0.001..=1e6).contains(s)),
        max_power: f("maxPower"),
        min_power: f("minPower"),
        passes: f("numPasses").map(|p| p.round().clamp(1.0, 1000.0) as u32),
        interval: f("interval").filter(|i| (0.01..=100.0).contains(i)),
        angle: f("angle").filter(|a| a.abs() <= 360.0),
        cross_hatch: b("crossHatch"),
        bidirectional: b("bidir"),
        priority: f("priority").map(|p| p.round().clamp(-1000.0, 1000.0) as i32),
        output: b("doOutput"),
        dither,
    }
}

/// One corner point of an outline with its two curve handles (c0 leads out of it, c1 leads into it).
#[derive(Clone, Copy, Debug, PartialEq)]
struct V { p: Pt, c0: Option<Pt>, c1: Option<Pt> }
/// Pieces between two corner points (by number): a straight line, or a curve using the handles.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Prim { Line(usize, usize), Curve(usize, usize) }
#[derive(Clone, Debug, PartialEq)]
enum Prims { List(Vec<Prim>), AllLines { closed: bool } }

struct Walk { items: Vec<Item>, left: Left, verts: HashMap<String, Arc<Vec<V>>>, prims: HashMap<String, Arc<Prims>>, pts: usize, pixels: u64, groups: u32 }

impl Walk {
    fn push(&mut self, kind: Kind, at: Mat, index: usize, group: Option<u32>) -> Result<(), String> {
        if self.items.len() >= MAX_SHAPES { return Err(TOO_BIG.into()); }
        let o = Obj { kind, at, layer: 0, group: None, locked: false, opts: Default::default() };
        let far = |p: &Pt| !(p.0.is_finite() && p.1.is_finite() && p.0.abs() < FAR && p.1.abs() < FAR);
        if !at.iter().all(|v| v.is_finite() && v.abs() < FAR) || o.outlines().iter().any(|p| p.pts.iter().any(far)) { self.left.damaged += 1; return Ok(()); }
        self.items.push(Item { kind: o.kind, at, index, group });
        Ok(())
    }

    fn shape(&mut self, n: roxmltree::Node, parent: &Mat, group: Option<u32>, deep: usize) -> Result<(), String> {
        if deep > MAX_DEPTH { return Err(TOO_BIG.into()); }
        let at = mul(parent, &xform(n));
        let index = attr(n, "CutIndex").filter(|i| *i >= 0.0 && *i < 1e6).map(|i| i as usize).unwrap_or(0);
        let ty = n.attribute("Type").unwrap_or("");
        match ty {
            "Rect" => {
                let (w, h) = (attr(n, "W").unwrap_or(0.0).abs(), attr(n, "H").unwrap_or(0.0).abs());
                if w <= 0.0 && h <= 0.0 { self.left.damaged += 1; return Ok(()); }
                let r = attr(n, "Cr").unwrap_or(0.0).max(0.0).min(w / 2.0).min(h / 2.0);
                self.push(Kind::Rect { w, h, r }, at, index, group)
            }
            "Ellipse" => {
                let (rx, ry) = (attr(n, "Rx").unwrap_or(0.0).abs(), attr(n, "Ry").unwrap_or(0.0).abs());
                if rx <= 0.0 && ry <= 0.0 { self.left.damaged += 1; return Ok(()); }
                self.push(Kind::Ellipse { rx, ry }, at, index, group)
            }
            "Group" => {
                // Groups inside groups become one BurnWorks group (BurnWorks groups do not nest).
                let g = match group { Some(g) => g, None => { self.groups += 1; self.groups } };
                if let Some(kids) = child(n, "Children") { for k in kids.children().filter(|k| k.is_element() && k.tag_name().name() == "Shape") { self.shape(k, &at, Some(g), deep + 1)?; } }
                Ok(())
            }
            "Text" => match child(n, "BackupPath") {
                Some(b) => { let at = mul(&at, &xform(b)); self.path(b, at, index, group) }
                None => { self.left.text += 1; Ok(()) }
            },
            "Bitmap" => self.bitmap(n, at, index, group),
            _ if child(n, "VertList").is_some() || n.attribute("VertID").is_some() => self.path(n, at, index, group),
            other => { self.left.unknown(if other.is_empty() { "shape of no type" } else { other }); Ok(()) }
        }
    }

    fn path(&mut self, n: roxmltree::Node, at: Mat, index: usize, group: Option<u32>) -> Result<(), String> {
        // Copies of a shape may share one outline: the first one holds it, the others name it by its number.
        let verts = match (child(n, "VertList"), n.attribute("VertID")) {
            (Some(l), id) => { let v = Arc::new(vert_list(l.text().unwrap_or(""))?); if let Some(id) = id { if self.verts.len() < MAX_SHAPES { self.verts.insert(id.to_string(), v.clone()); } } v }
            (None, Some(id)) => match self.verts.get(id) { Some(v) => v.clone(), None => { self.left.damaged += 1; return Ok(()); } },
            (None, None) => { self.left.damaged += 1; return Ok(()); }
        };
        let prims = match (child(n, "PrimList"), n.attribute("PrimID")) {
            (Some(l), id) => { let p = Arc::new(prim_list(l.text().unwrap_or(""))?); if let Some(id) = id { if self.prims.len() < MAX_SHAPES { self.prims.insert(id.to_string(), p.clone()); } } p }
            (None, Some(id)) => self.prims.get(id).cloned().unwrap_or_else(|| Arc::new(Prims::AllLines { closed: false })),
            (None, None) => Arc::new(Prims::AllLines { closed: false }),
        };
        let scale = at[0].hypot(at[1]).max(at[2].hypot(at[3])).max(1e-9);
        let mut paths = outlines(&verts, &prims, 0.01 / scale, MAX_TOTAL_PTS.saturating_sub(self.pts))?;
        self.pts += paths.iter().map(|p| p.0.len()).sum::<usize>();
        if self.pts > MAX_TOTAL_PTS { return Err(TOO_BIG.into()); }
        if paths.is_empty() { self.left.damaged += 1; return Ok(()); }
        let kind = if paths.len() == 1 { let (pts, closed) = paths.pop().unwrap(); Kind::Path { pts, closed } } else { Kind::Multi { paths } };
        self.push(kind, at, index, group)
    }

    fn bitmap(&mut self, n: roxmltree::Node, at: Mat, index: usize, group: Option<u32>) -> Result<(), String> {
        let Some(data) = n.attribute("Data").filter(|d| !d.trim().is_empty()) else { self.left.linked_pictures += 1; return Ok(()) };
        let Some(bytes) = unb64(data) else { self.left.bad_pictures += 1; return Ok(()) };
        let Ok(k) = files::picture(&bytes) else { self.left.bad_pictures += 1; return Ok(()) };
        let Kind::Image { w, h, .. } = &k else { self.left.bad_pictures += 1; return Ok(()) };
        let (w, h) = (*w, *h);
        if w == 0 || h == 0 { self.left.bad_pictures += 1; return Ok(()); }
        self.pixels += (w * h) as u64;
        if self.pixels > MAX_PIXELS { return Err(TOO_BIG.into()); }
        // The size on the bed in mm; one pixel = 0.1 mm if the file does not say.
        let size = |k: &str, px: usize| attr(n, k).map(f64::abs).filter(|v| *v > 1e-6 && *v < FAR).unwrap_or(px as f64 * 0.1);
        // BurnWorks pictures are centred, one unit per pixel, top row at the top: the same as the file's.
        let local = [size("W", w) / w as f64, 0.0, 0.0, size("H", h) / h as f64, 0.0, 0.0];
        self.push(k, mul(&at, &local), index, group)
    }
}

/// The shape's matrix (identity when missing or damaged).
fn xform(n: roxmltree::Node) -> Mat {
    let Some(t) = child(n, "XForm").and_then(|x| x.text()) else { return ID };
    let v: Vec<f64> = t.split_whitespace().take(7).filter_map(num).collect();
    if v.len() == 6 { [v[0], v[1], v[2], v[3], v[4], v[5]] } else { ID }
}

/// A number at the start of `s[i..]`; moves `i` past it.
fn read_num(s: &[u8], i: &mut usize) -> Option<f64> {
    while *i < s.len() && s[*i].is_ascii_whitespace() { *i += 1; }
    let st = *i;
    if *i < s.len() && (s[*i] == b'-' || s[*i] == b'+') { *i += 1; }
    while *i < s.len() && (s[*i].is_ascii_digit() || s[*i] == b'.') { *i += 1; }
    if *i < s.len() && (s[*i] == b'e' || s[*i] == b'E') && *i > st {
        let back = *i;
        *i += 1;
        if *i < s.len() && (s[*i] == b'-' || s[*i] == b'+') { *i += 1; }
        if *i < s.len() && s[*i].is_ascii_digit() { while *i < s.len() && s[*i].is_ascii_digit() { *i += 1; } } else { *i = back; }
    }
    std::str::from_utf8(&s[st..*i]).ok().and_then(num)
}

/// "V x y" for each corner, each followed by any of "c0x", "c0y", "c1x", "c1y" and a number for its handles.
fn vert_list(t: &str) -> Result<Vec<V>, String> {
    let s = t.as_bytes();
    let (mut i, mut v) = (0, vec![]);
    let mut part: [Option<f64>; 4] = [None; 4];
    let flush = |v: &mut Vec<V>, part: &mut [Option<f64>; 4]| {
        if let Some(l) = v.last_mut() {
            let h = |x: Option<f64>, y: Option<f64>, p: Pt| (x.is_some() || y.is_some()).then(|| (x.unwrap_or(p.0), y.unwrap_or(p.1)));
            l.c0 = h(part[0], part[1], l.p);
            l.c1 = h(part[2], part[3], l.p);
        }
        *part = [None; 4];
    };
    while i < s.len() {
        match s[i] {
            b'V' => {
                flush(&mut v, &mut part);
                i += 1;
                let (x, y) = (read_num(s, &mut i), read_num(s, &mut i));
                if v.len() >= MAX_VERTS { return Err(TOO_BIG.into()); }
                // A corner with a damaged number is placed impossibly far, so its shape is left out as damaged.
                v.push(V { p: (x.unwrap_or(f64::MAX), y.unwrap_or(f64::MAX)), c0: None, c1: None });
            }
            b'c' if i + 2 < s.len() && matches!(s[i + 1], b'0' | b'1') && matches!(s[i + 2], b'x' | b'y') => {
                let k = (s[i + 1] - b'0') as usize * 2 + (s[i + 2] == b'y') as usize;
                i += 3;
                part[k] = read_num(s, &mut i);
            }
            _ => i += 1,
        }
    }
    flush(&mut v, &mut part);
    Ok(v)
}

/// "L a b" (line) or "B a b" (curve) for each piece; or "LineClosed" / "Line" for corners joined in order.
fn prim_list(t: &str) -> Result<Prims, String> {
    let tt = t.trim();
    if tt.eq_ignore_ascii_case("LineClosed") { return Ok(Prims::AllLines { closed: true }); }
    if tt.is_empty() || tt.eq_ignore_ascii_case("Line") || tt.eq_ignore_ascii_case("LineOpen") { return Ok(Prims::AllLines { closed: false }); }
    let s = tt.as_bytes();
    let (mut i, mut v) = (0, vec![]);
    while i < s.len() {
        let c = s[i];
        i += 1;
        if !c.is_ascii_alphabetic() { continue; }
        let (Some(a), Some(b)) = (read_num(s, &mut i), read_num(s, &mut i)) else { continue };
        if a < 0.0 || b < 0.0 || a > 1e9 || b > 1e9 { continue; }
        if v.len() >= 2 * MAX_VERTS { return Err(TOO_BIG.into()); }
        v.push(if c == b'B' { Prim::Curve(a as usize, b as usize) } else { Prim::Line(a as usize, b as usize) });
    }
    Ok(Prims::List(v))
}

/// The outlines, in the shape's own units, with curves as short straight pieces at most `tol` off. `room`: most
/// points allowed.
fn outlines(v: &[V], prims: &Prims, tol: f64, room: usize) -> Result<Vec<(Vec<Pt>, bool)>, String> {
    let mut out: Vec<(Vec<Pt>, bool)> = vec![];
    let mut n = 0usize;
    let list: Vec<Prim>;
    let ps: &[Prim] = match prims {
        Prims::AllLines { closed } => {
            if v.len() < 2 { return Ok(vec![]); }
            let mut l: Vec<Prim> = (0..v.len() - 1).map(|i| Prim::Line(i, i + 1)).collect();
            if *closed { l.push(Prim::Line(v.len() - 1, 0)); }
            list = l;
            &list
        }
        Prims::List(l) => l,
    };
    // (points, first corner, last corner)
    let mut cur: Option<(Vec<Pt>, usize, usize)> = None;
    let finish = |c: Option<(Vec<Pt>, usize, usize)>, out: &mut Vec<(Vec<Pt>, bool)>| if let Some((mut p, a, b)) = c {
        let closed = a == b && p.len() > 2;
        if closed { p.pop(); }
        if p.len() > 1 { out.push((p, closed)); }
    };
    for &pr in ps {
        let (a, b) = match pr { Prim::Line(a, b) | Prim::Curve(a, b) => (a, b) };
        if a >= v.len() || b >= v.len() { continue; }
        if cur.as_ref().is_none_or(|c| c.2 != a) { finish(cur.take(), &mut out); cur = Some((vec![v[a].p], a, a)); }
        let c = cur.as_mut().unwrap();
        let before = c.0.len();
        match pr {
            Prim::Line(..) => c.0.push(v[b].p),
            Prim::Curve(..) => geom::cubic(v[a].p, v[a].c0.unwrap_or(v[a].p), v[b].c1.unwrap_or(v[b].p), v[b].p, tol, &mut c.0),
        }
        c.2 = b;
        n += c.0.len() - before + 1;
        if n > room { return Err(TOO_BIG.into()); }
    }
    finish(cur, &mut out);
    Ok(out)
}

/// Base64 as pictures are kept in the file; spaces and line breaks are allowed. None if damaged.
fn unb64(s: &str) -> Option<Vec<u8>> {
    let mut v = Vec::with_capacity(s.len() / 4 * 3);
    let (mut n, mut k) = (0u32, 0);
    for c in s.bytes() {
        let x = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' | b'-' => 62, b'/' | b'_' => 63, b'=' | b' ' | b'\t' | b'\r' | b'\n' => continue, _ => return None };
        n = n << 6 | x as u32;
        k += 1;
        if k == 4 { v.extend([(n >> 16) as u8, (n >> 8) as u8, n as u8]); n = 0; k = 0; }
    }
    match k { 2 => v.push((n >> 4) as u8), 3 => v.extend([(n >> 10) as u8, (n >> 2) as u8]), _ => {} }
    Some(v)
}

/// Puts a layer's settings from the file onto a BurnWorks layer. Power is capped at 100% (as everywhere in
/// BurnWorks); returns a note when the file asked for more.
fn apply(l: &mut Layer, c: &Cut, image: bool) -> Vec<String> {
    let mut notes = vec![];
    let label = if c.name.is_empty() { format!("number {}", c.index + 1) } else { format!("\"{}\"", c.name) };
    if !c.name.is_empty() { l.name = c.name.clone(); }
    l.mode = if image { Mode::Image } else { c.mode.filter(|m| *m != Mode::Image).unwrap_or(Mode::Line) };
    if let Some(s) = c.speed { l.speed = s; }
    if let Some(p) = c.max_power {
        if p > 100.0 {
            let asked = if p < 1e6 { format!("{p:.0}%") } else { "far more than 100%".into() };
            notes.push(format!("Layer {label} asked for {asked} power; BurnWorks lowered it to 100%, the most it ever uses.\n\nHow to fix it: nothing to do, unless the job now burns too weakly: then use a slower speed or more passes.")); }
        l.power = Power::saturating(p);
    }
    if let Some(p) = c.min_power { let p = Power::saturating(p); l.min_power = if p.percent() <= l.power.percent() { p } else { l.power }; }
    if l.min_power.percent() > l.power.percent() { l.min_power = l.power; }
    if let Some(p) = c.passes { l.passes = p; }
    if let Some(i) = c.interval { l.interval = i; }
    if let Some(a) = c.angle { l.angle = a; }
    if let Some(b) = c.cross_hatch { l.cross_hatch = b; }
    if let Some(b) = c.bidirectional { l.bidirectional = b; }
    if let Some(p) = c.priority { l.priority = p; }
    if let Some(o) = c.output { l.output = o; }
    if let Some(d) = c.dither { l.pic.dither = d; }
    notes
}

/// The name a layer is called by in notes.
fn label_of(c: &Cut) -> String { if c.name.is_empty() { format!("number {}", c.index + 1) } else { format!("\"{}\"", c.name) } }

/// How a layer that the file fills and then outlines comes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Both {
    /// One layer with a Line sub-layer at the same settings, which burns right after the fill.
    #[default]
    SubLayer,
    /// The fill on its layer, and a copy of each shape on a new Line layer that burns after it; each shape is
    /// grouped with its copy, so one click picks both.
    TwoLayers,
}

/// The sub-layer name that marks an outline added on import.
const OUTLINE: &str = " (outline)";

/// Choice A: a Line sub-layer with the layer's own settings, unless it has one already.
pub fn outline_sub(ed: &mut Editor, l: usize) {
    if ed.doc.subs.iter().any(|(p, s)| *p == l && s.mode == Mode::Line) { return; }
    let mut s = ed.doc.layers[l].clone();
    s.name = format!("{}{OUTLINE}", s.name);
    s.mode = Mode::Line;
    ed.doc.subs.push((l, s));
}

/// Choice B: takes away the outline sub-layer added on import, and puts a copy of each shape of layer `l` on a free
/// layer set to Line with the same settings, burning after `l`. Each shape and its copy share a group (a shape
/// already in a group takes its copy into that group). The new layer, or None (nothing changed) when no layer is
/// free. Not a step of its own in Undo: it finishes the import.
pub fn outline_copies(ed: &mut Editor, l: usize) -> Option<usize> {
    let used: Vec<usize> = ed.doc.objs.iter().map(|o| o.layer).collect();
    let free: Vec<usize> = (0..BURN_LAYERS).filter(|i| *i != l && !used.contains(i)).collect();
    // A later layer burns after it at the same priority; an earlier one needs a later priority.
    let (nl, later) = match free.iter().find(|i| **i > l) { Some(&i) => (i, false), None => (*free.first()?, true) };
    ed.doc.subs.retain(|(p, s)| !(*p == l && s.mode == Mode::Line && s.name.ends_with(OUTLINE)));
    let mut nlayer = ed.doc.layers[l].clone();
    nlayer.mode = Mode::Line;
    nlayer.name = format!("{} outline", ed.doc.layers[l].name).trim().to_string();
    if later { nlayer.priority = (ed.doc.layers[l].priority + 1).min(1000); }
    ed.doc.layers[nl] = nlayer;
    let mine: Vec<usize> = ed.doc.objs.iter().enumerate().filter(|(_, o)| o.layer == l && !matches!(o.kind, Kind::Image { .. })).map(|(i, _)| i).collect();
    for i in mine {
        let g = match ed.doc.objs[i].group { Some(g) => g, None => { let g = ed.next_group(); ed.doc.objs[i].group = Some(g); g } };
        let mut c = ed.doc.objs[i].clone();
        c.layer = nl;
        c.group = Some(g);
        ed.doc.objs.push(c);
    }
    Some(nl)
}

/// The note for the Import check-up on how such layers came in (`labels`: their names).
pub fn both_note(both: Both, labels: &[String]) -> String {
    let which = labels.join(", ");
    match both {
        Both::SubLayer => format!("Layer {which} fills and then outlines: BurnWorks added a Line sub-layer with the same settings, which burns right after the fill.\n\nHow to change it: change its speed or power in the layer's settings, or untick its Output to burn the fill only. Edit > Settings > Import sets how such files come in."),
        Both::TwoLayers => format!("Layer {which} fills and then outlines: BurnWorks put a copy of its shapes on a new Line layer that burns after the fill. Each shape is grouped with its copy, so one click moves both.\n\nHow to change it: change the new layer's speed or power, or untick its Output to burn the fill only. Edit > Settings > Import sets how such files come in."),
    }
}

/// Puts what was read into the design, each file layer on its own BurnWorks layer with the file's settings (the
/// same layer number when it is free). `center`: move it all there; None keeps the file's positions. Returns notes
/// on what was left out or changed.
pub fn add(ed: &mut Editor, f: Loaded, center: Option<Pt>) -> Result<Vec<String>, String> {
    let (mut notes, both) = add_with(ed, f, center, Both::SubLayer)?;
    if !both.is_empty() { notes.push(both_note(Both::SubLayer, &both.iter().map(|b| b.1.clone()).collect::<Vec<_>>())); }
    Ok(notes)
}

/// As `add`, with layers that fill and then outline brought in as `both` says. Also returns those layers (BurnWorks
/// layer, name for notes), and leaves their note to the caller. With no layer free for `TwoLayers`, a layer gets the
/// sub-layer instead (and a note says so).
pub fn add_with(ed: &mut Editor, f: Loaded, center: Option<Pt>, both: Both) -> Result<(Vec<String>, Vec<(usize, String)>), String> {
    let mut notes = f.left.notes();
    let used: Vec<usize> = ed.doc.objs.iter().map(|o| o.layer).collect();
    let mut free: Vec<usize> = (0..BURN_LAYERS).filter(|i| !used.contains(i)).collect();
    // Keys: (file layer number, pictures?) in the order first used.
    let mut keys: Vec<(usize, bool)> = vec![];
    for it in &f.items { let k = (it.index, matches!(it.kind, Kind::Image { .. })); if !keys.contains(&k) { keys.push(k); } }
    let mut map: HashMap<(usize, bool), usize> = HashMap::new();
    let mut set: Vec<((usize, bool), usize)> = vec![];
    // The file's tool layers stay tool layers; then each layer takes its own number if free.
    for &(i, img) in &keys {
        if !img && (T1..T1 + 2).contains(&i) { map.insert((i, img), i); continue; }
        let lines_here = keys.contains(&(i, false));
        if i < BURN_LAYERS && (!img || !lines_here) { if let Some(p) = free.iter().position(|x| *x == i) { free.remove(p); map.insert((i, img), i); set.push(((i, img), i)); } }
    }
    let mut shared = 0;
    for &k in &keys {
        if map.contains_key(&k) { continue; }
        if !free.is_empty() { let l = free.remove(0); map.insert(k, l); set.push((k, l)); continue; }
        // Out of layers: share one that already burns the same way, never a different one.
        let want_img = k.1;
        let l = set.iter().find(|(s, _)| s.1 == want_img).map(|s| s.1).ok_or("There are no free layers left for this file.\n\nHow to fix it: start a new design (File > New) and import it there, or move shapes in this design onto fewer layers.")?;
        map.insert(k, l);
        shared += 1;
    }
    if shared > 0 { notes.push("The file uses more layers than were free, so some of its layers share a BurnWorks layer (and its settings).\n\nHow to fix it: import it into a new design (File > New), or check the layer settings before burning.".into()); }
    let base = ed.next_group() - 1;
    let objs: Vec<Obj> = f.items.into_iter().map(|it| { let l = map[&(it.index, matches!(it.kind, Kind::Image { .. }))]; Obj { kind: it.kind, at: it.at, layer: l, group: it.group.map(|g| base + g), locked: false, opts: Default::default() } }).collect();
    let mut d = Doc { objs, layers: ed.doc.layers.clone(), notes: String::new(), notes_on_open: false, notes_before_start: false, hidden: vec![false; 32], pages: vec![], page: 0, pic_files: vec![], lib_links: vec![], subs: vec![] };
    files::sane(&d)?;
    if let Some(c) = center {
        let b = d.objs.iter().map(|o| o.bounds()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
        let m = [1.0, 0.0, 0.0, 1.0, c.0 - (b[0] + b[2]) / 2.0, c.1 - (b[1] + b[3]) / 2.0];
        for o in &mut d.objs { o.at = mul(&m, &o.at); }
    }
    ed.keep();
    let mut twice: Vec<(usize, String)> = vec![];
    for ((i, img), l) in set {
        let c = f.cuts.iter().find(|c| c.index == i && c.image == img).cloned().unwrap_or(Cut { index: i, ..Default::default() });
        notes.extend(apply(&mut ed.doc.layers[l], &c, img));
        if c.fill_and_line && !img && !twice.iter().any(|t| t.0 == l) { twice.push((l, label_of(&c))); }
    }
    let n = ed.doc.objs.len();
    ed.doc.objs.extend(d.objs);
    for (l, _) in &twice { outline_sub(ed, *l); }
    if both == Both::TwoLayers {
        let mut full = vec![];
        for (l, name) in &twice { if outline_copies(ed, *l).is_none() { full.push(name.clone()); } }
        if !full.is_empty() { notes.push(format!("No layer was free for the outlines of layer {}, so they burn from a Line sub-layer instead.\n\nHow to fix it: nothing to do; or free a layer and import again.", full.join(", "))); }
    }
    ed.sel = (n..ed.doc.objs.len()).collect();
    Ok((notes, twice))
}

/// Reads a project file and puts it into the design; returns notes on what was left out or changed.
pub fn import(ed: &mut Editor, data: &[u8], center: Option<Pt>) -> Result<Vec<String>, String> { add(ed, load(data)?, center) }
