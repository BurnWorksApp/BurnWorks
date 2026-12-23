//! Opening and saving. Everything read from disk is checked; nothing is trusted.

use crate::doc::*;
use burnworks_core::checker::Pt;
use burnworks_core::power::Power;
use burnworks_job::geom;
use burnworks_job::model::{Adjust, Dither, Gaps, Grouping, Layer, Mode, PicSettings};
use serde::{Deserialize, Serialize};
use std::path::Path as FsPath;
use std::sync::Arc;

const MAX_FILE: u64 = 64 * 1024 * 1024;
const MAX_OBJS: usize = 200_000;
const MAX_PTS: usize = 5_000_000;

pub fn read(p: &FsPath) -> Result<Vec<u8>, String> {
    let n = std::fs::metadata(p).map_err(|e| format!("Could not open the file: {e}"))?.len();
    if n > MAX_FILE { return Err("That file is too large (over 64 MB).\n\nHow to fix it: make the file smaller in the program that made it (fewer points, or a smaller picture).".into()); }
    std::fs::read(p).map_err(|e| format!("Could not open the file: {e}"))
}

/// Writes to a temporary file first, so a failed save can never damage the old one. Keeps one backup.
pub fn write(p: &FsPath, data: &[u8]) -> Result<(), String> {
    let e = |e: std::io::Error| format!("Could not save: {e}");
    let mut name = p.file_name().ok_or("Please type a file name.")?.to_os_string();
    name.push(".saving");
    let tmp = p.with_file_name(&name);
    { use std::io::Write; let mut f = std::fs::File::create(&tmp).map_err(e)?; f.write_all(data).map_err(e)?; f.sync_all().map_err(e)?; }
    if p.exists() { let mut b = p.file_name().unwrap().to_os_string(); b.push(".bak"); let _ = std::fs::copy(p, p.with_file_name(b)); }
    std::fs::rename(&tmp, p).map_err(e)
}

// ---------- project ----------

#[derive(Serialize, Deserialize)]
struct FileDoc { format: String, version: u32, layers: Vec<FileLayer>, objects: Vec<FileObj>, #[serde(default)] notes: String, #[serde(default)] notes_on_open: bool, #[serde(default)] notes_before_start: bool, #[serde(default)] hidden: Vec<bool>, #[serde(default)] pages: Vec<FilePage>, #[serde(default)] page: usize, #[serde(default)] picture_files: Vec<(u64, String)>, #[serde(default)] library_links: Vec<(usize, String)>, #[serde(default)] sub_layers: Vec<(usize, FileLayer)>, #[serde(default)] saved_by: String }
/// Read first, so a project from a newer BurnWorks is named as such even if the rest has changed shape.
#[derive(Deserialize)]
struct FileHead { #[serde(default)] format: String, #[serde(default)] version: u32, #[serde(default)] saved_by: String }
#[derive(Serialize, Deserialize)]
struct FileLayer { name: String, mode: String, output: bool, speed: f64, power: f64, min_power: f64, constant_power: bool, air: bool, passes: u32, z_offset: f64, z_step: f64, interval: f64, angle: f64, angle_step: f64, bidirectional: bool, cross_hatch: bool, overscan: f64, #[serde(default)] auto_overscan: bool, kerf: f64, gaps: FileGaps, #[serde(default)] scan_offset: f64, #[serde(default)] dot_width: f64, #[serde(default)] scan_angle: f64, #[serde(default)] flood_fill: bool, #[serde(default)] ramp: f64, #[serde(default)] ramp_min: f64, #[serde(default)] overcut: f64, #[serde(default)] lead_in: f64, #[serde(default)] lead_out: f64, #[serde(default)] lead_angle: f64, #[serde(default)] lead_arc: bool, #[serde(default)] tabs_skip_inner: bool, #[serde(default)] tab_power: f64, grouping: String, priority: i32, #[serde(default)] picture: Option<FilePic> }
#[derive(Serialize, Deserialize)]
struct FilePic { mode: String, negative: bool, threshold: u8, cells_per_inch: f64, halftone_angle: f64, pass_through: bool, #[serde(default)] clean_passes: u32, #[serde(default = "thirty")] clean_power: f64 }
fn thirty() -> f64 { 30.0 }
#[derive(Serialize, Deserialize)]
struct FileAdjust { brightness: f64, contrast: f64, gamma: f64, sharpen_radius: f64, sharpen_amount: f64 }
#[derive(Serialize, Deserialize)]
enum FileGaps { None, Dashes { burn: f64, skip: f64 }, Tabs { count: usize, size: f64 }, TabsEvery { spacing: f64, size: f64 } }
#[derive(Serialize, Deserialize)]
enum FileKind { Rect { w: f64, h: f64, r: f64 }, Ellipse { rx: f64, ry: f64 }, Polygon { n: u32, r: f64 }, Star { n: u32, r: f64, inner: f64 }, Path { pts: Vec<Pt>, closed: bool }, Multi { paths: Vec<(Vec<Pt>, bool)> }, Picture { w: usize, h: usize, png: String, #[serde(default)] adjust: Option<FileAdjust>, #[serde(default, skip_serializing_if = "Option::is_none")] color_png: Option<String> }, Text { text: String, font: String, height: f64, bold: bool, italic: bool, upper: bool, welded: bool, #[serde(default)] distort: bool, hspace: f64, vspace: f64, align_x: u8, align_y: u8, #[serde(default)] bend: f64 }, Sketch { sketch: crate::sketch::Sketch } }
#[derive(Serialize, Deserialize)]
struct FileObj { kind: FileKind, at: [f64; 6], layer: usize, group: Option<u32>, locked: bool, #[serde(default)] priority: i32, #[serde(default = "full")] power_scale: f64, #[serde(default, skip_serializing_if = "is_zero")] see_through: f64, #[serde(default, skip_serializing_if = "String::is_empty")] name: String, #[serde(default, skip_serializing_if = "is_false")] hide: bool, #[serde(default, skip_serializing_if = "Vec::is_empty")] measures: Vec<[f64; 4]>, #[serde(default, skip_serializing_if = "is_false")] hole: bool, #[serde(default, skip_serializing_if = "Vec::is_empty")] parts: Vec<FileObj> }
fn full() -> f64 { 100.0 }
fn is_zero(v: &f64) -> bool { *v == 0.0 }
fn is_false(v: &bool) -> bool { !*v }
#[derive(Serialize, Deserialize)]
struct FilePage { name: String, objects: Vec<FileObj> }

const MODES: [(&str, Mode); 4] = [("line", Mode::Line), ("fill", Mode::Fill), ("outline-fill", Mode::OffsetFill), ("picture", Mode::Image)];
const GROUPS: [(&str, Grouping); 3] = [("all", Grouping::AllAtOnce), ("groups", Grouping::Groups), ("each", Grouping::Individually)];

pub fn save_project(d: &Doc) -> Result<Vec<u8>, String> {
    let layers = d.layers.iter().map(file_layer).collect();
    let objects = d.objs.iter().map(file_obj).collect::<Result<Vec<_>, String>>()?;
    let pages = d.pages.iter().enumerate().map(|(i, p)| Ok(FilePage { name: p.name.clone(), objects: if i == d.page { vec![] } else { p.objs.iter().map(file_obj).collect::<Result<Vec<_>, String>>()? } })).collect::<Result<Vec<_>, String>>()?;
    serde_json::to_vec(&FileDoc { format: "BurnWorks project".into(), version: 1, layers, objects, notes: d.notes.clone(), notes_on_open: d.notes_on_open, notes_before_start: d.notes_before_start, hidden: d.hidden.clone(), pages, page: d.page, picture_files: d.pic_files.clone(), library_links: d.lib_links.clone(), sub_layers: d.subs.iter().map(|(p, l)| (*p, file_layer(l))).collect(), saved_by: format!("BurnWorks {}", env!("CARGO_PKG_VERSION")) }).map_err(|e| e.to_string())
}

fn file_layer(l: &Layer) -> FileLayer { FileLayer {
        name: l.name.clone(), mode: MODES.iter().find(|m| m.1 == l.mode).unwrap().0.into(), output: l.output, speed: l.speed, power: l.power.percent(), min_power: l.min_power.percent(), constant_power: l.constant_power, air: l.air, passes: l.passes, z_offset: l.z_offset, z_step: l.z_step, interval: l.interval, angle: l.angle, angle_step: l.angle_step, bidirectional: l.bidirectional, cross_hatch: l.cross_hatch, overscan: l.overscan, auto_overscan: l.auto_overscan, kerf: l.kerf,
        gaps: match l.gaps { Gaps::None => FileGaps::None, Gaps::Perforate { cut, skip } => FileGaps::Dashes { burn: cut, skip }, Gaps::Tabs { count, size } => FileGaps::Tabs { count, size }, Gaps::TabsEvery { spacing, size } => FileGaps::TabsEvery { spacing, size } },
        overcut: l.overcut, lead_in: l.lead_in, lead_out: l.lead_out, lead_angle: l.lead_angle, lead_arc: l.lead_arc, tabs_skip_inner: l.tabs_skip_inner, tab_power: l.tab_power, scan_offset: l.scan_offset, dot_width: l.dot_width, scan_angle: l.scan_angle, flood_fill: l.flood_fill, ramp: l.ramp, ramp_min: l.ramp_min,
        grouping: GROUPS.iter().find(|g| g.1 == l.grouping).unwrap().0.into(), priority: l.priority,
        picture: Some(FilePic { mode: l.pic.dither.key().into(), negative: l.pic.negative, threshold: l.pic.threshold, cells_per_inch: l.pic.cells_per_inch, halftone_angle: l.pic.halftone_angle, pass_through: l.pic.pass_through, clean_passes: l.pic.clean_passes, clean_power: l.pic.clean_power }),
} }

/// A layer read from a file, refused if any setting is unsafe or damaged.
fn read_layer(i: usize, l: FileLayer) -> Result<Layer, String> {
        let bad = |w: &str| format!("Layer {} in this project has an unsafe or damaged setting ({w}), so it was not opened.", i + 1);
        let power = Power::new(l.power).ok_or_else(|| bad("power must be 0 to 100%"))?;
        let min_power = Power::new(l.min_power).filter(|p| p.percent() <= power.percent()).ok_or_else(|| bad("lowest power"))?;
        let ok = |v: f64, lo: f64, hi: f64| v.is_finite() && v >= lo && v <= hi;
        if !ok(l.speed, 0.001, 1e6) { return Err(bad("speed")); }
        if l.passes == 0 || l.passes > 1000 { return Err(bad("passes")); }
        if !ok(l.interval, 0.01, 100.0) { return Err(bad("line spacing")); }
        if !ok(l.z_offset, -500.0, 500.0) || !ok(l.z_step, -500.0, 500.0) || !ok(l.angle, -1e6, 1e6) || !ok(l.angle_step, -1e6, 1e6) || !ok(l.overscan, 0.0, 100.0) || !ok(l.kerf, -10.0, 10.0) || !ok(l.overcut, 0.0, 100.0) || !ok(l.lead_in, 0.0, 100.0) || !ok(l.lead_out, 0.0, 100.0) || !ok(l.scan_offset, -2.0, 2.0) || !ok(l.dot_width, 0.0, 0.5) { return Err(bad("a number is out of range")); }
        if !ok(l.lead_angle, -90.0, 90.0) { return Err(bad("lead angle")); }
        if !ok(l.tab_power, 0.0, 100.0) { return Err(bad("tab cut power")); }
        if !ok(l.scan_angle, -90.0, 90.0) { return Err(bad("picture scan angle")); }
        if !ok(l.ramp, 0.0, 20.0) || !ok(l.ramp_min, 0.0, 100.0) { return Err(bad("ramped edges")); }
        let gaps = match l.gaps {
            FileGaps::None => Gaps::None,
            FileGaps::Dashes { burn, skip } if ok(burn, 0.01, 1e4) && ok(skip, 0.01, 1e4) => Gaps::Perforate { cut: burn, skip },
            FileGaps::Tabs { count, size } if count <= 1000 && ok(size, 0.01, 1e3) => Gaps::Tabs { count, size },
            FileGaps::TabsEvery { spacing, size } if ok(size, 0.01, 1e3) && ok(spacing, 2.0 * size, 1e4) => Gaps::TabsEvery { spacing, size },
            _ => return Err(bad("gaps")),
        };
        let pic = match l.picture {
            None => PicSettings::default(),
            Some(p) => {
                let s = PicSettings { dither: Dither::from_key(&p.mode).ok_or_else(|| bad("picture mode"))?, negative: p.negative, threshold: p.threshold, cells_per_inch: p.cells_per_inch, halftone_angle: p.halftone_angle, pass_through: p.pass_through, clean_passes: p.clean_passes, clean_power: p.clean_power };
                if !s.valid() || !ok(s.halftone_angle, -360.0, 360.0) { return Err(bad("picture settings")); }
                s
            }
        };
    Ok(Layer {
            name: l.name.chars().take(60).collect(), mode: MODES.iter().find(|m| m.0 == l.mode).ok_or_else(|| bad("mode"))?.1, output: l.output, speed: l.speed, power, min_power, constant_power: l.constant_power, air: l.air, passes: l.passes, z_offset: l.z_offset, z_step: l.z_step, interval: l.interval, angle: l.angle, angle_step: l.angle_step, bidirectional: l.bidirectional, cross_hatch: l.cross_hatch, overscan: l.overscan, auto_overscan: l.auto_overscan, kerf: l.kerf, gaps, overcut: l.overcut, lead_in: l.lead_in, lead_out: l.lead_out, lead_angle: l.lead_angle, lead_arc: l.lead_arc, tabs_skip_inner: l.tabs_skip_inner, tab_power: l.tab_power, scan_offset: l.scan_offset, dot_width: l.dot_width, scan_angle: l.scan_angle, flood_fill: l.flood_fill, ramp: l.ramp, ramp_min: l.ramp_min,
            grouping: GROUPS.iter().find(|g| g.0 == l.grouping).ok_or_else(|| bad("grouping"))?.1, priority: l.priority, pic,
        })
}

/// Layer settings as text (for the material library), and back again with the same checks as projects.
pub fn layer_to_json(l: &Layer) -> serde_json::Value { serde_json::to_value(file_layer(l)).unwrap_or_default() }
pub fn layer_from_json(v: serde_json::Value) -> Result<Layer, String> { read_layer(0, serde_json::from_value(v).map_err(|e| format!("Damaged settings ({e})."))?) }

fn file_obj(o: &Obj) -> Result<FileObj, String> {
    let kind = match &o.kind {
            Kind::Rect { w, h, r } => FileKind::Rect { w: *w, h: *h, r: *r },
            Kind::Ellipse { rx, ry } => FileKind::Ellipse { rx: *rx, ry: *ry },
            Kind::Polygon { n, r } => FileKind::Polygon { n: *n, r: *r },
            Kind::Star { n, r, inner } => FileKind::Star { n: *n, r: *r, inner: *inner },
            Kind::Path { pts, closed } => FileKind::Path { pts: pts.clone(), closed: *closed },
            Kind::Multi { paths } => FileKind::Multi { paths: paths.clone() },
            Kind::Sketch { sk } => FileKind::Sketch { sketch: (**sk).clone() },
            Kind::Text { style: s } => FileKind::Text { text: s.text.clone(), font: s.font.clone(), height: s.height, bold: s.bold, italic: s.italic, upper: s.upper, welded: s.welded, distort: s.distort, hspace: s.hspace, vspace: s.vspace, align_x: s.align_x, align_y: s.align_y, bend: s.bend },
            Kind::Image { w, h, px, adj, rgb } => {
                let mut v = std::io::Cursor::new(vec![]);
                image::write_buffer_with_format(&mut v, px, *w as u32, *h as u32, image::ExtendedColorType::L8, image::ImageFormat::Png).map_err(|e| e.to_string())?;
                // The colour copy (for Trace by Color) as a second PNG; older versions skip it.
                let color_png = match rgb { Some(c) if c.len() == w * h * 3 => { let mut cv = std::io::Cursor::new(vec![]); image::write_buffer_with_format(&mut cv, c, *w as u32, *h as u32, image::ExtendedColorType::Rgb8, image::ImageFormat::Png).map_err(|e| e.to_string())?; Some(b64(&cv.into_inner())) } _ => None };
                FileKind::Picture { w: *w, h: *h, png: b64(&v.into_inner()), adjust: Some(FileAdjust { brightness: adj.brightness, contrast: adj.contrast, gamma: adj.gamma, sharpen_radius: adj.sharpen_radius, sharpen_amount: adj.sharpen_amount }), color_png }
            }
    };
    Ok(FileObj { kind, at: o.at, layer: o.layer, group: o.group, locked: o.locked, priority: o.opts.priority, power_scale: o.opts.power_scale, see_through: o.opts.see_through, name: o.opts.name.clone(), hide: o.opts.hide, measures: o.opts.measures.clone(), hole: o.opts.hole, parts: o.opts.parts.iter().map(file_obj).collect::<Result<Vec<_>, String>>()? })
}

/// A shape read from a file (checked again as a whole by `sane`).
fn read_obj(o: FileObj) -> Result<Obj, String> {
    let kind = match o.kind {
            FileKind::Rect { w, h, r } => Kind::Rect { w, h, r },
            FileKind::Ellipse { rx, ry } => Kind::Ellipse { rx, ry },
            FileKind::Polygon { n, r } => Kind::Polygon { n: n.clamp(3, 1000), r },
            FileKind::Star { n, r, inner } => Kind::Star { n: n.clamp(2, 1000), r, inner },
            FileKind::Path { pts, closed } => Kind::Path { pts, closed },
            FileKind::Multi { paths } => Kind::Multi { paths },
            FileKind::Sketch { sketch } => { sketch.check()?; Kind::Sketch { sk: Box::new(sketch) } }
            FileKind::Text { text, font, height, bold, italic, upper, welded, distort, hspace, vspace, align_x, align_y, bend } => {
                let style = crate::text::TextStyle { text, font, height, bold, italic, upper, welded, distort, hspace, vspace, align_x, align_y, bend };
                if !style.valid() { return Err("A piece of text in this project is damaged.\n\nHow to fix it: open the backup copy (.bak) saved next to the file, or an auto-saved copy.".into()); }
                Kind::Text { style }
            }
            FileKind::Picture { w, h, png, adjust, color_png } => {
                let damaged = || "A picture in this project is damaged.\n\nHow to fix it: open the backup copy (.bak) saved next to the file, or an auto-saved copy.".to_string();
                let a = adjust.map(|a| Adjust { brightness: a.brightness, contrast: a.contrast, gamma: a.gamma, sharpen_radius: a.sharpen_radius, sharpen_amount: a.sharpen_amount }).unwrap_or_default();
                if !a.valid() { return Err(damaged()); }
                // A damaged or missing colour copy only means Trace by Color is not offered; the picture itself is fine.
                let rgb = color_png.and_then(|c| unb64(&c).ok()).and_then(|d| color_picture(&d).ok()).filter(|c| (c.0, c.1) == (w, h)).map(|c| Arc::new(c.2.into_iter().flatten().collect::<Vec<u8>>()));
                match picture(&unb64(&png)?)? { Kind::Image { w: pw, h: ph, px, .. } if (pw, ph) == (w, h) => Kind::Image { w, h, px, adj: a, rgb }, _ => return Err(damaged()) }
            }
    };
    if o.parts.len() > crate::doc::MAX_PARTS { return Err("A merged shape in this project holds too many shapes.".into()); }
    let parts = o.parts.into_iter().map(read_obj).collect::<Result<Vec<_>, String>>()?;
    let opts = ShapeOpts { priority: o.priority, power_scale: o.power_scale, see_through: o.see_through, name: o.name, hide: o.hide, measures: o.measures, hole: o.hole, parts };
    if !opts.valid() { return Err("A shape has a cut order priority power scale or see-through out of range (power scale must be 0 to 100%, see-through 0 to 90%).".into()); }
    Ok(Obj { kind, at: o.at, layer: o.layer, group: o.group, locked: o.locked, opts })
}

pub fn load_project(data: &[u8]) -> Result<Doc, String> {
    if let Ok(h) = serde_json::from_slice::<FileHead>(data) {
        if h.format == "BurnWorks project" && h.version > 1 {
            let by = if h.saved_by.is_empty() { "a newer BurnWorks".to_string() } else { h.saved_by };
            return Err(format!("This project was saved by {by}, which uses a newer project format than BurnWorks {}.\nHow to fix it: install that version of BurnWorks (or a later one) to open it.", env!("CARGO_PKG_VERSION")));
        }
    }
    let f: FileDoc = serde_json::from_slice(data).map_err(|e| format!("This is not a BurnWorks project, or it is damaged ({e}).\nHow to fix it: open a backup copy if you have one; the file itself has not been changed."))?;
    if f.format != "BurnWorks project" { return Err("This is not a BurnWorks project.\nHow to fix it: use File > Import for pictures, SVG and DXF drawings.".into()); }
    if f.version != 1 { return Err(format!("This project uses project format {}, which BurnWorks {} does not know.\nHow to fix it: install the BurnWorks version it was saved with.", f.version, env!("CARGO_PKG_VERSION"))); }
    if !(f.layers.len() == 30 || f.layers.len() == 32) || f.objects.len() > MAX_OBJS { return Err("The project is damaged.\n\nHow to fix it: open the backup copy (.bak) saved next to the file, or an auto-saved copy.".into()); }
    let mut layers = vec![];
    for (i, l) in f.layers.into_iter().enumerate() { layers.push(read_layer(i, l)?); }
    let objs = f.objects.into_iter().map(read_obj).collect::<Result<Vec<_>, String>>()?;
    let mut pages = vec![];
    for p in f.pages.into_iter().take(100) { pages.push(Page { name: p.name.chars().take(60).collect(), objs: p.objects.into_iter().map(read_obj).collect::<Result<Vec<_>, String>>()? }); }
    // Projects from before the tool layers get T1 and T2 added. Tool layers never burn.
    while layers.len() < 32 { layers.push(default_layers()[layers.len()].clone()); }
    for l in layers.iter_mut().skip(T1) { l.output = false; }
    let mut hidden = f.hidden; hidden.resize(32, false);
    let page = if pages.is_empty() { 0 } else { f.page.min(pages.len() - 1) };
    let pic_files = f.picture_files.into_iter().filter(|p| p.1.len() < 1000).take(10_000).collect();
    let d = Doc { objs, layers, notes: f.notes.chars().take(100_000).collect(), notes_on_open: f.notes_on_open, notes_before_start: f.notes_before_start, hidden, pages, page, pic_files, lib_links: f.library_links.into_iter().filter(|(l, k)| *l < 30 && k.len() < 300).take(30).collect(), subs: f.sub_layers.into_iter().take(100).filter(|(p, _)| *p < 30).map(|(p, l)| read_layer(p, l).map(|l| (p, l))).collect::<Result<Vec<_>, String>>()? };
    for p in &d.pages { sane(&Doc { objs: p.objs.clone(), ..d.clone() })?; }
    sane(&d)?;
    Ok(d)
}

pub(crate) fn sane(d: &Doc) -> Result<(), String> {
    let mut pts = 0usize;
    for o in &d.objs {
        if o.layer >= d.layers.len() || !o.at.iter().all(|v| v.is_finite() && v.abs() < 1e7) { return Err("A shape in this file is damaged.\n\nHow to fix it: open the backup copy (.bak) saved next to the file, or an auto-saved copy.".into()); }
        for p in o.outlines() { pts += p.pts.len(); if !p.pts.iter().all(|q| q.0.is_finite() && q.1.is_finite() && q.0.abs() < 1e7 && q.1.abs() < 1e7) { return Err("A shape in this file is damaged.\n\nHow to fix it: open the backup copy (.bak) saved next to the file, or an auto-saved copy.".into()); } }
    }
    if pts > MAX_PTS || d.objs.len() > MAX_OBJS { return Err("This file is too complicated to open.".into()); }
    Ok(())
}

fn b64(d: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(d.len() * 4 / 3 + 4);
    for c in d.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 { s.push(if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' }); }
    }
    s
}
fn unb64(s: &str) -> Result<Vec<u8>, String> {
    let mut v = vec![];
    let (mut n, mut k) = (0u32, 0);
    for c in s.bytes().filter(|c| *c != b'=') {
        let x = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => return Err("A picture in this project is damaged.\n\nHow to fix it: open the backup copy (.bak) saved next to the file, or an auto-saved copy.".into()) };
        n = n << 6 | x as u32;
        k += 1;
        if k == 4 { v.extend([(n >> 16) as u8, (n >> 8) as u8, n as u8]); n = 0; k = 0; }
    }
    match k { 2 => v.push((n >> 4) as u8), 3 => v.extend([(n >> 10) as u8, (n >> 2) as u8]), _ => {} }
    Ok(v)
}

// ---------- pictures ----------

/// Any common picture, as shades of gray. See-through parts become white (not burned).
pub fn picture(data: &[u8]) -> Result<Kind, String> { Ok(picture_of(decode(data)?)) }

/// A picture from pixels (red, green, blue, see-through; 4 bytes each, rows from the top), as `picture` makes.
pub fn picture_rgba(w: usize, h: usize, rgba: Vec<u8>) -> Result<Kind, String> {
    if w == 0 || h == 0 || w > 30000 || h > 30000 || rgba.len() != w * h * 4 { return Err("That picture is empty or too big.".into()); }
    let img = image::RgbaImage::from_raw(w as u32, h as u32, rgba).ok_or("That picture could not be read.")?;
    Ok(picture_of(image::DynamicImage::ImageRgba8(img)))
}

/// Puts a picture on the design, its longest side 100 mm, with its middle at `center` (as Import does).
pub fn add_picture(ed: &mut Editor, k: Kind, name: &str, center: Pt) -> Result<(), String> {
    let Kind::Image { w, h, .. } = &k else { return Err("That is not a picture.".into()) };
    let s = (100.0 / (*w).max(*h) as f64).max(1e-4);
    let before = ed.doc.objs.len();
    add(ed, vec![Found { kind: k, color: 0, filled: true, at: [s, 0.0, 0.0, s, 0.0, 0.0] }], Some(center))?;
    for o in ed.doc.objs.iter_mut().skip(before) { if matches!(o.kind, Kind::Image { .. }) { o.opts.name = name.into(); } }
    Ok(())
}

fn picture_of(img: image::DynamicImage) -> Kind {
    let g = img.to_luma_alpha8();
    let px: Vec<u8> = g.pixels().map(|p| { let a = p.0[1] as u32; ((p.0[0] as u32 * a + 255 * (255 - a) + 127) / 255) as u8 }).collect();
    // A colour copy, kept only when the picture has colour in it (a grey picture needs none).
    let rgb = if img.color().has_color() {
        let c = img.to_rgba8();
        let v: Vec<u8> = c.pixels().flat_map(|p| { let a = p.0[3] as u32; let m = |x: u8| ((x as u32 * a + 255 * (255 - a) + 127) / 255) as u8; [m(p.0[0]), m(p.0[1]), m(p.0[2])] }).collect();
        let grey = v.chunks_exact(3).all(|q| q[0] == q[1] && q[1] == q[2]);
        (!grey).then(|| Arc::new(v))
    } else { None };
    Kind::Image { w: g.width() as usize, h: g.height() as usize, px: Arc::new(px), adj: Adjust::default(), rgb }
}

/// A photo in colour (red, green, blue per pixel; see-through parts made white), the right way up.
pub fn color_picture(data: &[u8]) -> Result<(usize, usize, Vec<[u8; 3]>), String> {
    let img = decode(data)?.to_rgba8();
    let px = img.pixels().map(|p| { let a = p.0[3] as u32; let m = |c: u8| ((c as u32 * a + 255 * (255 - a) + 127) / 255) as u8; [m(p.0[0]), m(p.0[1]), m(p.0[2])] }).collect();
    Ok((img.width() as usize, img.height() as usize, px))
}

/// Reads any common picture (HEIC through Windows' decoder), turned the right way up.
fn decode(data: &[u8]) -> Result<image::DynamicImage, String> {
    if is_heic(data) { return decode(&heic_to_png(data)?); }
    let mut r = image::ImageReader::new(std::io::Cursor::new(data)).with_guessed_format().map_err(|e| e.to_string())?;
    let mut lim = image::Limits::default();
    lim.max_image_width = Some(12_000);
    lim.max_image_height = Some(12_000);
    lim.max_alloc = Some(512 * 1024 * 1024);
    r.limits(lim);
    // Phones store "turn this photo" separately from the pixels; apply it so the photo is the right way up.
    use image::ImageDecoder;
    let mut dec = r.into_decoder().map_err(|e| format!("Could not read that picture: {e}"))?;
    let turn = dec.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = image::DynamicImage::from_decoder(dec).map_err(|e| format!("Could not read that picture: {e}"))?;
    img.apply_orientation(turn);
    Ok(img)
}

/// iPhone photos (HEIC / HEIF): the file starts with an "ftyp" box naming a HEIF brand.
pub fn is_heic(d: &[u8]) -> bool { d.len() > 12 && &d[4..8] == b"ftyp" && [&b"heic"[..], b"heix", b"heim", b"heis", b"hevc", b"hevx", b"mif1", b"msf1"].contains(&&d[8..12]) }

/// Turns a HEIC photo into PNG with Windows' own picture decoder (the same one the Photos app uses), turned the
/// right way up. Nothing is downloaded and no other program is installed by BurnWorks.
pub fn heic_to_png(data: &[u8]) -> Result<Vec<u8>, String> {
    let fix = "\n\nHow to fix it, either:\n• Install Microsoft's free \"HEIF Image Extensions\" from the Microsoft Store (on some PCs \"HEVC Video Extensions\" is needed too), then try again; or\n• On the iPhone: Settings > Camera > Formats > Most Compatible, so new photos are saved as JPG; or\n• Open the photo in the Windows Photos app and use Save as > JPG.";
    if !cfg!(windows) { return Err(format!("BurnWorks opens HEIC photos with Windows' own decoder, which is not available here.{fix}")); }
    let dir = std::env::temp_dir().join(format!("burnworks-heic-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let (inp, out) = (dir.join("in.heic"), dir.join("out.png"));
    std::fs::write(&inp, data).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&out);
    // The paths go in through environment variables, so nothing in a file name can change the command.
    let script = "$ErrorActionPreference='Stop'; Add-Type -AssemblyName PresentationCore; \
        $d=[System.Windows.Media.Imaging.BitmapDecoder]::Create([Uri]$env:BC_IN,[System.Windows.Media.Imaging.BitmapCreateOptions]::None,[System.Windows.Media.Imaging.BitmapCacheOption]::OnLoad); \
        $f=$d.Frames[0]; $o=1; try { $o=[int]$f.Metadata.GetQuery('System.Photo.Orientation') } catch {}; \
        $a=@{3=180;6=90;8=270}[$o]; $b=$f; if ($a) { $b=New-Object System.Windows.Media.Imaging.TransformedBitmap($f,(New-Object System.Windows.Media.RotateTransform($a))) }; \
        $e=New-Object System.Windows.Media.Imaging.PngBitmapEncoder; $e.Frames.Add([System.Windows.Media.Imaging.BitmapFrame]::Create($b)); \
        $s=[IO.File]::Create($env:BC_OUT); $e.Save($s); $s.Close()";
    let mut c = std::process::Command::new("powershell.exe");
    c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]).env("BC_IN", &inp).env("BC_OUT", &out);
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); } // no console window
    let r = c.output().map_err(|e| format!("Could not start Windows' picture decoder: {e}.{fix}"))?;
    let png = std::fs::read(&out);
    let _ = std::fs::remove_dir_all(&dir);
    match png {
        Ok(p) if r.status.success() && !p.is_empty() => Ok(p),
        _ => Err(format!("Windows could not open this HEIC photo ({}).{fix}", String::from_utf8_lossy(&r.stderr).lines().find(|l| !l.trim().is_empty()).unwrap_or("no decoder").trim())),
    }
}
// ---------- SVG ----------

#[derive(Debug)]
pub struct Found { pub kind: Kind, pub color: u32, pub filled: bool, pub at: Mat }

/// The fonts installed on this PC, loaded once.
pub fn fonts_db() -> Arc<usvg::fontdb::Database> {
    static DB: std::sync::OnceLock<Arc<usvg::fontdb::Database>> = std::sync::OnceLock::new();
    DB.get_or_init(|| { let mut d = usvg::fontdb::Database::new(); d.load_system_fonts(); Arc::new(d) }).clone()
}

// Import settings (Settings > Import): SVG size for files without units (0 auto-detect, 1 96 DPI, 2 72 DPI), and
// the DXF unit in mm for files that do not say, with or without trusting the unit a DXF names.
thread_local! { static IMPORT: std::cell::Cell<(u8, f64, bool)> = const { std::cell::Cell::new((0, 1.0, true)) }; }
pub fn set_import(svg_dpi: u8, dxf_mm: f64, dxf_auto: bool) { IMPORT.with(|c| c.set((svg_dpi.min(2), if dxf_mm.is_finite() && dxf_mm > 0.0 { dxf_mm } else { 1.0 }, dxf_auto))); }
/// SVG files from Illustrator without units on their size are 72 dots per inch, not 96.
fn svg_is_72(data: &[u8]) -> bool {
    match IMPORT.with(|c| c.get().0) {
        1 => false,
        2 => true,
        _ => {
            let t = String::from_utf8_lossy(&data[..data.len().min(4096)]);
            let Some(i) = t.find("<svg") else { return false };
            let tag = &t[i..t[i..].find('>').map_or(t.len(), |e| i + e)];
            let unitless = tag.find("width=\"").map(|w| tag[w + 7..].chars().take_while(|c| *c != '"').all(|c| c.is_ascii_digit() || c == '.')).unwrap_or(false);
            t.contains("Adobe Illustrator") && unitless
        }
    }
}

pub fn load_svg(data: &[u8]) -> Result<Vec<Found>, String> {
    let mut v = load_svg_raw(data)?;
    if svg_is_72(data) { let k = 96.0 / 72.0; for f in &mut v { f.at = mul(&[k, 0.0, 0.0, k, 0.0, 0.0], &f.at); } }
    Ok(v)
}
/// An SVG exactly as its own units say (no import size setting applied).
pub fn load_svg_raw(data: &[u8]) -> Result<Vec<Found>, String> {
    let mut o = usvg::Options::default();
    o.fontdb = fonts_db();
    // Never follow links to other files on this PC.
    o.image_href_resolver.resolve_string = Box::new(|_, _| None);
    let t = usvg::Tree::from_data(data, &o).map_err(|e| format!("Could not read that SVG: {e}"))?;
    let mut out = vec![];
    let h = t.size().height() as f64;
    group(t.root(), h, &mut out, 0)?;
    if out.is_empty() { return Err("There are no shapes in that SVG.\n\nHow to fix it: in the program that made it, turn text and objects into paths (outlines), then save the SVG again.".into()); }
    Ok(out)
}
const PX: f64 = 25.4 / 96.0;
fn mat(t: usvg::Transform, h: f64) -> Mat {
    // SVG is y-down in pixels; the bed is y-up in mm.
    [t.sx as f64 * PX, -t.ky as f64 * PX, t.kx as f64 * PX, -t.sy as f64 * PX, t.tx as f64 * PX, (h - t.ty as f64) * PX]
}
fn group(g: &usvg::Group, h: f64, out: &mut Vec<Found>, deep: usize) -> Result<(), String> {
    if deep > 200 || out.len() > MAX_OBJS { return Err("That SVG is too complicated.\n\nHow to fix it: simplify it in the program that made it (fewer points or shapes), then import again.".into()); }
    for n in g.children() {
        match n {
            usvg::Node::Group(g) => group(g, h, out, deep + 1)?,
            usvg::Node::Text(t) => group(t.flattened(), h, out, deep + 1)?,
            usvg::Node::Image(i) if i.is_visible() => if let usvg::ImageKind::PNG(d) | usvg::ImageKind::JPEG(d) | usvg::ImageKind::GIF(d) | usvg::ImageKind::WEBP(d) = i.kind() {
                let k = picture(d)?;
                if let Kind::Image { w, h: ph, .. } = &k {
                    let (sw, sh) = (i.size().width() as f64, i.size().height() as f64);
                    // Our pictures are centred, y-up, one unit per pixel.
                    let local = [sw / *w as f64, 0.0, 0.0, -sh / *ph as f64, sw / 2.0, sh / 2.0];
                    out.push(Found { at: mul(&mat(i.abs_transform(), h), &local), kind: k, color: 0, filled: true });
                }
            },
            usvg::Node::Path(p) if p.is_visible() => {
                let m = mat(p.abs_transform(), h);
                let mut paths: Vec<(Vec<Pt>, bool)> = vec![];
                let q = |p: usvg::tiny_skia_path::Point| ap(&m, (p.x as f64, p.y as f64));
                use usvg::tiny_skia_path::PathSegment as S;
                for s in p.data().segments() {
                    match s {
                        S::MoveTo(a) => paths.push((vec![q(a)], false)),
                        S::LineTo(a) => if let Some(l) = paths.last_mut() { l.0.push(q(a)); },
                        S::QuadTo(c, a) => if let Some(l) = paths.last_mut() { let (p0, c, a) = (*l.0.last().unwrap(), q(c), q(a)); let w = |x: Pt, y: Pt| (x.0 + (y.0 - x.0) * 2.0 / 3.0, x.1 + (y.1 - x.1) * 2.0 / 3.0); geom::cubic(p0, w(p0, c), w(a, c), a, 0.01, &mut l.0); },
                        S::CubicTo(c, d, a) => if let Some(l) = paths.last_mut() { let p0 = *l.0.last().unwrap(); geom::cubic(p0, q(c), q(d), q(a), 0.01, &mut l.0); },
                        S::Close => if let Some(l) = paths.last_mut() { l.1 = true; let f = l.0[0]; if l.0.len() > 2 && geom::d(f, *l.0.last().unwrap()) < 1e-6 { l.0.pop(); } let _ = f; },
                    }
                }
                paths.retain(|p| p.0.len() > 1);
                if paths.is_empty() { continue; }
                let col = |p: &usvg::Paint| if let usvg::Paint::Color(c) = p { (c.red as u32) << 16 | (c.green as u32) << 8 | c.blue as u32 } else { 0 };
                let (color, filled) = match (p.stroke(), p.fill()) { (Some(s), _) => (col(s.paint()), false), (None, Some(f)) => (col(f.paint()), true), _ => continue };
                let kind = if paths.len() == 1 { let (pts, closed) = paths.pop().unwrap(); Kind::Path { pts, closed } } else { Kind::Multi { paths } };
                out.push(Found { kind, color, filled, at: ID });
            }
            _ => {}
        }
    }
    Ok(())
}

pub fn save_svg(d: &Doc, color: impl Fn(usize) -> (u8, u8, u8)) -> Vec<u8> { save_svg_with(d, color, 0.1, false) }
/// An SVG of the design with lines `stroke` mm wide; `fit` fills the page (for printing) instead of real size.
pub fn save_svg_with(d: &Doc, color: impl Fn(usize) -> (u8, u8, u8), stroke: f64, fit: bool) -> Vec<u8> {
    let b = d.objs.iter().map(|o| o.bounds()).fold([0.0f64, 0.0, 1.0, 1.0], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
    let (w, h) = (b[2] - b[0], b[3] - b[1]);
    let mut s = if fit { format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100%\" height=\"100%\" preserveAspectRatio=\"xMidYMid meet\" viewBox=\"0 0 {w:.4} {h:.4}\">\n") } else { format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.4}mm\" height=\"{h:.4}mm\" viewBox=\"0 0 {w:.4} {h:.4}\">\n") };
    for o in d.objs.iter().filter(|o| !matches!(o.kind, Kind::Image { .. })) {
        s += "<path d=\"";
        // Sketches keep their curves exact (arcs and smooth curves as cubic curves); everything else as lines.
        if let Kind::Sketch { sk } = &o.kind {
            let q = |p: Pt| { let p = ap(&o.at, p); format!("{:.4} {:.4}", p.0 - b[0], b[3] - p.1) };
            for (start, segs, closed) in sk.curves() {
                s += &format!("M{}", q(start));
                for g in segs { s += &match g { crate::sketch::Seg::Line(e) => format!("L{}", q(e)), crate::sketch::Seg::Cubic(c1, c2, e) => format!("C{} {} {}", q(c1), q(c2), q(e)) }; }
                if closed { s += "Z"; }
            }
        } else {
            for p in o.outlines() { for (i, q) in p.pts.iter().enumerate() { s += &format!("{}{:.4} {:.4}", if i == 0 { "M" } else { "L" }, q.0 - b[0], b[3] - q.1); } if p.closed { s += "Z"; } }
        }
        let c = color(o.layer);
        s += &format!("\" fill=\"none\" stroke=\"#{:02x}{:02x}{:02x}\" stroke-width=\"{stroke:.3}\"/>\n", c.0, c.1, c.2);
    }
    (s + "</svg>\n").into_bytes()
}

// ---------- DXF ----------

/// A shape's outlines with true arcs, in its own units: corner points with bulges (see `Sketch::bulges`), or a whole
/// circle (centre, radius). None: the shape has no true arcs; its straight-piece outlines are used.
fn dxf_arcs(k: &Kind) -> Option<(Vec<(Vec<(Pt, f64)>, bool)>, Option<(Pt, f64)>)> {
    match k {
        Kind::Ellipse { rx, ry } if (rx.abs() - ry.abs()).abs() < 1e-9 && rx.abs() > 1e-9 => Some((vec![], Some(((0.0, 0.0), rx.abs())))),
        Kind::Rect { w, h, r } => {
            let (w, h) = (w.abs(), h.abs());
            let r = r.max(0.0).min(w / 2.0).min(h / 2.0);
            if r < 1e-6 { return None; }
            let b = (std::f64::consts::FRAC_PI_8).tan(); // a quarter turn
            let (x, y) = (w / 2.0, h / 2.0);
            let v = vec![((x - r, -y), 0.0), ((x, -y + r), b), ((x, y - r), 0.0), ((x - r, y), b), ((-x + r, y), 0.0), ((-x, y - r), b), ((-x, -y + r), 0.0), ((-x + r, -y), b)];
            // Each corner point carries the bulge of the piece that follows it: put the arcs after their start.
            let v: Vec<(Pt, f64)> = (0..8).map(|i| (v[i].0, v[(i + 1) % 8].1)).collect();
            Some((vec![(v, true)], None))
        }
        Kind::Sketch { sk } => Some((sk.bulges(), None)),
        _ => None,
    }
}

pub fn save_dxf(d: &Doc) -> Vec<u8> {
    let mut s = String::from("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    for o in d.objs.iter().filter(|o| !matches!(o.kind, Kind::Image { .. })) {
        let m = &o.at;
        // Arcs stay arcs only when the shape is not stretched more one way than the other.
        let (sx, sy) = (m[0].hypot(m[1]), m[2].hypot(m[3]));
        let even = (sx - sy).abs() <= 1e-9 * sx.max(sy).max(1.0) && (m[0] * m[2] + m[1] * m[3]).abs() <= 1e-9 * (sx * sy).max(1.0) && sx > 1e-12;
        let flip = if m[0] * m[3] - m[1] * m[2] < 0.0 { -1.0 } else { 1.0 };
        let lay = o.layer + 1;
        match even.then(|| dxf_arcs(&o.kind)).flatten() {
            Some((runs, circle)) => {
                if let Some((c, r)) = circle { let c = ap(m, c); s += &format!("0\nCIRCLE\n8\nLayer{lay}\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n40\n{:.6}\n", c.0, c.1, r * sx); }
                for (v, closed) in runs {
                    s += &format!("0\nPOLYLINE\n8\nLayer{lay}\n66\n1\n10\n0.0\n20\n0.0\n30\n0.0\n70\n{}\n", closed as u8);
                    for (q, b) in v {
                        let q = ap(m, q);
                        s += &format!("0\nVERTEX\n8\nLayer{lay}\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n", q.0, q.1);
                        if b != 0.0 { s += &format!("42\n{:.9}\n", b * flip); }
                    }
                    s += "0\nSEQEND\n";
                }
            }
            None => for p in o.outlines() {
                s += &format!("0\nPOLYLINE\n8\nLayer{lay}\n66\n1\n10\n0.0\n20\n0.0\n30\n0.0\n70\n{}\n", p.closed as u8);
                for q in &p.pts { s += &format!("0\nVERTEX\n8\nLayer{lay}\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n", q.0, q.1); }
                s += "0\nSEQEND\n";
            },
        }
    }
    (s + "0\nENDSEC\n0\nEOF\n").into_bytes()
}

type Ent = (String, Vec<(i32, String)>);

pub fn load_dxf(data: &[u8]) -> Result<Vec<Found>, String> {
    if data.starts_with(b"AutoCAD Binary DXF") { return Err("That is a binary DXF. Please save it as a text (ASCII) DXF.".into()); }
    let text = String::from_utf8_lossy(data);
    let mut it = text.lines().map(str::trim);
    let mut pairs: Vec<(i32, &str)> = vec![];
    // Reading stops at the end-of-file marker, so blank lines or other text after it do not matter.
    while let (Some(c), Some(v)) = (it.next(), it.next()) {
        let code: i32 = c.parse().map_err(|_| "That DXF is damaged.".to_string())?;
        pairs.push((code, v));
        if code == 0 && v.eq_ignore_ascii_case("EOF") { break; }
    }
    let (_, fallback, trust) = IMPORT.with(|c| c.get());
    let mut named: Option<f64> = None;
    for w in pairs.windows(2) { if w[0] == (9, "$INSUNITS") { named = match w[1].1 { "1" => Some(25.4), "2" => Some(304.8), "4" => Some(1.0), "5" => Some(10.0), "6" => Some(1000.0), "7" => Some(1_000_000.0), _ => None }; } }
    let unit = if trust { named.unwrap_or(fallback) } else { fallback };
    let mut ents: Vec<Ent> = vec![];
    let mut blocks: std::collections::HashMap<String, (Pt, Vec<Ent>)> = Default::default();
    let (mut section, mut block): (String, Option<String>) = (String::new(), None);
    let mut i = 0;
    while i < pairs.len() {
        if pairs[i].0 != 0 { i += 1; continue; }
        let name = pairs[i].1.to_string();
        let mut f = vec![];
        i += 1;
        while i < pairs.len() && pairs[i].0 != 0 { f.push((pairs[i].0, pairs[i].1.to_string())); i += 1; }
        let g = |c: i32| f.iter().find(|x| x.0 == c).map(|x| x.1.clone());
        match name.as_str() {
            "SECTION" => section = g(2).unwrap_or_default(),
            "BLOCK" => { let n = g(2).unwrap_or_default(); blocks.insert(n.clone(), ((num(&f, 10), num(&f, 20)), vec![])); block = Some(n); }
            "ENDBLK" => block = None,
            _ => match &block { Some(b) => blocks.get_mut(b).unwrap().1.push((name, f)), None if section == "ENTITIES" => ents.push((name, f)), _ => {} },
        }
    }
    let mut out = vec![];
    dxf_ents(&ents, &blocks, &[unit, 0.0, 0.0, unit, 0.0, 0.0], &mut out, 0, &mut 0)?;
    let out = join(out);
    if out.is_empty() { return Err("There are no shapes BurnWorks can read in that DXF.\n\nHow to fix it: in the program that made it, explode or convert the drawing to lines, arcs and polylines, then save the DXF again.".into()); }
    Ok(out)
}
/// A number from the DXF; "inf", "NaN" and the like count as 0 (they would put shapes nowhere).
fn num(f: &[(i32, String)], c: i32) -> f64 { f.iter().find(|x| x.0 == c).and_then(|x| x.1.trim().parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(0.0) }
fn has(f: &[(i32, String)], c: i32) -> bool { f.iter().any(|x| x.0 == c) }
fn all(f: &[(i32, String)], c: i32) -> Vec<f64> { f.iter().filter(|x| x.0 == c).filter_map(|x| x.1.trim().parse::<f64>().ok()).map(|v| if v.is_finite() { v } else { 0.0 }).collect() }
/// The end angle of an arc that goes anticlockwise from `a` to `b`: more than `a`, at most a whole turn on. Found by
/// arithmetic, not by adding turns one at a time (with a huge angle such as 1e20 adding a turn changes nothing).
fn end_angle(a: f64, b: f64) -> f64 { let d = (b - a).rem_euclid(std::f64::consts::TAU); a + if d <= 1e-12 || !d.is_finite() { std::f64::consts::TAU } else { d } }

/// `tol` is how far the straight pieces may stray, in the units of the points.
fn arc(c: Pt, r: f64, a0: f64, a1: f64, tol: f64) -> Vec<Pt> {
    let n = ((a1 - a0).abs() / (8.0 * tol / r.max(tol)).sqrt()).ceil().clamp(4.0, 20_000.0) as usize;
    (0..=n).map(|i| { let a = a0 + (a1 - a0) * i as f64 / n as f64; (c.0 + r * a.cos(), c.1 + r * a.sin()) }).collect()
}
/// Points from a to b with a DXF bulge, start not included.
fn bulge(a: Pt, b: Pt, k: f64, tol: f64) -> Vec<Pt> {
    if k.abs() < 1e-9 { return vec![b]; }
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = 4.0 * k.atan();
    let h = (1.0 - k * k) / (4.0 * k);
    let c = ((a.0 + b.0) / 2.0 - dy * h, (a.1 + b.1) / 2.0 + dx * h);
    let a0 = (a.1 - c.1).atan2(a.0 - c.0);
    let mut v = arc(c, geom::d(a, c), a0, a0 + t, tol);
    v.remove(0);
    *v.last_mut().unwrap() = b;
    v
}
fn poly(v: &[(Pt, f64)], closed: bool, tol: f64) -> (Vec<Pt>, bool) {
    let mut p = vec![v[0].0];
    for w in v.windows(2) { p.extend(bulge(w[0].0, w[1].0, w[0].1, tol)); }
    if closed { p.extend(bulge(v.last().unwrap().0, v[0].0, v.last().unwrap().1, tol)); p.pop(); }
    (p, closed)
}

fn dxf_ents(e: &[Ent], blocks: &std::collections::HashMap<String, (Pt, Vec<Ent>)>, m: &Mat, out: &mut Vec<Found>, deep: usize, work: &mut usize) -> Result<(), String> {
    // Blocks inside blocks can multiply (even when they hold nothing), so the work done is counted as well.
    *work += e.len().max(1);
    if deep > 20 || out.len() > MAX_OBJS || *work > 5_000_000 { return Err("That DXF is too complicated (too many shapes or blocks inside blocks).\n\nHow to fix it: explode the blocks in the program that made it, or remove parts you do not need, then save again.".into()); }
    let tol = 0.005 / m[0].hypot(m[1]).max(m[2].hypot(m[3])).max(1e-9);
    let mut i = 0;
    while i < e.len() {
        let (n, f) = &e[i];
        i += 1;
        let layer = f.iter().find(|x| x.0 == 8).map(|x| x.1.as_str()).unwrap_or("0");
        // Layer name and colour together decide the BurnWorks layer.
        let color = layer.bytes().fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32) ^ (num(f, 62) as u32).wrapping_mul(2654435761);
        let mut push = |(pts, closed): (Vec<Pt>, bool)| if pts.len() > 1 { out.push(Found { kind: Kind::Path { pts: pts.into_iter().map(|p| ap(m, p)).collect(), closed }, color, filled: false, at: ID }) };
        match n.as_str() {
            "LINE" => push((vec![(num(f, 10), num(f, 20)), (num(f, 11), num(f, 21))], false)),
            "CIRCLE" if num(f, 40) > 0.0 => { let mut v = arc((num(f, 10), num(f, 20)), num(f, 40), 0.0, std::f64::consts::TAU, tol); v.pop(); push((v, true)); }
            "ARC" if num(f, 40) > 0.0 => { let a = num(f, 50).to_radians().rem_euclid(std::f64::consts::TAU); let b = end_angle(a, num(f, 51).to_radians()); push((arc((num(f, 10), num(f, 20)), num(f, 40), a, b, tol), false)); }
            "ELLIPSE" => {
                let (c, mx, k) = ((num(f, 10), num(f, 20)), (num(f, 11), num(f, 21)), num(f, 40));
                let a = num(f, 41).rem_euclid(std::f64::consts::TAU);
                let b = if has(f, 42) { end_angle(a, num(f, 42)) } else { a + std::f64::consts::TAU };
                let full = (b - a - std::f64::consts::TAU).abs() < 1e-6;
                let mut v: Vec<Pt> = arc((0.0, 0.0), mx.0.hypot(mx.1), a, b, tol).len().max(120).pipe(|n| (0..=n).map(|i| { let t = a + (b - a) * i as f64 / n as f64; (c.0 + mx.0 * t.cos() - mx.1 * k * t.sin(), c.1 + mx.1 * t.cos() + mx.0 * k * t.sin()) }).collect());
                if full { v.pop(); }
                push((v, full));
            }
            "LWPOLYLINE" => {
                let mut v: Vec<(Pt, f64)> = vec![];
                for (c, t) in f { let x: f64 = t.parse().unwrap_or(0.0); match c { 10 => v.push(((x, 0.0), 0.0)), 20 => if let Some(l) = v.last_mut() { l.0 .1 = x; }, 42 => if let Some(l) = v.last_mut() { l.1 = x; }, _ => {} } }
                if v.len() > 1 { push(poly(&v, num(f, 70) as i64 & 1 == 1, tol)); }
            }
            "POLYLINE" => {
                let closed = num(f, 70) as i64 & 1 == 1;
                let mut v = vec![];
                while i < e.len() && e[i].0 == "VERTEX" { let q = &e[i].1; v.push(((num(q, 10), num(q, 20)), num(q, 42))); i += 1; }
                if v.len() > 1 { push(poly(&v, closed, tol)); }
            }
            "SPLINE" => {
                let (d, k) = (num(f, 71) as usize, all(f, 40));
                let (x, y) = (all(f, 10), all(f, 20));
                let w = { let w = all(f, 41); if w.len() == x.len() { w } else { vec![1.0; x.len()] } };
                if d >= 1 && d <= 10 && x.len() == y.len() && x.len() > d && k.len() == x.len() + d + 1 {
                    let (a, b) = (k[d], k[x.len()]);
                    let n = (x.len() * 24).min(20_000);
                    let v: Vec<Pt> = (0..=n).map(|i| deboor(d, &k, &x, &y, &w, a + (b - a) * i as f64 / n as f64)).collect();
                    let closed = num(f, 70) as i64 & 1 == 1 && geom::d(v[0], *v.last().unwrap()) < 1e-6;
                    push((v, closed));
                }
            }
            "INSERT" => if let Some((base, list)) = f.iter().find(|x| x.0 == 2).and_then(|x| blocks.get(&x.1)) {
                let s = |c| if has(f, c) { num(f, c) } else { 1.0 };
                let a = num(f, 50).to_radians();
                let t = [a.cos() * s(41), a.sin() * s(41), -a.sin() * s(42), a.cos() * s(42), num(f, 10), num(f, 20)];
                let t = mul(&t, &[1.0, 0.0, 0.0, 1.0, -base.0, -base.1]);
                dxf_ents(list, blocks, &mul(m, &t), out, deep + 1, work)?;
            },
            _ => {}
        }
    }
    Ok(())
}
trait Pipe: Sized { fn pipe<R>(self, f: impl FnOnce(Self) -> R) -> R { f(self) } }
impl<T> Pipe for T {}

fn deboor(d: usize, k: &[f64], x: &[f64], y: &[f64], w: &[f64], t: f64) -> Pt {
    let n = x.len();
    let mut s = d;
    while s < n - 1 && t >= k[s + 1] { s += 1; }
    let mut p: Vec<[f64; 3]> = (0..=d).map(|j| { let q = s - d + j; [x[q] * w[q], y[q] * w[q], w[q]] }).collect();
    for r in 1..=d {
        for j in (r..=d).rev() {
            let i = s - d + j;
            let den = k[i + d + 1 - r] - k[i];
            let a = if den.abs() < 1e-12 { 0.0 } else { (t - k[i]) / den };
            for c in 0..3 { p[j][c] = p[j - 1][c] * (1.0 - a) + p[j][c] * a; }
        }
    }
    let z = if p[d][2].abs() < 1e-12 { 1.0 } else { p[d][2] };
    (p[d][0] / z, p[d][1] / z)
}

/// Loose lines that touch end to end become one path, closed when they meet.
fn join(v: Vec<Found>) -> Vec<Found> {
    use std::collections::HashMap;
    let key = |c: u32, p: Pt| (c, (p.0 * 200.0).round() as i64, (p.1 * 200.0).round() as i64);
    let (mut out, mut open): (Vec<Found>, Vec<Option<(Vec<Pt>, u32)>>) = (vec![], vec![]);
    for f in v { match f.kind { Kind::Path { pts, closed: false } => open.push(Some((pts, f.color))), k => out.push(Found { kind: k, ..f }) } }
    let mut ends: HashMap<_, Vec<usize>> = HashMap::new();
    for (i, o) in open.iter().enumerate() { let (p, c) = o.as_ref().unwrap(); ends.entry(key(*c, p[0])).or_default().push(i); ends.entry(key(*c, *p.last().unwrap())).or_default().push(i); }
    for i in 0..open.len() {
        let Some((mut p, c)) = open[i].take() else { continue };
        for _ in 0..2 {
            loop {
                let e = *p.last().unwrap();
                if p.len() > 2 && key(c, e) == key(c, p[0]) { break; }
                let Some(list) = ends.get(&key(c, e)) else { break };
                // Only join where exactly two ends meet, so crossings stay as drawn.
                if list.len() != 2 { break; }
                let Some(&j) = list.iter().find(|&&j| open[j].is_some()) else { break };
                let (mut q, _) = open[j].take().unwrap();
                if key(c, q[0]) != key(c, e) { q.reverse(); }
                p.extend_from_slice(&q[1..]);
            }
            p.reverse();
        }
        let closed = p.len() > 3 && key(c, p[0]) == key(c, *p.last().unwrap());
        if closed { p.pop(); }
        out.push(Found { kind: Kind::Path { pts: p, closed }, color: c, filled: false, at: ID });
    }
    out
}

// ---------- adding to a design ----------

/// Puts shapes into the design, giving each colour its own unused layer. Returns what was skipped, if anything.
pub fn add(ed: &mut Editor, found: Vec<Found>, center: Option<Pt>) -> Result<(), String> {
    let used: Vec<usize> = ed.doc.objs.iter().map(|o| o.layer).collect();
    let mut free: Vec<usize> = (0..BURN_LAYERS).filter(|i| !used.contains(i)).collect();
    free.reverse();
    let mut map: Vec<((u32, Mode), usize)> = vec![];
    let mut objs = vec![];
    for f in found {
        let mode = match &f.kind { Kind::Image { .. } => Mode::Image, _ if f.filled => Mode::Fill, _ => Mode::Line };
        let k = (if mode == Mode::Image { 0 } else { f.color }, mode);
        let l = match map.iter().find(|m| m.0 == k) {
            Some(m) => m.1,
            None => {
                // Out of layers: share one that already does the same thing, never a different one.
                let l = free.pop().or_else(|| map.iter().find(|m| m.0 .1 == mode).map(|m| m.1)).ok_or("There are no free layers left for this file.")?;
                map.push((k, l));
                l
            }
        };
        objs.push(Obj { kind: f.kind, at: f.at, layer: l, group: None, locked: false, opts: Default::default() });
    }
    let mut d = Doc { objs, layers: ed.doc.layers.clone(), notes: String::new(), notes_on_open: false, notes_before_start: false, hidden: vec![false; 32], pages: vec![], page: 0, pic_files: vec![], lib_links: vec![], subs: vec![] };
    sane(&d)?;
    if let Some(c) = center {
        let b = d.objs.iter().map(|o| o.bounds()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
        let m = [1.0, 0.0, 0.0, 1.0, c.0 - (b[0] + b[2]) / 2.0, c.1 - (b[1] + b[3]) / 2.0];
        for o in &mut d.objs { o.at = mul(&m, &o.at); }
    }
    ed.keep();
    for ((_, mode), l) in map { ed.doc.layers[l].mode = mode; }
    let n = ed.doc.objs.len();
    ed.doc.objs.extend(d.objs);
    ed.sel = (n..ed.doc.objs.len()).collect();
    Ok(())
}

/// Opens any supported drawing or picture by its extension.
/// Brings a file's shapes in, centred on `center`.
pub fn import(ed: &mut Editor, p: &FsPath, center: Pt) -> Result<(), String> { import_notes(ed, p, center).map(|_| ()) }
/// As `import_notes`; a project file's layers that fill and then outline come in as `both` says (None: the
/// sub-layer way, without its note, for the caller to ask), and are returned (BurnWorks layer, name).
pub fn import_notes_with(ed: &mut Editor, p: &FsPath, center: Pt, both: Option<crate::project_import::Both>) -> Result<(Vec<String>, Vec<(usize, String)>), String> {
    if crate::project_import::is_project(p) { return crate::project_import::add_with(ed, crate::project_import::load(&read(p)?)?, Some(center), both.unwrap_or_default()); }
    import_notes(ed, p, center).map(|n| (n, vec![]))
}
/// As `import`, and returns notes on what the file had that was not brought in (each with how to fix it).
pub fn import_notes(ed: &mut Editor, p: &FsPath, center: Pt) -> Result<Vec<String>, String> {
    let data = read(p)?;
    // Project files bring their layer settings too, so they are put in by their own reader.
    if crate::project_import::is_project(p) { return crate::project_import::import(ed, &data, Some(center)); }
    let mut notes = vec![];
    let found = match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "svg" => load_svg(&data)?,
        "dxf" => load_dxf(&data)?,
        "pdf" | "ai" => { let (f, left) = crate::pdf::load(&data)?; notes = left.notes(); f }
        "plt" | "hpgl" | "hgl" => { let (f, n) = crate::hpgl::load(&data)?; notes = n; f }
        // Brought in as shapes to edit; Run G-code in the Laser panel is what sends a file to the laser as it is.
        "gcode" | "nc" | "gc" | "ngc" | "tap" => { let (f, n) = crate::gcode_import::load(&data)?; notes = n; f }
        "stl" => crate::stl::footprint(&data, false)?.into_iter().map(|r| Found { kind: Kind::Path { pts: r, closed: true }, color: 0, filled: false, at: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0] }).collect(),
        "png" | "jpg" | "jpeg" | "bmp" | "gif" | "tif" | "tiff" | "webp" | "heic" | "heif" => {
            let k = picture(&data)?;
            let Kind::Image { w, h, .. } = &k else { unreachable!() };
            let s = (100.0 / (*w).max(*h) as f64).max(1e-4); // longest side 100 mm to begin with
            vec![Found { kind: k, color: 0, filled: true, at: [s, 0.0, 0.0, s, 0.0, 0.0] }]
        }
        _ => return Err("BurnWorks cannot open that kind of file yet.\n\nHow to fix it: save or export it as SVG, DXF, PDF, HPGL, PNG or JPG, then import that. Project files (.lbrn, .lbrn2) can be imported too.".into()),
    };
    let before = ed.doc.objs.len();
    add(ed, found, Some(center))?;
    // A picture keeps its file name, for the Pictures list.
    let stem: String = p.file_stem().map(|s| s.to_string_lossy().chars().take(200).collect()).unwrap_or_default();
    for o in ed.doc.objs.iter_mut().skip(before) { if matches!(o.kind, Kind::Image { .. }) { o.opts.name = stem.clone(); } }
    Ok(notes)
}
