//! Skip & Rework pieces: a design is split into pieces (an outline and everything inside it), so that while a job
//! runs each piece can be skipped (it finishes what it is doing, then gets no more passes) or reworked (cut once
//! more afterwards). The job is made in chunks, one for each piece in each pass of each layer, and every chunk starts
//! with a travel move with the laser off, so dropping a chunk that has not started can never leave a burn that does
//! not belong to the design.

use crate::geom::inside;
use crate::model::*;
use burnworks_core::checker::Pt;

/// One piece: its outline (the outermost closed shape, or the box round loose shapes) and the box round all of it,
/// in design millimetres.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece { pub outline: Vec<Pt>, pub bbox: [f64; 4] }
impl Piece {
    /// The point is on this piece (inside its outline, or for loose shapes inside its box).
    pub fn contains(&self, p: Pt) -> bool { in_box(&self.bbox, p) && (self.outline.len() < 3 || inside(&self.outline, p)) }
}

/// One piece's moves in one pass of one layer: job lines `first..end` (counted the way the laser link counts them:
/// every line of the job's G-code, which has no empty or comment lines).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chunk { pub piece: usize, pub layer: usize, pub pass: u32, pub first: usize, pub end: usize }

/// Where each pass of each layer starts in the job (before its settings lines), for Pause after each pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassStart { pub line: usize, pub layer: usize, pub pass: u32 }

/// What a job made in pieces knows besides its G-code.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PieceMap { pub pieces: Vec<Piece>, pub chunks: Vec<Chunk>, pub passes: Vec<PassStart> }
impl PieceMap {
    /// The chunks of these pieces that start at or after job line `from`, as line ranges.
    pub fn ranges(&self, pieces: &[usize], from: usize) -> Vec<(usize, usize)> {
        self.chunks.iter().filter(|c| pieces.contains(&c.piece) && c.first >= from).map(|c| (c.first, c.end)).collect()
    }
    /// The chunk running at job line `line`, if any.
    pub fn chunk_at(&self, line: usize) -> Option<&Chunk> { self.chunks.iter().find(|c| (c.first..c.end).contains(&line)) }
    /// The piece at a point on the design (the smallest one there).
    pub fn piece_at(&self, p: Pt) -> Option<usize> {
        (0..self.pieces.len()).filter(|&i| self.pieces[i].contains(p)).min_by(|&a, &b| area_of(&self.pieces[a].bbox).total_cmp(&area_of(&self.pieces[b].bbox)))
    }
    /// How many passes of a piece have finished by job line `line` (its chunks that end at or before it), and how
    /// many it has in all.
    pub fn passes_done(&self, piece: usize, line: usize) -> (usize, usize) {
        let mine = self.chunks.iter().filter(|c| c.piece == piece);
        (mine.clone().filter(|c| c.end <= line).count(), mine.count())
    }
}

fn in_box(b: &[f64; 4], p: Pt) -> bool { p.0 >= b[0] && p.0 <= b[2] && p.1 >= b[1] && p.1 <= b[3] }
fn area_of(b: &[f64; 4]) -> f64 { (b[2] - b[0]).max(0.0) * (b[3] - b[1]).max(0.0) }
fn box_of(pts: impl IntoIterator<Item = Pt>) -> [f64; 4] { pts.into_iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]) }
fn ring_area(r: &[Pt]) -> f64 { (0..r.len()).map(|k| { let (p, q) = (r[k], r[(k + 1) % r.len()]); p.0 * q.1 - q.0 * p.1 }).sum::<f64>().abs() / 2.0 }
fn join(a: [f64; 4], b: [f64; 4]) -> [f64; 4] { [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])] }

/// Splits the shapes into pieces. Returns the pieces and, for each shape, its parts as (piece, part of the shape).
/// A piece is an outermost closed shape with everything that lies inside it, on any layer (an engraving inside a
/// cut-out belongs to the cut-out). Shapes inside no outline are a piece each; a picture goes with the outline round
/// its middle.
pub fn find(shapes: &[&Shape]) -> (Vec<Piece>, Vec<Vec<(usize, Shape)>>) {
    // Every closed path, biggest first.
    struct Ring { shape: usize, path: usize, bbox: [f64; 4], area: f64 }
    let mut rings: Vec<Ring> = vec![];
    for (i, s) in shapes.iter().enumerate() {
        if let Body::Paths(v) = &s.body {
            for (j, p) in v.iter().enumerate() {
                if p.closed && p.pts.len() > 2 { rings.push(Ring { shape: i, path: j, bbox: box_of(p.pts.iter().copied()), area: ring_area(&p.pts) }); }
            }
        }
    }
    rings.sort_by(|a, b| b.area.total_cmp(&a.area));
    let pts = |r: &Ring| -> &Vec<Pt> { match &shapes[r.shape].body { Body::Paths(v) => &v[r.path].pts, _ => unreachable!() } };
    // Outermost rings: inside no bigger ring (a ring inside another ring is inside an outermost one too).
    let mut outer: Vec<usize> = vec![];
    for k in 0..rings.len() {
        let p0 = pts(&rings[k])[0];
        if !outer.iter().any(|&o| in_box(&rings[o].bbox, p0) && inside(pts(&rings[o]), p0)) { outer.push(k); }
    }
    let mut pieces: Vec<Piece> = outer.iter().map(|&o| Piece { outline: pts(&rings[o]).clone(), bbox: rings[o].bbox }).collect();
    let own: std::collections::HashMap<(usize, usize), usize> = outer.iter().enumerate().map(|(n, &o)| ((rings[o].shape, rings[o].path), n)).collect();
    let home = |p: Pt, pieces: &[Piece]| (0..outer.len()).filter(|&n| pieces[n].contains(p)).min_by(|&a, &b| rings[outer[a]].area.total_cmp(&rings[outer[b]].area));
    let mut parts: Vec<Vec<(usize, Shape)>> = Vec::with_capacity(shapes.len());
    for (i, s) in shapes.iter().enumerate() {
        let mut mine: Vec<(usize, Shape)> = vec![];
        let mut put = |piece: usize, body: Body| match mine.iter_mut().find(|m| m.0 == piece) {
            Some(m) => if let (Body::Paths(a), Body::Paths(b)) = (&mut m.1.body, body) { a.extend(b); },
            None => mine.push((piece, Shape { body, layer: s.layer, group: s.group })),
        };
        match &s.body {
            Body::Paths(v) => {
                let mut loose: Vec<Path> = vec![];
                for (j, p) in v.iter().enumerate() {
                    if p.pts.is_empty() { continue; }
                    let at = own.get(&(i, j)).copied().or_else(|| home(p.pts[0], &pieces));
                    match at { Some(n) => put(n, Body::Paths(vec![p.clone()])), None => loose.push(p.clone()) }
                }
                if !loose.is_empty() {
                    let b = box_of(loose.iter().flat_map(|p| p.pts.iter().copied()));
                    pieces.push(Piece { outline: vec![], bbox: b });
                    put(pieces.len() - 1, Body::Paths(loose));
                }
            }
            Body::Image(r) => {
                let mid = (r.x + r.w_mm / 2.0, r.y + r.h_mm / 2.0);
                let n = home(mid, &pieces).unwrap_or_else(|| { pieces.push(Piece { outline: vec![], bbox: [r.x, r.y, r.x + r.w_mm, r.y + r.h_mm] }); pieces.len() - 1 });
                mine.push((n, (*s).clone()));
            }
        }
        parts.push(mine);
    }
    // Each piece's box covers everything in it.
    for m in &parts {
        for (n, s) in m {
            let b = match &s.body { Body::Paths(v) => box_of(v.iter().flat_map(|p| p.pts.iter().copied())), Body::Image(r) => [r.x, r.y, r.x + r.w_mm, r.y + r.h_mm] };
            pieces[*n].bbox = join(pieces[*n].bbox, b);
        }
    }
    (pieces, parts)
}
