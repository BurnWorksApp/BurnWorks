//! Text: any font installed on this PC, turned into outlines through the same SVG reader used for imports.

use crate::files;
use burnworks_core::checker::Pt;
use burnworks_job::shapeops;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// How a piece of text looks. Height is the font size in mm.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    pub text: String, pub font: String, pub height: f64, pub bold: bool, pub italic: bool, pub upper: bool, pub welded: bool, pub distort: bool,
    pub hspace: f64, pub vspace: f64,
    /// 0 left, 1 middle, 2 right.
    pub align_x: u8,
    /// 0 top, 1 middle, 2 bottom.
    pub align_y: u8,
}
impl Default for TextStyle {
    fn default() -> Self { TextStyle { text: "Text".into(), font: "Arial".into(), height: 10.0, bold: false, italic: false, upper: false, welded: true, distort: false, hspace: 0.0, vspace: 0.0, align_x: 1, align_y: 1 } }
}
impl TextStyle {
    pub fn valid(&self) -> bool {
        self.text.chars().count() <= 5000 && self.font.len() <= 200 && (0.1..=2000.0).contains(&self.height) && self.hspace.is_finite() && self.vspace.is_finite() && self.hspace.abs() <= 1000.0 && self.vspace.abs() <= 1000.0 && self.align_x <= 2 && self.align_y <= 2
    }
}

/// Variable Text: the current serial number and the current CSV row, shared by all text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vars { pub serial: i64, pub row: Vec<String> }
static VARS: std::sync::RwLock<Option<Vars>> = std::sync::RwLock::new(None);
pub fn set_vars(v: Vars) { *VARS.write().unwrap() = Some(v); }

/// Fills in {serial} (or {serial:0000} for leading zeros), {date}, {time} and {csv1}, {csv2}... from the CSV row.
pub fn expand(t: &str) -> String {
    if !t.contains('{') { return t.to_string(); }
    let v = VARS.read().unwrap().clone().unwrap_or_default();
    expand_with(t, &v)
}
/// The same, with the given values (no shared state).
pub fn expand_with(t: &str, v: &Vars) -> String {
    let (date, clock) = now_strings();
    let mut out = String::new();
    let mut rest = t;
    while let Some(a) = rest.find('{') {
        out.push_str(&rest[..a]);
        let Some(b) = rest[a..].find('}') else { break };
        let code = &rest[a + 1..a + b];
        let val = match code {
            "serial" => Some(v.serial.to_string()),
            "date" => Some(date.clone()),
            "time" => Some(clock.clone()),
            c if c.starts_with("serial:") && c[7..].chars().all(|x| x == '0') && c.len() <= 27 => Some(format!("{:0w$}", v.serial, w = c.len() - 7)),
            c if c.starts_with("csv") => c[3..].parse::<usize>().ok().filter(|n| *n >= 1).map(|n| v.row.get(n - 1).cloned().unwrap_or_default()),
            _ => None,
        };
        match val { Some(s) => out.push_str(&s), None => out.push_str(&rest[a..a + b + 1]) }
        rest = &rest[a + b + 1..];
    }
    out.push_str(rest);
    out
}

/// Today's date (YYYY-MM-DD) and the time (HH:MM) on this PC's clock.
pub fn now_strings() -> (String, String) {
    let n = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    (format!("{:04}-{:02}-{:02}", n.year(), u8::from(n.month()), n.day()), format!("{:02}:{:02}", n.hour(), n.minute()))
}

/// A simple CSV reader (commas, quotes with doubled quotes inside). Rows of cells.
pub fn read_csv(t: &str) -> Vec<Vec<String>> {
    let mut rows = vec![];
    let (mut row, mut cell, mut q) = (vec![], String::new(), false);
    let mut it = t.chars().peekable();
    while let Some(c) = it.next() {
        match (c, q) {
            ('"', true) if it.peek() == Some(&'"') => { cell.push('"'); it.next(); }
            ('"', _) => q = !q,
            (',', false) => row.push(std::mem::take(&mut cell)),
            ('\n', false) => { row.push(std::mem::take(&mut cell)); if row.iter().any(|c: &String| !c.trim().is_empty()) { rows.push(std::mem::take(&mut row)); } else { row.clear(); } }
            ('\r', false) => {}
            (c, _) => cell.push(c),
        }
        if rows.len() > 100_000 { break; }
    }
    row.push(cell);
    if row.iter().any(|c| !c.trim().is_empty()) { rows.push(row); }
    rows
}

type Lines = Arc<Vec<(Vec<Pt>, bool)>>;
static CACHE: OnceLock<Mutex<HashMap<String, Lines>>> = OnceLock::new();

/// The outlines of the text, around (0, 0) as set by the alignment. Kept so they are only worked out once.
pub fn outline(s: &TextStyle) -> Lines {
    let filled;
    let s = if s.text.contains('{') { filled = TextStyle { text: expand(&s.text), ..s.clone() }; &filled } else { s };
    let key = format!("{s:?}");
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(v) = cache.lock().unwrap().get(&key) { return v.clone(); }
    let v: Lines = Arc::new(if s.valid() { build(s) } else { vec![] });
    let mut c = cache.lock().unwrap();
    if c.len() > 400 { c.clear(); }
    c.insert(key, v.clone());
    v
}

fn esc(t: &str) -> String { t.chars().filter(|c| !c.is_control() || *c == '\t').map(|c| match c { '&' => "&amp;".into(), '<' => "&lt;".into(), '>' => "&gt;".into(), '"' => "&quot;".into(), '\'' => "&apos;".into(), c => c.to_string() }).collect() }

fn build(s: &TextStyle) -> Vec<(Vec<Pt>, bool)> {
    let text = if s.upper { s.text.to_uppercase() } else { s.text.clone() };
    if text.trim().is_empty() { return vec![]; }
    let h = s.height;
    let mut lines = if s.font == crate::single_line::NAME { crate::single_line::layout(&text, h, s.hspace, s.vspace, s.italic, s.align_x) } else { svg_lines(s, &text) };
    if s.welded {
        let closed: Vec<Vec<Pt>> = lines.iter().filter(|l| l.1).map(|l| l.0.clone()).collect();
        let open: Vec<(Vec<Pt>, bool)> = lines.iter().filter(|l| !l.1).cloned().collect();
        if !closed.is_empty() { lines = shapeops::weld_letters(&closed).into_iter().map(|r| (r, true)).chain(open).collect(); }
    }
    let b = lines.iter().flat_map(|l| l.0.iter()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
    if b[0] > b[2] { return vec![]; }
    let x = [b[0], (b[0] + b[2]) / 2.0, b[2]][s.align_x as usize];
    let y = [b[3], (b[1] + b[3]) / 2.0, b[1]][s.align_y as usize];
    for l in lines.iter_mut() { for p in l.0.iter_mut() { p.0 -= x; p.1 -= y; } }
    lines
}

/// Text in an installed font, as letter outlines (through the SVG reader).
fn svg_lines(s: &TextStyle, text: &str) -> Vec<(Vec<Pt>, bool)> {
    let h = s.height;
    let anchor = ["start", "middle", "end"][s.align_x as usize];
    let spans: String = text.split('\n').enumerate().map(|(i, l)| {
        let dy = if i == 0 { 0.0 } else { h * 1.2 + s.vspace };
        format!(r#"<tspan x="5000" dy="{dy}">{}</tspan>"#, if l.is_empty() { "\u{a0}".to_string() } else { esc(l) })
    }).collect();
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10000mm" height="10000mm" viewBox="0 0 10000 10000"><text x="5000" y="5000" font-family="'{}', sans-serif" font-size="{h}" font-weight="{}" font-style="{}" letter-spacing="{}" text-anchor="{anchor}" xml:space="preserve">{spans}</text></svg>"#,
        esc(&s.font), if s.bold { "bold" } else { "normal" }, if s.italic { "italic" } else { "normal" }, s.hspace);
    // The plain reader: the SVG import size setting (72 or 96 DPI) is for files from other programs, never for text.
    let Ok(found) = files::load_svg_raw(svg.as_bytes()) else { return vec![] };
    found.into_iter().flat_map(|f| crate::doc::Obj { kind: f.kind, at: f.at, layer: 0, group: None, locked: false, opts: Default::default() }.outlines()).map(|p| (p.pts, p.closed)).collect()
}

/// The font families on this PC, sorted.
pub fn fonts() -> Arc<Vec<String>> {
    static F: OnceLock<Arc<Vec<String>>> = OnceLock::new();
    F.get_or_init(|| {
        let db = files::fonts_db();
        let mut v: Vec<String> = db.faces().filter_map(|f| f.families.first().map(|x| x.0.clone())).collect();
        v.sort_by_key(|a| a.to_lowercase());
        v.dedup();
        // BurnWorks's own single-stroke engraving font comes first.
        v.insert(0, crate::single_line::NAME.to_string());
        Arc::new(v)
    }).clone()
}
