//! Camera lens calibration: finds the lens correction (the same setting as the "Lens correction" slider) from a
//! photo of a grid of dots, such as the lens grid BurnWorks adds to the design for burning on scrap.
//!
//! How: the dark round dots are found and their middles measured. A straight row of evenly spaced dots stays
//! straight in a photo taken at an angle (perspective keeps lines straight) but bends with a wide-angle lens. So
//! for each dot, its two neighbours on opposite sides are found once, and the lens correction that puts every dot
//! back on the line through its two neighbours is the answer.

use burnworks_core::checker::Pt;

/// The corrected-photo point for a raw-photo point: the inverse of `camera::distort` (found by repeating it).
pub fn undistort(p: Pt, w: usize, h: usize, k1: f64) -> Pt {
    // distort moves a point at (normalised) radius r to r (1 - k1 r²) along the same line from the middle, so
    // the radius is found by halving the gap; a point past the lens's turning point goes to the turning point.
    let c = (w as f64 / 2.0, h as f64 / 2.0);
    let n = c.0.hypot(c.1).max(1.0);
    let (dx, dy) = ((p.0 - c.0) / n, (p.1 - c.1) / n);
    let rd = dx.hypot(dy);
    if rd < 1e-12 || k1.abs() < 1e-12 { return p; }
    let g = |r: f64| r * (1.0 - k1 * r * r);
    let (mut lo, mut hi) = if k1 < 0.0 { (0.0, rd) } else {
        let top = (1.0 / (3.0 * k1)).sqrt();
        if g(top) <= rd { (top, top) } else { (rd, top) }
    };
    for _ in 0..60 { let m = (lo + hi) / 2.0; if g(m) < rd { lo = m; } else { hi = m; } }
    let ru = (lo + hi) / 2.0;
    (c.0 + dx / rd * ru * n, c.1 + dy / rd * ru * n)
}
/// The middles of the dark round dots in a grey photo (top row first), in pixels.
pub fn find_dots(w: usize, h: usize, px: &[u8]) -> Vec<Pt> {
    if w * h == 0 || px.len() < w * h { return vec![]; }
    // Dark: below the middle of the darkest and lightest tenth of the photo.
    let mut hist = [0usize; 256];
    for &v in &px[..w * h] { hist[v as usize] += 1; }
    let at = |f: f64| { let goal = (f * (w * h) as f64) as usize; let mut s = 0; for (k, &c) in hist.iter().enumerate() { s += c; if s > goal { return k as f64; } } 255.0 };
    let (lo, hi) = (at(0.05), at(0.95));
    if hi - lo < 30.0 { return vec![]; }
    let cut = ((lo + hi) / 2.0) as u8;
    let mut seen = vec![false; w * h];
    let mut blobs: Vec<(f64, f64, usize, [usize; 4])> = vec![];
    let mut stack = vec![];
    for start in 0..w * h {
        if seen[start] || px[start] >= cut { continue; }
        seen[start] = true; stack.push(start);
        let (mut sx, mut sy, mut n, mut bb) = (0.0, 0.0, 0usize, [usize::MAX, usize::MAX, 0, 0]);
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            sx += x as f64; sy += y as f64; n += 1;
            bb = [bb[0].min(x), bb[1].min(y), bb[2].max(x), bb[3].max(y)];
            for (dx, dy) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)] {
                let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 { continue; }
                let j = ny as usize * w + nx as usize;
                if !seen[j] && px[j] < cut { seen[j] = true; stack.push(j); }
            }
        }
        blobs.push((sx / n as f64 + 0.5, sy / n as f64 + 0.5, n, bb));
    }
    // Round, and about the size most dots are (the photo's edges, shadows and text are left out).
    let round: Vec<&(f64, f64, usize, [usize; 4])> = blobs.iter().filter(|b| {
        let (bw, bh) = ((b.3[2] - b.3[0] + 1) as f64, (b.3[3] - b.3[1] + 1) as f64);
        b.2 >= 6 && bw / bh < 1.8 && bh / bw < 1.8 && b.2 as f64 / (bw * bh) > 0.5 && b.3[0] > 0 && b.3[1] > 0 && b.3[2] + 1 < w && b.3[3] + 1 < h
    }).collect();
    if round.is_empty() { return vec![]; }
    let mut sizes: Vec<usize> = round.iter().map(|b| b.2).collect();
    sizes.sort_unstable();
    let med = sizes[sizes.len() / 2] as f64;
    round.into_iter().filter(|b| (b.2 as f64) > med * 0.35 && (b.2 as f64) < med * 3.0).map(|b| (b.0, b.1)).collect()
}

/// For each dot, its nearest neighbours on opposite sides (a dot in the middle of a row has a pair across and a
/// pair down): (left, middle, right) index triples.
pub fn triples(d: &[Pt]) -> Vec<(usize, usize, usize)> {
    let mut out = vec![];
    for (i, &p) in d.iter().enumerate() {
        let mut near: Vec<(f64, usize)> = d.iter().enumerate().filter(|(j, _)| *j != i).map(|(j, q)| ((q.0 - p.0).hypot(q.1 - p.1), j)).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(8);
        let Some(&(d0, _)) = near.first() else { continue };
        let near: Vec<usize> = near.into_iter().filter(|n| n.0 < d0 * 1.6).map(|n| n.1).collect();
        for (k, &a) in near.iter().enumerate() {
            for &b in &near[k + 1..] {
                let (u, v) = ((d[a].0 - p.0, d[a].1 - p.1), (d[b].0 - p.0, d[b].1 - p.1));
                let cos = (u.0 * v.0 + u.1 * v.1) / (u.0.hypot(u.1) * v.0.hypot(v.1));
                let even = (u.0.hypot(u.1) / v.0.hypot(v.1) - 1.0).abs() < 0.3;
                if cos < -0.985 && even && !out.contains(&(b, i, a)) { out.push((a, i, b)); }
            }
        }
    }
    out
}

/// How far, on average, the dots are off the lines through their neighbours after correcting with `k1` (pixels).
pub fn bend(d: &[Pt], t: &[(usize, usize, usize)], w: usize, h: usize, k1: f64) -> f64 {
    if t.is_empty() { return f64::MAX; }
    let u: Vec<Pt> = d.iter().map(|&p| undistort(p, w, h, k1)).collect();
    t.iter().map(|&(a, m, b)| {
        let (p, q, r) = (u[a], u[m], u[b]);
        let (dx, dy) = (r.0 - p.0, r.1 - p.1);
        let l = dx.hypot(dy).max(1e-9);
        ((q.0 - p.0) * dy - (q.1 - p.1) * dx).abs() / l
    }).sum::<f64>() / t.len() as f64
}

/// The lens correction that straightens the grid in the photo, with how far off the dots were before and after
/// (pixels). An error when too few dots are found.
pub fn calibrate(w: usize, h: usize, px: &[u8]) -> Result<(f64, f64, f64, usize), String> {
    let d = find_dots(w, h, px);
    let t = triples(&d);
    if d.len() < 12 || t.len() < 8 {
        return Err(format!("Found only {} dot(s) in rows in the photo.\n\nHow to fix it: burn the lens grid (Add the lens grid to the design) on light scrap, light it evenly, and take the photo so the whole grid fills most of the picture.", d.len()));
    }
    // The best setting in the slider's range: a coarse look, then golden-section search round the best.
    let f = |k: f64| bend(&d, &t, w, h, k);
    let mut best = (0.0, f(0.0));
    for i in -20..=20 { let k = i as f64 * 0.025; let v = f(k); if v < best.1 { best = (k, v); } }
    let (mut a, mut b) = ((best.0 - 0.025).max(-0.5), (best.0 + 0.025).min(0.5));
    let g = 0.618_033_988_75;
    for _ in 0..40 {
        let (c, e) = (b - g * (b - a), a + g * (b - a));
        if f(c) < f(e) { b = e; } else { a = c; }
    }
    let k = ((a + b) / 2.0 * 1000.0).round() / 1000.0;
    Ok((k, f(0.0), f(k), d.len()))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A photo of a 9 x 7 grid of dots taken through a lens with correction `k1` (the photo is bent; correcting by
    /// `k1` straightens it), slightly turned.
    pub(crate) fn photo(k1: f64) -> (usize, usize, Vec<u8>) {
        let (w, h) = (360usize, 280usize);
        let dots: Vec<Pt> = (0..7).flat_map(|r| (0..9).map(move |c| (40.0 + c as f64 * 35.0 + r as f64 * 1.5, 35.0 + r as f64 * 35.0 - c as f64 * 1.0))).collect();
        let px = (0..w * h).map(|i| {
            let q = undistort(((i % w) as f64 + 0.5, (i / w) as f64 + 0.5), w, h, k1);
            if dots.iter().any(|d| (d.0 - q.0).hypot(d.1 - q.1) < 7.0) { 30 } else { 220 }
        }).collect();
        (w, h, px)
    }

    #[test]
    fn undistort_undoes_distort() {
        for k in [-0.3, 0.0, 0.2, 0.45] {
            let p = (240.0, 110.0);
            let q = crate::ui::camera::distort(undistort(p, 360, 280, k), 360, 280, k);
            assert!((q.0 - p.0).abs() < 1e-6 && (q.1 - p.1).abs() < 1e-6, "k {k}: {q:?}");
        }
    }

    /// The lens correction is found for barrel and pincushion lenses, and a straight photo needs none.
    #[test]
    fn finds_the_lens_correction_from_a_dot_grid() {
        for k in [0.2, -0.15, 0.0] {
            let (w, h, px) = photo(k);
            let (found, before, after, n) = calibrate(w, h, &px).unwrap();
            assert_eq!(n, 63, "all 63 dots found");
            assert!((found - k).abs() < 0.03, "lens {k}: found {found}");
            assert!(after <= before + 1e-9 && after < 0.3, "straighter after: {before} -> {after}");
        }
        // A plain photo has no grid.
        assert!(calibrate(100, 80, &vec![200; 8000]).is_err());
    }
}
