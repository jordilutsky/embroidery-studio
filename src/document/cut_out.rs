//! Shift+Y, the Cut tool (Dec 13): a path clicked out pen-style across
//! filled shapes. An open path from edge to edge is ZigZag's Knife (see
//! `build.rs`), its ends reached a little past where they were clicked
//! ([`reach_past`]); a loop closed on its first point cuts what's inside
//! it out as a shape of its own ([`Document::cut_out`]).

use super::Document;
use super::build::{Made, SAME, SLIVER, area_of, fit, off_segment, op, parts_kept};
use crate::bezier::BezPath;
use crate::boolean::PathOp;
use crate::geom::{P, Polyline, point_inside};
use crate::params::Kind;
use crate::svg::Geometry;
use anyhow::{Result, anyhow, bail};

/// How far past each end an open cut reaches (units: 0.5 mm), so a click
/// snapped onto an edge, or a hair inside it, still cuts right through.
pub const CUT_REACH: f64 = 5.0;

/// `path` with each end reached `d` further out along its own segment.
pub fn reach_past(path: &[P], d: f64) -> Vec<P> {
    let mut out = path.to_vec();
    let n = out.len();
    if n < 2 {
        return out;
    }
    let push = |end: P, from: P| -> P {
        let v = end - from;
        let l = v.len();
        if l < 1e-9 { end } else { end + v * (d / l) }
    };
    out[0] = push(path[0], path[1]);
    out[n - 1] = push(path[n - 1], path[n - 2]);
    out
}

/// A piece's outline flattened, for its size and what's inside it.
fn flat(piece: &BezPath) -> Vec<Polyline> {
    piece
        .iter()
        .map(|sp| sp.segments().iter().flat_map(|&(a, b)| crate::bezier::sample(&sp.cubic(a, b), 16)).collect())
        .collect()
}

impl Document {
    /// Filled shape `i` cut along the open path `path` (design units, the
    /// points as clicked) into objects of their own. Exactly where it can
    /// be: each piece its outline as it was — its own anchors and handles —
    /// split where the path crosses it, the path the edge the pieces share.
    /// Else with the Knife, each end reached [`CUT_REACH`] on past its
    /// click (never back into the shape: an end on an inside corner point
    /// stays on it, and the Knife goes out through it). The first piece
    /// is the object as it was; its walls each go to the piece holding
    /// their middle. An error, the shape as it was, if the path doesn't
    /// part it.
    pub fn cut_along(&mut self, i: usize, path: &[P]) -> Result<Vec<usize>> {
        if path.len() < 2 {
            bail!("click at least two points across the shape");
        }
        if !self.builds(i) {
            bail!("that's not a filled shape");
        }
        let (rings, rule) = self.area(i);
        // (TQ_TIME set: how it was cut, for the tests. Counts only.)
        let say = |what: String| {
            if std::env::var_os("TQ_TIME").is_some() {
                eprintln!("        cut_along: {what}");
            }
        };
        let exact = self.edit_path(i).ok().and_then(|outline| super::exact_cut::cut(&outline, path, false, rule));
        say(match &exact {
            None => "exact: no".into(),
            Some(p) => format!("exact: {} pieces, sizes {:?}", p.len(), p.iter().map(|p| area_of(&flat(p)).round()).collect::<Vec<_>>()),
        });
        if let Some(pieces) = exact
            && pieces.len() >= 2
            && pieces.iter().all(|p| area_of(&flat(p)) > SLIVER)
        {
            let kind = self.shapes[i].params.kind.unwrap_or(Kind::Fill);
            let uid = self.shapes[i].uid;
            let walls: Vec<[f64; 4]> = self.shapes[i].params.splits.clone().unwrap_or_default();
            self.shapes[i].params.splits = None;
            self.shapes[i].params.pieces = None;
            let made = self.pieces_at_once(uid, pieces.clone(), kind)?;
            for (n, piece) in pieces.iter().enumerate() {
                let f = flat(piece);
                let keep: Vec<[f64; 4]> = walls
                    .iter()
                    .copied()
                    .filter(|l| point_inside(&f, rule, P::new((l[0] + l[2]) * 5.0, (l[1] + l[3]) * 5.0)))
                    .collect();
                if let Some(j) = self.shapes.iter().position(|s| s.uid == made[n]) {
                    self.shapes[j].params.splits = (!keep.is_empty()).then_some(keep);
                    self.shapes[j].params.pieces = None;
                }
            }
            self.sync()?;
            return Ok(made.iter().filter_map(|u| self.shapes.iter().position(|s| s.uid == *u)).collect());
        }
        let mut cut = path.to_vec();
        let reached = reach_past(path, CUT_REACH);
        let n = cut.len();
        for k in [0, n - 1] {
            if !point_inside(&rings, rule, reached[k]) {
                cut[k] = reached[k];
            }
        }
        let got = self.knife(&[i], &cut);
        say(match &got {
            Ok(p) => format!("knife: {} pieces", p.len()),
            Err(e) => format!("knife: {e:#}"),
        });
        got
    }

    /// A line (running stitch, an outline) cut wherever the path `path`
    /// crosses it, exactly there, each piece an object of its own.
    /// Returns the pieces; an error if the path crosses it nowhere.
    pub fn cut_line_along(&mut self, i: usize, path: &[P]) -> Result<Vec<usize>> {
        let s = self.shapes.get(i).ok_or_else(|| anyhow!("no such object"))?;
        if !matches!(s.geometry, Geometry::Stroke { .. }) {
            bail!("that's not a line");
        }
        let mut uids = vec![s.uid];
        let mut any = false;
        for w in path.windows(2) {
            let mut next = Vec::new();
            for u in uids {
                let Some(k) = self.shapes.iter().position(|s| s.uid == u) else { continue };
                match self.cut_lines_along(k, w[0], w[1], true) {
                    Ok(made) => {
                        any = true;
                        next.extend(made.into_iter().map(|m| self.shapes[m].uid));
                    }
                    Err(_) => next.push(u),
                }
            }
            next.dedup();
            uids = next;
        }
        if !any {
            bail!("draw across the line to cut it");
        }
        Ok(uids.iter().filter_map(|u| self.shapes.iter().position(|s| s.uid == *u)).collect())
    }
}

impl Document {
    /// Cut the filled shapes among `indices` along the closed loop `ring`
    /// (design units, straight sides): what's inside the loop becomes a
    /// shape of its own (one per part), and what's outside another, each
    /// with the original's look, in its group and its place in the sewing
    /// order. The outside has a hole where the loop lies inside it, or is
    /// in pieces where the loop crosses its edge. A shape the loop misses,
    /// or takes in whole, is left as it is. Returns the indices of the
    /// inside pieces and of the outside pieces.
    pub fn cut_out(&mut self, indices: &[usize], ring: &[P]) -> Result<(Vec<usize>, Vec<usize>)> {
        if ring.len() < 3 {
            bail!("click at least three points round the part to cut out");
        }
        let uids: Vec<usize> = indices
            .iter()
            .filter(|&&i| self.builds(i))
            .map(|&i| self.shapes[i].uid)
            .collect();
        self.sync()?;
        let lasso: Vec<Polyline> = vec![ring.to_vec()];
        let n = ring.len();
        let on_loop = |p: P| (0..n).any(|k| off_segment(p, ring[k], ring[(k + 1) % n]) <= SAME);
        let mut made: Vec<Made> = Vec::new();
        let mut inside_flags: Vec<bool> = Vec::new();
        let mut gone = Vec::new();
        for i in self.uid_indices(&uids) {
            let area = self.clean_area(i);
            let inside = parts_kept(&op(&area, &lasso, PathOp::Intersect));
            let outside = parts_kept(&op(&area, &lasso, PathOp::MinusFront));
            if inside.is_empty() || outside.is_empty() {
                continue;
            }
            let (color, params, name) = (self.shapes[i].color, self.made_params(i), self.name_of(i));
            // The loop's points, and where it crosses the outline, are
            // corners of the pieces.
            let mut corners = self.corners_of(i);
            corners.extend(ring.iter().copied());
            for part in inside.iter().chain(&outside) {
                corners.extend(part.iter().flatten().copied().filter(|&p| on_loop(p)));
            }
            let before = made.len();
            // (The outside first, the inside sewn after it, on top.)
            let all = outside.into_iter().map(|p| (p, false)).chain(inside.into_iter().map(|p| (p, true)));
            for (part, is_in) in all {
                if area_of(&part) <= 0.0 {
                    continue;
                }
                let path = fit(&part, &corners);
                if !path.is_empty() {
                    made.push(Made {
                        path,
                        beside: i,
                        color,
                        params: params.clone(),
                        name: name.clone(),
                        keep: None,
                        line: None,
                    });
                    inside_flags.push(is_in);
                }
            }
            if made.len() - before >= 2 && inside_flags[before..].contains(&true) {
                // (A trim before the shape comes before its first piece; a
                // trim or stop after it, after its last.)
                let own = &self.shapes[i].params;
                made[before].params.trim_before = own.trim_before;
                if let Some(last) = made.last_mut() {
                    (last.params.trim, last.params.stop, last.params.join) = (own.trim, own.stop, own.join);
                }
                gone.push(i);
            } else {
                made.truncate(before);
                inside_flags.truncate(before);
            }
        }
        if made.is_empty() {
            bail!("the loop has to go round part of a filled shape");
        }
        let gone = self.with_outlines(&gone);
        let idx = self.insert_made(made, &gone)?;
        let (mut inside, mut outside) = (Vec::new(), Vec::new());
        for (k, i) in idx.into_iter().enumerate() {
            if inside_flags.get(k).copied().unwrap_or(true) {
                inside.push(i);
            } else {
                outside.push(i);
            }
        }
        Ok((inside, outside))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boolean;
    use crate::params::Kind;

    fn doc() -> Document {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="60mm" height="60mm" viewBox="0 0 60 60">
            <rect id="box" x="10" y="10" width="40" height="30" fill="#c00000"/></svg>"##;
        Document::from_svg(svg, "t", None).unwrap()
    }

    /// A point of the document (mm from its corner) in design units.
    fn pt(d: &Document, x: f64, y: f64) -> P {
        P::new(x * 10.0, y * 10.0) - d.offset
    }

    fn filled(d: &Document) -> Vec<usize> {
        (0..d.shapes.len()).filter(|&i| d.builds(i)).collect()
    }

    fn rings_of(d: &Document, i: usize) -> usize {
        let (rings, rule) = d.area(i);
        boolean::normalize(&rings, rule).len()
    }

    fn mm2(d: &Document, i: usize) -> f64 {
        let (rings, rule) = d.area(i);
        boolean::parts(&rings, rule).iter().map(|p| area_of(p)).sum::<f64>() / 100.0
    }

    #[test]
    fn reach_past_pushes_each_end_out_along_its_own_segment() {
        let path = [P::new(0.0, 0.0), P::new(10.0, 0.0), P::new(10.0, 10.0)];
        let out = reach_past(&path, 5.0);
        assert!(out[0].dist(P::new(-5.0, 0.0)) < 1e-9, "{:?}", out[0]);
        assert_eq!(out[1], path[1]);
        assert!(out[2].dist(P::new(10.0, 15.0)) < 1e-9, "{:?}", out[2]);
        // One point: nothing to reach along.
        assert_eq!(reach_past(&path[..1], 5.0), path[..1].to_vec());
    }

    #[test]
    fn a_cut_clicked_exactly_on_both_edges_parts_the_shape_once_reached_past() {
        // Clicked onto the edges (snapped: exactly on them), with a bend in
        // the middle: reached half a millimetre past each end, the Knife
        // parts the box in two separate objects.
        let mut d = doc();
        let i = filled(&d)[0];
        let path = [pt(&d, 25.0, 10.0), pt(&d, 30.0, 25.0), pt(&d, 25.0, 40.0)];
        let pieces = d.knife(&[i], &reach_past(&path, CUT_REACH)).unwrap();
        assert_eq!(pieces.len(), 2);
        assert_eq!(filled(&d).len(), 2);
        let total: f64 = pieces.iter().map(|&k| mm2(&d, k)).sum();
        assert!((total - 1200.0).abs() < 2.0, "{total}");
        for &k in &pieces {
            assert!(d.shapes[k].params.splits.is_none() && d.shapes[k].params.cuts.is_none(), "clean params");
        }
    }

    #[test]
    fn a_loop_inside_cuts_out_a_piece_and_leaves_a_hole() {
        let mut d = doc();
        let i = filled(&d)[0];
        d.shapes[i].params.kind = Some(Kind::Fill);
        let ring = [pt(&d, 20.0, 20.0), pt(&d, 30.0, 20.0), pt(&d, 30.0, 30.0), pt(&d, 20.0, 30.0)];
        let (inside, outside) = d.cut_out(&[i], &ring).unwrap();
        assert_eq!((inside.len(), outside.len()), (1, 1));
        assert_eq!(filled(&d).len(), 2, "two objects, the old one gone");
        assert!((mm2(&d, inside[0]) - 100.0).abs() < 1.0, "{}", mm2(&d, inside[0]));
        assert!((mm2(&d, outside[0]) - 1100.0).abs() < 1.0, "{}", mm2(&d, outside[0]));
        assert_eq!(rings_of(&d, outside[0]), 2, "the outside has a hole");
        assert!(outside[0] < inside[0], "the piece cut out is sewn after, on top");
        for k in [inside[0], outside[0]] {
            assert_eq!(d.shapes[k].color, [0xc0, 0, 0], "the look kept");
        }
    }

    #[test]
    fn a_loop_over_the_edge_parts_the_shape() {
        let mut d = doc();
        let i = filled(&d)[0];
        // Round the box's left end, out past its edge.
        let ring = [pt(&d, 5.0, 5.0), pt(&d, 20.0, 5.0), pt(&d, 20.0, 45.0), pt(&d, 5.0, 45.0)];
        let (inside, outside) = d.cut_out(&[i], &ring).unwrap();
        assert_eq!((inside.len(), outside.len()), (1, 1));
        assert!((mm2(&d, inside[0]) - 300.0).abs() < 1.0);
        assert_eq!(rings_of(&d, outside[0]), 1, "parted, no hole");
    }

    /// An L: its inside corner at (30, 30) mm.
    fn ell() -> Document {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="60mm" height="60mm" viewBox="0 0 60 60">
            <path id="ell" d="M10 10 H50 V30 H30 V50 H10 Z" fill="#c00000"/></svg>"##;
        Document::from_svg(svg, "t", None).unwrap()
    }

    #[test]
    fn the_knife_from_an_inside_corner_point_cuts_through_it() {
        // From the inside corner, the shape all round it but for the
        // notch, slanting to the far edge: reached on along its own line,
        // the cut would start inside; hooked out through the corner, it
        // parts the L.
        let mut d = ell();
        let i = filled(&d)[0];
        let path = [pt(&d, 30.0, 30.0), pt(&d, 8.0, 41.0)];
        let pieces = d.knife(&[i], &path).unwrap();
        assert_eq!(pieces.len(), 2);
        let total: f64 = pieces.iter().map(|&k| mm2(&d, k)).sum();
        assert!((total - 1200.0).abs() < 2.0, "{total}");
    }

    #[test]
    fn cut_along_from_an_inside_corner_point_keeps_every_point() {
        // Clicked from the inside corner to the far edge (snapped: exactly
        // on them), cut exactly: two objects, every point of the L kept.
        let mut d = ell();
        let i = filled(&d)[0];
        let before: Vec<P> = d.edit_path(i).unwrap().iter().flat_map(|sp| sp.anchors.iter().map(|a| a.p)).collect();
        let path = [pt(&d, 30.0, 30.0), pt(&d, 10.0, 40.0)];
        let pieces = d.cut_along(i, &path).unwrap();
        assert_eq!(pieces.len(), 2);
        assert_eq!(filled(&d).len(), 2);
        let all: Vec<P> = pieces.iter().flat_map(|&k| d.edit_path(k).unwrap()).flat_map(|sp| sp.anchors.into_iter().map(|a| a.p)).collect();
        for p in &before {
            assert!(all.iter().any(|q| q.dist(*p) < 0.01), "{p:?} kept");
        }
        let total: f64 = pieces.iter().map(|&k| mm2(&d, k)).sum();
        assert!((total - 1200.0).abs() < 2.0, "{total}");
    }

    #[test]
    fn a_loop_that_misses_the_shape_cuts_nothing() {
        let mut d = doc();
        let i = filled(&d)[0];
        let ring = [pt(&d, 52.0, 52.0), pt(&d, 58.0, 52.0), pt(&d, 58.0, 58.0)];
        assert!(d.cut_out(&[i], &ring).is_err());
        assert_eq!(filled(&d).len(), 1);
    }
}
