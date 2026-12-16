//! What a burned material test says: what each square did, which square is best, and what to try on the same material
//! in another thickness. Also the built-in table of settings that laser makers publish for 10 W diode lasers
//! (assets/materials-10w.tsv). The numbers only; the window is analyzer_ui.rs.

use super::mattest::{Axis, Cut, MatTest, Param};
use super::*;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// What the settings are for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Use { #[default] Cut, Engrave, Line, Photo }
impl Use {
    pub const ALL: [Use; 4] = [Use::Cut, Use::Engrave, Use::Line, Use::Photo];
    pub fn name(self) -> &'static str { match self { Use::Cut => "Cut", Use::Engrave => "Engrave", Use::Line => "Line / writing", Use::Photo => "Photo" } }
    /// Short name, as used for Material Library entries.
    pub fn title(self) -> &'static str { match self { Use::Line => "Line", u => u.name() } }
}

/// Did the square come out?
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Out { #[default] Unknown, No, Partly, Full }
impl Out {
    pub const PICK: [Out; 3] = [Out::Full, Out::Partly, Out::No];
    pub fn name(self) -> &'static str { match self { Out::Unknown => "not checked", Out::No => "Not through", Out::Partly => "Partly", Out::Full => "Cut out" } }
}

/// What the square (engraving) or its edge (cutting) looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Look { #[default] Unknown, Nothing, Light, Good, Dark, Burnt }
impl Look {
    pub fn choices(u: Use) -> &'static [Look] { if u == Use::Cut { &[Look::Good, Look::Dark, Look::Burnt] } else { &[Look::Nothing, Look::Light, Look::Good, Look::Dark, Look::Burnt] } }
    pub fn name(self, u: Use) -> &'static str {
        match (self, u == Use::Cut) {
            (Look::Unknown, _) => "not checked",
            (Look::Nothing, _) => "No mark", (Look::Light, _) => "Too light",
            (Look::Good, true) => "Clean edge", (Look::Dark, true) => "Browned edge", (Look::Burnt, true) => "Charred edge",
            (Look::Good, false) => "Just right", (Look::Dark, false) => "Too dark", (Look::Burnt, false) => "Burnt",
        }
    }
}

/// One square of a burned test. Depth and kerf in mm; 0 = not measured.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Cell { pub out: Out, pub look: Look, pub depth: f64, pub kerf: f64, pub note: String }

/// A burned test and what you saw on it. `cells` goes row by row from the top, like the test itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Tested {
    pub id: u64, pub date: String, pub laser: String, /// Burned on the practice laser: there is nothing real to judge, so it never counts.
    pub practice: bool,
    pub material: String, pub thickness: f64, pub what: Use, pub t: MatTest, pub cells: Vec<Cell>, /// The square you chose yourself.
    pub pick: Option<usize>, pub note: String,
}

/// Works out the type of a test from how its squares were burned, and says why.
pub fn kind_of(t: &MatTest) -> (Use, &'static str) {
    if t.mat.fill || t.rows.param == Param::Interval || t.cols.param == Param::Interval { return (Use::Engrave, "the squares were filled"); }
    let slowest = if t.rows.param == Param::Speed { t.rows.min.min(t.rows.max) } else if t.cols.param == Param::Speed { t.cols.min.min(t.cols.max) } else { t.mat.speed };
    if slowest <= 1500.0 { (Use::Cut, "only the outlines were burned, at cutting speeds") } else { (Use::Line, "only the outlines were burned, too fast to cut") }
}

/// Minutes per mm of line (or per square mm when filled): lower is faster.
fn time_of(c: &Cut) -> f64 { c.passes.max(1) as f64 / c.speed.max(1.0) / if c.fill { c.interval.max(0.01) } else { 1.0 } }
/// Laser work put into each mm of line, in full-power minutes. Cutting depth follows it.
fn energy(power: f64, speed: f64, passes: u32) -> f64 { power / 100.0 * passes.max(1) as f64 / speed.max(1.0) }

impl Tested {
    pub fn new(id: u64, t: MatTest) -> Tested {
        let n = t.rows.count * t.cols.count;
        Tested { id, what: kind_of(&t).0, cells: vec![Cell::default(); n], t, ..Default::default() }
    }
    /// Puts right a test read from a file. False: it cannot be used.
    pub fn repair(&mut self) -> bool {
        if self.t.problem().is_some() || !self.thickness.is_finite() { return false; }
        self.cells.resize(self.t.rows.count * self.t.cols.count, Cell::default());
        if self.pick.is_some_and(|p| p >= self.cells.len()) { self.pick = None; }
        for c in &mut self.cells { for v in [&mut c.depth, &mut c.kerf] { if !(v.is_finite() && *v >= 0.0) { *v = 0.0; } } }
        true
    }
    /// The settings square `i` was burned with.
    pub fn cut(&self, i: usize) -> Cut { let n = self.t.cols.count.max(1); self.t.cell(i / n, i % n) }
    pub fn name(&self) -> String { format!("{}  {} {}, {}{}", self.date, if self.material.is_empty() { "Unnamed material" } else { &self.material }, super::units::len_text(self.thickness), self.what.name(), if self.practice { " (practice laser)" } else { "" }) }
    /// How many squares have been judged.
    pub fn judged(&self) -> usize { self.cells.iter().filter(|c| if self.what == Use::Cut { c.out != Out::Unknown } else { c.look != Look::Unknown }).count() }
    /// A square that did worse although it got more laser work: the good one may have been luck.
    fn lucky(&self, i: usize) -> bool {
        let a = self.cut(i);
        (0..self.cells.len()).any(|k| { let b = self.cut(k); matches!(self.cells[k].out, Out::No | Out::Partly) && b.power >= a.power && b.speed <= a.speed && b.passes >= a.passes })
    }
    /// The best square: the one you chose, or the cleanest one that cut out, or the fastest one that looks right.
    pub fn best(&self) -> Option<usize> {
        if let Some(p) = self.pick { return Some(p); }
        let look = |c: &Cell| match c.look { Look::Good => 0u8, Look::Unknown => 1, Look::Dark => 2, _ => 3 };
        let score = |i: usize| { let c = self.cut(i); (if self.what == Use::Cut { self.lucky(i) } else { false }, if self.what == Use::Cut { look(&self.cells[i]) } else { 0 }, time_of(&c), c.power) };
        (0..self.cells.len()).filter(|&i| if self.what == Use::Cut { self.cells[i].out == Out::Full } else { self.cells[i].look == Look::Good })
            .min_by(|&a, &b| score(a).partial_cmp(&score(b)).unwrap_or(std::cmp::Ordering::Equal))
    }
    /// The middle of the kerf widths you measured.
    pub fn kerf(&self) -> Option<f64> {
        let mut k: Vec<f64> = self.cells.iter().map(|c| c.kerf).filter(|k| *k > 0.0).collect();
        k.sort_by(f64::total_cmp);
        (!k.is_empty()).then(|| k[k.len() / 2])
    }
    /// What the test says, in plain words.
    pub fn advice(&self) -> String {
        if self.judged() == 0 { return "Click a square (or drag over several) and say what it did. A click on a row or column label picks them all.".into(); }
        if let Some(b) = self.best() {
            let c = self.cut(b);
            let mut s = format!("{}: {}.", if self.pick.is_some() { "Your choice" } else { "Best square" }, describe(&c));
            if self.pick.is_none() {
                s.push_str(match self.what { Use::Cut => " It is the fastest of the cleanest squares that cut out.", _ => " It is the fastest square that looks just right." });
                if self.what == Use::Cut && self.lucky(b) { s.push_str(" Be careful: a square that got more laser work did not come out, so test this one again."); }
            }
            return s;
        }
        if self.what == Use::Cut {
            let deep = (0..self.cells.len()).filter(|&i| self.cells[i].depth > 0.0 && self.cells[i].depth < self.thickness).max_by(|&a, &b| self.cells[a].depth.total_cmp(&self.cells[b].depth));
            if let Some(i) = deep {
                let c = self.cut(i);
                // A tenth extra, because later passes work deeper in the cut.
                let n = (self.thickness * 1.1 / self.cells[i].depth * c.passes.max(1) as f64).ceil().clamp(1.0, 50.0);
                return format!("No square cut out. The deepest went {} of {}, with {}. Try about {n:.0} passes with those settings.", super::units::len_text(self.cells[i].depth), super::units::len_text(self.thickness), describe(&c));
            }
            return "No square cut out yet. Measure how deep the deepest one went and BurnWorks works out how many passes to try, or test slower speeds.".into();
        }
        if self.cells.iter().all(|c| matches!(c.look, Look::Unknown | Look::Nothing | Look::Light)) { return "Every square judged so far is too light. Test slower speeds or more power.".into(); }
        if self.cells.iter().all(|c| matches!(c.look, Look::Unknown | Look::Dark | Look::Burnt)) { return "Every square judged so far is too dark. Test faster speeds or less power.".into(); }
        "No square is marked Just right. Choose your favourite with This is the best one.".into()
    }
    /// The results as a table for a spreadsheet (tabs between the columns). Always in mm and mm/min.
    pub fn table(&self) -> String {
        let mut s = String::from("Material\tThickness mm\tTest\tRow\tColumn\tPower %\tSpeed mm/min\tPasses\tInterval mm\tCut out\tLooks\tDepth mm\tKerf mm\tNote\tBest\n");
        let (best, n) = (self.best(), self.t.cols.count.max(1));
        let clean = |t: &str| t.replace(['\t', '\n', '\r'], " ");
        for (i, c) in self.cells.iter().enumerate() {
            let k = self.cut(i);
            let num = |v: f64| if v > 0.0 { format!("{v:.2}") } else { String::new() };
            s.push_str(&format!("{}\t{:.2}\t{}\t{}\t{}\t{:.0}\t{:.0}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", clean(&self.material), self.thickness, self.what.name(), i / n + 1, i % n + 1, k.power, k.speed, k.passes, if k.fill { format!("{:.3}", k.interval) } else { String::new() },
                if c.out == Out::Unknown { "" } else { c.out.name() }, if c.look == Look::Unknown { "" } else { c.look.name(self.what) }, num(c.depth), num(c.kerf), clean(&c.note), if best == Some(i) { "yes" } else { "" }));
        }
        s
    }
}

/// Settings in words: "80% power, 300 mm/min, 2 passes".
pub fn describe(c: &Cut) -> String {
    format!("{:.0}% power, {}, {}{}", c.power, super::units::speed_text(c.speed), if c.passes == 1 { "1 pass".to_string() } else { format!("{} passes", c.passes) }, if c.fill { format!(", lines {} apart", super::units::len_text(c.interval)) } else { String::new() })
}

/// Where a setting comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Src { Test(u64), Library, Maker(char), Worked }
impl Src {
    pub fn mine(self) -> bool { matches!(self, Src::Test(_) | Src::Library) }
    pub fn name(self) -> &'static str {
        match self {
            Src::Test(_) => "Your test", Src::Library => "Your library", Src::Worked => "Worked out",
            Src::Maker('A') => "Creality Falcon A1C", Src::Maker('B') => "Creality CR-Laser Falcon", Src::Maker('C') => "Atomstack 10 W module", Src::Maker('E') => "ELEGOO Phecda 10 W",
            Src::Maker('O') => "Ortur LU2-10A", Src::Maker('T') => "TwoTrees TTS-10 Pro", Src::Maker('X') => "xTool 10 W", Src::Maker('G') => "Hobby site", Src::Maker(_) => "Other",
        }
    }
    pub fn about(self) -> &'static str {
        match self {
            Src::Test(_) => "The best square of a test you burned and judged", Src::Library => "Saved in your Material Library", Src::Worked => "Worked out from other thicknesses",
            Src::Maker('A') => "Creality's own table for the Falcon A1C 10 W", Src::Maker('B') => "Creality's own sheet for the CR-Laser Falcon 10 W", Src::Maker('C') => "Atomstack's own sheet for its 10 W module",
            Src::Maker('E') => "ELEGOO's own table for the Phecda 10 W, from its manual", Src::Maker('O') => "Ortur's own table for the LU2-10A, 10 W", Src::Maker('T') => "TwoTrees's article about the TTS-10 Pro, 10 W. It gives ranges; this is the middle.",
            Src::Maker('X') => "xTool's table for the D1 Pro and M1 with 10 W, as a dealer shows it", Src::Maker('G') => "laserengravingguide.com, a hobby site, not a laser maker. Used only for materials no maker lists. It gives ranges; this is the middle.", Src::Maker(_) => "",
        }
    }
}

/// One line of settings: from the built-in table, your tests or your library. Thickness 0 = any.
#[derive(Clone, Debug, PartialEq)]
pub struct Row { pub material: String, pub thickness: f64, pub what: Use, pub power: f64, pub speed: f64, pub passes: u32, /// 0 = not given.
    pub interval: f64, pub src: Src, pub note: String }
impl Row {
    pub fn cut(&self, air: bool) -> Cut { Cut { fill: matches!(self.what, Use::Engrave | Use::Photo), speed: self.speed, power: self.power, min_power: if self.what == Use::Photo { 0.0 } else { self.power }, passes: self.passes, interval: if self.interval > 0.0 { self.interval } else { 0.1 }, air } }
    /// A layer with these settings.
    pub fn layer(&self) -> Layer {
        // Air clears the smoke out of a cut; on an engraving it can spread it.
        let mut l = self.cut(self.what == Use::Cut).layer(String::new());
        if self.what == Use::Photo { l.mode = Mode::Image; }
        l
    }
    fn energy(&self) -> f64 { energy(self.power, self.speed, self.passes) }
}

/// The built-in table.
pub fn makers_table() -> &'static [Row] {
    static T: OnceLock<Vec<Row>> = OnceLock::new();
    T.get_or_init(|| include_str!("../assets/materials-10w.tsv").lines().skip(1).filter_map(read_row).collect())
}
fn read_row(l: &str) -> Option<Row> {
    let c: Vec<&str> = l.split('\t').collect();
    if c.len() < 8 { return None; }
    Some(Row { material: c[0].into(), thickness: c[1].parse().ok()?, what: match c[2] { "cut" => Use::Cut, "engrave" => Use::Engrave, "line" => Use::Line, "photo" => Use::Photo, _ => return None },
        power: c[3].parse().ok()?, speed: c[4].parse().ok()?, passes: c[5].parse().ok()?, interval: if c[6].is_empty() { 0.0 } else { c[6].parse().ok()? }, src: Src::Maker(c[7].chars().next()?), note: c.get(8).unwrap_or(&"").to_string() })
}

fn same(a: &str, b: &str) -> bool { a.trim().eq_ignore_ascii_case(b.trim()) }
/// Every word you typed is in the name.
pub fn matches_words(name: &str, find: &str) -> bool { let n = name.to_lowercase(); find.to_lowercase().split_whitespace().all(|w| n.contains(w)) }

/// Settings for a material, thickness and use: an exact one if there is one, otherwise worked out from the
/// thicknesses that are known. With words saying how.
pub fn suggest(rows: &[Row], material: &str, thick: f64, what: Use) -> Option<(Row, String)> {
    let of: Vec<&Row> = rows.iter().filter(|r| r.what == what && same(&r.material, material)).collect();
    let mine: Vec<&Row> = of.iter().copied().filter(|r| r.src.mine()).collect();
    let whose = |own: bool| if own { "your own results" } else { "the makers' tables" };
    // Your own results come first, even for another thickness.
    for (own, set) in [(true, mine), (false, of.iter().copied().filter(|r| !r.src.mine()).collect::<Vec<_>>())] {
        if set.is_empty() { continue; }
        if what != Use::Cut {
            // Thickness hardly matters on the surface.
            let near = set.iter().map(|r| if r.thickness > 0.0 { (r.thickness - thick).abs() } else { 0.0 }).fold(f64::MAX, f64::min);
            let same: Vec<&Row> = set.into_iter().filter(|r| (if r.thickness > 0.0 { (r.thickness - thick).abs() } else { 0.0 }) <= near + 0.05).collect();
            let r = middle(&same, own)?;
            return Some((r.clone(), from(&r, same.len(), own)));
        }
        let known: Vec<&Row> = set.into_iter().filter(|r| r.thickness > 0.0).collect();
        let exact: Vec<&Row> = known.iter().copied().filter(|r| (r.thickness - thick).abs() < 0.05).collect();
        if let Some(r) = middle(&exact, own) { return Some((r.clone(), from(&r, exact.len(), own))); }
        if thick <= 0.0 { continue; }
        // One point per thickness, thinnest first.
        let mut pts: Vec<Row> = vec![];
        let mut ts: Vec<f64> = known.iter().map(|r| r.thickness).collect();
        ts.sort_by(f64::total_cmp); ts.dedup_by(|a, b| (*a - *b).abs() < 0.05);
        for t in ts { let v: Vec<&Row> = known.iter().copied().filter(|r| (r.thickness - t).abs() < 0.05).collect(); if let Some(r) = middle(&v, own) { pts.push(r); } }
        let Some(near) = pts.iter().min_by(|a, b| (a.thickness - thick).abs().total_cmp(&(b.thickness - thick).abs())).cloned() else { continue };
        // Too far away to say anything useful.
        if thick > near.thickness * 2.5 || thick * 4.0 < near.thickness { continue; }
        let up = pts.iter().find(|r| r.thickness > thick);
        let lo = pts.iter().rev().find(|r| r.thickness < thick);
        let e = match (lo, up) {
            (Some(a), Some(b)) => a.energy() + (b.energy() - a.energy()) * (thick - a.thickness) / (b.thickness - a.thickness),
            _ => near.energy() * thick / near.thickness,
        };
        let power = near.power;
        // Slower than about 200 mm/min chars badly and can set light to the material: rather more passes.
        let floor = near.speed.min(200.0);
        let mut passes = 1u32;
        let speed = |n: u32| power / 100.0 * n as f64 / e.max(1e-9);
        while speed(passes) < floor && passes < 20 { passes += 1; }
        let top = pts.iter().map(|r| r.speed).fold(0.0, f64::max).max(near.speed) * 2.0;
        let v = (speed(passes).min(top) / 10.0).floor() * 10.0;
        if v < 20.0 { continue; }
        let how = match (lo, up) {
            (Some(a), Some(b)) => format!("Worked out between {} and {} in {}.", super::units::len_text(a.thickness), super::units::len_text(b.thickness), whose(own)),
            _ => format!("Worked out from {} in {}: thicker needs more laser work, thinner less.", super::units::len_text(near.thickness), whose(own)),
        };
        return Some((Row { material: near.material.clone(), thickness: thick, what, power, speed: v, passes, interval: 0.0, src: Src::Worked, note: String::new() }, format!("{how} Try it on scrap first.")));
    }
    // Marks on the surface are much alike across woods, acrylics and metals: the middle one of the family, named.
    // Never for cutting, which depends too much on the exact material.
    let fam = family(material).filter(|_| matches!(what, Use::Line | Use::Engrave))?;
    let like: Vec<&Row> = rows.iter().filter(|r| r.what == what && family(&r.material) == Some(fam)).collect();
    let own = like.iter().any(|r| r.src.mine());
    let like: Vec<&Row> = like.into_iter().filter(|r| r.src.mine() == own).collect();
    let r = middle(&like, own)?;
    let how = format!("Nothing is listed for {} itself. This is for {}{}. Try it on scrap first.", material.trim(), r.material, if own { ", from your own results" } else { "" });
    Some((Row { material: material.trim().into(), thickness: thick, ..r }, how))
}
/// Materials that mark in much the same way.
fn family(m: &str) -> Option<u8> {
    const WOOD: [&str; 24] = ["wood", "ply", "pine", "oak", "walnut", "birch", "balsa", "cherry", "maple", "beech", "mahogany", "cedar", "poplar", "paulownia", "bamboo", "mdf", "alder", "spruce", "teak", "acacia", "hickory", "elm", "fir", "ash"];
    let m = m.to_lowercase();
    // Short names must be whole words: "ash" is not in "washer", nor "elm" in "helmet".
    let has = |w: &str| if w.len() <= 3 && w != "ply" && w != "mdf" { m.split(|c: char| !c.is_alphanumeric()).any(|x| x == w) } else { m.contains(w) };
    if WOOD.iter().any(|w| has(w)) { Some(0) } else if m.contains("acrylic") || m.contains("plexi") || m.contains("perspex") { Some(1) } else if m.contains("stainless") { Some(2) } else { None }
}
/// Of several settings for the same thing: your newest, or the makers' middle one.
fn middle(v: &[&Row], own: bool) -> Option<Row> {
    if v.is_empty() { return None; }
    if own { return v.iter().max_by_key(|r| if let Src::Test(id) = r.src { id + 1 } else { u64::MAX }).map(|r| (*r).clone()); }
    let mut s: Vec<&Row> = v.to_vec();
    s.sort_by(|a, b| a.energy().total_cmp(&b.energy()));
    Some(s[s.len() / 2].clone())
}
fn from(r: &Row, n: usize, own: bool) -> String {
    if own { return match r.src { Src::Library => "Your own saved setting.".into(), _ => "The best square of your own test.".into() }; }
    if n > 1 { format!("{} {n} published settings ({}). Try it on scrap first.", if n == 2 { "The stronger of" } else { "The middle one of" }, r.src.name()) } else { format!("From {}. Try it on scrap first.", r.src.name()) }
}

/// A test grid around a setting, to find the exact one for your laser and your material.
pub fn test_around(r: &Row) -> MatTest {
    let mut t = super::mattest::preset(if r.what == Use::Engrave || r.what == Use::Photo { "Diode - Engrave test" } else { "Diode - Cut test" }).unwrap_or_default();
    let round = |v: f64| (v / 10.0).round().max(1.0) * 10.0;
    t.rows = Axis { count: 6, param: Param::Speed, min: round(r.speed * 0.5), max: round(r.speed * 1.5).min(60000.0), size: 8.0 };
    let hi = (r.power * 1.25).clamp(10.0, 100.0).round();
    t.cols = Axis { count: 6, param: Param::Power, min: (hi * 0.5).round().max(1.0), max: hi, size: 8.0 };
    t.mat = Cut { air: r.what == Use::Cut, ..r.cut(true) };
    t.mat.min_power = t.mat.power;
    // The border cuts the piece out: with the setting itself, which is meant to go through.
    if r.what == Use::Cut { t.border = t.mat.clone(); } else { t.border_on = false; }
    t.title = if r.thickness > 0.0 { format!("{} {} mm", r.material, (r.thickness * 100.0).round() / 100.0) } else { r.material.clone() };
    t
}
