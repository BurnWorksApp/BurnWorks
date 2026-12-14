//! STL footprint: the outline of a 3D model seen from straight above (its "shadow" on the bed), for tray and
//! drawer shapes made for 3D printing. Reads binary and text STL files.

use burnworks_core::checker::Pt;

/// Triangles in mm.
pub fn triangles(data: &[u8]) -> Result<Vec<[[f64; 3]; 3]>, String> {
    let text = data.len() >= 5 && data[..5].eq_ignore_ascii_case(b"solid") && std::str::from_utf8(&data[..data.len().min(2000)]).is_ok_and(|s| s.contains("facet"));
    let mut out = vec![];
    if text {
        let s = String::from_utf8_lossy(data);
        let mut v: Vec<[f64; 3]> = vec![];
        for line in s.lines() {
            let mut w = line.split_whitespace();
            if w.next() == Some("vertex") {
                let n: Vec<f64> = w.filter_map(|x| x.parse().ok()).collect();
                if n.len() != 3 { return Err("The STL file has a broken vertex line.\n\nHow to fix it: export the model again from the program that made it.".into()); }
                v.push([n[0], n[1], n[2]]);
                if v.len() == 3 { out.push([v[0], v[1], v[2]]); v.clear(); }
            }
        }
    } else {
        if data.len() < 84 { return Err("That STL file is too short to be a 3D model.\n\nHow to fix it: export the model again from the program that made it.".into()); }
        let n = u32::from_le_bytes([data[80], data[81], data[82], data[83]]) as usize;
        if data.len() < 84 + n * 50 { return Err(format!("The STL file says it has {n} triangles but is cut short.\n\nHow to fix it: copy or download the file again (it is incomplete).")); }
        let f = |o: usize| f32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]) as f64;
        for i in 0..n {
            let o = 84 + 50 * i + 12;
            out.push([[f(o), f(o + 4), f(o + 8)], [f(o + 12), f(o + 16), f(o + 20)], [f(o + 24), f(o + 28), f(o + 32)]]);
        }
    }
    if out.is_empty() { return Err("The STL file has no triangles in it.\n\nHow to fix it: export the model again from the program that made it.".into()); }
    if out.iter().flatten().flatten().any(|v| !v.is_finite() || v.abs() > 100_000.0) { return Err("The STL file has invalid numbers in it.\n\nHow to fix it: export the model again from the program that made it.".into()); }
    Ok(out)
}

/// The outside outline of the model seen from above, in mm, with the model's own X and Y (0.1 mm detail).
/// Holes through the model are kept as inner outlines when `holes` is set.
pub fn footprint(data: &[u8], holes: bool) -> Result<Vec<Vec<Pt>>, String> {
    let tris = triangles(data)?;
    let b = tris.iter().flatten().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]);
    let mut mm = (((b[2] - b[0]) * (b[3] - b[1]) / 25_000_000.0).sqrt()).max(0.1);
    // Each triangle fills the pixels of its own box; many big overlapping triangles would mean billions of pixel
    // tests (the program would seem to hang), so the detail is lowered until the work is at most about 300 million.
    let boxes: f64 = tris.iter().map(|t| { let (x0, x1) = (t[0][0].min(t[1][0]).min(t[2][0]), t[0][0].max(t[1][0]).max(t[2][0])); let (y0, y1) = (t[0][1].min(t[1][1]).min(t[2][1]), t[0][1].max(t[1][1]).max(t[2][1])); (x1 - x0 + 2.0 * mm) * (y1 - y0 + 2.0 * mm) }).sum();
    let work = boxes / (mm * mm);
    if work > 3e8 { mm *= (work / 3e8).sqrt(); }
    let pad = 2usize;
    let (w, h) = (((b[2] - b[0]) / mm).ceil() as usize + 2 * pad, ((b[3] - b[1]) / mm).ceil() as usize + 2 * pad);
    if w < 3 || h < 3 { return Err("The model is too small to outline.\n\nHow to fix it: scale the model up in the program that made it (STL sizes are read as millimetres).".into()); }
    // Fill every triangle's shadow (pixel centres inside it). Row 0 is the top (largest Y).
    let mut light = vec![255u8; w * h];
    let to = |p: &[f64; 3]| ((p[0] - b[0]) / mm + pad as f64, (b[3] - p[1]) / mm + pad as f64);
    for t in &tris {
        let (a, c, d) = (to(&t[0]), to(&t[1]), to(&t[2]));
        let area = (c.0 - a.0) * (d.1 - a.1) - (d.0 - a.0) * (c.1 - a.1);
        if area.abs() < 1e-9 { continue; } // a wall seen edge-on
        let (x0, x1) = (a.0.min(c.0).min(d.0).floor().max(0.0) as usize, (a.0.max(c.0).max(d.0).ceil() as usize).min(w - 1));
        let (y0, y1) = (a.1.min(c.1).min(d.1).floor().max(0.0) as usize, (a.1.max(c.1).max(d.1).ceil() as usize).min(h - 1));
        for y in y0..=y1 { for x in x0..=x1 {
            let p = (x as f64 + 0.5, y as f64 + 0.5);
            let e = |u: (f64, f64), v: (f64, f64)| (v.0 - u.0) * (p.1 - u.1) - (p.0 - u.0) * (v.1 - u.1);
            let (k1, k2, k3) = (e(a, c), e(c, d), e(d, a));
            let s = area.signum();
            if k1 * s >= -1e-9 && k2 * s >= -1e-9 && k3 * s >= -1e-9 { light[y * w + x] = 0; }
        } }
    }
    let rings = burnworks_job::picture::trace(&light, w, h, &burnworks_job::picture::TraceSettings { threshold: 128, smooth: 0.0, ignore: 25.0, tolerance: 0.3, centre_line: false, ..Default::default() });
    // Picture units are centred on the picture, y up; back to the model's mm.
    let back = |p: Pt| ((p.0 + w as f64 / 2.0 - pad as f64) * mm + b[0], (p.1 - h as f64 / 2.0 + pad as f64) * mm + b[3]);
    let mut out: Vec<Vec<Pt>> = rings.into_iter().map(|r| r.0.into_iter().map(back).collect()).collect();
    let area = |p: &Vec<Pt>| ((0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a.0 * b.1 - b.0 * a.1 }).sum::<f64>() / 2.0).abs();
    out.sort_by(|a, b| area(b).total_cmp(&area(a)));
    if !holes { out.truncate(1); }
    if out.is_empty() { return Err("No outline could be found in that model.\n\nHow to fix it: try another height, or check the model is a closed solid.".into()); }
    Ok(out)
}

/// The model cut straight across at height `z` mm above its lowest point: closed outlines in mm (the walls'
/// outsides and insides at that height). Useful for the inside of a cup or bin just above its floor.
pub fn slice(data: &[u8], z: f64) -> Result<Vec<Vec<Pt>>, String> {
    let tris = triangles(data)?;
    let z0 = tris.iter().flatten().map(|p| p[2]).fold(f64::MAX, f64::min);
    let h = z0 + z + 1e-7; // never exactly on a vertex
    let key = |p: Pt| ((p.0 * 1e4).round() as i64, (p.1 * 1e4).round() as i64);
    let mut segs: Vec<(Pt, Pt)> = vec![];
    for t in &tris {
        let mut pts = vec![];
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if (a[2] - h) * (b[2] - h) < 0.0 { let f = (h - a[2]) / (b[2] - a[2]); pts.push((a[0] + f * (b[0] - a[0]), a[1] + f * (b[1] - a[1]))); }
        }
        if pts.len() == 2 && key(pts[0]) != key(pts[1]) { segs.push((pts[0], pts[1])); }
    }
    if segs.is_empty() { return Err(format!("Nothing of the model is at {z} mm above its bottom.\n\nHow to fix it: choose a height between 0 and the model's height.")); }
    // Join the pieces end to end into loops.
    let mut by_start: std::collections::HashMap<(i64, i64), Vec<usize>> = Default::default();
    for (i, s) in segs.iter().enumerate() { by_start.entry(key(s.0)).or_default().push(i); by_start.entry(key(s.1)).or_default().push(i); }
    let mut used = vec![false; segs.len()];
    let mut out = vec![];
    for s0 in 0..segs.len() {
        if used[s0] { continue; }
        used[s0] = true;
        let mut ring = vec![segs[s0].0, segs[s0].1];
        loop {
            let end = key(*ring.last().unwrap());
            if end == key(ring[0]) { ring.pop(); break; }
            let Some(&n) = by_start.get(&end).and_then(|v| v.iter().find(|&&i| !used[i])) else { break };
            used[n] = true;
            let s = segs[n];
            ring.push(if key(s.0) == end { s.1 } else { s.0 });
        }
        if ring.len() >= 3 { out.push(burnworks_job::picture::simplify_closed(&ring, 0.02)); }
    }
    out.retain(|r| r.len() >= 3);
    out.sort_by(|a, b| area(b).total_cmp(&area(a)));
    Ok(out)
}
fn area(p: &[Pt]) -> f64 { ((0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a.0 * b.1 - b.0 * a.1 }).sum::<f64>() / 2.0).abs() }
