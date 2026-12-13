//! Needle-point fit: where two filled shapes meet, the one sewn first (the
//! back) is trimmed so its edge lies where the other's needle points land
//! (its outline grown by its pull compensation), less the overlap asked
//! for, or grown across a gap to it. Only inside an area drawn round the
//! spot (a lasso), so the rest of each outline stays as it is.

use super::Document;
use super::build::fit;
use crate::bezier::BezPath;
use crate::boolean::{self, PathOp};
use crate::geom::{FillRule, P, Polyline};
use crate::params::Kind;
use crate::svg::Geometry;
use anyhow::{Result, anyhow, bail};

/// How far across a gap a back shape is grown to reach the front one,
/// design units (3 mm).
const GAP_REACH: f64 = 30.0;

impl Document {
    /// Shape `i`'s area (filled shapes only) and its fill rule.
    fn fill_area(&self, i: usize) -> Result<(Vec<Polyline>, FillRule)> {
        match &self.shapes.get(i).ok_or_else(|| anyhow!("no object {i}"))?.geometry {
            Geometry::Fill { rings, rule } => Ok((rings.clone(), *rule)),
            _ => bail!("only filled shapes can be fitted (this one is a line)"),
        }
    }

    /// Where shape `front`'s needle points land: its outline grown by its
    /// pull compensation (each side), design units.
    pub fn needle_edge(&self, front: usize) -> Result<Vec<Polyline>> {
        let (rings, rule) = self.fill_area(front)?;
        let f = self.settings.fabric();
        let p = &self.shapes[front].params;
        let pull_mm = if p.kind == Some(Kind::Satin) { p.satin_pull(&f) } else { p.fill_pull(&f) };
        Ok(boolean::offset(&rings, rule, pull_mm * 10.0))
    }

    /// Spots where the sewing may come out lumpy or gappy, for the X tool's
    /// yellow circles: where one shape lies in under another past the
    /// overlap asked for, in a narrow band along their edges (a background
    /// under a whole letter is meant, and isn't marked), and where two
    /// shapes leave a small gap of fabric between them. Each: its middle,
    /// its size (design units) and whether it's a gap.
    pub fn uneven_spots(&self, overlap_mm: f64) -> Vec<(P, f64, bool)> {
        const MIN_AREA: f64 = 100.0; // 1 mm²
        let shapes: Vec<(usize, Vec<Polyline>, (P, P))> = self
            .shapes
            .iter()
            .enumerate()
            .filter(|(_, s)| s.params.kind != Some(Kind::Skip))
            .filter_map(|(i, _)| {
                let (rings, rule) = self.fill_area(i).ok()?;
                let norm = boolean::normalize(&rings, rule);
                let mut lo = P::new(f64::MAX, f64::MAX);
                let mut hi = P::new(f64::MIN, f64::MIN);
                for q in norm.iter().flatten() {
                    (lo.x, lo.y, hi.x, hi.y) = (lo.x.min(q.x), lo.y.min(q.y), hi.x.max(q.x), hi.y.max(q.y));
                }
                (!norm.is_empty()).then_some((i, norm, (lo, hi)))
            })
            .take(300)
            .collect();
        let ev = |a: Vec<Polyline>, b: Vec<Polyline>, op: PathOp| {
            boolean::pathfinder(&[(a, FillRule::EvenOdd), (b, FillRule::EvenOdd)], op)
        };
        let mut out = Vec::new();
        let mark = |rings: &[Polyline], gap: bool, out: &mut Vec<(P, f64, bool)>| {
            for r in rings.iter().filter(|r| r.len() >= 3 && boolean::ring_area(r) > MIN_AREA) {
                let n = r.len() as f64;
                let c = P::new(r.iter().map(|q| q.x).sum::<f64>() / n, r.iter().map(|q| q.y).sum::<f64>() / n);
                let size = r.iter().map(|q| q.dist(c)).fold(0.0, f64::max).clamp(15.0, 150.0);
                out.push((c, size, gap));
            }
        };
        for (a, (ia, ra, (alo, ahi))) in shapes.iter().enumerate() {
            for (ib, rb, (blo, bhi)) in shapes.iter().skip(a + 1) {
                let m = GAP_REACH;
                if alo.x > bhi.x + m || blo.x > ahi.x + m || alo.y > bhi.y + m || blo.y > ahi.y + m {
                    continue;
                }
                // (The one sewn first is the back.)
                let (back, front) = if ia < ib { (ra, *ib) } else { (rb, *ia) };
                if let Ok(edge) = self.needle_edge(front) {
                    let under = boolean::offset(&edge, FillRule::EvenOdd, -overlap_mm.max(0.0) * 10.0);
                    let deep = ev(back.clone(), under, PathOp::Intersect);
                    // Only narrow bands along the edges.
                    if !deep.is_empty() && boolean::offset(&deep, FillRule::EvenOdd, -m).is_empty() {
                        mark(&deep, false, &mut out);
                    }
                }
                let both = ev(ra.clone(), rb.clone(), PathOp::Unite);
                let closed = |x: &[Polyline]| boolean::offset(&boolean::offset(x, FillRule::EvenOdd, m), FillRule::EvenOdd, -m);
                let gap = ev(ev(closed(&both), closed(ra), PathOp::MinusFront), closed(rb), PathOp::MinusFront);
                mark(&gap, true, &mut out);
            }
        }
        out
    }

    /// What [`Document::needle_fit`] would take away from `back` (`close`
    /// false) or add to it (`close`): the area, design units, for showing
    /// before it's done. Empty: nothing to do there.
    pub fn needle_fit_preview(&self, back: usize, front: usize, area: &[P], overlap_mm: f64, close: bool) -> Result<Vec<Polyline>> {
        if area.len() < 3 {
            bail!("draw round the spot first");
        }
        let lasso: Vec<Polyline> = vec![area.to_vec()];
        let (back_rings, back_rule) = self.fill_area(back)?;
        let edge = self.needle_edge(front)?;
        // How far in under the front shape the back one may go.
        let under = boolean::offset(&edge, FillRule::EvenOdd, -overlap_mm.max(0.0) * 10.0);
        let back_norm = boolean::normalize(&back_rings, back_rule);
        let ev = |a: Vec<Polyline>, b: Vec<Polyline>, op: PathOp| {
            boolean::pathfinder(&[(a, FillRule::EvenOdd), (b, FillRule::EvenOdd)], op)
        };
        if close {
            // The gap: what closing the two together fills in (grown over
            // and shrunk back, so no bump is added past their outsides),
            // inside the lasso; then the overlap in under the front from it.
            let _ = &under;
            let both = ev(back_norm.clone(), edge.clone(), PathOp::Unite);
            let closed = boolean::offset(&boolean::offset(&both, FillRule::EvenOdd, GAP_REACH), FillRule::EvenOdd, -GAP_REACH);
            let gap = ev(ev(ev(closed, lasso, PathOp::Intersect), edge.clone(), PathOp::MinusFront), back_norm.clone(), PathOp::MinusFront);
            let into = ev(
                boolean::offset(&gap, FillRule::EvenOdd, overlap_mm.max(0.0) * 10.0),
                edge,
                PathOp::Intersect,
            );
            let reach = ev(gap, into, PathOp::Unite);
            Ok(ev(reach, back_norm, PathOp::MinusFront))
        } else {
            // What of the back lies under the front, inside the lasso, more
            // than the overlap in from where the back comes out from under
            // it (measured from the meeting edge, so no slivers are left
            // along the front's other sides).
            let _ = under;
            let outside = ev(back_norm.clone(), edge.clone(), PathOp::MinusFront);
            let keep = ev(
                boolean::offset(&outside, FillRule::EvenOdd, overlap_mm.max(0.0) * 10.0),
                back_norm.clone(),
                PathOp::Intersect,
            );
            let under_front = ev(ev(back_norm, edge, PathOp::Intersect), lasso, PathOp::Intersect);
            Ok(ev(under_front, keep, PathOp::MinusFront))
        }
    }

    /// Shape `back` fitted to shape `front` inside `area` (a closed loop,
    /// design units): trimmed so it reaches only `overlap_mm` in past where
    /// `front`'s needle points land, or (`close`) grown across a gap to
    /// there. Corners elsewhere are kept.
    pub fn needle_fit(&mut self, back: usize, front: usize, area: &[P], overlap_mm: f64, close: bool) -> Result<()> {
        let change = self.needle_fit_preview(back, front, area, overlap_mm, close)?;
        if boolean::normalize(&change, FillRule::EvenOdd).iter().all(|r| boolean::ring_area(r).abs() < 1.0) {
            bail!(if close { "no gap there to close" } else { "nothing overlaps past that there" });
        }
        let (back_rings, back_rule) = self.fill_area(back)?;
        let made: Vec<Polyline> = boolean::pathfinder(
            &[(back_rings, back_rule), (change, FillRule::EvenOdd)],
            if close { PathOp::Unite } else { PathOp::MinusFront },
        )
        .into_iter()
        // (Cutting along an edge can leave a ring with no width there.)
        .filter(|r| r.len() >= 3 && boolean::ring_area(r).abs() > 4.0)
        .collect();
        // The corners the outline had, kept where they still are.
        let corners: Vec<P> = self
            .edit_path(back)
            .map(|p| p.iter().flat_map(|s| s.anchors.iter().map(|a| a.p)).collect())
            .unwrap_or_default();
        let path = fit(&made, &corners);
        if path.is_empty() {
            bail!("that would leave nothing of the shape");
        }
        self.set_paths(&[(back, path)])
    }
}

impl Document {
    /// The area of filled shape `i` that point `q` is in, as cut up by
    /// `walls` (lines, design units): flooded like water up to its outline
    /// and the walls (the N Magic Wand). In one of its holes: the hole.
    pub fn area_at(&self, i: usize, walls: &[Polyline], q: P) -> Option<Vec<Polyline>> {
        let (rings, rule) = self.fill_area(i).ok()?;
        if crate::geom::point_inside(&rings, rule, q) {
            let parts = boolean::slice(&rings, rule, walls);
            return parts.into_iter().find(|p| crate::geom::point_inside(p, FillRule::EvenOdd, q));
        }
        // A hole: the smallest ring round the point.
        rings
            .iter()
            .filter(|r| r.len() >= 3 && crate::geom::point_inside(std::slice::from_ref(*r), FillRule::EvenOdd, q))
            .min_by(|a, b| boolean::ring_area(a).abs().total_cmp(&boolean::ring_area(b).abs()))
            .map(|r| vec![r.clone()])
    }

    /// Filled shape `i`'s pieces: its area cut by its walls (the lines Y
    /// drew), or its parts as they are when it has none.
    pub fn walled_pieces(&self, i: usize) -> Option<Vec<Vec<Polyline>>> {
        let (rings, rule) = self.fill_area(i).ok()?;
        let walls: Vec<Polyline> = self.shapes[i]
            .params
            .splits
            .iter()
            .flatten()
            .map(|l| vec![P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0)])
            .collect();
        Some(if walls.is_empty() { boolean::parts(&rings, rule) } else { boolean::slice(&rings, rule, &walls) })
    }

    /// Filled shape `i` cut along the line `a`–`b` (Shift+Y) into objects
    /// of their own: the first piece keeps the object, every other piece is
    /// a copy with the same thread and stitch. Pieces that no longer touch
    /// are separate. Returns them all.
    pub fn cut_shape_along(&mut self, i: usize, a: P, b: P) -> Result<Vec<usize>> {
        let (rings, rule) = self.fill_area(i)?;
        // As a Y line: the outline split exactly where the line meets it,
        // nothing redrawn.
        if let Ok(path) = self.edit_path(i)
            && let Some(pieces) = super::exact_cut::cut(&path, &[a, b], false, rule)
        {
            let kind = self.shapes[i].params.kind.unwrap_or(Kind::Fill);
            let uid = self.shapes[i].uid;
            // (Every piece at once, beside it in its group.)
            let made = self.pieces_at_once(uid, pieces, kind)?;
            return Ok(made.iter().filter_map(|u| self.shapes.iter().position(|s| s.uid == *u)).collect());
        }
        // (A little past each end, so a line drawn edge to edge cuts.)
        let d = b - a;
        let len = a.dist(b).max(1e-6);
        let over = d * (30.0 / len);
        let parts: Vec<Vec<Polyline>> = boolean::slice(&rings, rule, &[vec![a - over, b + over]])
            .into_iter()
            .filter(|p| p.iter().map(|r| boolean::ring_area(r).abs()).sum::<f64>() > 4.0)
            .collect();
        if parts.len() < 2 {
            bail!("the line has to cross the shape from one side to the other");
        }
        let kind = self.shapes[i].params.kind.unwrap_or(Kind::Fill);
        let uid = self.shapes[i].uid;
        let i = self.shapes.iter().position(|s| s.uid == uid).ok_or_else(|| anyhow!("lost"))?;
        let paths: Vec<BezPath> = parts.iter().map(|p| self.fit_kept(i, p)).collect();
        let out = self.pieces_at_once(uid, paths, kind)?;
        Ok(out.iter().filter_map(|u| self.shapes.iter().position(|s| s.uid == *u)).collect())
    }

    /// Filled shape `i` cut at one wall (Shift-click on a Y line): that
    /// wall, and the walls joined end to end with it (a line carried on
    /// round a curve), become a cut — the shape separated there into
    /// objects of their own. Its other walls stay, each on the piece it's
    /// in. Returns the pieces.
    /// A pink line (where object `i` was cut from its neighbour) clicked
    /// in Y to go green: the two joined back into one, exactly as they
    /// were, with a wall where the cut was. The joined object's index.
    /// Pink lines waiting on object `i`: cuts she made from green walls
    /// that didn't part it on their own (each lies inside it, not on its
    /// edge).
    pub fn waiting_pinks(&self, i: usize) -> Vec<[f64; 4]> {
        let Ok((rings, rule)) = self.fill_area(i) else { return Vec::new() };
        let ends = |l: &[f64; 4]| (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0));
        self.shapes[i]
            .params
            .cuts
            .clone()
            .unwrap_or_default()
            .into_iter()
            .filter(|l| {
                let (a, b) = ends(l);
                // (Its middle on the shape once the ends clicked off it are
                // brought onto the outline: a line from beside a ring into
                // its hole has its own middle in the hole.)
                let (a, b) = self.clip_to_outline(i, a, b);
                // (Not one it was cut along: that lies on its edge.)
                let mid = (a + b) * 0.5;
                crate::geom::point_inside(&rings, rule, mid) && !self.on_outline(i, mid, 0.3)
            })
            .collect()
    }

    /// The line from `a` to `b` with each end that lies off shape `i`
    /// brought back to where the line first meets its outline (from a
    /// click beside a ring into its hole: just the stretch across the ring).
    /// Ends on or inside the shape stay where they are.
    pub fn clip_to_outline(&self, i: usize, a: P, b: P) -> (P, P) {
        let Ok((rings, rule)) = self.fill_area(i) else { return (a, b) };
        let d = b - a;
        let mut ts: Vec<f64> = Vec::new();
        for r in &rings {
            let n = r.len();
            for k in 0..n {
                let (p, q) = (r[k], r[(k + 1) % n]);
                let e = q - p;
                let den = d.x * e.y - d.y * e.x;
                if den.abs() < 1e-12 {
                    continue;
                }
                let w = p - a;
                let t = (w.x * e.y - w.y * e.x) / den;
                let u = (w.x * d.y - w.y * d.x) / den;
                if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                    ts.push(t);
                }
            }
        }
        if ts.is_empty() {
            return (a, b);
        }
        let (lo, hi) = ts.iter().fold((f64::MAX, f64::MIN), |(l, h), &t| (l.min(t), h.max(t)));
        let inside = |q: P| crate::geom::point_inside(&rings, rule, q);
        let near = |q: P| rings.iter().any(|r| {
            let n = r.len();
            (0..n).any(|k| super::build::off_segment(q, r[k], r[(k + 1) % n]) <= 0.3)
        });
        let a2 = if inside(a) || near(a) { a } else { a + d * lo };
        let b2 = if inside(b) || near(b) { b } else { a + d * hi };
        if a2.dist(b2) < 1e-6 { (a, b) } else { (a2, b2) }
    }

    /// Whether `q` lies on shape `i`'s outline (within `tol` design units).
    pub fn on_outline(&self, i: usize, q: P, tol: f64) -> bool {
        let Ok((rings, _)) = self.fill_area(i) else { return false };
        rings.iter().any(|r| {
            let n = r.len();
            (0..n).any(|k| super::build::off_segment(q, r[k], r[(k + 1) % n]) <= tol)
        })
    }

    /// Whether the line from `a` to `b` runs across shape `i`'s stitched
    /// area from edge to edge: some of it over the shape, and each end on
    /// the outline or off the shape (one side of a ring, say — a cut that
    /// waits, pink, for the line across the other side).
    pub fn spans_across(&self, i: usize, a: P, b: P) -> bool {
        let Ok((rings, rule)) = self.fill_area(i) else { return false };
        let inside = |q: P| crate::geom::point_inside(&rings, rule, q);
        let near_edge = |q: P| {
            rings.iter().any(|r| {
                let n = r.len();
                (0..n).any(|k| super::build::off_segment(q, r[k], r[(k + 1) % n]) <= 1.0)
            })
        };
        let over = (1..20).any(|k| inside(a + (b - a) * (k as f64 / 20.0)));
        over && [a, b].iter().all(|&q| !inside(q) || near_edge(q))
    }

    /// A green wall made a cut (Y: click the wall, Make it a cut). If it
    /// parts the shape on its own, cut there. If not, it turns pink and
    /// waits; the moment the pink lines together part the shape (her
    /// junction points, one short line at each joint), it's cut along all
    /// of them — as Wilcom/Hatch cut along a set of lines. Returns the
    /// pieces, or None when the line is waiting.
    pub fn wall_to_cut_or_wait(&mut self, i: usize, line: (P, P)) -> Result<Option<Vec<usize>>> {
        let snap = self.clone();
        match self.cut_at_wall(i, line) {
            Ok(m) => return Ok(Some(m)),
            Err(_) => *self = snap,
        }
        let ends = |l: &[f64; 4]| (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0));
        let same = |l: &[f64; 4]| {
            let (p, q) = ends(l);
            (p.dist(line.0) < 2.0 && q.dist(line.1) < 2.0) || (p.dist(line.1) < 2.0 && q.dist(line.0) < 2.0)
        };
        let walls = self.shapes.get(i).ok_or_else(|| anyhow!("no such object"))?.params.splits.clone().unwrap_or_default();
        // (The line as kept can sit a little off the clicks — carried onto
        // the outline, hooked into a corner point: the wall nearest the
        // line then, within 2 mm.)
        let gap = |l: &[f64; 4]| {
            let (p, q) = ends(l);
            (p.dist(line.0) + q.dist(line.1)).min(p.dist(line.1) + q.dist(line.0))
        };
        let wall = match walls.iter().find(|l| same(l)) {
            Some(&w) => w,
            None => *walls
                .iter()
                .filter(|l| gap(l) < 20.0)
                .min_by(|x, y| gap(x).total_cmp(&gap(y)))
                .ok_or_else(|| anyhow!("click on a wall (a green Y line)"))?,
        };
        let rest: Vec<[f64; 4]> = walls.iter().copied().filter(|l| *l != wall).collect();
        let mut pinks = self.waiting_pinks(i);
        pinks.push(wall);
        let (rings, rule) = self.fill_area(i)?;
        let mut only = self.shapes[i].params.clone();
        // Each line carried on to the outline (a click a hair short of the
        // corner point leaves a gap the size of a stitch otherwise).
        let reach: Vec<[f64; 4]> = pinks
            .iter()
            .map(|l| {
                let (a, b) = ends(l);
                // (An end clicked off the shape — beside a ring, or in its
                // hole — brought back onto the outline first.)
                let (a, b) = self.clip_to_outline(i, a, b);
                // (An end that only grazes its corner hooks into it rather
                // than being carried on under the piece past it.)
                match self.hook_to_corners(i, a, b).or_else(|| self.reach_to_outline(i, a, b)) {
                    Some((x, y)) => [x.x / 10.0, x.y / 10.0, y.x / 10.0, y.y / 10.0],
                    None => [a.x / 10.0, a.y / 10.0, b.x / 10.0, b.y / 10.0],
                }
            })
            .collect();
        only.splits = Some(reach);
        let parts = crate::design::walled_parts(&only, &rings, rule);
        let Some(parts) = parts else {
            // Not parted yet: pink, waiting for the rest.
            let p = &mut self.shapes[i].params;
            p.splits = (!rest.is_empty()).then(|| rest.clone());
            let c = p.cuts.get_or_insert_with(Vec::new);
            if !c.iter().any(|l| same(l) || *l == wall) {
                c.push(wall);
            }
            self.sync()?;
            return Ok(None);
        };
        let kind = self.shapes[i].params.kind.unwrap_or(Kind::Fill);
        let uid = self.shapes[i].uid;
        let old_cuts: Vec<[f64; 4]> = self.shapes[i].params.cuts.clone().unwrap_or_default();
        self.shapes[i].params.splits = None;
        self.shapes[i].params.pieces = None;
        let paths: Vec<BezPath> = parts.iter().map(|p| self.fit_kept(i, p)).collect();
        let made = self.pieces_at_once(uid, paths, kind)?;
        for (n, part) in parts.iter().enumerate() {
            let inside = |l: &[f64; 4]| {
                let (a, b) = ends(l);
                crate::geom::point_inside(part, FillRule::EvenOdd, (a + b) * 0.5)
            };
            let keep: Vec<[f64; 4]> = rest.iter().copied().filter(|l| inside(l)).collect();
            if let Some(j) = self.shapes.iter().position(|s| s.uid == made[n]) {
                let p = &mut self.shapes[j].params;
                p.splits = (!keep.is_empty()).then_some(keep);
                p.pieces = None;
                // Its pink lines: the ones it was cut along, and any older
                // ones still inside it.
                let mut c: Vec<[f64; 4]> = old_cuts.iter().copied().filter(|l| !pinks.contains(l)).collect();
                c.extend(pinks.iter().copied());
                p.cuts = Some(c);
            }
        }
        self.sync()?;
        Ok(Some(made.iter().filter_map(|u| self.shapes.iter().position(|s| s.uid == *u)).collect()))
    }

    pub fn join_at_cut(&mut self, i: usize, line: (P, P)) -> Result<usize> {
        let ends = |l: &[f64; 4]| (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0));
        let same = |l: &[f64; 4], m: (P, P)| {
            let (p, q) = ends(l);
            (p.dist(m.0) < 2.0 && q.dist(m.1) < 2.0) || (p.dist(m.1) < 2.0 && q.dist(m.0) < 2.0)
        };
        let mine: Vec<[f64; 4]> = self.shapes.get(i).ok_or_else(|| anyhow!("no such object"))?.params.cuts.clone().unwrap_or_default();
        if !mine.iter().any(|l| same(l, line)) {
            bail!("click on a cut (a pink line)");
        }
        // A pink line still waiting (inside the shape, nothing cut yet):
        // back to a green wall.
        if let Some(&w) = self.waiting_pinks(i).iter().find(|l| same(l, line)) {
            let p = &mut self.shapes[i].params;
            if let Some(c) = p.cuts.as_mut() {
                c.retain(|l| !same(l, line));
            }
            if p.cuts.as_ref().is_some_and(|c| c.is_empty()) {
                p.cuts = None;
            }
            p.splits.get_or_insert_with(Vec::new).push(w);
            self.sync()?;
            return Ok(i);
        }
        // Its neighbour: the other object cut along the same line.
        let j = (0..self.shapes.len())
            .find(|&k| k != i && self.shapes[k].params.cuts.as_ref().is_some_and(|c| c.iter().any(|l| same(l, line))))
            .ok_or_else(|| anyhow!("the piece on the other side of this cut isn't here any more"))?;
        let theirs: Vec<[f64; 4]> = self.shapes[j].params.cuts.clone().unwrap_or_default();
        // Every stretch of the cut the two share.
        let shared: Vec<[f64; 4]> = mine.iter().copied().filter(|l| theirs.iter().any(|m| same(m, ends(l)))).collect();
        let wall: Vec<(P, P)> = shared.iter().map(ends).collect();
        let (pa, pb) = (self.edit_path(i)?, self.edit_path(j)?);
        let joined = super::exact_cut::join(&pa, &pb, &wall).ok_or_else(|| anyhow!("these two don't meet along that line, so they can't be joined"))?;
        let (ui, uj) = (self.shapes[i].uid, self.shapes[j].uid);
        let other_walls = self.shapes[j].params.splits.clone().unwrap_or_default();
        // (Its curved walls too: still curves, with their handles.)
        let other_bends = self.shapes[j].params.bends.clone().unwrap_or_default();
        self.set_paths(&[(i, joined)])?;
        let i = self.shapes.iter().position(|s| s.uid == ui).ok_or_else(|| anyhow!("lost"))?;
        {
            let p = &mut self.shapes[i].params;
            let mut walls = p.splits.take().unwrap_or_default();
            walls.extend(other_walls);
            walls.extend(shared.iter().copied());
            p.splits = Some(walls);
            if !other_bends.is_empty() {
                p.bends.get_or_insert_with(Vec::new).extend(other_bends);
            }
            let left: Vec<[f64; 4]> = mine.iter().copied().filter(|l| !shared.contains(l)).collect();
            p.cuts = (!left.is_empty()).then_some(left);
            p.pieces = None;
        }
        self.delete_elements(&[uj])?;
        self.sync()?;
        self.shapes.iter().position(|s| s.uid == ui).ok_or_else(|| anyhow!("lost"))
    }

    /// A cut line of hers that stops short of the outline (a click on an
    /// inside corner, or just inside the edge): each end carried on
    /// straight, the way the line runs, until it leaves the shape — as
    /// Wilcom/Hatch's knife does — so point to point always cuts. None if
    /// neither end needed it.
    pub fn reach_to_outline(&self, i: usize, a: P, b: P) -> Option<(P, P)> {
        self.reach_on(i, a, b, false)
    }

    /// [`Self::reach_to_outline`], carried on as far as the shape reaches
    /// (Shift+Y point to point: on to the far edge however far).
    pub fn reach_to_far_edge(&self, i: usize, a: P, b: P) -> Option<(P, P)> {
        self.reach_on(i, a, b, true)
    }

    fn reach_on(&self, i: usize, a: P, b: P, far: bool) -> Option<(P, P)> {
        let (rings, rule) = self.fill_area(i).ok()?;
        let l = a.dist(b);
        if l < 1e-6 {
            return None;
        }
        let dir = (b - a) * (1.0 / l);
        let inside = |p: P| crate::geom::point_inside(&rings, rule, p);
        // Out from `end` the way `way` points: just past where it leaves.
        // (As far as the shape reaches: on to its far edge however far.)
        let (mut lo, mut hi) = (P::new(f64::MAX, f64::MAX), P::new(f64::MIN, f64::MIN));
        for p in rings.iter().flatten() {
            lo = P::new(lo.x.min(p.x), lo.y.min(p.y));
            hi = P::new(hi.x.max(p.x), hi.y.max(p.y));
        }
        let reach = if far { lo.dist(hi).max(20.0) } else { (l * 0.75).max(20.0) };
        let carry = |end: P, way: P| -> P {
            let step = 0.25;
            let max = reach;
            let mut t = 0.0;
            // (On an inside corner the point itself may read either way:
            // look a hair on.)
            while t < max && inside(end + way * (t + step)) {
                t += step;
            }
            end + way * (t + 1.0)
        };
        let (na, nb) = (carry(a, dir * -1.0), carry(b, dir));
        (na.dist(a) > 1.01 || nb.dist(b) > 1.01).then_some((na, nb))
    }

    /// A wall drawn corner to corner (her junction lines): an end on a
    /// corner point of the outline, where the line itself only grazes the
    /// corner (the shape goes on past it), is hooked a hair into the
    /// corner's outside, so the cut truly reaches the hole or the edge
    /// there. Other ends are carried on as [`Self::reach_to_outline`] does.
    pub fn hook_to_corners(&self, i: usize, a: P, b: P) -> Option<(P, P)> {
        let (rings, rule) = self.fill_area(i).ok()?;
        let l = a.dist(b);
        if l < 1e-6 {
            return None;
        }
        let dir = (b - a) * (1.0 / l);
        let inside = |p: P| crate::geom::point_inside(&rings, rule, p);
        let hook = |end: P, way: P| -> Option<P> {
            // Only where the line runs on inside the shape past this end,
            // clear of the edge on both sides (a line running along an
            // edge from its corner isn't grazing a corner).
            let side = P::new(-way.y, way.x) * 0.1;
            let on = end + way * 1.0;
            if !(inside(on + side) && inside(on - side) && inside(end + way * 0.5)) {
                return None;
            }
            let mut best: Option<(f64, P, P, P)> = None;
            for r in &rings {
                let n = r.len();
                for k in 0..n {
                    let v = r[k];
                    let d = v.dist(end);
                    if d <= 1.5 && best.is_none_or(|(bd, ..)| d < bd) {
                        best = Some((d, v, r[(k + n - 1) % n], r[(k + 1) % n]));
                    }
                }
            }
            let (_, v, prev, next) = best?;
            let unit = |p: P| {
                let len = p.len();
                if len < 1e-9 { P::new(0.0, 0.0) } else { p * (1.0 / len) }
            };
            let (u1, u2) = (unit(prev - v), unit(next - v));
            let mut out = unit(u1 + u2);
            if out.len() < 0.5 {
                out = P::new(-u1.y, u1.x);
            }
            if inside(v + out * 0.5) {
                out = out * -1.0;
            }
            if inside(v + out * 0.5) {
                return None;
            }
            Some(v + out * 1.0)
        };
        let ha = hook(a, dir * -1.0);
        let hb = hook(b, dir);
        if ha.is_none() && hb.is_none() {
            return None;
        }
        let carried = self.reach_to_outline(i, a, b).unwrap_or((a, b));
        Some((ha.unwrap_or(carried.0), hb.unwrap_or(carried.1)))
    }

    pub fn cut_at_wall(&mut self, i: usize, line: (P, P)) -> Result<Vec<usize>> {
        // (TQ_TIME set: how long each part of a cut takes, for the tests.)
        let t0 = std::time::Instant::now();
        let tick = |what: &str| {
            if std::env::var_os("TQ_TIME").is_some() {
                eprintln!("        cut_at_wall {what}: {:.2} s", t0.elapsed().as_secs_f32());
            }
        };
        let all: Vec<[f64; 4]> = self.shapes.get(i).ok_or_else(|| anyhow!("no such object"))?.params.splits.clone().unwrap_or_default();
        let ends = |l: &[f64; 4]| (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0));
        let same = |l: &[f64; 4]| {
            let (p, q) = ends(l);
            (p.dist(line.0) < 2.0 && q.dist(line.1) < 2.0) || (p.dist(line.1) < 2.0 && q.dist(line.0) < 2.0)
        };
        let Some(first) = all.iter().position(same) else {
            bail!("click on a wall (a green Y line)");
        };
        // The chain: walls sharing an end with one already in it.
        let mut chain = vec![first];
        loop {
            let pts: Vec<P> = chain.iter().flat_map(|&k| { let (a, b) = ends(&all[k]); [a, b] }).collect();
            let more: Vec<usize> = (0..all.len())
                .filter(|k| !chain.contains(k))
                .filter(|&k| { let (a, b) = ends(&all[k]); pts.iter().any(|p| p.dist(a) < 1.0 || p.dist(b) < 1.0) })
                .collect();
            if more.is_empty() { break; }
            chain.extend(more);
        }
        let rest: Vec<[f64; 4]> = (0..all.len()).filter(|k| !chain.contains(k)).map(|k| all[k]).collect();
        let (rings, rule) = self.fill_area(i)?;
        // As a Y line: nothing redrawn. The outline split exactly where the
        // wall meets it, the wall the edge the pieces share.
        let lines: Vec<(P, P)> = chain.iter().map(|&k| ends(&all[k])).collect();
        if let Some((wall, closed)) = wall_line(&lines)
            && let Ok(path) = self.edit_path(i)
            && let Some(pieces) = { tick("start"); super::exact_cut::cut(&path, &wall, closed, rule) }
        {
            tick(&format!("exact cut into {}", pieces.len()));
            let kind = self.shapes[i].params.kind.unwrap_or(Kind::Fill);
            let uid = self.shapes[i].uid;
            self.shapes[i].params.splits = None;
            self.shapes[i].params.pieces = None;
            // (Every piece at once, beside it in its group.)
            let made = self.pieces_at_once(uid, pieces.clone(), kind)?;
            tick("pieces made");
            // The other walls: back on whichever piece holds their middle.
            for (n, piece) in pieces.iter().enumerate() {
                let flat: Vec<Polyline> = piece
                    .iter()
                    .map(|sp| sp.segments().iter().flat_map(|&(a, b)| crate::bezier::sample(&sp.cubic(a, b), 16)).collect())
                    .collect();
                let keep: Vec<[f64; 4]> = rest
                    .iter()
                    .copied()
                    .filter(|l| { let (a, b) = ends(l); crate::geom::point_inside(&flat, rule, (a + b) * 0.5) })
                    .collect();
                if let Some(j) = self.shapes.iter().position(|s| s.uid == made[n]) {
                    self.shapes[j].params.splits = (!keep.is_empty()).then_some(keep);
                    self.shapes[j].params.pieces = None;
                    // The pink line: where it was cut from its neighbour
                    // (clicked in Y, it goes back to a green wall).
                    let c = self.shapes[j].params.cuts.get_or_insert_with(Vec::new);
                    for &k in &chain {
                        if !c.contains(&all[k]) {
                            c.push(all[k]);
                        }
                    }
                }
            }
            self.sync()?;
            tick("done");
            return Ok(made.iter().filter_map(|u| self.shapes.iter().position(|s| s.uid == *u)).collect());
        }
        tick("exact cut didn't work: cut as areas");
        let mut only = self.shapes[i].params.clone();
        only.splits = Some(chain.iter().map(|&k| all[k]).collect());
        let Some(parts) = crate::design::walled_parts(&only, &rings, rule).filter(|p| p.len() >= 2) else {
            // Still cut — as the Knife cuts, along the wall reaching a
            // hair past its ends: wherever the Knife would cut, Shift+Y does.
            tick("areas didn't work: cut as the Knife does");
            let Some((mut wall, false)) = wall_line(&lines) else {
                bail!("the wall has to cross the shape from one side to the other to cut it");
            };
            let m = wall.len();
            if m >= 2 {
                let out = |from: P, to: P| to + (to - from) * (3.0 / (to - from).len().max(1e-9));
                wall[0] = out(wall[1], wall[0]);
                wall[m - 1] = out(wall[m - 2], wall[m - 1]);
            }
            self.shapes[i].params.splits = (!rest.is_empty()).then(|| rest.clone());
            return self.knife(&[i], &wall);
        };
        tick(&format!("areas: {}", parts.len()));
        let kind = self.shapes[i].params.kind.unwrap_or(Kind::Fill);
        let uid = self.shapes[i].uid;
        self.shapes[i].params.splits = None;
        self.shapes[i].params.pieces = None;
        // (Each piece's outline worked out from the shape as it was, then
        // all made at once.)
        let i = self.shapes.iter().position(|s| s.uid == uid).ok_or_else(|| anyhow!("lost"))?;
        let paths: Vec<BezPath> = parts.iter().map(|p| self.fit_kept(i, p)).collect();
        let made = self.pieces_at_once(uid, paths, kind)?;
        // The other walls: back on whichever piece holds their middle.
        for (n, part) in parts.iter().enumerate() {
            let keep: Vec<[f64; 4]> = rest
                .iter()
                .copied()
                .filter(|l| { let (a, b) = ends(l); crate::geom::point_inside(part, FillRule::EvenOdd, (a + b) * 0.5) })
                .collect();
            if let Some(j) = self.shapes.iter().position(|s| s.uid == made[n]) {
                self.shapes[j].params.splits = (!keep.is_empty()).then_some(keep);
                self.shapes[j].params.pieces = None;
            }
        }
        self.sync()?;
        Ok(made.iter().filter_map(|u| self.shapes.iter().position(|s| s.uid == *u)).collect())
    }

    /// Shape `uid`'s pieces: it keeps the first outline in `paths`, and a
    /// copy of it (same thread, `kind`) is made for each other one — all at
    /// once, the design read back in once (one at a time it was twice per
    /// piece: very slow with many). Returns their uids, in order.
    pub(super) fn pieces_at_once(&mut self, uid: usize, paths: Vec<BezPath>, kind: Kind) -> Result<Vec<usize>> {
        // (What was just changed on it — its walls used up — written down
        // first: the pieces are read back in from the file.)
        self.sync()?;
        let i = self.shapes.iter().position(|s| s.uid == uid).ok_or_else(|| anyhow!("lost"))?;
        let mut made = vec![uid];
        if paths.len() > 1 {
            // The other pieces go in beside it: in the same group, sewn just
            // before it (as the Knife does) — not out at the end of the file.
            let (color, name) = (self.shapes[i].color, self.name_of(i));
            let mut params = self.made_params(i);
            params.kind = Some(kind);
            (params.rails, params.splits, params.pieces, params.held, params.off) = (None, None, None, None, None);
            // (Y and Shift+Y's pieces carry the pink lines, curves, the
            // stitch from before N and the walk as they always have: those
            // tools set them afterwards. Break Apart clears them itself.)
            {
                let own = &self.shapes[i].params;
                (params.bends, params.was, params.cuts, params.walk) =
                    (own.bends.clone(), own.was, own.cuts.clone(), own.walk);
            }
            let mut first = params.clone();
            // (A trim before the shape comes before the first of its pieces.)
            first.trim_before = self.shapes[i].params.trim_before;
            let more: Vec<super::build::Made> = paths[1..]
                .iter()
                .enumerate()
                .map(|(k, p)| super::build::Made {
                    path: p.clone(),
                    beside: i,
                    color,
                    params: if k == 0 { first.clone() } else { params.clone() },
                    name: name.clone(),
                    keep: None,
                    line: None,
                })
                .collect();
            let new = self.insert_made(more, &[])?;
            if new.len() != paths.len() - 1 {
                bail!("couldn't make the pieces");
            }
            made.extend(new.iter().map(|&j| self.shapes[j].uid));
            if let Some(j) = self.shapes.iter().position(|s| s.uid == uid) {
                self.shapes[j].params.trim_before = None;
            }
        }
        // Every piece's outline written exactly as cut (nothing refitted).
        let mut edits = Vec::with_capacity(paths.len());
        for (u, p) in made.iter().zip(paths) {
            let j = self.shapes.iter().position(|s| s.uid == *u).ok_or_else(|| anyhow!("lost"))?;
            edits.push((j, p));
        }
        self.set_paths(&edits)?;
        self.sync()?;
        Ok(made)
    }

    /// Filled shape `i` cut at its walls (the lines Y drew) into objects of
    /// their own, any kind; the walls are used up. Returns them all.
    pub fn separate_at_walls(&mut self, i: usize) -> Result<Vec<usize>> {
        let (rings, rule) = self.fill_area(i)?;
        let Some(parts) = crate::design::walled_parts(&self.shapes[i].params, &rings, rule) else {
            bail!("draw a wall across it first (Y)");
        };
        let kind = self.shapes[i].params.kind.unwrap_or(Kind::Fill);
        let uid = self.shapes[i].uid;
        self.shapes[i].params.splits = None;
        self.shapes[i].params.pieces = None;
        // (Each piece's outline worked out from the shape as it was, then
        // all made at once.)
        let i = self.shapes.iter().position(|s| s.uid == uid).ok_or_else(|| anyhow!("lost"))?;
        let paths: Vec<BezPath> = parts.iter().map(|p| self.fit_kept(i, p)).collect();
        let made = self.pieces_at_once(uid, paths, kind)?;
        Ok(made.iter().filter_map(|u| self.shapes.iter().position(|s| s.uid == *u)).collect())
    }

    /// Whether filled shape `i` is in pieces that don't touch (what
    /// [`Document::separate_parts`], Break Apart, makes objects of).
    pub fn has_separate_parts(&self, i: usize) -> bool {
        let Ok((rings, rule)) = self.fill_area(i) else {
            return false;
        };
        // (One ring is one piece: no need to work it out.)
        rings.len() >= 2
            && boolean::parts(&rings, rule)
                .iter()
                .filter(|p| p.iter().map(|r| boolean::ring_area(r).abs()).sum::<f64>() > 4.0)
                .count()
                >= 2
    }

    /// Filled shape `i`'s pieces that don't touch, each made an object of
    /// its own (the first keeps the object; the rest are copies with the
    /// same thread and stitch). Returns them all; one piece: just it.
    pub fn separate_parts(&mut self, i: usize) -> Result<Vec<usize>> {
        let (rings, rule) = self.fill_area(i)?;
        let parts: Vec<Vec<Polyline>> = boolean::parts(&rings, rule)
            .into_iter()
            .filter(|p| p.iter().map(|r| boolean::ring_area(r).abs()).sum::<f64>() > 4.0)
            .collect();
        if parts.len() < 2 {
            return Ok(vec![i]);
        }
        let kind = self.shapes[i].params.kind.unwrap_or(Kind::Fill);
        let uid = self.shapes[i].uid;
        // (Each piece's outline worked out from the shape as it was, then
        // all made at once.)
        let i = self.shapes.iter().position(|s| s.uid == uid).ok_or_else(|| anyhow!("lost"))?;
        let paths: Vec<BezPath> = parts.iter().map(|p| self.fit_kept(i, p)).collect();
        let made = self.pieces_at_once(uid, paths, kind)?;
        // Every piece has an outline of its own now: what was bound to the
        // old one (columns held, walls, cuts) goes.
        for u in &made {
            if let Some(j) = self.shapes.iter().position(|s| s.uid == *u) {
                self.shapes[j].params.drop_outline_bound(false);
            }
        }
        self.sync()?;
        Ok(made.iter().filter_map(|u| self.shapes.iter().position(|s| s.uid == *u)).collect())
    }

    /// A piece cut out of shape `i` (still as it was), as a path that keeps
    /// what the shape had: every point of its outline stays where it was,
    /// a corner still a corner, and every point the cut made (where the
    /// line meets the edge, and along the line) is a corner too — so the
    /// cut edge stays straight, and nothing else goes soft or bulges.
    /// Only the stretches between those points are fitted.
    pub fn fit_kept(&self, i: usize, area: &[Polyline]) -> BezPath {
        let mut corners: Vec<P> = self
            .edit_path(i)
            .map(|p| p.iter().flat_map(|s| s.anchors.iter().map(|a| a.p)).collect())
            .unwrap_or_default();
        if let Ok((rings, _)) = self.fill_area(i) {
            // The outline's own points, by where they are (a grid, so a
            // big shape stays quick).
            const CELL: f64 = 1.0;
            const NEAR: f64 = 0.3;
            let cell = |q: P| ((q.x / CELL).floor() as i64, (q.y / CELL).floor() as i64);
            let mut grid: std::collections::HashMap<(i64, i64), Vec<P>> = std::collections::HashMap::new();
            for &q in rings.iter().flatten() {
                grid.entry(cell(q)).or_default().push(q);
            }
            let was = |q: P| {
                let (cx, cy) = cell(q);
                (-1..=1).any(|dx| (-1..=1).any(|dy| grid.get(&(cx + dx, cy + dy)).is_some_and(|v| v.iter().any(|o| o.dist(q) <= NEAR))))
            };
            corners.extend(area.iter().flatten().copied().filter(|&q| !was(q)));
        }
        fit(area, &corners)
    }

    /// A line (running stitch, an outline) cut where the line from `a` to
    /// `b` crosses it, as Y does a shape: exactly there, nothing redrawn,
    /// each piece an object of its own (`trim`: the thread cut there too —
    /// Shift+Y). Returns the pieces.
    pub fn cut_lines_along(&mut self, i: usize, a: P, b: P, trim: bool) -> Result<Vec<usize>> {
        let s = self.shapes.get(i).ok_or_else(|| anyhow!("no such object"))?;
        if !matches!(s.geometry, Geometry::Stroke { .. }) {
            bail!("that's not a line");
        }
        let path = self.edit_path(i)?;
        let pieces = super::exact_cut::cut_lines(&path, a, b).ok_or_else(|| anyhow!("draw across the line to cut it"))?;
        let uid = self.shapes[i].uid;
        let mut made = vec![uid];
        for piece in &pieces[1..] {
            let like = self.shapes.iter().position(|s| s.uid == uid).ok_or_else(|| anyhow!("lost"))?;
            let j = *self.duplicate(&[like], P::new(0.0, 0.0))?.first().ok_or_else(|| anyhow!("couldn't make it"))?;
            self.set_paths(&[(j, piece.clone())])?;
            let p = &mut self.shapes[j].params;
            (p.splits, p.pieces) = (None, None);
            if trim {
                p.trim_before = Some(true);
            }
            made.push(self.shapes[j].uid);
        }
        let i = self.shapes.iter().position(|s| s.uid == uid).ok_or_else(|| anyhow!("lost"))?;
        self.set_paths(&[(i, pieces[0].clone())])?;
        Ok(made.iter().filter_map(|u| self.shapes.iter().position(|s| s.uid == *u)).collect())
    }

    /// `path` made an object of its own, exactly as given, sewn as `kind`,
    /// with shape `like`'s thread, just after it in the sewing order.
    pub fn path_to_shape(&mut self, like: usize, path: BezPath, kind: Kind) -> Result<usize> {
        if path.is_empty() {
            bail!("nothing there to make a shape of");
        }
        let made = self.duplicate(&[like], P::new(0.0, 0.0))?;
        let j = *made.first().ok_or_else(|| anyhow!("couldn't make it"))?;
        self.set_paths(&[(j, path)])?;
        let s = &mut self.shapes[j];
        s.params.kind = Some(kind);
        (s.params.rails, s.params.splits, s.params.pieces, s.params.held, s.params.off) = (None, None, None, None, None);
        Ok(j)
    }

    /// `area` (design units) made an object of its own, sewn as `kind`,
    /// with shape `like`'s thread, just after it in the sewing order.
    pub fn area_to_shape(&mut self, like: usize, area: &[Polyline], kind: Kind) -> Result<usize> {
        let path = self.fit_kept(like, area);
        if path.is_empty() {
            bail!("that area is too small to make a shape of");
        }
        let made = self.duplicate(&[like], P::new(0.0, 0.0))?;
        let j = *made.first().ok_or_else(|| anyhow!("couldn't make it"))?;
        self.set_paths(&[(j, path)])?;
        let s = &mut self.shapes[j];
        s.params.kind = Some(kind);
        (s.params.rails, s.params.splits, s.params.pieces, s.params.held, s.params.off) = (None, None, None, None, None);
        Ok(j)
    }
}

/// Points of `sp` that bunch up within `near` (design units) of the one
/// kept before them, merged into it: the first of each bunch stays (its
/// way in), taking the last's way out. `only`: just these points.
pub fn merge_clusters(sp: &mut crate::bezier::SubPath, near: f64, only: Option<&[usize]>) -> usize {
    let mut out: Vec<crate::bezier::Anchor> = Vec::new();
    let mut gone = 0;
    for (k, a) in sp.anchors.iter().enumerate() {
        let may = only.is_none_or(|o| o.contains(&k));
        if let Some(last) = out.last_mut()
            && may
            && last.p.dist(a.p) < near
        {
            // (Its way out is the merged point's now.)
            let d = a.h_out - a.p;
            last.h_out = last.p + d;
            gone += 1;
            continue;
        }
        out.push(*a);
    }
    // A closed outline's last bunching into its first.
    if sp.closed && out.len() > 3 && out[0].p.dist(out[out.len() - 1].p) < near && only.is_none() {
        out.pop();
        gone += 1;
    }
    if out.len() >= 2 {
        sp.anchors = out;
    }
    gone
}

impl Document {
    /// Shape `i`'s bunched-up points merged (Object › Clean Up Clusters):
    /// points closer than `near_mm` to the one before them go into it, the
    /// outline otherwise as it was. `only`: the points picked (subpath,
    /// anchor). Returns how many went.
    pub fn clean_clusters(&mut self, i: usize, near_mm: f64, only: Option<&[crate::bezier::AnchorRef]>) -> Result<usize> {
        let mut path = self.edit_path(i)?;
        let mut gone = 0;
        for (s, sp) in path.iter_mut().enumerate() {
            let picked: Option<Vec<usize>> = only.map(|o| o.iter().filter(|r| r.0 == s).map(|r| r.1).collect());
            if picked.as_ref().is_some_and(|p| p.is_empty()) {
                continue;
            }
            gone += merge_clusters(sp, near_mm * 10.0, picked.as_deref());
        }
        if gone > 0 {
            self.set_path(i, &path)?;
        }
        Ok(gone)
    }
}

impl Document {
    /// Auto-digitize (a first pass): each filled shape of `indices` sewn
    /// the way its size says — narrow (on average under 7 mm across)
    /// satin, wider fill with its rows across its length; a shape that's
    /// Don't Stitch or hidden is left alone. Returns how many changed.
    pub fn auto_digitize(&mut self, indices: &[usize]) -> Result<usize> {
        let mut changed = 0;
        for &i in indices {
            let Some(s) = self.shapes.get(i) else { continue };
            if s.params.hidden() || s.params.kind == Some(Kind::Skip) || s.params.rails.is_some() {
                continue;
            }
            let Geometry::Fill { rings, rule } = &s.geometry else { continue };
            let norm = boolean::normalize(rings, *rule);
            let area: f64 = norm.iter().map(|r| boolean::ring_area(r)).sum::<f64>().abs();
            let perimeter: f64 = norm
                .iter()
                .map(|r| r.windows(2).map(|w| w[0].dist(w[1])).sum::<f64>() + r.first().zip(r.last()).map_or(0.0, |(a, b)| a.dist(*b)))
                .sum();
            if area < 1.0 || perimeter < 1.0 {
                continue;
            }
            // (A long band's width: twice its area over its outline.)
            let width_mm = 2.0 * area / perimeter / 10.0;
            // Its length's direction: the main axis of its outline points.
            let pts: Vec<P> = norm.iter().flatten().copied().collect();
            let n = pts.len() as f64;
            let c = pts.iter().fold(P::default(), |a, &p| a + p) * (1.0 / n);
            let (mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0);
            for p in &pts {
                let d = *p - c;
                sxx += d.x * d.x;
                syy += d.y * d.y;
                sxy += d.x * d.y;
            }
            let along = 0.5 * (2.0 * sxy).atan2(sxx - syy);
            let s = &mut self.shapes[i];
            if width_mm < 7.0 {
                s.params.kind = Some(Kind::Satin);
            } else {
                s.params.kind = Some(Kind::Fill);
                // Rows across the length: a little off square, as hand
                // digitizing does, so they don't line up with the edges.
                s.params.angle = Some(((along.to_degrees() + 90.0 + 10.0) % 180.0 + 180.0) % 180.0);
            }
            changed += 1;
        }
        if changed > 0 {
            self.sync()?;
        }
        Ok(changed)
    }
}

/// How Uniform reshapes a band's width along it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taper {
    /// The same width all along.
    Even,
    /// Thin, full in the middle, thin: symmetrical.
    Both,
    /// Thin at its start, full at its end.
    One,
}

/// `line` resampled at `n` points evenly along it.
fn resample(line: &[P], n: usize) -> Vec<P> {
    let mut acc = vec![0.0];
    for w in line.windows(2) {
        let l = *acc.last().unwrap() + w[0].dist(w[1]);
        acc.push(l);
    }
    let total = *acc.last().unwrap();
    (0..n)
        .map(|k| {
            let s = total * k as f64 / (n - 1) as f64;
            let j = acc.partition_point(|&a| a < s).clamp(1, line.len() - 1);
            let (a0, a1) = (acc[j - 1], acc[j]);
            let t = if a1 > a0 { (s - a0) / (a1 - a0) } else { 0.0 };
            line[j - 1] + (line[j] - line[j - 1]) * t
        })
        .collect()
}

/// Smooth a line of points by averaging each with its neighbours
/// (`passes` times), keeping the ends.
fn smooth(pts: &mut [P], passes: usize) {
    for _ in 0..passes {
        let old = pts.to_vec();
        for k in 1..pts.len().saturating_sub(1) {
            pts[k] = (old[k - 1] + old[k] * 2.0 + old[k + 1]) * 0.25;
        }
    }
}

impl Document {
    /// Uniform (U): shape `i`, a band (a crescent, a swoosh), redrawn clean:
    /// its centre line smoothed (no wobble) and its width along it even,
    /// or tapering evenly, as `taper` says. Works on a filled shape that
    /// reads as one column, and on a satin built with rails.
    pub fn uniform(&mut self, i: usize, taper: Taper) -> Result<()> {
        let s = self.shapes.get(i).ok_or_else(|| anyhow!("no object {i}"))?;
        // Its two edges, as a satin sees them.
        let mut probe = s.clone();
        probe.params.kind = Some(Kind::Satin);
        probe.params.splits = None;
        let cols: Vec<crate::stitch::satin::Rails> =
            crate::design::satin_rails(&probe).into_iter().filter_map(|r| r.ok()).collect();
        let [r] = cols.as_slice() else {
            bail!("Uniform works on one band at a time (this shape has {} parts as a satin)", cols.len());
        };
        if r.closed || r.a.len() < 2 || r.b.len() < 2 {
            bail!("Uniform works on a band with two ends, not a ring");
        }
        let n = 60;
        let (a, b) = (resample(&r.a, n), resample(&r.b, n));
        let mut centre: Vec<P> = a.iter().zip(&b).map(|(p, q)| (*p + *q) * 0.5).collect();
        let widths: Vec<f64> = a.iter().zip(&b).map(|(p, q)| p.dist(*q)).collect();
        smooth(&mut centre, 60);
        let full = widths.iter().cloned().fold(0.0_f64, f64::max);
        // (Even: the width most of it has — a bump doesn't pull it wider.)
        let mean = {
            let mut w = widths.clone();
            w.sort_by(f64::total_cmp);
            w[w.len() / 2]
        };
        let w_at = |k: usize| {
            let t = k as f64 / (n - 1) as f64;
            match taper {
                Taper::Even => mean,
                Taper::Both => full * (std::f64::consts::PI * t).sin().max(0.08),
                Taper::One => full * t.max(0.08),
            }
        };
        // Across the centre line at each point, on the side edge `a` was.
        let mut side_a = Vec::with_capacity(n);
        let mut side_b = Vec::with_capacity(n);
        for k in 0..n {
            let (p, q) = (centre[k.saturating_sub(1)], centre[(k + 1).min(n - 1)]);
            let t = q - p;
            let len = t.x.hypot(t.y).max(1e-9);
            let mut nrm = P::new(-t.y / len, t.x / len);
            // (Pointing the way edge `a` lies.)
            if (a[k] - centre[k]).x * nrm.x + (a[k] - centre[k]).y * nrm.y < 0.0 {
                nrm = nrm * -1.0;
            }
            let half = w_at(k) / 2.0;
            side_a.push(centre[k] + nrm * half);
            side_b.push(centre[k] - nrm * half);
        }
        let mut ring = side_a;
        ring.extend(side_b.into_iter().rev());
        let path = fit(&[ring], &[]);
        if path.is_empty() {
            bail!("couldn't redraw it");
        }
        self.set_paths(&[(i, path)])
    }
}

impl Document {
    /// Deboss (Object › Deboss): shape `top`'s outline pressed into fill
    /// `into` — the fill's needles drop along it, so the word or shape
    /// sinks in — and `top` itself not sewn (Don't Stitch), kept to change.
    pub fn deboss(&mut self, into: usize, top: usize) -> Result<()> {
        let lines: Vec<Vec<(f64, f64)>> = match &self.shapes.get(top).ok_or_else(|| anyhow!("no object {top}"))?.geometry {
            Geometry::Fill { rings, .. } => rings
                .iter()
                .map(|r| {
                    let mut l: Vec<(f64, f64)> = r.iter().map(|p| ((p.x / 10.0 * 100.0).round() / 100.0, (p.y / 10.0 * 100.0).round() / 100.0)).collect();
                    if let Some(&f) = l.first() {
                        l.push(f);
                    }
                    l
                })
                .collect(),
            Geometry::Stroke { lines, .. } => lines
                .iter()
                .map(|(l, _)| l.iter().map(|p| ((p.x / 10.0 * 100.0).round() / 100.0, (p.y / 10.0 * 100.0).round() / 100.0)).collect())
                .collect(),
        };
        if !matches!(self.shapes.get(into).map(|s| &s.geometry), Some(Geometry::Fill { .. })) {
            bail!("pick the fill to press it into, and the shape or word on top of it");
        }
        let s = &mut self.shapes[into];
        s.params.kind = Some(Kind::Fill);
        s.params.stamp = Some(lines);
        self.shapes[top].params.kind = Some(Kind::Skip);
        self.sync()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two squares overlapping 4 mm: the back (sewn first) 0–20 mm, the
    /// front 16–36 mm across.
    const PAIR: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="40mm" viewBox="0 0 100 40">
        <rect id="back fill pc=0" x="0" y="5" width="20" height="20" fill="#c00000"/>
        <rect id="front fill pc=0" x="16" y="5" width="20" height="20" fill="#0000c0"/>
    </svg>"##;

    #[test]
    fn spots_where_two_shapes_overlap_or_gap_are_marked() {
        // Overlapping 4 mm along an edge: marked, not a gap.
        let d = Document::from_svg(PAIR, "t", None).unwrap();
        let spots = d.uneven_spots(0.5);
        assert!(spots.iter().any(|s| !s.2), "{spots:?}");
        // Two squares 2 mm apart: a gap.
        let gap = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="40mm" viewBox="0 0 100 40">
            <rect id="a fill pc=0" x="0" y="5" width="20" height="20" fill="#c00000"/>
            <rect id="b fill pc=0" x="22" y="5" width="20" height="20" fill="#0000c0"/>
        </svg>"##;
        let d = Document::from_svg(gap, "t", None).unwrap();
        assert!(d.uneven_spots(0.5).iter().any(|s| s.2), "{:?}", d.uneven_spots(0.5));
        // A small square wholly on a big one: meant, nothing marked.
        let on = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
            <rect id="big fill pc=0" x="0" y="0" width="90" height="90" fill="#c00000"/>
            <rect id="small fill pc=0" x="30" y="30" width="20" height="20" fill="#0000c0"/>
        </svg>"##;
        let d = Document::from_svg(on, "t", None).unwrap();
        assert!(d.uneven_spots(0.5).is_empty(), "{:?}", d.uneven_spots(0.5));
    }

    /// Shift+Y works as a Y line: nothing is redrawn. Cut across a shape
    /// with corners and a curve — every point it had is still there with
    /// its handles, and every edge of the pieces lies on the old outline
    /// (or on the wall). Straight through, through the curve, and a square
    /// drawn inside: on a fill, a satin and Don't Stitch.
    #[test]
    fn a_shift_y_cut_redraws_nothing_it_only_adds_the_wall() {
        for kind in ["fill", "satin", "skip"] {
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="60mm" viewBox="0 0 100 60">
                <path id="x_{kind}" d="M0 0 L40 0 C55 10 55 30 40 40 L0 40 Z" fill="#c00000"/></svg>"##
            );
            let on_outline = |d: &Document, before: &BezPath, q: P| {
                before.iter().any(|sp| {
                    sp.segments().iter().any(|&(a, b)| {
                        let c = sp.cubic(a, b);
                        (0..=4000).any(|k| crate::bezier::cubic_at(&c, k as f64 / 4000.0).dist(q) < 0.6)
                    })
                }) || { let _ = d; false }
            };
            // (Where the shape is: the design sits centred, so from its own
            // corner — the top-left of its square part.)
            let o = {
                let d = Document::from_svg(&svg, "t", None).unwrap();
                let path = d.edit_path(0).unwrap();
                path.iter().flat_map(|sp| sp.anchors.iter()).fold(P::new(f64::MAX, f64::MAX), |m, a| P::new(m.x.min(a.p.x), m.y.min(a.p.y)))
            };
            let at = |x: f64, y: f64| o + P::new(x, y);
            for (what, wall, loop_) in [
                ("straight through", vec![at(200.0, -20.0), at(200.0, 420.0)], false),
                ("through the curve", vec![at(-20.0, 200.0), at(560.0, 200.0)], false),
                ("a square inside", vec![at(100.0, 100.0), at(200.0, 100.0), at(200.0, 200.0), at(100.0, 200.0)], true),
            ] {
                let mut d = Document::from_svg(&svg, "t", None).unwrap();
                let i = 0;
                let before = d.edit_path(i).unwrap();
                let n = wall.len();
                let segs: Vec<(P, P)> = (0..if loop_ { n } else { n - 1 }).map(|k| (wall[k], wall[(k + 1) % n])).collect();
                for &(a, b) in &segs {
                    d.add_split(i, a, b).unwrap();
                }
                let made = d.cut_at_wall(i, segs[0]).unwrap_or_else(|e| panic!("{kind} {what}: {e}"));
                assert_eq!(made.len(), 2, "{kind} {what}: two objects");
                let after: Vec<BezPath> = made.iter().map(|&k| d.edit_path(k).unwrap()).collect();
                // Every point it had: still there, handles and all (on a
                // curve that's cut, its handles shorten — the curve's the same).
                // (To a thousandth of a unit — a ten-thousandth of a mm: a
                // piece written into its group beside the shape is rounded
                // that finely in the file.)
                let near = |x: P, y: P| x.dist(y) < 1e-3;
                for a in before.iter().flat_map(|sp| sp.anchors.iter()) {
                    let kept = after.iter().flatten().flat_map(|sp| sp.anchors.iter()).any(|b| near(b.p, a.p));
                    assert!(kept, "{kind} {what}: point {:?} kept", a.p);
                    if what == "straight through" {
                        let same = after.iter().flatten().flat_map(|sp| sp.anchors.iter()).any(|b| near(b.p, a.p) && (near(b.h_in, a.h_in) || near(b.h_out, a.h_out)));
                        assert!(same, "{kind} {what}: point {:?} keeps its handles", a.p);
                    }
                }
                // Every edge of the pieces: on the old outline or the wall.
                let on_wall = |q: P| {
                    segs.iter().any(|&(a, b)| {
                        let ab = b - a;
                        let t = ((q - a).dot(ab) / ab.dot(ab)).clamp(-0.1, 1.1);
                        (a + ab * t).dist(q) < 0.6
                    })
                };
                for sp in after.iter().flatten() {
                    for (a, b) in sp.segments() {
                        let c = sp.cubic(a, b);
                        for k in 0..=20 {
                            let q = crate::bezier::cubic_at(&c, k as f64 / 20.0);
                            assert!(on_outline(&d, &before, q) || on_wall(q), "{kind} {what}: {q:?} is off the old outline");
                        }
                    }
                }
            }
        }
    }

    fn find(d: &Document, name: &str) -> usize {
        d.shapes.iter().position(|s| s.id.starts_with(name) && matches!(s.geometry, Geometry::Fill { .. })).unwrap()
    }

    fn xs(d: &Document, i: usize) -> (f64, f64) {
        match &d.shapes[i].geometry {
            Geometry::Fill { rings, .. } => rings.iter().flatten().map(|p| p.x).fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x))),
            _ => unreachable!(),
        }
    }

    fn lasso(d: &Document) -> Vec<P> {
        let (mut lo, mut hi) = (P::new(f64::MAX, f64::MAX), P::new(f64::MIN, f64::MIN));
        for s in &d.shapes {
            if let Geometry::Fill { rings, .. } = &s.geometry {
                for p in rings.iter().flatten() {
                    (lo.x, lo.y, hi.x, hi.y) = (lo.x.min(p.x), lo.y.min(p.y), hi.x.max(p.x), hi.y.max(p.y));
                }
            }
        }
        let pad = 20.0;
        vec![P::new(lo.x - pad, lo.y - pad), P::new(hi.x + pad, lo.y - pad), P::new(hi.x + pad, hi.y + pad), P::new(lo.x - pad, hi.y + pad)]
    }

    fn all(d: &Document) -> String {
        d.shapes.iter().enumerate().map(|(i, s)| format!("{i} {} {:?}", s.id, xs_any(s))).collect::<Vec<_>>().join("; ")
    }

    fn xs_any(s: &crate::svg::Shape) -> Option<(f64, f64)> {
        match &s.geometry {
            Geometry::Fill { rings, .. } => Some(rings.iter().flatten().map(|p| p.x).fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)))),
            _ => None,
        }
    }

    #[test]
    fn pieces_that_don_t_touch_become_objects_of_their_own() {
        // One object, two squares apart.
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="40mm" viewBox="0 0 100 40">
            <path id="two fill" d="M0 5 H10 V15 H0 Z M30 5 H40 V15 H30 Z" fill="#c00000"/>
        </svg>"##;
        let mut d = Document::from_svg(svg, "t", None).unwrap();
        let i = find(&d, "two");
        let n = d.shapes.len();
        let made = d.separate_parts(i).unwrap();
        assert_eq!(made.len(), 2);
        assert_eq!(d.shapes.len(), n + 1);
        // Already one piece: left as it is.
        assert_eq!(d.separate_parts(made[0]).unwrap(), vec![made[0]]);
    }

    #[test]
    fn cut_pieces_stay_in_their_group_and_sew_where_the_shape_was() {
        // A border in a group, sewn before a shape that comes after it:
        // its pieces stay in that group, beside it, not out at the end.
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="40mm" viewBox="0 0 100 40">
            <g id="letter">
              <rect id="base fill" x="50" y="0" width="20" height="20" fill="#0000c0"/>
              <g id="border">
                <path id="two satin" d="M0 5 H10 V15 H0 Z M30 5 H40 V15 H30 Z" fill="#ffffff"/>
              </g>
            </g>
            <rect id="last fill" x="80" y="0" width="10" height="10" fill="#00c000"/>
        </svg>"##;
        let mut d = Document::from_svg(svg, "t", None).unwrap();
        let i = find(&d, "two");
        let groups = d.shapes[i].groups.clone();
        assert!(!groups.is_empty());
        let made = d.separate_parts(i).unwrap();
        assert_eq!(made.len(), 2);
        for &k in &made {
            assert_eq!(d.shapes[k].groups, groups, "each piece in the border's group");
            assert_eq!(d.shapes[k].params.kind, Some(Kind::Satin));
        }
        let (lo, hi) = (*made.iter().min().unwrap(), *made.iter().max().unwrap());
        assert_eq!(hi - lo, 1, "the pieces sewn one after the other");
        let last = find(&d, "last");
        assert!(last > hi, "the shape after the group still sews after them");
        // And so it comes back from the file.
        d.sync().unwrap();
        let back = Document::from_svg(&d.xml, "t", None).unwrap();
        let in_group = back.shapes.iter().filter(|s| s.groups == groups).count();
        assert_eq!(in_group, 2, "both pieces in the group in the file");
    }

    #[test]
    fn a_satin_ring_parts_with_a_line_across_each_side() {
        for kind in ["fill", "satin"] {
            let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="80mm" viewBox="0 0 100 80">
                <path id="ring {kind}" d="M10 10 L90 10 L90 70 L10 70 Z M13 13 L13 67 L87 67 L87 13 Z" fill="#ffffff"/>
            </svg>"##);
            let mut d = Document::from_svg(&svg, "t", None).unwrap();
            let i = find(&d, "ring");
            let (lo, hi) = xs(&d, i);
            let ys: Vec<f64> = match &d.shapes[i].geometry {
                Geometry::Fill { rings, .. } => rings.iter().flatten().map(|p| p.y).collect(),
                _ => unreachable!(),
            };
            let y = (ys.iter().cloned().fold(f64::MAX, f64::min) + ys.iter().cloned().fold(f64::MIN, f64::max)) / 2.0;
            let w = hi - lo;
            let left = (P::new(lo - 10.0, y), P::new(lo + 0.12 * w, y));
            let right = (P::new(hi + 10.0, y), P::new(hi - 0.12 * w, y));
            d.add_split(i, left.0, left.1).unwrap();
            assert!(d.wall_to_cut_or_wait(i, left).unwrap().is_none(), "{kind}: one side waits");
            d.add_split(i, right.0, right.1).unwrap();
            let got = d.wall_to_cut_or_wait(i, right).unwrap_or_else(|e| panic!("{kind}: {e}"));
            assert_eq!(got.map(|v| v.len()), Some(2), "{kind}: the other side parts it");
        }
    }

    #[test]
    fn deboss_presses_a_shape_into_a_fill() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="60mm" height="60mm" viewBox="0 0 60 60">
            <rect id="base fill" x="0" y="0" width="50" height="50" fill="#c00000"/>
            <rect id="word fill" x="15" y="15" width="20" height="20" fill="#ffffff"/>
        </svg>"##;
        let mut d = Document::from_svg(svg, "t", None).unwrap();
        let before = d.plan().per_shape[find(&d, "base")];
        let (b, w) = (find(&d, "base"), find(&d, "word"));
        d.deboss(b, w).unwrap();
        let (b, w) = (find(&d, "base"), find(&d, "word"));
        assert_eq!(d.shapes[w].params.kind, Some(Kind::Skip));
        assert!(d.shapes[b].params.stamp.is_some());
        let after = d.plan().per_shape[b];
        assert!(after > before, "needles drop along the word: {after} vs {before}");
        // Kept through saving.
        let again = Document::from_svg(&d.to_svg().unwrap(), "t", None).unwrap();
        assert!(again.shapes[find(&again, "base")].params.stamp.is_some());
    }

    #[test]
    fn uniform_evens_out_a_lumpy_band() {
        // A bar 4 mm tall with a bump in its top edge.
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="40mm" viewBox="0 0 100 40">
            <path id="band satin" d="M0 10 L20 10 L25 7 L30 10 L60 10 L60 14 L0 14 Z" fill="#c00000"/>
        </svg>"##;
        let mut d = Document::from_svg(svg, "t", None).unwrap();
        let i = find(&d, "band");
        d.uniform(i, Taper::Even).unwrap();
        let i = find(&d, "band");
        // The bump's gone: the top edge no higher than a hair over the rest.
        let ys: Vec<f64> = match &d.shapes[i].geometry {
            Geometry::Fill { rings, .. } => rings.iter().flatten().map(|p| p.y).collect(),
            _ => unreachable!(),
        };
        let (top, bottom) = (ys.iter().cloned().fold(f64::MAX, f64::min), ys.iter().cloned().fold(f64::MIN, f64::max));
        let tall_mm = (bottom - top) / 10.0;
        assert!(tall_mm < 5.5, "evened out: {tall_mm} mm tall (was 7 with the bump)");
    }

    #[test]
    fn auto_digitize_makes_narrow_shapes_satin_and_wide_ones_fill() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="60mm" viewBox="0 0 100 60">
            <rect id="thin" x="0" y="0" width="60" height="4" fill="#c00000"/>
            <rect id="wide" x="0" y="10" width="60" height="40" fill="#0000c0"/>
        </svg>"##;
        let mut d = Document::from_svg(svg, "t", None).unwrap();
        let all: Vec<usize> = (0..d.shapes.len()).collect();
        assert_eq!(d.auto_digitize(&all).unwrap(), 2);
        let k = |id: &str| d.shapes.iter().find(|s| s.id.starts_with(id)).unwrap().params.kind;
        assert_eq!(k("thin"), Some(Kind::Satin));
        assert_eq!(k("wide"), Some(Kind::Fill));
    }

    #[test]
    fn bunched_points_merge_and_the_rest_stay() {
        use crate::bezier::{Anchor, SubPath};
        let c = |x: f64, y: f64| Anchor::corner(P::new(x, y));
        let mut sp = SubPath { anchors: vec![c(0.0, 0.0), c(100.0, 0.0), c(101.0, 1.0), c(102.0, 0.0), c(100.0, 100.0), c(0.0, 100.0)], closed: true };
        let gone = merge_clusters(&mut sp, 5.0, None);
        assert_eq!(gone, 2);
        let pts: Vec<P> = sp.anchors.iter().map(|a| a.p).collect();
        assert_eq!(pts, vec![P::new(0.0, 0.0), P::new(100.0, 0.0), P::new(100.0, 100.0), P::new(0.0, 100.0)]);
    }

    #[test]
    fn walls_work_on_every_kind_and_separate_into_objects() {
        for kind in ["fill", "skip", "satin"] {
            let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="40mm" viewBox="0 0 100 40">
                <rect id="sq {kind}" x="0" y="5" width="20" height="20" fill="#c00000"/>
            </svg>"##);
            let mut d = Document::from_svg(&svg, "t", None).unwrap();
            let i = find(&d, "sq");
            let (lo, hi) = xs(&d, i);
            let mid = (lo + hi) / 2.0;
            d.add_split(i, P::new(mid, -1000.0), P::new(mid, 1000.0)).unwrap_or_else(|e| panic!("{kind}: {e}"));
            assert_eq!(d.shapes.len(), 1, "{kind}: a wall keeps one object");
            let made = d.separate_at_walls(i).unwrap_or_else(|e| panic!("{kind}: {e}"));
            assert_eq!(made.len(), 2, "{kind}");
            for &k in &made {
                let (a, b) = xs(&d, k);
                assert!((b - a - (hi - lo) / 2.0).abs() < 1.5, "{kind}: each half wide: {a}..{b}");
                assert!(d.shapes[k].params.splits.is_none(), "{kind}: walls used up");
            }
        }
    }

    #[test]
    fn a_wall_shift_clicked_becomes_a_cut_and_the_other_walls_stay() {
        for kind in ["fill", "skip", "satin"] {
            let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="40mm" viewBox="0 0 100 40">
                <rect id="sq {kind}" x="0" y="5" width="30" height="20" fill="#c00000"/>
            </svg>"##);
            let mut d = Document::from_svg(&svg, "t", None).unwrap();
            let i = find(&d, "sq");
            let (lo, hi) = xs(&d, i);
            let third = (hi - lo) / 3.0;
            let (a, b) = (lo + third, lo + 2.0 * third);
            d.add_split(i, P::new(a, -1000.0), P::new(a, 1000.0)).unwrap();
            d.add_split(i, P::new(b, -1000.0), P::new(b, 1000.0)).unwrap();
            let line = {
                let l = d.shapes[i].params.splits.as_ref().unwrap()[0];
                (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0))
            };
            let made = d.cut_at_wall(i, line).unwrap_or_else(|e| panic!("{kind}: {e}"));
            assert_eq!(made.len(), 2, "{kind}: cut in two at the clicked wall only");
            let walls: usize = made.iter().map(|&k| d.shapes[k].params.splits.as_ref().map_or(0, |s| s.len())).sum();
            assert_eq!(walls, 1, "{kind}: the other wall stays, on its piece");
        }
    }

    #[test]
    fn shift_y_cuts_a_fill_into_separate_objects() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="40mm" viewBox="0 0 100 40">
            <rect id="sq fill" x="0" y="5" width="20" height="20" fill="#c00000"/>
        </svg>"##;
        let mut d = Document::from_svg(svg, "t", None).unwrap();
        let i = find(&d, "sq");
        let (lo, hi) = xs(&d, i);
        let mid = (lo + hi) / 2.0;
        let n = d.shapes.len();
        let made = d.cut_shape_along(i, P::new(mid, -1000.0), P::new(mid, 1000.0)).unwrap();
        assert_eq!(made.len(), 2);
        assert_eq!(d.shapes.len(), n + 1);
        for &k in &made {
            let (a, b) = xs(&d, k);
            assert!((b - a - (hi - lo) / 2.0).abs() < 1.5, "each half wide: {a}..{b}");
            assert_eq!(d.shapes[k].params.kind, Some(Kind::Fill));
        }
    }

    #[test]
    fn the_magic_wand_floods_to_the_walls_and_makes_a_shape_of_the_area() {
        // A 20 mm square with a wall across its middle.
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="40mm" viewBox="0 0 100 40">
            <rect id="sq skip" x="0" y="5" width="20" height="20" fill="#c00000"/>
        </svg>"##;
        let mut d = Document::from_svg(svg, "t", None).unwrap();
        let i = find(&d, "sq");
        let (lo, hi) = xs(&d, i);
        let ys: Vec<f64> = match &d.shapes[i].geometry {
            Geometry::Fill { rings, .. } => rings.iter().flatten().map(|p| p.y).collect(),
            _ => unreachable!(),
        };
        let (top, bottom) = (ys.iter().cloned().fold(f64::MAX, f64::min), ys.iter().cloned().fold(f64::MIN, f64::max));
        let mid = (lo + hi) / 2.0;
        let wall = vec![vec![P::new(mid, top - 5.0), P::new(mid, bottom + 5.0)]];
        let left = d.area_at(i, &wall, P::new(lo + 10.0, (top + bottom) / 2.0)).expect("an area");
        let ext = |r: &[Polyline]| r.iter().flatten().map(|p| p.x).fold((f64::MAX, f64::MIN), |(a, c), x| (a.min(x), c.max(x)));
        let (l0, l1) = ext(&left);
        assert!((l0 - lo).abs() < 1.0 && (l1 - mid).abs() < 1.0, "the left half: {l0}..{l1} of {lo}..{hi}");
        let n = d.shapes.len();
        let j = d.area_to_shape(i, &left, Kind::Satin).unwrap();
        assert_eq!(d.shapes.len(), n + 1);
        assert_eq!(d.shapes[j].params.kind, Some(Kind::Satin));
        let (m0, m1) = xs(&d, j);
        assert!((m0 - lo).abs() < 1.0 && (m1 - mid).abs() < 1.5, "made {m0}..{m1}");
    }

    #[test]
    fn the_back_is_trimmed_to_the_front_s_needle_points_plus_the_overlap() {
        let mut d = Document::from_svg(PAIR, "t", None).unwrap();
        let (b, f) = (find(&d, "back"), find(&d, "front"));
        let front_left = xs(&d, f).0;
        let area = lasso(&d);
        let before = all(&d);
        let change = d.needle_fit_preview(b, f, &area, 1.0, false).unwrap();
        let ext = |r: &[Polyline]| r.iter().flatten().map(|p| (p.x, p.y)).fold((f64::MAX, f64::MIN, f64::MAX, f64::MIN), |(a, c, e, g), (x, y)| (a.min(x), c.max(x), e.min(y), g.max(y)));
        let before = format!("{before}; change {:?} in {} rings", ext(&change), change.len());
        d.needle_fit(b, f, &area, 1.0, false).unwrap();
        let before = format!("{before}; path now {:?}", d.edit_path(find(&d, "back")).map(|p| p.iter().flat_map(|s| s.anchors.iter().map(|a| (a.p.x.round(), a.p.y.round()))).collect::<Vec<_>>()).ok());
        let (b, f) = (find(&d, "back"), find(&d, "front"));
        let unit = (xs(&d, f).1 - xs(&d, f).0) / 20.0; // design units per mm
        let edge = xs(&d, b).1;
        assert!((edge - (front_left + unit)).abs() < unit * 0.15, "1 mm under the front: {edge} vs {front_left} (unit {unit}); before: {before}; after: {}", all(&d));
    }

    #[test]
    fn a_gap_is_closed_up_to_the_front_and_the_overlap_under_it() {
        // 2 mm apart.
        let svg = PAIR.replace(r#"x="16""#, r#"x="22""#);
        let mut d = Document::from_svg(&svg, "t", None).unwrap();
        let (b, f) = (find(&d, "back"), find(&d, "front"));
        let front_left = xs(&d, f).0;
        let unit = (xs(&d, f).1 - xs(&d, f).0) / 20.0;
        let area = lasso(&d);
        let before = all(&d);
        d.needle_fit(b, f, &area, 0.5, true).unwrap();
        let b = find(&d, "back");
        let edge = xs(&d, b).1;
        assert!((edge - (front_left + unit * 0.5)).abs() < unit * 0.15, "reaches 0.5 mm under: {edge} vs {front_left} (unit {unit}); before: {before}; after: {}", all(&d));
    }
}

/// Walls joined end to end, as one line of points in order; whether it
/// comes back round to its start (a shape drawn inside). None if they
/// branch.
fn wall_line(lines: &[(P, P)]) -> Option<(Vec<P>, bool)> {
    const SAME_END: f64 = 1.0;
    let first = *lines.first()?;
    let mut left: Vec<(P, P)> = lines[1..].to_vec();
    let mut pts = vec![first.0, first.1];
    // Grow from the back, then from the front.
    for front in [false, true] {
        loop {
            let end = if front { pts[0] } else { *pts.last()? };
            let Some(k) = left.iter().position(|&(a, b)| a.dist(end) < SAME_END || b.dist(end) < SAME_END) else { break };
            let (a, b) = left.remove(k);
            let next = if a.dist(end) < SAME_END { b } else { a };
            if front { pts.insert(0, next) } else { pts.push(next) }
        }
    }
    if !left.is_empty() {
        return None;
    }
    let closed = pts.len() >= 4 && pts[0].dist(*pts.last()?) < SAME_END;
    if closed {
        pts.pop();
    }
    Some((pts, closed))
}
