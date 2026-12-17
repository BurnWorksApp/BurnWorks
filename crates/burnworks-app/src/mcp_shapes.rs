//! More design tools for the AI chat and AI agents (see mcp.rs, which carries them out): size and turn shapes, copy
//! them in a grid or a circle, join or cut them, outline them, line them up, change and bend text, trace pictures and
//! export the design. Like the others they only ever touch the design, and each one is a single Undo step.

use crate::doc::*;
use crate::mcp::{f, ids_of, layer_of, new_obj, place, size};
use burnworks_job::model::Mode;
use burnworks_job::picture::TraceSettings;
use serde_json::{json, Value};
use std::path::PathBuf;

pub const TOOLS: [&str; 12] = ["change_shapes", "copy_shapes", "combine_shapes", "outline_shapes", "align_shapes", "group_shapes", "add_polygon", "change_text", "text_on_line", "trace_picture", "export_file", "undo_change"];

/// The most pixels traced at full detail; a bigger photo is traced from a smaller copy, so the window does not stop.
const TRACE_PIXELS: f64 = 4_000_000.0;
/// The most shapes one copy call makes.
const COPIES: u64 = 2000;

/// The tools with what they take, for the list in mcp.rs.
pub fn list(layer: &Value, ids: &Value) -> Vec<Value> {
    let num = |d: &str| json!({ "type": "number", "description": d });
    let yes = |d: &str| json!({ "type": "boolean", "description": d });
    let one = |d: &str| json!({ "type": "integer", "description": d });
    let pick = |v: &[&str], d: &str| json!({ "type": "string", "enum": v, "description": d });
    let tool = |name: &str, d: &str, p: Value, need: &[&str]| json!({ "name": name, "description": d, "inputSchema": { "type": "object", "properties": p, "required": need } });
    vec![
        tool("change_shapes", "Resizes, turns, mirrors or places shapes, together as one block. Give only what should change. With just width or just height the proportions stay; give both to stretch.",
            json!({ "ids": ids, "width": num("New width of the block, mm"), "height": num("New height of the block, mm"), "scale_percent": num("Or a new size in percent (200: twice as big)"), "rotate": num("Degrees to turn, anticlockwise (negative: clockwise)"), "mirror": pick(&["left_right", "top_bottom"], "Flip the block"), "centre_x": num("New middle of the block, mm"), "centre_y": num("New middle of the block, mm") }), &["ids"]),
        tool("copy_shapes", "Copies shapes: in a grid (columns, rows; copies go right and up, with gap_x and gap_y mm between them), or round a circle (around_x, around_y and count, which includes the original).",
            json!({ "ids": ids, "columns": one("Grid: how many across, with the original"), "rows": one("Grid: how many up, with the original"), "gap_x": num("mm between columns (default 2)"), "gap_y": num("mm between rows (default 2)"), "count": one("Circle: how many in all"), "around_x": num("Circle: its middle, mm"), "around_y": num("Circle: its middle, mm"), "turn": yes("Circle: turn each copy with the circle (default true)") }), &["ids"]),
        tool("combine_shapes", "Makes one shape out of two or more closed shapes: join (weld into one outline), cut_out (the first shape with all the others cut out of it) or overlap (only the part they share). The originals are replaced.",
            json!({ "ids": ids, "how": pick(&["join", "cut_out", "overlap"], "How to combine them") }), &["ids", "how"]),
        tool("outline_shapes", "Adds an outline round shapes at a distance (an offset): outside, or inside with a negative distance. Good for borders, and for a cut line round a design.",
            json!({ "ids": ids, "distance": num("mm; negative goes inside"), "corners": pick(&["round", "sharp"], "Corner style (default round)"), "layer": layer, "delete_original": yes("Remove the originals (default false)") }), &["ids", "distance"]),
        tool("align_shapes", "Lines shapes up. With to = each_other (default), each shape lines up with the box round them all; with to = bed they move together, keeping their places, to that part of the bed. spread spaces three or more shapes evenly.",
            json!({ "ids": ids, "across": pick(&["left", "middle", "right"], "Left to right"), "up": pick(&["bottom", "middle", "top"], "Bottom to top"), "to": pick(&["each_other", "bed"], "What to line up with"), "spread": pick(&["across", "up"], "Equal gaps between the shapes") }), &["ids"]),
        tool("group_shapes", "Groups shapes so a person selects and moves them together, or ungroups them.", json!({ "ids": ids, "group": yes("true: group, false: ungroup") }), &["ids", "group"]),
        tool("add_polygon", "Adds a regular polygon (hexagon, triangle...) or, with star true, a star.",
            json!({ "centre_x": num("mm"), "centre_y": num("mm"), "sides": one("Sides, or points of the star: 3 to 100"), "diameter": num("Across the corners, mm"), "star": yes("Make a star"), "inner_percent": num("Star: how far out the inner corners are, 5 to 95 percent (default 50)"), "layer": layer }), &["centre_x", "centre_y", "sides", "diameter"]),
        tool("change_text", "Changes text that is already in the design: its words, letter height, font, style, or its bend (the text curves round a circle). Give only what should change.",
            json!({ "id": one("The text's id from get_design"), "text": { "type": "string" }, "height": num("Letter height, mm"), "font": { "type": "string", "description": "An installed font's name" }, "bold": yes("Bold"), "italic": yes("Italic"), "bend": num("Degrees of a circle, -360 to 360: above 0 curves up like a rainbow, below 0 down like a smile, 0 straight"), "letter_gap": num("Extra mm between letters") }), &["id"]),
        tool("text_on_line", "Makes text follow a line, or run round a circle or other closed shape in the design: outside over the top, or inside along the bottom. It reads the right way up either way. The letters become plain shapes (the words cannot be edited afterwards).",
            json!({ "text_id": one("The text's id"), "line_id": one("The id of the line or shape to follow"), "inside": yes("Closed shape: along the bottom on the inside (default: over the top on the outside)"), "gap": num("mm between the letters and the line (default 0; use 1 or more when the line is cut)"), "distance": num("On a line: how far along the text begins, mm. Round a shape: how far it moves from the middle, clockwise outside and anticlockwise inside (default 0)") }), &["text_id", "line_id"]),
        tool("trace_picture", "Traces a picture into shapes that lie exactly over it, for cutting or engraving: its dark parts, or one colour.",
            json!({ "id": one("The picture's id"), "threshold": one("How dark counts, 1 to 255 (default 128; higher takes in lighter parts)"), "color": { "type": "string", "description": "Trace this colour instead, as #rrggbb" }, "color_tolerance": num("How different a colour may be, 0 to 100 (default 15)"), "outer_edges_only": yes("No holes or inner shapes"), "centre_lines": yes("Follow the middle of strokes (handwriting)"), "smooth": num("Smoothing, 0 to 10 pixels (default 1)"), "ignore_smaller_than": num("Leave out specks smaller than this many square pixels (default 2)"), "layer": layer, "delete_picture": yes("Remove the picture afterwards (default false)") }), &["id"]),
        tool("export_file", "Saves the design as a file for other programs; the ending of the path picks the kind: .svg, .dxf, .pdf or .png. A name without a folder goes in Documents. Will not replace an existing file unless overwrite is true.",
            json!({ "path": { "type": "string", "description": "File name or full path" }, "overwrite": { "type": "boolean" }, "dpi": num("PNG: dots per inch (default 300)"), "see_through": yes("PNG: no white background") }), &["path"]),
        tool("undo_change", "Takes back the last change to the design, the user's or yours, as Ctrl+Z does. Use it when the user asks, or to take back your own change.", json!({}), &[]),
    ]
}

fn flag(a: &Value, k: &str) -> bool { a.get(k).and_then(|v| v.as_bool()).unwrap_or(false) }
/// A number that may be left out, but not be wrong.
fn maybe(a: &Value, k: &str, lo: f64, hi: f64) -> Result<Option<f64>, String> {
    match a.get(k) { None | Some(Value::Null) => Ok(None), Some(_) => f(a, k).filter(|v| (lo..=hi).contains(v)).map(Some).ok_or_else(|| format!("{k} must be a number from {lo} to {hi}.")) }
}
/// A whole number that may be left out, but not be wrong.
fn count(a: &Value, k: &str, lo: u64, hi: u64) -> Result<Option<u32>, String> {
    match a.get(k) { None | Some(Value::Null) => Ok(None), Some(v) => v.as_u64().filter(|n| (lo..=hi).contains(n)).map(|n| Some(n as u32)).ok_or_else(|| format!("{k} must be a whole number from {lo} to {hi}.")) }
}
/// One of the listed words, or None when left out.
fn word<'a>(a: &'a Value, k: &str, v: &[&str]) -> Result<Option<&'a str>, String> {
    match a.get(k) { None | Some(Value::Null) => Ok(None), Some(x) => x.as_str().filter(|s| v.contains(s)).map(Some).ok_or_else(|| format!("{k} must be {}.", v.join(" or "))) }
}
/// The shape whose id is under `k`.
fn one(ed: &Editor, a: &Value, k: &str) -> Result<usize, String> {
    a.get(k).and_then(|v| v.as_u64()).map(|i| i as usize).filter(|&i| i < ed.doc.objs.len()).ok_or_else(|| format!("{k} is not a shape id (see get_design)."))
}
/// The same, and it may be changed.
fn free(ed: &Editor, a: &Value, k: &str) -> Result<usize, String> {
    let i = one(ed, a, k)?;
    if ed.doc.objs[i].locked { Err(format!("Shape {i} is locked, so it cannot be changed.")) } else { Ok(i) }
}
/// The installed font meant by `name`, whatever its capitals; or which ones are like it.
pub fn font(name: &str) -> Result<String, String> {
    let all = crate::text::fonts();
    let n = name.trim().to_lowercase();
    if let Some(x) = all.iter().find(|x| x.to_lowercase() == n) { return Ok(x.clone()); }
    let first = n.split_whitespace().next().unwrap_or("").to_string();
    let like: Vec<&str> = all.iter().filter(|x| !first.is_empty() && x.to_lowercase().contains(&first)).take(8).map(|x| x.as_str()).collect();
    Err(format!("The font {:?} is not installed on this PC.{}", name.chars().take(60).collect::<String>(), if like.is_empty() { " Leave font out for the usual one, or ask the user for a font they have.".into() } else { format!(" Installed ones like it: {}.", like.join(", ")) }))
}
/// Where a file goes: a full path as it is; a bare name in Documents. Other relative paths are refused.
pub fn target(p: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(p.trim());
    if path.is_absolute() { return Ok(path); }
    if path.components().count() != 1 || path.file_name().is_none() || p.contains(':') { return Err("path must be a file name, or a full path such as C:\\Folder\\sign.svg.".into()); }
    Ok(crate::ui::home().join(path))
}
/// `#rrggbb` as red, green, blue.
fn colour(s: &str) -> Result<[u8; 3], String> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) { return Err("color must look like #ff8800.".into()); }
    let v = |k: usize| u8::from_str_radix(&h[k..k + 2], 16).unwrap_or(0);
    Ok([v(0), v(2), v(4)])
}
const RENUMBERED: &str = "Shape ids have changed; call get_design before using other ids.";
fn r2(v: f64) -> f64 { (v * 100.0).round() / 100.0 }
fn box_of(b: [f64; 4]) -> Value { json!(b.map(r2)) }

/// Carries out one of these tools; None if `tool` is not one of them.
pub fn run(ed: &mut Editor, tool: &str, a: &Value, layer: usize, bed: (f64, f64)) -> Option<Result<(Value, String), String>> {
    if !TOOLS.contains(&tool) { return None; }
    let from = ed.undo_steps();
    let r = go(ed, tool, a, layer, bed);
    if tool != "undo_change" { ed.one_step(from); }
    Some(r)
}

fn go(ed: &mut Editor, tool: &str, a: &Value, layer: usize, bed: (f64, f64)) -> Result<(Value, String), String> {
    match tool {
        "change_shapes" => change(ed, a),
        "copy_shapes" => copy(ed, a),
        "combine_shapes" => {
            let ids = ids_of(ed, a)?;
            let how = word(a, "how", &["join", "cut_out", "overlap"])?.ok_or("how is missing (join, cut_out or overlap).")?;
            if ids.len() < 2 { return Err("ids needs two or more shapes.".into()); }
            if let Some(i) = ids.iter().find(|&&i| !ed.is_closed(i)) { return Err(format!("Shape {i} is a picture or an open line, so it cannot be combined. Only closed shapes can.")); }
            ed.sel = ids.clone();
            ed.combine(match how { "join" => Bool::Union, "cut_out" => Bool::Subtract, _ => Bool::Intersect })?;
            let id = ed.doc.objs.len() - 1;
            Ok((json!({ "id": id, "box_mm": box_of(ed.doc.objs[id].bounds()), "note": RENUMBERED }), match how { "join" => format!("joined {} shapes into one", ids.len()), "cut_out" => format!("cut {} shape(s) out of another", ids.len() - 1), _ => format!("kept the overlap of {} shapes", ids.len()) }))
        }
        "outline_shapes" => {
            let ids = ids_of(ed, a)?;
            let d = maybe(a, "distance", -1000.0, 1000.0)?.filter(|d| *d != 0.0).ok_or("distance is missing (mm, not 0).")?;
            let corner = if word(a, "corners", &["round", "sharp"])? == Some("sharp") { Corner::Sharp } else { Corner::Round };
            let l = match a.get("layer") { None | Some(Value::Null) => None, _ => Some(layer_of(a, layer)?) };
            let gone = flag(a, "delete_original");
            ed.sel = ids;
            let n = ed.offset(d, false, corner, gone)?;
            let new: Vec<usize> = (ed.doc.objs.len() - n..ed.doc.objs.len()).collect();
            if let Some(l) = l { for &i in &new { ed.doc.objs[i].layer = l; } }
            Ok((json!({ "ids": new, "note": if gone { RENUMBERED } else { "" } }), format!("made {n} outline(s) {} mm {}", d.abs(), if d > 0.0 { "outside" } else { "inside" })))
        }
        "align_shapes" => align(ed, a, bed),
        "group_shapes" => {
            let ids = ids_of(ed, a)?;
            let on = a.get("group").and_then(|v| v.as_bool()).ok_or("group is missing (true or false).")?;
            if on && ids.len() < 2 { return Err("ids needs two or more shapes to group.".into()); }
            ed.sel = ids.clone();
            if on { ed.group(); } else { ed.ungroup(); }
            Ok((json!({ "shapes": ids.len(), "grouped": on }), format!("{} {} shape(s)", if on { "grouped" } else { "ungrouped" }, ids.len())))
        }
        "add_polygon" => {
            let (x, y, d, l) = (place(a, "centre_x")?, place(a, "centre_y")?, size(a, "diameter")?, layer_of(a, layer)?);
            let n = count(a, "sides", 3, 100)?.ok_or("sides is missing (3 to 100).")?;
            let inner = maybe(a, "inner_percent", 5.0, 95.0)?.unwrap_or(50.0);
            let star = flag(a, "star");
            ed.add(new_obj(if star { Kind::Star { n, r: d / 2.0, inner: d / 2.0 * inner / 100.0 } } else { Kind::Polygon { n, r: d / 2.0 } }, [1.0, 0.0, 0.0, 1.0, x, y], l));
            Ok((json!({ "id": ed.doc.objs.len() - 1 }), format!("added a {n}-{} {d} mm across on layer {l:02}", if star { "pointed star" } else { "sided shape" })))
        }
        "change_text" => text(ed, a),
        "text_on_line" => {
            let (t, l) = (free(ed, a, "text_id")?, one(ed, a, "line_id")?);
            if !matches!(ed.doc.objs[t].kind, Kind::Text { .. }) { return Err(format!("Shape {t} is not text.")); }
            if matches!(ed.doc.objs[l].kind, Kind::Image { .. } | Kind::Text { .. }) { return Err(format!("Shape {l} is not a line or shape that text can follow.")); }
            let at = maybe(a, "distance", -100_000.0, 100_000.0)?.unwrap_or(0.0);
            let gap = maybe(a, "gap", -1000.0, 1000.0)?.unwrap_or(0.0);
            ed.sel = vec![t, l];
            ed.text_on_path(at, flag(a, "inside"), gap)?;
            let id = ed.doc.objs.len() - 1;
            Ok((json!({ "id": id, "box_mm": box_of(ed.doc.objs[id].bounds()), "note": RENUMBERED }), "put text along a line".into()))
        }
        "trace_picture" => trace(ed, a, layer),
        "export_file" => export(ed, a),
        _ => {
            if !ed.can_undo() { return Err("There is nothing to undo.".into()); }
            ed.undo();
            ed.changed = true;
            Ok((json!({ "undone": 1, "shape_count": ed.doc.objs.len(), "note": RENUMBERED }), "undid the last change".into()))
        }
    }
}

fn change(ed: &mut Editor, a: &Value) -> Result<(Value, String), String> {
    let ids = ids_of(ed, a)?;
    let (nw, nh) = (maybe(a, "width", 0.01, 100_000.0)?, maybe(a, "height", 0.01, 100_000.0)?);
    let pct = maybe(a, "scale_percent", 0.1, 100_000.0)?;
    let turn = maybe(a, "rotate", -3600.0, 3600.0)?;
    let flip = word(a, "mirror", &["left_right", "top_bottom"])?;
    let to = (maybe(a, "centre_x", -1_000_000.0, 1_000_000.0)?, maybe(a, "centre_y", -1_000_000.0, 1_000_000.0)?);
    if pct.is_some() && (nw.is_some() || nh.is_some()) { return Err("Give scale_percent, or width and height, not both.".into()); }
    if nw.is_none() && nh.is_none() && pct.is_none() && turn.is_none() && flip.is_none() && to == (None, None) { return Err("Nothing to change: give width, height, scale_percent, rotate, mirror, centre_x or centre_y.".into()); }
    ed.sel = ids.clone();
    let b = ed.bounds().ok_or("Those shapes have no size.")?;
    let (w, h, c) = (b[2] - b[0], b[3] - b[1], ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0));
    // A straight line has no width (or height) that could be changed.
    if (nw.is_some() && w < 1e-6) || (nh.is_some() && h < 1e-6) { return Err(format!("The block is {} x {} mm, so that side cannot be resized. Use the other one, or scale_percent.", r2(w), r2(h))); }
    let (mut sx, mut sy) = match (nw, nh, pct) {
        (Some(x), Some(y), _) => (x / w, y / h),
        (Some(x), None, _) => (x / w, x / w),
        (None, Some(y), _) => (y / h, y / h),
        (None, None, p) => { let k = p.unwrap_or(100.0) / 100.0; (k, k) }
    };
    if !(sx.is_finite() && sy.is_finite()) || w * sx > 100_001.0 || h * sy > 100_001.0 { return Err("That would be bigger than 100000 mm.".into()); }
    // The editor refuses sizes that squash a shape to nothing.
    if sx * sy < 1e-8 { return Err("That would be too small.".into()); }
    match flip { Some("left_right") => sx = -sx, Some(_) => sy = -sy, None => {} }
    let (s, k) = turn.unwrap_or(0.0).to_radians().sin_cos();
    ed.keep();
    ed.transform(&about(c, mul(&[k, s, -s, k, 0.0, 0.0], &[sx, 0.0, 0.0, sy, 0.0, 0.0])));
    if to != (None, None) {
        let q = ed.bounds().unwrap_or(b);
        ed.transform(&[1.0, 0.0, 0.0, 1.0, to.0.map_or(0.0, |x| x - (q[0] + q[2]) / 2.0), to.1.map_or(0.0, |y| y - (q[1] + q[3]) / 2.0)]);
    }
    let q = ed.bounds().unwrap_or(b);
    let mut did = vec![];
    if nw.is_some() || nh.is_some() || pct.is_some() { did.push("resized"); }
    if flip.is_some() { did.push("mirrored"); }
    if turn.is_some() { did.push("turned"); }
    if to != (None, None) { did.push("placed"); }
    Ok((json!({ "shapes": ids.len(), "box_mm": box_of(q) }), format!("{} {} shape(s), now {} x {} mm", did.join(", "), ids.len(), r2(q[2] - q[0]), r2(q[3] - q[1]))))
}

fn copy(ed: &mut Editor, a: &Value) -> Result<(Value, String), String> {
    let ids = ids_of(ed, a)?;
    let (cols, rows, n) = (count(a, "columns", 1, 1000)?, count(a, "rows", 1, 1000)?, count(a, "count", 2, 1000)?);
    let gap = (maybe(a, "gap_x", -10_000.0, 10_000.0)?.unwrap_or(2.0), maybe(a, "gap_y", -10_000.0, 10_000.0)?.unwrap_or(2.0));
    let before = ed.doc.objs.len();
    let grid = cols.is_some() || rows.is_some();
    if grid == n.is_some() { return Err("Give columns and rows for a grid, or count with around_x and around_y for a circle.".into()); }
    let all = if grid { cols.unwrap_or(1) as u64 * rows.unwrap_or(1) as u64 } else { n.unwrap_or(0) as u64 };
    if all < 2 { return Err("That makes no copies: columns times rows must be 2 or more.".into()); }
    if all * ids.len() as u64 > COPIES { return Err(format!("That would make more than {COPIES} shapes.")); }
    let mid = if grid { (0.0, 0.0) } else { (place(a, "around_x")?, place(a, "around_y")?) };
    ed.sel = ids;
    let line = if grid {
        let (c, r) = (cols.unwrap_or(1), rows.unwrap_or(1));
        ed.grid_array_with(c, r, gap, GridOpts { reverse_y: true, ..Default::default() });
        format!("copied shapes into a grid of {c} by {r}")
    } else {
        ed.circular_array(n.unwrap_or(2), mid, 0.0, 360.0, a.get("turn").and_then(|v| v.as_bool()).unwrap_or(true));
        format!("copied shapes round a circle, {all} in all")
    };
    let new: Vec<usize> = (before..ed.doc.objs.len()).collect();
    ed.sel.extend(new.iter().copied());
    Ok((json!({ "new_ids": new, "box_mm": ed.bounds().map(box_of) }), line))
}

fn align(ed: &mut Editor, a: &Value, bed: (f64, f64)) -> Result<(Value, String), String> {
    let ids = ids_of(ed, a)?;
    let part = |v: Option<&str>| v.map(|w| match w { "left" | "bottom" => 0.0, "middle" => 0.5, _ => 1.0 });
    let (x, y) = (part(word(a, "across", &["left", "middle", "right"])?), part(word(a, "up", &["bottom", "middle", "top"])?));
    let spread = word(a, "spread", &["across", "up"])?;
    let to_bed = word(a, "to", &["each_other", "bed"])? == Some("bed");
    if x.is_none() && y.is_none() && spread.is_none() { return Err("Give across, up or spread.".into()); }
    if spread.is_some() && ids.len() < 3 { return Err("spread needs three or more shapes.".into()); }
    if !to_bed && ids.len() < 2 { return Err("One shape has nothing to line up with. Give more ids, or to: bed.".into()); }
    ed.sel = ids.clone();
    if let Some(s) = spread { ed.distribute(s == "across", false); }
    if to_bed && (x.is_some() || y.is_some()) {
        let b = ed.bounds().ok_or("Those shapes have no size.")?;
        let d = |t: Option<f64>, room: f64, lo: f64, hi: f64| t.map_or(0.0, |t| (room - (hi - lo)) * t - lo);
        ed.keep();
        ed.transform(&[1.0, 0.0, 0.0, 1.0, d(x, bed.0, b[0], b[2]), d(y, bed.1, b[1], b[3])]);
    } else if x.is_some() || y.is_some() { ed.align(x, y); }
    Ok((json!({ "shapes": ids.len(), "box_mm": ed.bounds().map(box_of) }), format!("lined up {} shape(s)", ids.len())))
}

fn text(ed: &mut Editor, a: &Value) -> Result<(Value, String), String> {
    let i = free(ed, a, "id")?;
    let Kind::Text { style } = &ed.doc.objs[i].kind else { return Err(format!("Shape {i} is not text.")) };
    let was = style.clone();
    let mut s = was.clone();
    if let Some(t) = a.get("text").and_then(|v| v.as_str()) { if t.trim().is_empty() || t.chars().count() > 2000 { return Err("text must have 1 to 2000 characters.".into()); } s.text = t.into(); }
    if let Some(h) = maybe(a, "height", 0.1, 2000.0)? { s.height = h; }
    if let Some(n) = a.get("font").and_then(|v| v.as_str()) { s.font = font(n)?; }
    if let Some(b) = a.get("bold").and_then(|v| v.as_bool()) { s.bold = b; }
    if let Some(b) = a.get("italic").and_then(|v| v.as_bool()) { s.italic = b; }
    if let Some(b) = maybe(a, "bend", -360.0, 360.0)? { s.bend = b; }
    if let Some(g) = maybe(a, "letter_gap", -1000.0, 1000.0)? { s.hspace = g; }
    if s == was { return Err("Nothing to change: give a new text, height, font, bold, italic, bend or letter_gap.".into()); }
    if !s.valid() { return Err("Those text settings are not usable.".into()); }
    ed.sel = vec![i];
    ed.keep();
    let words: String = s.text.chars().take(40).collect();
    ed.doc.objs[i].kind = Kind::Text { style: s };
    Ok((json!({ "id": i, "box_mm": box_of(ed.doc.objs[i].bounds()) }), format!("changed the text {words:?}")))
}

fn trace(ed: &mut Editor, a: &Value, layer: usize) -> Result<(Value, String), String> {
    let i = one(ed, a, "id")?;
    let Kind::Image { w, h, .. } = ed.doc.objs[i].kind else { return Err(format!("Shape {i} is not a picture.")) };
    let gone = flag(a, "delete_picture");
    if gone && ed.doc.objs[i].locked { return Err(format!("Picture {i} is locked, so it cannot be deleted.")); }
    let mut s = TraceSettings { outer_only: flag(a, "outer_edges_only"), centre_line: flag(a, "centre_lines"), ..Default::default() };
    if s.outer_only && s.centre_line { return Err("Give outer_edges_only or centre_lines, not both.".into()); }
    if let Some(t) = count(a, "threshold", 1, 255)? { s.threshold = t as u8; }
    if let Some(v) = maybe(a, "smooth", 0.0, 10.0)? { s.smooth = v; }
    if let Some(v) = maybe(a, "ignore_smaller_than", 0.0, 100_000.0)? { s.ignore = v; }
    if let Some(c) = a.get("color").and_then(|v| v.as_str()) {
        let c = colour(c)?;
        if !ed.has_color(i) { return Err("That picture is grey, so it has no colours to trace. Use threshold.".into()); }
        s.by_color = Some((c, maybe(a, "color_tolerance", 0.0, 100.0)?.unwrap_or(15.0)));
    }
    s.scale = (100.0 * (TRACE_PIXELS / (w as f64 * h as f64)).sqrt()).clamp(25.0, 100.0);
    let mut l = layer_of(a, layer)?;
    ed.keep();
    // Outlines on a Picture layer would be burned as a picture, not cut.
    if ed.doc.layers[l].mode == Mode::Image { l = ed.line_layer(l); }
    let n = ed.trace(i, &s, l);
    if n == 0 { ed.undo(); return Err("Nothing was found to trace. Try a higher threshold, or another color.".into()); }
    if gone { ed.sel = vec![i]; ed.delete(); }
    let id = ed.doc.objs.len() - 1;
    ed.sel = vec![id];
    Ok((json!({ "id": id, "outlines": n, "layer": l, "box_mm": box_of(ed.doc.objs[id].bounds()), "note": if gone { RENUMBERED } else { "" } }), format!("traced a picture into {n} outline(s) on layer {l:02}")))
}

fn export(ed: &Editor, a: &Value) -> Result<(Value, String), String> {
    let path = target(a.get("path").and_then(|v| v.as_str()).ok_or("path is missing.")?)?;
    let ext = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
    if !["svg", "dxf", "pdf", "png"].contains(&ext.as_str()) { return Err("path must end in .svg, .dxf, .pdf or .png.".into()); }
    if path.exists() && !flag(a, "overwrite") { return Err(format!("{} already exists. Ask the user, then pass overwrite: true to replace it, or choose another name.", path.display())); }
    let dpi = maybe(a, "dpi", 10.0, 10_000.0)?.unwrap_or(300.0);
    let page = crate::export_pdf::area(&ed.doc, None, 2.0)?;
    let c = |i: usize| { let c = crate::ui::layer_color(i); (c.r(), c.g(), c.b()) };
    let data = match ext.as_str() {
        "svg" => crate::files::save_svg(&ed.doc, c),
        "dxf" => crate::files::save_dxf(&ed.doc),
        "pdf" => crate::export_pdf::pdf(&ed.doc, page, c),
        _ => crate::export_png::png(&ed.doc, page, dpi, flag(a, "see_through"), c)?,
    };
    crate::files::write(&path, &data)?;
    Ok((json!({ "saved": path.display().to_string() }), format!("exported the design as {}", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())))
}
