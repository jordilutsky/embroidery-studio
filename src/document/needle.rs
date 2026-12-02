//! Needle-point fit: where two filled shapes meet, the one sewn first (the
//! back) is trimmed so its edge lies where the other's needle points land
//! (its outline grown by its pull compensation), less the overlap asked
//! for, or grown across a gap to it. Only inside an area drawn round the
//! spot (a lasso), so the rest of each outline stays as it is.

use super::Document;
use super::build::fit;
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

    /// `area` (design units) made an object of its own, sewn as `kind`,
    /// with shape `like`'s thread, just after it in the sewing order.
    pub fn area_to_shape(&mut self, like: usize, area: &[Polyline], kind: Kind) -> Result<usize> {
        let path = fit(area, &[]);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Two squares overlapping 4 mm: the back (sewn first) 0–20 mm, the
    /// front 16–36 mm across.
    const PAIR: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="40mm" viewBox="0 0 100 40">
        <rect id="back fill pc=0" x="0" y="5" width="20" height="20" fill="#c00000"/>
        <rect id="front fill pc=0" x="16" y="5" width="20" height="20" fill="#0000c0"/>
    </svg>"##;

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
