//! Automatic guidelines: while shapes are dragged, their left edge, middle and right edge (and top, middle and
//! bottom) line up with those of the other shapes and of the bed. Within 8 pixels on screen they jump into line, and
//! a pink guide line shows what they line up with, from one shape to the other. Holding Alt moves freely, and so
//! does Snap to Grid (the grid wins). Edit > Settings > Automatic guidelines turns them off.

use super::*;

/// A guide line on the design: up and down at `x` from `y0` to `y1`, or across at `y` from `x0` to `x1` (mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Guide { V { x: f64, y0: f64, y1: f64 }, H { y: f64, x0: f64, x1: f64 } }

/// Within this many pixels on screen, an edge or middle jumps into line.
pub const REACH_PX: f64 = 8.0;

fn xs(b: [f64; 4]) -> [f64; 3] { [b[0], (b[0] + b[2]) / 2.0, b[2]] }
fn ys(b: [f64; 4]) -> [f64; 3] { [b[1], (b[1] + b[3]) / 2.0, b[3]] }

/// The nearest line-up within `r` of the box `m` (left, bottom, right, top) with any of `targets`: how far to move it
/// across and up (0 when nothing is near), and the guide lines to show once moved.
pub fn line_up(m: [f64; 4], targets: &[[f64; 4]], r: f64) -> (f64, f64, Vec<Guide>) {
    let best = |of: fn([f64; 4]) -> [f64; 3]| {
        let mut best: Option<f64> = None;
        for t in targets { for a in of(m) { for b in of(*t) { let d = b - a; if d.abs() <= r && best.is_none_or(|x| d.abs() < x.abs() - 1e-9) { best = Some(d); } } } }
        best
    };
    let (bx, by) = (best(xs), best(ys));
    let (dx, dy) = (bx.unwrap_or(0.0), by.unwrap_or(0.0));
    let mm = [m[0] + dx, m[1] + dy, m[2] + dx, m[3] + dy];
    let mut g: Vec<Guide> = vec![];
    for t in targets {
        if bx.is_some() {
            for a in xs(mm) { for b in xs(*t) { if (a - b).abs() < 1e-6 {
                let (y0, y1) = (mm[1].min(t[1]), mm[3].max(t[3]));
                match g.iter_mut().find(|x| matches!(x, Guide::V { x, .. } if (*x - a).abs() < 1e-6)) {
                    Some(Guide::V { y0: p, y1: q, .. }) => { *p = p.min(y0); *q = q.max(y1); }
                    _ => g.push(Guide::V { x: a, y0, y1 }),
                }
            } } }
        }
        if by.is_some() {
            for a in ys(mm) { for b in ys(*t) { if (a - b).abs() < 1e-6 {
                let (x0, x1) = (mm[0].min(t[0]), mm[2].max(t[2]));
                match g.iter_mut().find(|x| matches!(x, Guide::H { y, .. } if (*y - a).abs() < 1e-6)) {
                    Some(Guide::H { x0: p, x1: q, .. }) => { *p = p.min(x0); *q = q.max(x1); }
                    _ => g.push(Guide::H { y: a, x0, x1 }),
                }
            } } }
        }
    }
    (dx, dy, g)
}

impl App {
    /// A drag step `d` of the selected shapes, lined up by the automatic guidelines; the guides to show are kept.
    pub(super) fn guide_move(&mut self, d: Pt, bed: (f64, f64), alt: bool) -> Pt {
        self.guides.clear();
        if !self.prefs.smart_guides || self.prefs.snap || alt || self.ed.sel.is_empty() { return d; }
        let Some(b) = self.ed.bounds() else { return d };
        let m = [b[0] + d.0, b[1] + d.1, b[2] + d.0, b[3] + d.1];
        let mut targets: Vec<[f64; 4]> = vec![[0.0, 0.0, bed.0, bed.1]];
        for (i, o) in self.ed.doc.objs.iter().enumerate().take(3000) {
            if self.ed.sel.contains(&i) || self.ed.doc.hidden.get(o.layer).copied().unwrap_or(false) { continue; }
            targets.push(o.bounds());
        }
        let (dx, dy, g) = line_up(m, &targets, REACH_PX / self.zoom.max(1e-6) as f64);
        self.guides = g;
        (d.0 + dx, d.1 + dy)
    }

    /// The guide lines, pink, a little past both ends.
    pub(super) fn draw_guides(&self, pa: &egui::Painter, to: &dyn Fn(Pt) -> Pos2) {
        if !matches!(self.drag, Some(Drag::Move(_))) { return; }
        let st = Stroke::new(1.0, Color32::from_rgb(235, 60, 200));
        let more = 6.0 / self.zoom.max(1e-6) as f64;
        for g in &self.guides {
            match *g {
                Guide::V { x, y0, y1 } => { pa.line_segment([to((x, y0 - more)), to((x, y1 + more))], st); }
                Guide::H { y, x0, x1 } => { pa.line_segment([to((x0 - more, y)), to((x1 + more, y))], st); }
            }
        }
    }
}
