//! Measurements while drawing a shape: width and height beside its sides, a circle's diameter and radius, a
//! polygon's side and radius, a star's outer and inner radius. Language-free marks (Ø, r) so every language reads
//! them. Settings > Show measurements while drawing shapes turns them off.
use super::*;

/// Where a measurement goes.
#[derive(Debug, Clone, PartialEq)]
pub enum Place {
    /// Above the shape's top edge, centred.
    Above,
    /// Right of the shape's right edge, halfway up.
    Right,
    /// On a line drawn from `a` to `b` (a radius), beside its middle.
    OnLine(Pt, Pt),
    /// Outside the edge from `a` to `b`, away from the shape's middle.
    Edge(Pt, Pt),
}

/// The measurements of a shape being drawn (not turned or stretched yet), in the order they are drawn.
pub fn measures(o: &Obj) -> Vec<(String, Place)> {
    let c = (o.at[4], o.at[5]);
    let len = units::len_text;
    let pts = o.outlines().first().map(|p| p.pts.clone()).unwrap_or_default();
    match &o.kind {
        Kind::Ellipse { rx, ry } if (rx - ry).abs() < 1e-9 => {
            // A circle: the diameter above it, the radius on a line from its middle.
            vec![(format!("Ø {}", len(rx * 2.0)), Place::Above), (format!("r {}", len(*rx)), Place::OnLine(c, (c.0 + rx, c.1)))]
        }
        Kind::Rect { w, h, .. } => vec![(len(*w), Place::Above), (len(*h), Place::Right)],
        Kind::Ellipse { rx, ry } => vec![(len(rx * 2.0), Place::Above), (len(ry * 2.0), Place::Right)],
        Kind::Polygon { n, r } if pts.len() >= 2 => {
            let side = 2.0 * r * (std::f64::consts::PI / *n as f64).sin();
            let b = o.bounds();
            vec![(len(b[2] - b[0]), Place::Above), (len(b[3] - b[1]), Place::Right), (len(side), Place::Edge(pts[0], pts[1])), (format!("r {}", len(*r)), Place::OnLine(c, pts[0]))]
        }
        Kind::Star { r, inner, .. } if pts.len() >= 2 => {
            let b = o.bounds();
            vec![(len(b[2] - b[0]), Place::Above), (len(b[3] - b[1]), Place::Right), (format!("r {}", len(*r)), Place::OnLine(c, pts[0])), (format!("r {}", len(r * inner)), Place::OnLine(c, pts[1]))]
        }
        _ => {
            let b = o.bounds();
            if !(b[2] > b[0] && b[3] > b[1]) { return vec![]; }
            let mut v = vec![(len(b[2] - b[0]), Place::Above), (len(b[3] - b[1]), Place::Right)];
            // Two stars over each other: their radius too.
            if let Kind::Multi { paths } = &o.kind { if let Some(p) = paths.first().and_then(|p| p.0.first()) { let q = (c.0 + p.0, c.1 + p.1); v.push((format!("r {}", len((p.0).hypot(p.1))), Place::OnLine(c, q))); } }
            v
        }
    }
}

/// A dark box with white text, its middle at `mid`.
fn tag(pa: &egui::Painter, mid: Pos2, g: std::sync::Arc<egui::Galley>) {
    let rr = Rect::from_center_size(mid, g.size()).expand(3.0);
    pa.rect_filled(rr, 3.0, Color32::from_black_alpha(190));
    pa.galley(rr.min + Vec2::splat(3.0), g, Color32::WHITE);
}

impl App {
    /// Draws the measurements of the shape being drawn.
    pub(super) fn shape_measures_draw(&self, pa: &egui::Painter, to: &dyn Fn(Pt) -> Pos2, o: &Obj) {
        if !self.prefs.shape_measure { return; }
        let b = o.bounds();
        let (p, q) = (to((b[0], b[1])), to((b[2], b[3])));
        let sr = Rect::from_two_pos(p, q);
        // Too small on screen to read beside it.
        if sr.width().max(sr.height()) < 6.0 { return; }
        let c = to((o.at[4], o.at[5]));
        let gap = 8.0;
        for (t, at) in measures(o) {
            let g = pa.layout_no_wrap(t, egui::FontId::proportional(13.0), Color32::WHITE);
            let sz = g.size() + Vec2::splat(6.0);
            let mid = match at {
                Place::Above => Pos2::new(sr.center().x, sr.top() - gap - sz.y / 2.0),
                Place::Right => Pos2::new(sr.right() + gap + sz.x / 2.0, sr.center().y),
                Place::OnLine(a, e) => {
                    let (sa, sb) = (to(a), to(e));
                    pa.add(egui::Shape::dashed_line(&[sa, sb], Stroke::new(1.0, Color32::from_gray(200)), 4.0, 3.0));
                    Pos2::ZERO + feel::beside_line(sa, sb, sz, 4.0)
                }
                Place::Edge(a, e) => {
                    let m = to(((a.0 + e.0) / 2.0, (a.1 + e.1) / 2.0));
                    let d = (m - c).normalized();
                    let d = if d.is_finite() && d.length() > 0.5 { d } else { Vec2::new(0.0, -1.0) };
                    m + d * (gap + d.x.abs() * sz.x / 2.0 + d.y.abs() * sz.y / 2.0)
                }
            };
            tag(pa, mid, g);
        }
    }
}
