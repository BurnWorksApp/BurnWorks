//! Export the design as a PDF: one page at true size in millimetres, every shape as a vector path in its layer's
//! colour (filled where the layer fills), and pictures as pictures. Written by hand from the PDF file format's
//! published description: numbered objects, a table of where each one starts (xref), and a trailer.
//!
//! The same page area is used by the PNG export (export_png.rs): the design's box plus a margin, or the whole bed.

use crate::doc::*;
use burnworks_core::checker::Pt;
use burnworks_job::model::Mode;
use std::io::Write;

/// Points (1/72 inch) in a millimetre.
const PT: f64 = 72.0 / 25.4;
/// Line width on the page, in mm (the same as the SVG export).
const LINE: f64 = 0.1;

/// Where the export's page lies on the bed, in mm: [left, bottom, right, top].
/// `bed`: Some((width, height)) for the whole bed; None for the design's box plus `margin` mm all round.
pub fn area(d: &Doc, bed: Option<(f64, f64)>, margin: f64) -> Result<[f64; 4], String> {
    if d.objs.is_empty() { return Err("There is nothing to export yet.\n\nHow to fix it: draw or import something first, then export again.".into()); }
    if let Some((w, h)) = bed {
        if !(w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite()) { return Err("The bed size is not known.\n\nHow to fix it: choose \"Fit the design\" instead, or set the bed size in Machine Settings.".into()); }
        return Ok([0.0, 0.0, w, h]);
    }
    let b = d.objs.iter().map(|o| o.bounds()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
    if !b.iter().all(|v| v.is_finite()) || b[0] > b[2] || b[1] > b[3] { return Err("The design's size could not be worked out.\n\nHow to fix it: check for damaged shapes (Edit > Delete Duplicates, or delete and redraw the odd one), then try again.".into()); }
    let m = if margin.is_finite() { margin.clamp(0.0, 1000.0) } else { 0.0 };
    let mut a = [b[0] - m, b[1] - m, b[2] + m, b[3] + m];
    // A single straight line has no height (or width): give the page at least 1 mm each way.
    for (lo, hi) in [(0, 2), (1, 3)] { if a[hi] - a[lo] < 1.0 { let c = (a[lo] + a[hi]) / 2.0; a[lo] = c - 0.5; a[hi] = c + 0.5; } }
    Ok(a)
}

/// Whether shapes on layer `l` are filled (Fill and Outline fill engrave the inside).
pub fn fills(d: &Doc, l: usize) -> bool { d.layers.get(l).is_some_and(|x| matches!(x.mode, Mode::Fill | Mode::OffsetFill)) }

/// A picture's shades with its adjustments applied (top row first), as it looks in the design.
pub fn adjusted(w: usize, h: usize, px: &[u8], adj: &burnworks_job::model::Adjust) -> Option<Vec<u8>> {
    if w == 0 || h == 0 || px.len() != w * h { return None; }
    let mut v = px.to_vec();
    adj.apply(&mut v, w, h, 1.0);
    Some(v)
}

/// A number for the drawing commands: 4 decimals, without trailing zeros.
fn n(v: f64) -> String {
    let s = format!("{:.4}", if v.abs() < 5e-5 { 0.0 } else { v });
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-" { "0".into() } else { s.into() }
}
fn p(q: Pt) -> String { format!("{} {}", n(q.0), n(q.1)) }
fn colour(c: (u8, u8, u8)) -> String { format!("{} {} {}", n(c.0 as f64 / 255.0), n(c.1 as f64 / 255.0), n(c.2 as f64 / 255.0)) }

/// Drawing commands for one shape's outlines (in bed mm). `which`: Some(true) only closed ones, Some(false) only open.
fn outline_ops(o: &Obj, which: Option<bool>) -> String {
    let mut s = String::new();
    let want = |closed: bool| which.is_none_or(|w| w == closed);
    // Sketches keep their curves exact (arcs and smooth curves as cubic curves), as in the SVG export.
    if let Kind::Sketch { sk } = &o.kind {
        for (start, segs, closed) in sk.curves() {
            if !want(closed) { continue; }
            s += &format!("{} m\n", p(ap(&o.at, start)));
            for g in segs {
                s += &match g {
                    crate::sketch::Seg::Line(e) => format!("{} l\n", p(ap(&o.at, e))),
                    crate::sketch::Seg::Cubic(c1, c2, e) => format!("{} {} {} c\n", p(ap(&o.at, c1)), p(ap(&o.at, c2)), p(ap(&o.at, e))),
                };
            }
            if closed { s += "h\n"; }
        }
        return s;
    }
    for path in o.outlines() {
        if path.pts.len() < 2 || !want(path.closed) { continue; }
        for (i, q) in path.pts.iter().enumerate() { s += &format!("{} {}\n", p(*q), if i == 0 { "m" } else { "l" }); }
        if path.closed { s += "h\n"; }
    }
    s
}

/// The design as a one-page PDF. `area` is the page on the bed in mm (see `area`); `color` gives each layer's colour.
pub fn pdf(d: &Doc, area: [f64; 4], color: impl Fn(usize) -> (u8, u8, u8)) -> Vec<u8> {
    let (w, h) = ((area[2] - area[0]).max(0.01), (area[3] - area[1]).max(0.01));
    // Everything is drawn in bed millimetres; this first command turns them into points on the page.
    let mut c = format!("q\n{:.9} 0 0 {:.9} {} {} cm\n1 J 1 j {} w\n", PT, PT, n(-area[0] * PT), n(-area[1] * PT), n(LINE));
    let mut pics: Vec<Vec<u8>> = vec![];
    for o in &d.objs {
        if let Kind::Image { w: pw, h: ph, px, adj, .. } = &o.kind {
            let Some(v) = adjusted(*pw, *ph, px, adj) else { continue };
            // The picture fills a 1 x 1 square: stretch it to its pixels, centred, then place it like the shape.
            let m = mul(&o.at, &[*pw as f64, 0.0, 0.0, *ph as f64, -(*pw as f64) / 2.0, -(*ph as f64) / 2.0]);
            if !m.iter().all(|x| x.is_finite()) { continue; }
            pics.push(picture_object(*pw, *ph, &v));
            c += &format!("q {} {} {} {} {} {} cm /Im{} Do Q\n", n(m[0]), n(m[1]), n(m[2]), n(m[3]), n(m[4]), n(m[5]), pics.len());
            continue;
        }
        let col = colour(color(o.layer));
        if fills(d, o.layer) {
            let closed = outline_ops(o, Some(true));
            if !closed.is_empty() { c += &format!("{col} rg\n{closed}f*\n"); }
            let open = outline_ops(o, Some(false));
            if !open.is_empty() { c += &format!("{col} RG\n{open}S\n"); }
        } else {
            let all = outline_ops(o, None);
            if !all.is_empty() { c += &format!("{col} RG\n{all}S\n"); }
        }
    }
    c += "Q\n";

    // Objects: 1 catalogue, 2 page list, 3 page, 4 drawing, 5 information, then one per picture.
    let mut objs: Vec<Vec<u8>> = vec![];
    objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    objs.push(b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec());
    let xo: String = (0..pics.len()).map(|k| format!("/Im{} {} 0 R ", k + 1, k + 6)).collect();
    objs.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Contents 4 0 R /Resources << /ProcSet [/PDF /ImageC] /XObject << {xo}>> >> >>", n(w * PT), n(h * PT)).into_bytes());
    objs.push(stream("", &zip(c.as_bytes())));
    objs.push(format!("<< /Producer (BurnWorks {}) /Title (Design, {} x {} mm) >>", env!("CARGO_PKG_VERSION"), n(w), n(h)).into_bytes());
    objs.extend(pics);
    file(&objs, 5)
}

/// Packs bytes the way PDF's FlateDecode unpacks them.
fn zip(b: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
    let _ = e.write_all(b);
    e.finish().unwrap_or_default()
}
fn stream(dict: &str, packed: &[u8]) -> Vec<u8> {
    let mut v = format!("<< {dict}/Filter /FlateDecode /Length {} >>\nstream\n", packed.len()).into_bytes();
    v.extend(packed);
    v.extend(b"\nendstream");
    v
}
/// A picture object: shades of gray as RGB, packed.
fn picture_object(w: usize, h: usize, shade: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::ZlibEncoder::new(Vec::with_capacity(shade.len() / 4), flate2::Compression::default());
    let mut row = Vec::with_capacity(w * 3);
    for r in shade.chunks(w) { row.clear(); for &g in r { row.extend([g, g, g]); } let _ = e.write_all(&row); }
    let packed = e.finish().unwrap_or_default();
    stream(&format!("/Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 "), &packed)
}

/// The whole file: header, objects numbered from 1, the table of where each starts, and the trailer.
fn file(objs: &[Vec<u8>], info: usize) -> Vec<u8> {
    // The second line's high bytes tell programs the file holds binary data.
    let mut f = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut at = Vec::with_capacity(objs.len());
    for (k, o) in objs.iter().enumerate() {
        at.push(f.len());
        f.extend(format!("{} 0 obj\n", k + 1).as_bytes());
        f.extend(o);
        f.extend(b"\nendobj\n");
    }
    let x = f.len();
    // Each line of the table is exactly 20 bytes, ending in a space and a line feed.
    f.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for a in at { f.extend(format!("{a:010} 00000 n \n").as_bytes()); }
    f.extend(format!("trailer\n<< /Size {} /Root 1 0 R /Info {info} 0 R >>\nstartxref\n{x}\n%%EOF\n", objs.len() + 1).as_bytes());
    f
}
