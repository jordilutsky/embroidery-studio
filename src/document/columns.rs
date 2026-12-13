//! Object › Break into Columns: a satin worked out from a shape's outline,
//! made the objects it's sewn as, to see and change: each column a
//! two-rail satin of its own (its rails and rungs), in the order and the
//! way round the planner sews them, so that what's sewn is as it was. As
//! Ink/Stitch leaves the result of its Auto-Route Satin Columns: ordinary
//! objects, which the sewing order, start and end points, trims and the
//! path tools all work on as on any other.

use super::{Document, xml_escape};
use crate::bezier::{self, Anchor, BezPath, SubPath};
use crate::geom::{FillRule, IDENTITY, P, affine_inv, affine_mul};
use crate::params::{Kind, Params};
use crate::stitch::satin::{self, Rails};
use crate::svg::{Geometry, Part};
use anyhow::{Context, Result, anyhow, bail};
use std::collections::HashMap;

/// Rungs on a piece of satin no further apart than this (units): enough to
/// hold its stitches square to it, as the column it came from had them.
const RUNG_EVERY: f64 = 80.0;

/// How far past each rail a rung reaches (units: 0.2 mm), so it surely
/// crosses both — its end dots still sit on the rails to the eye.
const RUNG_OVER: f64 = 2.0;

/// `a`–`b` reached `RUNG_OVER` past each end.
fn rung_past(a: P, b: P) -> (P, P) {
    let len = a.dist(b);
    if len < 1e-9 {
        return (a, b);
    }
    let over = (b - a) * (RUNG_OVER / len);
    (a - over, b + over)
}

/// What one object comes to, broken into columns: its pieces as paths (in
/// design units) with their settings, in sewing order.
struct Pieces {
    paths: Vec<(BezPath, Params, &'static str)>,
}

impl Document {
    /// Break each of `indices` (a filled shape sewn in satin) into the
    /// columns it's sewn as, routed: see the module. Returns the new
    /// objects' indices.
    pub fn break_into_columns(&mut self, indices: &[usize]) -> Result<Vec<usize>> {
        // All or nothing: a refusal part-way leaves the document as it was.
        let mut next = self.clone();
        let made = next.columns_of(indices)?;
        *self = next;
        Ok(made)
    }

    /// Manual (O): object `i`'s column `column` (its place among the
    /// shape's columns) taken over by hand: made a two-rail satin of its
    /// own, its rails and rungs there to change, put just after the object,
    /// which no longer sews that column (`held`). The rest of the object
    /// is as it was. All or nothing. Returns the new object's index.
    pub fn manual_piece(&mut self, i: usize, column: usize) -> Result<usize> {
        let mut next = self.clone();
        let made = next.manual_piece_in(i, column)?;
        *self = next;
        Ok(made)
    }

    fn manual_piece_in(&mut self, i: usize, column: usize) -> Result<usize> {
        let s = self.shapes.get(i).ok_or_else(|| anyhow!("no such object"))?;
        if !matches!(s.geometry, Geometry::Fill { .. })
            || s.part != Part::Fill
            || s.params.kind != Some(Kind::Satin)
        {
            bail!("select a filled shape sewn in satin");
        }
        let uid = s.uid;
        let columns: Vec<Rails> = crate::design::satin_rails(s)
            .into_iter()
            .filter_map(|r| r.ok())
            .collect();
        let rails = columns
            .get(column)
            .cloned()
            .ok_or_else(|| anyhow!("that piece isn't there any more"))?;
        if s.params.held.as_ref().is_some_and(|h| h.contains(&column)) {
            bail!("that piece is manual already");
        }
        let color = s.color;
        let name = self.name_of(i);
        // The new satin: the shape's own stitch settings, as a column.
        let mut params = s.params.clone();
        params.kind = Some(Kind::Satin);
        params.rails = Some((1, 2));
        for clear in [&mut params.border, &mut params.overlap, &mut params.cut, &mut params.mitred] {
            *clear = None;
        }
        (params.width, params.start, params.end) = (None, None, None);
        (params.trim, params.join, params.trim_before, params.stop) = (None, None, None, None);
        (params.order, params.pieces, params.held, params.letters) = (None, None, None, None);
        // The shape no longer sews it.
        {
            let s = &mut self.shapes[i];
            let mut held = s.params.held.take().unwrap_or_default();
            held.push(column);
            held.sort_unstable();
            s.params.held = Some(held);
        }
        self.sync()?;
        let i = self
            .shapes
            .iter()
            .position(|s| s.uid == uid)
            .ok_or_else(|| anyhow!("the object went away"))?;
        let m = self.mm_to_user()?;
        let made_id;
        let edit = {
            let doc = roxmltree::Document::parse(&self.xml).context("parsing document")?;
            let by_id = super::elements_by_id(&doc);
            let mut id = format!("{name}_manual{}_{}", column + 1, params.tokens().join("_"));
            let mut n = 2;
            while by_id.contains_key(id.as_str()) {
                id = format!("{name}_manual{}_#{n}_{}", column + 1, params.tokens().join("_"));
                n += 1;
            }
            let hex = format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2]);
            let d = bezier::to_svg_d(&bezier::transform(
                &rails_path(&rails),
                [0.1, 0.0, 0.0, 0.1, 0.0, 0.0],
            ));
            let node = *by_id
                .get(self.shapes[i].id.as_str())
                .ok_or_else(|| anyhow!("element {} not found", self.shapes[i].id))?;
            let groups: Vec<_> = node
                .ancestors()
                .skip(1)
                .filter(|a| a.is_element() && *a != doc.root_element())
                .collect();
            let inside = groups
                .iter()
                .rev()
                .filter_map(|g| g.attribute("transform"))
                .fold(IDENTITY, |all, t| affine_mul(all, super::edit::parse_transform(t)));
            let (at, undo) = match affine_inv(inside) {
                Some(out) if groups.iter().all(|g| g.tag_name().name() == "g") => (node.range().end, out),
                _ => {
                    let top = groups.last().copied().unwrap_or(node);
                    (top.range().end, IDENTITY)
                }
            };
            self.next_group += 1;
            let el = format!(
                "\n<g id=\"tl-drawing-{}\" transform=\"{}\"><path id=\"{}\" d=\"{d}\" fill=\"none\" stroke=\"{hex}\" stroke-width=\"0.2\" stroke-linejoin=\"round\"/></g>",
                self.next_group,
                super::edit::fmt_matrix(affine_mul(undo, m)),
                xml_escape(&id)
            );
            made_id = id;
            (at..at, el)
        };
        self.xml = super::apply_edits(&self.xml, vec![edit]);
        let map = self.uid_map(&HashMap::new());
        self.import(&map)?;
        let n = self
            .shapes
            .iter()
            .position(|s| s.id == made_id)
            .ok_or_else(|| anyhow!("the manual piece wasn't made"))?;
        self.shapes[n].color = color;
        Ok(n)
    }

    /// Y with the line drawn along a hand-built satin (not across it):
    /// split lengthwise into two columns side by side, the line a rail of
    /// both: one between the satin's first rail and the line, the other
    /// between the line and its second rail, each the satin's whole length
    /// (the line's ends, near the satin's ends, run out to them). All or
    /// nothing. Returns both.
    pub fn split_lengthwise(&mut self, i: usize, p: P, q: P) -> Result<(usize, usize)> {
        let mut next = self.clone();
        let made = next.split_lengthwise_in(i, p, q)?;
        *self = next;
        Ok(made)
    }

    /// (Her rule, Dec 6: "split the head in half … so it doesn't fuck up
    /// everything below it". A line that stops well short of an end of the
    /// satin splits only as far as it goes: the satin is cut across there
    /// first — a wall — and only the stretch the line runs along is split
    /// in two. The rest stays one column, as it was.)
    fn split_lengthwise_in(&mut self, i: usize, p: P, q: P) -> Result<(usize, usize)> {
        // (A fan — one rail all but a point, its angle lines spread out from
        // there, as at an arm's corner: halved, every stitch, Wilcom's way.)
        if self.fan_width(i).is_some() {
            return self.halve_lengthwise_in(i);
        }
        let s = self.shapes.get(i).ok_or_else(|| anyhow!("no such object"))?;
        if s.params.rails.is_some() && s.params.kind == Some(Kind::Satin)
            && let Some(r) = crate::design::satin_rails(s).into_iter().find_map(|r| r.ok())
            && !r.closed
            && r.a.len() == r.b.len()
            && r.a.len() >= 2
        {
            let mid: Vec<P> = r.a.iter().zip(&r.b).map(|(&x, &y)| (x + y) * 0.5).collect();
            let mut along = vec![0.0];
            for w in mid.windows(2) {
                along.push(along.last().unwrap() + w[0].dist(w[1]));
            }
            let total = *along.last().unwrap();
            // How far down the column a point is, and how wide it is there.
            let at = |x: P| -> (f64, f64) {
                let k = (0..mid.len()).min_by(|&u, &v| mid[u].dist(x).total_cmp(&mid[v].dist(x))).unwrap_or(0);
                (along[k], r.a[k].dist(r.b[k]).max(1.0))
            };
            let ((sp, wp), (sq, wq)) = (at(p), at(q));
            let (p, q, sp, sq, wp, wq) = if sp <= sq { (p, q, sp, sq, wp, wq) } else { (q, p, sq, sp, wq, wp) };
            let short_end = total - sq > wq * 1.5;
            let short_start = sp > wp * 1.5;
            if short_end || short_start {
                let mut k = i;
                if short_end {
                    // (The first piece is the start's side: the line's.)
                    k = self.cut_satin_at(k, q)?.0;
                }
                if short_start {
                    k = self.cut_satin_at(k, p)?.1;
                }
                return self.split_lengthwise_core(k, p, q);
            }
        }
        self.split_lengthwise_core(i, p, q)
    }

    fn split_lengthwise_core(&mut self, i: usize, p: P, q: P) -> Result<(usize, usize)> {
        let s = self.shapes.get(i).ok_or_else(|| anyhow!("no such object"))?;
        if s.params.rails.is_none() || s.params.kind != Some(Kind::Satin) {
            bail!("select a hand-built satin (Manual, O, makes one)");
        }
        let r = crate::design::satin_rails(s)
            .into_iter()
            .find_map(|r| r.ok())
            .ok_or_else(|| anyhow!("no column"))?;
        if r.closed {
            bail!("a ring can't be split lengthwise yet");
        }
        let (a0, b0) = (r.a[0], r.b[0]);
        let (a1, b1) = (*r.a.last().unwrap(), *r.b.last().unwrap());
        // The line the satin's way round: its first end at the satin's start.
        let (cap0, cap1) = ((a0 + b0) * 0.5, (a1 + b1) * 0.5);
        let (p, q) = if p.dist(cap0) + q.dist(cap1) <= q.dist(cap0) + p.dist(cap1) { (p, q) } else { (q, p) };
        // Its ends run out to the satin's ends (on the end cap, where the line
        // meets it, or its middle).
        let on_cap = |x: P, c0: P, c1: P| {
            let d = c1 - c0;
            let l2 = d.x * d.x + d.y * d.y;
            if l2 < 1e-9 {
                return c0;
            }
            let t = (((x - c0).x * d.x + (x - c0).y * d.y) / l2).clamp(0.15, 0.85);
            c0 + d * t
        };
        let mut line = vec![on_cap(p, a0, b0)];
        if line[0].dist(p) > 1.0 {
            line.push(p);
        }
        if q.dist(*line.last().unwrap()) > 1.0 {
            line.push(q);
        }
        let end = on_cap(q, a1, b1);
        if end.dist(*line.last().unwrap()) > 1.0 {
            line.push(end);
        }
        if line.len() < 2 {
            bail!("draw the line along the satin, from near one end to near the other");
        }
        // Its angle lines, each cut where it crosses the line: one half to
        // each column (a ladder either side).
        let (ra, rb) = s.params.rails.map_or((0, 1), |(x, y)| (x as usize - 1, y as usize - 1));
        let path = self.edit_path(i)?;
        let crossing = |u: P, v: P| -> Option<P> {
            line.windows(2).find_map(|w| {
                let (a, b) = (w[0], w[1]);
                let (r1, r2) = (v - u, b - a);
                let den = r1.x * r2.y - r1.y * r2.x;
                if den.abs() < 1e-12 {
                    return None;
                }
                let ac = a - u;
                let t = (ac.x * r2.y - ac.y * r2.x) / den;
                let k = (ac.x * r1.y - ac.y * r1.x) / den;
                ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&k)).then(|| u + r1 * t)
            })
        };
        let near_a = |x: P| r.a.iter().map(|q| q.dist(x)).fold(f64::INFINITY, f64::min);
        let near_b = |x: P| r.b.iter().map(|q| q.dist(x)).fold(f64::INFINITY, f64::min);
        let mut cuts = Vec::new();
        for (k, sp) in path.iter().enumerate() {
            if k == ra || k == rb || sp.anchors.len() < 2 {
                continue;
            }
            let (u, v) = (sp.anchors[0].p, sp.anchors[sp.anchors.len() - 1].p);
            // (Its end on the first rail first.)
            let (u, v) = if near_a(u) + near_b(v) <= near_a(v) + near_b(u) { (u, v) } else { (v, u) };
            if let Some(m) = crossing(u, v) {
                cuts.push((u, m, v));
            }
        }
        self.split_on_line(i, &r, &line, &cuts)
    }

    /// The end of a lengthwise split, whatever the middle line: satin `i`
    /// (its column `r`) made two side by side, the first between its first
    /// rail and `line`, the second between `line` and its second rail, and
    /// each angle line `(u, m, v)` cut at `m` (on the line), `u`..`m` to the
    /// first and `m`..`v` to the second. The second is a copy of the
    /// object, in its group and next in the sewing order.
    fn split_on_line(&mut self, i: usize, r: &Rails, line: &[P], cuts: &[(P, P, P)]) -> Result<(usize, usize)> {
        let mut first: BezPath = vec![rail(&r.a), rail(line)];
        let mut second: BezPath = vec![rail(line), rail(&r.b)];
        for &(u, m, v) in cuts {
            first.push(open(&[u, m]));
            second.push(open(&[m, v]));
        }
        let uid = self.shapes.get(i).ok_or_else(|| anyhow!("no such object"))?.uid;
        let j = self.duplicate_beside(i)?;
        let uid_j = self.shapes[j].uid;
        let find = |d: &Document, u: usize| d.shapes.iter().position(|s| s.uid == u).ok_or_else(|| anyhow!("lost"));
        let (i, j) = (find(self, uid)?, find(self, uid_j)?);
        for k in [i, j] {
            self.shapes[k].params.rails = Some((1, 2));
        }
        self.sync()?;
        let (i, j) = (find(self, uid)?, find(self, uid_j)?);
        self.set_paths(&[(i, first), (j, second)])?;
        Ok((find(self, uid)?, find(self, uid_j)?))
    }


    /// Hand-built satin `i` split lengthwise into two side by side of equal
    /// width: the new rail between them runs through the middle of every
    /// stitch (each angle line's middle, and between them half way across
    /// from rail to rail), so every stitch is halved, and each angle line is
    /// cut there, a half to each. The halves never overlap and never leave
    /// the satin. All or nothing. Returns both.
    pub fn halve_lengthwise(&mut self, i: usize) -> Result<(usize, usize)> {
        let mut next = self.clone();
        let made = next.halve_lengthwise_in(i)?;
        *self = next;
        Ok(made)
    }

    fn halve_lengthwise_in(&mut self, i: usize) -> Result<(usize, usize)> {
        let s = self.shapes.get(i).ok_or_else(|| anyhow!("no such object"))?;
        if s.params.rails.is_none() || s.params.kind != Some(Kind::Satin) {
            bail!("select a hand-built satin (Manual, O, makes one)");
        }
        let r = crate::design::satin_rails(s)
            .into_iter()
            .find_map(|r| r.ok())
            .ok_or_else(|| anyhow!("no column"))?;
        if r.closed {
            bail!("a ring can't be split lengthwise yet");
        }
        let (ra, rb) = s.params.rails.map_or((0, 1), |(x, y)| (x as usize - 1, y as usize - 1));
        let path = self.edit_path(i)?;
        // How far along each rail its points are.
        let cum = |rail: &[P]| -> Vec<f64> {
            let mut c = vec![0.0];
            for w in rail.windows(2) {
                c.push(c.last().unwrap() + w[0].dist(w[1]));
            }
            c
        };
        let (ca, cb) = (cum(&r.a), cum(&r.b));
        let (la, lb) = (*ca.last().unwrap(), *cb.last().unwrap());
        // How far along a rail the point on it nearest `x` is.
        let arc_of = |rail: &[P], c: &[f64], x: P| -> f64 {
            let mut best = (f64::INFINITY, 0.0);
            for (k, w) in rail.windows(2).enumerate() {
                let e = w[1] - w[0];
                let l2 = e.x * e.x + e.y * e.y;
                let t = if l2 > 1e-12 { (((x - w[0]).x * e.x + (x - w[0]).y * e.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
                let d = w[0].lerp(w[1], t).dist(x);
                if d < best.0 {
                    best = (d, c[k] + t * (c[k + 1] - c[k]));
                }
            }
            best.1
        };
        // The point that far along a rail.
        let point_at = |rail: &[P], c: &[f64], at: f64| -> P {
            let at = at.clamp(0.0, *c.last().unwrap());
            let k = (1..c.len()).find(|&k| c[k] >= at).unwrap_or(c.len() - 1);
            let span = c[k] - c[k - 1];
            if span < 1e-12 { rail[k] } else { rail[k - 1].lerp(rail[k], (at - c[k - 1]) / span) }
        };
        let mid_of = |sa: f64, sb: f64| (point_at(&r.a, &ca, sa) + point_at(&r.b, &cb, sb)) * 0.5;
        let near = |rail: &[P], x: P| rail.iter().map(|q| q.dist(x)).fold(f64::INFINITY, f64::min);
        // Its angle lines: their ends, and where on each rail they are.
        let mut rungs: Vec<(f64, f64, P, P)> = Vec::new();
        for (k, sp) in path.iter().enumerate() {
            if k == ra || k == rb || sp.anchors.len() < 2 {
                continue;
            }
            let (u, v) = (sp.anchors[0].p, sp.anchors[sp.anchors.len() - 1].p);
            let (u, v) = if near(&r.a, u) + near(&r.b, v) <= near(&r.a, v) + near(&r.b, u) { (u, v) } else { (v, u) };
            rungs.push((arc_of(&r.a, &ca, u), arc_of(&r.b, &cb, v), u, v));
        }
        // The stitches' pairings down the column, ends included, in order
        // along its longer rail (a fan's short rail is all one place).
        let by_b = lb >= la;
        let mut stops: Vec<(f64, f64)> = rungs.iter().map(|x| (x.0, x.1)).collect();
        stops.push((0.0, 0.0));
        stops.push((la, lb));
        stops.sort_by(|x, y| if by_b { x.1.total_cmp(&y.1) } else { x.0.total_cmp(&y.0) });
        let (mut ha, mut hb) = (0.0f64, 0.0f64);
        for x in stops.iter_mut() {
            ha = ha.max(x.0);
            hb = hb.max(x.1);
            *x = (ha, hb);
        }
        // The middle line: half way across at every pairing, and between
        // them at each corner of either rail.
        let mut line: Vec<P> = Vec::new();
        for w in stops.windows(2) {
            let ((s0, t0), (s1, t1)) = (w[0], w[1]);
            line.push(mid_of(s0, t0));
            let mut fs: Vec<f64> = Vec::new();
            if s1 - s0 > 1e-6 {
                fs.extend(ca.iter().filter(|&&c| c > s0 && c < s1).map(|&c| (c - s0) / (s1 - s0)));
            }
            if t1 - t0 > 1e-6 {
                fs.extend(cb.iter().filter(|&&c| c > t0 && c < t1).map(|&c| (c - t0) / (t1 - t0)));
            }
            fs.sort_by(|x, y| x.total_cmp(y));
            for f in fs {
                line.push(mid_of(s0 + (s1 - s0) * f, t0 + (t1 - t0) * f));
            }
        }
        line.push(mid_of(la, lb));
        line.dedup_by(|x, y| x.dist(*y) < 0.5);
        if line.len() < 2 {
            bail!("this satin is too small to halve");
        }
        // Each angle line cut where it meets the middle line.
        let on_line = |x: P| -> P {
            line.windows(2)
                .map(|w| {
                    let e = w[1] - w[0];
                    let l2 = e.x * e.x + e.y * e.y;
                    let t = if l2 > 1e-12 { (((x - w[0]).x * e.x + (x - w[0]).y * e.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
                    w[0].lerp(w[1], t)
                })
                .min_by(|p, q| p.dist(x).total_cmp(&q.dist(x)))
                .unwrap_or(x)
        };
        let cuts: Vec<(P, P, P)> = rungs.iter().map(|&(sa, sb, u, v)| (u, on_line(mid_of(sa, sb)), v)).collect();
        self.split_on_line(i, &r, &line, &cuts)
    }

    /// A fan: hand-built satin `i` with one rail all but a point (shorter
    /// than ~30% of how wide it gets), its angle lines spreading out from
    /// there — an arm's corner. How wide it gets at its widest, if so.
    pub fn fan_width(&self, i: usize) -> Option<f64> {
        let s = self.shapes.get(i)?;
        if s.params.rails.is_none() || s.params.kind != Some(Kind::Satin) {
            return None;
        }
        let r = crate::design::satin_rails(s).into_iter().find_map(|r| r.ok())?;
        if r.closed {
            return None;
        }
        let (la, lb) = (crate::geom::polyline_length(&r.a), crate::geom::polyline_length(&r.b));
        let (short, long) = if la <= lb { (&r.a, &r.b) } else { (&r.b, &r.a) };
        let width = long.iter().map(|&x| dist_to_line(short, x)).fold(0.0, f64::max);
        (width > 1.0 && la.min(lb) < width * 0.3).then_some(width)
    }

    /// Whether the line from `p` to `q` runs along hand-built satin `i`
    /// (lengthwise) rather than across it from rail to rail.
    pub fn line_runs_along(&self, i: usize, p: P, q: P) -> bool {
        let Some(r) = self.shapes.get(i).and_then(|s| crate::design::satin_rails(s).into_iter().find_map(|r| r.ok())) else {
            return false;
        };
        let near = |rail: &[P], x: P| -> f64 {
            rail.windows(2)
                .map(|w| {
                    let d = w[1] - w[0];
                    let l2 = d.x * d.x + d.y * d.y;
                    let t = if l2 > 1e-12 { (((x - w[0]).x * d.x + (x - w[0]).y * d.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
                    (w[0] + d * t).dist(x)
                })
                .fold(f64::INFINITY, f64::min)
        };
        let width = r.a[r.a.len() / 2].dist(r.b[r.b.len() / 2]).max(1.0);
        // Across: one end on (near) each rail. Else along.
        let (pa, pb, qa, qb) = (near(&r.a, p), near(&r.b, p), near(&r.a, q), near(&r.b, q));
        let across = (pa < width * 0.3 && qb < width * 0.3) || (pb < width * 0.3 && qa < width * 0.3);
        !across && p.dist(q) > width
    }

    /// Shift+Y on a satin built by hand: whether the line lies along its
    /// rails where it crosses it (within ~40°), so it splits a too-wide
    /// satin down its length into two narrower ones side by side (Wilcom's
    /// knife), even with its ends out past the satin's end. (Only Shift+Y
    /// on a built satin asks this; Y's corner-to-tip keeps
    /// [`Document::line_runs_along`].)
    pub fn line_lies_along(&self, i: usize, p: P, q: P) -> bool {
        let Some(r) = self.shapes.get(i).and_then(|s| crate::design::satin_rails(s).into_iter().find_map(|r| r.ok())) else {
            return false;
        };
        // A fan (one rail all but a point): any line through its inside
        // that doesn't head out from the point, as its angle lines do.
        if let Some(width) = self.fan_width(i) {
            let (la, lb) = (crate::geom::polyline_length(&r.a), crate::geom::polyline_length(&r.b));
            let short = if la <= lb { &r.a } else { &r.b };
            let pivot = short.iter().fold(P::new(0.0, 0.0), |acc, &x| acc + x) * (1.0 / short.len() as f64);
            let ring: Vec<P> = r.a.iter().copied().chain(r.b.iter().rev().copied()).collect();
            let ring = [ring];
            let inside = (0..=20)
                .filter(|&k| crate::geom::point_inside(&ring, FillRule::NonZero, p.lerp(q, k as f64 / 20.0)))
                .count();
            let (l, out) = (q - p, (p + q) * 0.5 - pivot);
            let n = l.len() * out.len();
            let heads_out = n > 1e-9 && ((l.x * out.x + l.y * out.y) / n).abs() > 0.77;
            return inside >= 13 && !heads_out && p.dist(q) > width * 0.3;
        }
        let width = r.a[r.a.len() / 2].dist(r.b[r.b.len() / 2]).max(1.0);
        let dir_at = |rail: &[P], x: P| -> Option<P> {
            rail.windows(2)
                .min_by(|u, v| {
                    let d = |w: &[P]| {
                        let e = w[1] - w[0];
                        let l2 = e.x * e.x + e.y * e.y;
                        let t = if l2 > 1e-12 { (((x - w[0]).x * e.x + (x - w[0]).y * e.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
                        (w[0] + e * t).dist(x)
                    };
                    d(u).total_cmp(&d(v))
                })
                .map(|w| w[1] - w[0])
        };
        let mid = (p + q) * 0.5;
        let lined_up = dir_at(&r.a, mid).zip(dir_at(&r.b, mid)).is_some_and(|(da, db)| {
            let l = q - p;
            let cos = |d: P| {
                let n = (d.x * d.x + d.y * d.y).sqrt() * (l.x * l.x + l.y * l.y).sqrt();
                if n > 1e-9 { ((d.x * l.x + d.y * l.y) / n).abs() } else { 0.0 }
            };
            cos(da).max(cos(db)) > 0.77
        });
        lined_up && p.dist(q) > width
    }

    /// Split (Y): hand-built satin `i` split along the line from `p` (the
    /// inner corner of a point) to `q` (its tip), the line a SIDE of each
    /// half: on each half the rail `p` is on runs on down the line to `q`,
    /// so each half lies between its own outer edge and the split line, and
    /// both end at the tip, where their rails meet. Neither stretches across
    /// the point. All or nothing. Returns both halves.
    pub fn split_satin(&mut self, i: usize, p: P, q: P) -> Result<(usize, usize)> {
        let mut next = self.clone();
        let made = next.cut_satin_how(i, p, q, true)?;
        *self = next;
        Ok(made)
    }

    /// Cut two-rail satin `i` across, along the line from `p` to `q` (one
    /// on each rail, or near them): two satins, each ending on that line,
    /// which is a rung of both, so the stitches there lie along it and
    /// neither stretches past it (Split, Y; and Rails' Shift+N, where a
    /// crossing's back stroke stops and starts again). The first keeps the
    /// object; the second is a copy of it. All or nothing. Returns both.
    pub fn cut_satin(&mut self, i: usize, p: P, q: P) -> Result<(usize, usize)> {
        let mut next = self.clone();
        let made = next.cut_satin_how(i, p, q, false)?;
        *self = next;
        Ok(made)
    }

    fn cut_satin_in(&mut self, i: usize, p: P, q: P) -> Result<(usize, usize)> {
        self.cut_satin_how(i, p, q, false)
    }

    /// [`Document::cut_satin`] (`side` false: the line the end of both
    /// halves, a rung of both) or [`Document::split_satin`] (`side` true:
    /// the line a side of both, run on from the rail `p` is on).
    fn cut_satin_how(&mut self, i: usize, p: P, q: P, side: bool) -> Result<(usize, usize)> {
        let s = self.shapes.get(i).ok_or_else(|| anyhow!("no such object"))?;
        let (ra, rb) = s
            .params
            .rails
            .ok_or_else(|| anyhow!("select a hand-built satin (Manual, O, makes one)"))?;
        let (ra, rb) = (ra as usize - 1, rb as usize - 1);
        let path = self.edit_path(i)?;
        let (Some(rail_a), Some(rail_b)) = (path.get(ra).cloned(), path.get(rb).cloned()) else {
            bail!("its rails aren't there");
        };
        // A ring (an O sewn all the way round): cut across, it opens there
        // — one satin from the line all the way round back to it. (A
        // second cut then makes two.)
        if rail_a.closed && rail_b.closed && !side {
            let open_at = |sp: &SubPath, x: P| -> Result<SubPath> {
                let one: BezPath = vec![sp.clone()];
                let (_, a, t) = bezier::hit_segment(&one, x, f64::INFINITY).ok_or_else(|| anyhow!("no rail"))?;
                let mut one = one;
                let (_, k) = bezier::split(&mut one, 0, a, t);
                let an = &one[0].anchors;
                let mut v: Vec<Anchor> = an[k..].iter().chain(an[..=k].iter()).copied().collect();
                if let Some(f) = v.first_mut() {
                    f.h_in = f.p;
                }
                if let Some(l) = v.last_mut() {
                    l.h_out = l.p;
                }
                Ok(SubPath { anchors: v, closed: false })
            };
            let (pa, pb) = (open_at(&rail_a, p)?, open_at(&rail_b, q)?);
            let (pa, pb) = if pa.anchors[0].p.dist(p) + pb.anchors[0].p.dist(q) <= open_at(&rail_a, q)?.anchors[0].p.dist(q) + open_at(&rail_b, p)?.anchors[0].p.dist(p) {
                (pa, pb)
            } else {
                (open_at(&rail_a, q)?, open_at(&rail_b, p)?)
            };
            let line = SubPath { anchors: vec![Anchor::corner(pa.anchors[0].p), Anchor::corner(pb.anchors[0].p)], closed: false };
            let mut out: BezPath = vec![pa, pb];
            out.extend(path.iter().enumerate().filter(|(k, sp)| *k != ra && *k != rb && sp.anchors.len() >= 2).map(|(_, sp)| sp.clone()));
            out.push(line);
            let uid = self.shapes[i].uid;
            self.shapes[i].params.rails = Some((1, 2));
            self.sync()?;
            let i = self.shapes.iter().position(|s| s.uid == uid).ok_or_else(|| anyhow!("lost"))?;
            self.set_path(i, &out)?;
            let i = self.shapes.iter().position(|s| s.uid == uid).ok_or_else(|| anyhow!("lost"))?;
            return Ok((i, i));
        }
        if rail_a.closed || rail_b.closed {
            bail!("a satin whose rails are rings can't be split along yet");
        }
        // Which end of the line is on which rail: whichever way is nearer.
        let near = |sp: &SubPath, x: P| -> Option<(usize, f64, P)> {
            let one: BezPath = vec![sp.clone()];
            let (_, a, t) = bezier::hit_segment(&one, x, f64::INFINITY)?;
            let b = if a + 1 < sp.anchors.len() { a + 1 } else { 0 };
            Some((a, t, bezier::cubic_at(&sp.cubic(a, b), t)))
        };
        let (pa, pb, qa, qb) = (
            near(&rail_a, p).ok_or_else(|| anyhow!("no rail"))?,
            near(&rail_b, p).ok_or_else(|| anyhow!("no rail"))?,
            near(&rail_a, q).ok_or_else(|| anyhow!("no rail"))?,
            near(&rail_b, q).ok_or_else(|| anyhow!("no rail"))?,
        );
        let p_on_a = pa.2.dist(p) + qb.2.dist(q) <= pb.2.dist(p) + qa.2.dist(q);
        let (on_a, on_b) = if p_on_a { (pa, qb) } else { (qa, pb) };
        // Each rail in two, at its end of the line.
        let halves = |sp: &SubPath, (a, t, _): (usize, f64, P)| -> Result<(SubPath, SubPath)> {
            let mut one: BezPath = vec![sp.clone()];
            let (_, k) = bezier::split(&mut one, 0, a, t);
            let anchors = &one[0].anchors;
            let at = anchors[k].p;
            if k == 0
                || k + 1 >= anchors.len()
                || at.dist(anchors[0].p) < 1.0
                || at.dist(anchors[anchors.len() - 1].p) < 1.0
            {
                bail!("the line has to cross the satin, not touch its end");
            }
            let mut first = anchors[..=k].to_vec();
            let mut second = anchors[k..].to_vec();
            if let Some(last) = first.last_mut() {
                last.h_out = last.p;
            }
            if let Some(start) = second.first_mut() {
                start.h_in = start.p;
            }
            Ok((SubPath { anchors: first, closed: false }, SubPath { anchors: second, closed: false }))
        };
        let (mut a1, mut a2) = halves(&rail_a, on_a)?;
        let (mut b1, mut b2) = halves(&rail_b, on_b)?;
        let line = SubPath { anchors: vec![Anchor::corner(on_a.2), Anchor::corner(on_b.2)], closed: false };
        // Split (Y): the line a side of both halves. The rail the inner
        // corner (`p`) is on runs on down the line to the tip (`q`), on each
        // half; both rails of each half then meet at the tip.
        if side {
            let (tip, from_p_rail1, from_p_rail2) = if p_on_a {
                (on_b.2, &mut a1, &mut a2)
            } else {
                (on_a.2, &mut b1, &mut b2)
            };
            from_p_rail1.anchors.push(Anchor::corner(tip));
            from_p_rail2.anchors.insert(0, Anchor::corner(tip));
        }
        // The rungs it had, each to the half it's in (by where it meets
        // the first rail).
        let mut first: BezPath = vec![a1.clone(), b1];
        let mut second: BezPath = vec![a2.clone(), b2];
        if !side {
            second.push(line.clone());
        }
        for (s, sp) in path.iter().enumerate() {
            if s == ra || s == rb || sp.anchors.len() < 2 {
                continue;
            }
            let ends = [sp.anchors[0].p, sp.anchors[sp.anchors.len() - 1].p];
            let d = |half: &SubPath| {
                ends.iter()
                    .filter_map(|&e| near(half, e).map(|n| n.2.dist(e)))
                    .fold(f64::INFINITY, f64::min)
            };
            if d(&a1) <= d(&a2) {
                first.push(sp.clone());
            } else {
                second.push(sp.clone());
            }
        }
        if !side {
            first.push(line);
        }
        let uid = s.uid;
        // The second half: a copy of the object, the same stitch settings.
        let j = self.duplicate_beside(i)?;
        let i = self
            .shapes
            .iter()
            .position(|s| s.uid == uid)
            .ok_or_else(|| anyhow!("the object went away"))?;
        for k in [i, j] {
            self.shapes[k].params.rails = Some((1, 2));
        }
        self.sync()?;
        let uid_j = self.shapes[j].uid;
        self.set_paths(&[(i, first), (j, second)])?;
        let find = |u: usize| self.shapes.iter().position(|s| s.uid == u);
        Ok((find(uid).ok_or_else(|| anyhow!("lost"))?, find(uid_j).ok_or_else(|| anyhow!("lost"))?))
    }

    /// Fuse filled satin `i`'s columns `steps` (in that order, each sewn
    /// from its end where it says), which touch end to end, into one
    /// hand-built satin: their rails run on from one into the next, so
    /// it's sewn in one pass, no cut, no travel, no restart; its rungs
    /// there to change (Z). Put just after the object, which no longer sews
    /// those columns. All or nothing. Returns the new object.
    pub fn fuse_columns(&mut self, i: usize, steps: &[(usize, bool)]) -> Result<usize> {
        let mut next = self.clone();
        let made = next.fuse_columns_in(i, steps)?;
        *self = next;
        Ok(made)
    }

    fn fuse_columns_in(&mut self, i: usize, steps: &[(usize, bool)]) -> Result<usize> {
        let s = self.shapes.get(i).ok_or_else(|| anyhow!("no such object"))?;
        // Any filled shape: satin, fill, Don't Stitch, every kind alike.
        if !matches!(s.geometry, Geometry::Fill { .. }) {
            bail!("select a filled shape");
        }
        if steps.len() < 2 {
            bail!("pick two pieces or more to fuse");
        }
        let columns: Vec<Rails> = crate::design::satin_rails(s).into_iter().filter_map(|r| r.ok()).collect();
        // Each piece the way round that meets the one before (the first:
        // the way that meets the second), whichever way it's sewn now.
        let mut pieces: Vec<Rails> = Vec::new();
        for &(c, _) in steps {
            let r = columns.get(c).ok_or_else(|| anyhow!("that piece isn't there any more"))?;
            if r.closed {
                bail!("a ring can't be fused with another piece");
            }
            pieces.push(r.clone());
        }
        let ends = |r: &Rails| ((r.a[0], r.b[0]), (*r.a.last().unwrap(), *r.b.last().unwrap()));
        let gap = |(p, q): (P, P), (u, v): (P, P)| (p.dist(u) + q.dist(v)).min(p.dist(v) + q.dist(u));
        {
            let (f0, f1) = ends(&pieces[0]);
            let (n0, n1) = ends(&pieces[1]);
            if gap(f0, n0).min(gap(f0, n1)) < gap(f1, n0).min(gap(f1, n1)) {
                pieces[0] = satin::reversed(&pieces[0]);
            }
        }
        let mut fused: Option<Rails> = None;
        for r in pieces {
            match fused.as_mut() {
                None => fused = Some(r),
                Some(f) => {
                    let end = (*f.a.last().unwrap(), *f.b.last().unwrap());
                    let (r0, r1) = ends(&r);
                    let r = if gap(end, r1) < gap(end, r0) { satin::reversed(&r) } else { r };
                    let (fa, fb) = end;
                    let (ra, rb) = (r.a[0], r.b[0]);
                    let width = fa.dist(fb).max(1.0);
                    let straight = fa.dist(ra) + fb.dist(rb);
                    let swapped = fa.dist(rb) + fb.dist(ra);
                    let (na, nb) = if straight <= swapped { (r.a, r.b) } else { (r.b, r.a) };
                    if straight.min(swapped) > width * 1.5 {
                        bail!("those pieces don't touch end to end");
                    }
                    let skip = |rail: &Vec<P>, at: P| if rail[0].dist(at) < 1.0 { 1 } else { 0 };
                    let (sa, sb) = (skip(&na, fa), skip(&nb, fb));
                    f.a.extend_from_slice(&na[sa..]);
                    f.b.extend_from_slice(&nb[sb..]);
                }
            }
        }
        let mut rails = fused.unwrap();
        rails.sync = Vec::new();
        let label = format!("fused{}", steps[0].0 + 1);
        let held: Vec<usize> = steps.iter().map(|s| s.0).collect();
        self.add_rails_after(i, &rails, &held, &label)
    }

    /// Fuse hand-built satins `a` then `b` (two-rail satins whose ends
    /// touch) into one: its rails run on from `a`'s into `b`'s, its rungs
    /// both's. `a` keeps it; `b` goes. All or nothing. Returns `a`.
    pub fn fuse_satins(&mut self, a: usize, b: usize) -> Result<usize> {
        let mut next = self.clone();
        let made = next.fuse_satins_in(a, b)?;
        *self = next;
        Ok(made)
    }

    fn fuse_satins_in(&mut self, a: usize, b: usize) -> Result<usize> {
        if a == b {
            bail!("that's the same satin");
        }
        let rails_of = |d: &Document, i: usize| -> Result<(Rails, BezPath)> {
            let s = d.shapes.get(i).ok_or_else(|| anyhow!("no such object"))?;
            if s.params.rails.is_none() || s.params.kind != Some(Kind::Satin) {
                bail!("both have to be hand-built satins");
            }
            let r = crate::design::satin_rails(s)
                .into_iter()
                .find_map(|r| r.ok())
                .ok_or_else(|| anyhow!("no column"))?;
            Ok((r, d.edit_path(i)?))
        };
        let (ra, pa) = rails_of(self, a)?;
        let (rb, pb) = rails_of(self, b)?;
        // `a` then `b`, each the way round that makes them meet.
        let ends = |r: &Rails| ((r.a[0], r.b[0]), (*r.a.last().unwrap(), *r.b.last().unwrap()));
        let (a0, a1) = ends(&ra);
        let (b0, b1) = ends(&rb);
        let gap = |(p, q): (P, P), (u, v): (P, P)| (p.dist(u) + q.dist(v)).min(p.dist(v) + q.dist(u));
        let options = [
            (gap(a1, b0), false, false),
            (gap(a1, b1), false, true),
            (gap(a0, b0), true, false),
            (gap(a0, b1), true, true),
        ];
        let (best, turn_a, turn_b) = options.iter().copied().min_by(|x, y| x.0.total_cmp(&y.0)).unwrap();
        let width = a1.0.dist(a1.1).max(a0.0.dist(a0.1)).max(1.0);
        // (A pointed end measures next to nothing across: at least 2 mm.)
        if best > (width * 1.5).max(20.0) {
            bail!(
                "those satins don't touch end to end (ends {:?} {:?} and {:?} {:?}: {:.0} apart, {:.0} wide)",
                a0,
                a1,
                b0,
                b1,
                best,
                width
            );
        }
        let ra = if turn_a { satin::reversed(&ra) } else { ra };
        let rb = if turn_b { satin::reversed(&rb) } else { rb };
        let (fa, fb) = (*ra.a.last().unwrap(), *ra.b.last().unwrap());
        let (na, nb) = if fa.dist(rb.a[0]) + fb.dist(rb.b[0]) <= fa.dist(rb.b[0]) + fb.dist(rb.a[0]) {
            (rb.a.clone(), rb.b.clone())
        } else {
            (rb.b.clone(), rb.a.clone())
        };
        let mut rail_a = ra.a.clone();
        let mut rail_b = ra.b.clone();
        rail_a.extend_from_slice(&na[usize::from(na[0].dist(fa) < 1.0)..]);
        rail_b.extend_from_slice(&nb[usize::from(nb[0].dist(fb) < 1.0)..]);
        // The rails, then every rung of both.
        let (sa, sb) = rails_maybe_ring(&rail_a, &rail_b, (width * 0.5).clamp(6.0, 20.0));
        let mut path: BezPath = vec![sa, sb];
        for (i, p) in [(a, &pa), (b, &pb)] {
            let (x, y) = self.shapes[i].params.rails.unwrap_or((1, 2));
            let (x, y) = (x as usize - 1, y as usize - 1);
            path.extend(p.iter().enumerate().filter(|(k, sp)| *k != x && *k != y && sp.anchors.len() >= 2).map(|(_, sp)| sp.clone()));
        }
        let (ua, ub) = (self.shapes[a].uid, self.shapes[b].uid);
        self.shapes[a].params.rails = Some((1, 2));
        self.sync()?;
        let find = |d: &Document, u: usize| d.shapes.iter().position(|s| s.uid == u).ok_or_else(|| anyhow!("lost"));
        let a = find(self, ua)?;
        self.set_path(a, &path)?;
        // (The second is sewn in the first now: gone.)
        let b = find(self, ub)?;
        self.delete(b)?;
        find(self, ua)
    }

    /// Rails picked by hand (N, with Option): the satin between two
    /// stretches of filled satin `i`'s outline, `rail_a` and `rail_b` (each
    /// an edge of it, between two of its corners), made a hand-built satin;
    /// the columns of `i` it covers no longer sewn there. Returns it.
    pub fn satin_from_edges(&mut self, i: usize, rail_a: &[P], rail_b: &[P]) -> Result<usize> {
        let mut next = self.clone();
        let made = next.satin_from_edges_in(i, rail_a, rail_b)?;
        *self = next;
        Ok(made)
    }

    fn satin_from_edges_in(&mut self, i: usize, rail_a: &[P], rail_b: &[P]) -> Result<usize> {
        let s = self.shapes.get(i).ok_or_else(|| anyhow!("no such object"))?;
        // (A satin, or an outline only, Don't Stitch, to build satin on.)
        if !matches!(s.geometry, Geometry::Fill { .. }) || !matches!(s.params.kind, Some(Kind::Satin) | Some(Kind::Skip)) {
            bail!("select a filled shape (sewn in satin, or Don't Stitch to see just its outline)");
        }
        if rail_a.len() < 2 || rail_b.len() < 2 {
            bail!("pick two edges of the outline");
        }
        // The second rail the same way round as the first.
        let mut b: Vec<P> = rail_b.to_vec();
        if rail_a[0].dist(b[0]) + rail_a[rail_a.len() - 1].dist(b[b.len() - 1])
            > rail_a[0].dist(b[b.len() - 1]) + rail_a[rail_a.len() - 1].dist(b[0])
        {
            b.reverse();
        }
        let rails = Rails { a: rail_a.to_vec(), b, closed: false, sync: Vec::new() };
        // The columns it covers: those whose middle is inside it.
        let ring = rails.outline().into_iter().next().unwrap_or_default();
        let held: Vec<usize> = crate::design::satin_rails(s)
            .into_iter()
            .filter_map(|r| r.ok())
            .enumerate()
            .filter(|(_, r)| {
                let n = r.a.len() / 2;
                let mid = (r.a[n] + r.b[r.b.len() / 2]) * 0.5;
                crate::geom::point_inside(std::slice::from_ref(&ring), FillRule::EvenOdd, mid)
            })
            .map(|(c, _)| c)
            .collect();
        self.add_rails_after(i, &rails, &held, "rails")
    }

    /// A two-rail satin made of `rails` (with rungs along it), the stitch
    /// settings of satin `i`, put just after it; `i` no longer sews its
    /// columns `held`. Returns the new object.
    fn add_rails_after(&mut self, i: usize, rails: &Rails, held: &[usize], label: &str) -> Result<usize> {
        self.add_path_after(i, &rails_path(rails), held, label)
    }

    /// Start from scratch (N on a shape shown hollow): a hand-built satin
    /// between `rail_a` and `rail_b` (stretches of shape `src`'s outline)
    /// with just the angle lines drawn, `rungs`; it takes the place of
    /// the one made before for the same stroke (`replace`, a uid), if any.
    /// Returns the new satin's uid.
    pub fn satin_from_rungs(
        &mut self,
        src: usize,
        rail_a: &[P],
        rail_b: &[P],
        rungs: &[(P, P)],
        replace: Option<usize>,
        label: &str,
    ) -> Result<usize> {
        if rail_a.len() < 2 || rail_b.len() < 2 || rungs.len() < 2 {
            bail!("draw two angle lines or more");
        }
        let mut next = self.clone();
        // The stroke's satin made before (by uid, and by its label: an undo
        // can bring back an older one the uid doesn't name), taken away:
        // one satin per stroke, never a second layer.
        let tag = format!("_{label}_");
        let mut gone: Vec<usize> = (0..next.shapes.len())
            .filter(|&k| Some(next.shapes[k].uid) == replace || next.shapes[k].id.contains(&tag))
            .collect();
        gone.sort_unstable();
        for k in gone.into_iter().rev() {
            next.delete(k)?;
        }
        let i = next.shapes.iter().position(|s| s.uid == src).ok_or_else(|| anyhow!("the shape went away"))?;
        // (Her last angle line on her first: all the way round, a ring.)
        let across = rungs[0].0.dist(rungs[0].1).max(1.0);
        let (sa, sb) = rails_maybe_ring(rail_a, rail_b, (across * 0.5).clamp(6.0, 20.0));
        let mut path = vec![sa, sb];
        for &(a, b) in rungs {
            let (x, y) = rung_past(a, b);
            path.push(open(&[x, y]));
        }
        let n = next.add_path_after(i, &path, &[], label)?;
        let uid = next.shapes[n].uid;
        *self = next;
        Ok(uid)
    }

    /// A satin built by hand (N) given a fill type (Fill, Contour, Motif…),
    /// as Wilcom changes an object's type: the same outline (rail A, then
    /// rail B back, closed) becomes a filled shape sewn as `kind`, in the
    /// satin's place in the order, with its thread. Keeps its "scratch"
    /// name, so deleting it still gives back the shape it was built on.
    pub fn satin_to_fill(&mut self, i: usize, kind: Kind) -> Result<usize> {
        let (path, ra, rb) = self.rails_of(i)?;
        let mut ring = path[ra].clone();
        let back = bezier::reversed(&path[rb]);
        // (Each rail's ends meet the other's: one line across at each end.)
        ring.anchors.extend(back.anchors);
        ring.closed = true;
        if ring.anchors.len() < 3 {
            bail!("the satin is too small to fill");
        }
        let s = &self.shapes[i];
        let uid = s.uid;
        let color = s.color;
        let tag = s
            .id
            .split(|c: char| c == '_' || c == ' ')
            .find(|w| w.starts_with("scratch"))
            .unwrap_or("scratch")
            .to_string();
        let mut params = s.params.clone();
        params.kind = Some(kind);
        (params.rails, params.fwd, params.width) = (None, None, None);
        let mut name = self.name_of(i);
        if !name.contains("scratch") {
            name = format!("{name}_{tag}");
        }
        let mut next = self.clone();
        next.sync()?;
        let id = next.insert_shape(&vec![ring], Some(i), &name)?;
        let k = next.shapes.iter().position(|s| s.uid == uid).ok_or_else(|| anyhow!("the satin went away"))?;
        next.delete(k)?;
        let n = next.finish_new(&id, color, params)?;
        let made = next.shapes[n].uid;
        *self = next;
        Ok(made)
    }

    /// A hand-built satin's width (its `rails`): the mean distance, mm,
    /// from each rail's points to the other rail.
    pub fn rail_width(&self, i: usize) -> Result<f64> {
        let (path, ra, rb) = self.rails_of(i)?;
        let (la, lb) = (rail_line(&path[ra]), rail_line(&path[rb]));
        let d: Vec<f64> = path[ra]
            .anchors
            .iter()
            .map(|a| nearest_on_line(a.p, &lb).0)
            .chain(path[rb].anchors.iter().map(|a| nearest_on_line(a.p, &la).0))
            .collect();
        if d.is_empty() {
            bail!("the satin has no rails");
        }
        Ok(d.iter().sum::<f64>() / d.len() as f64 / 10.0)
    }

    /// A hand-built satin made `by_mm` wider (narrower, below 0): each
    /// rail's points pushed half of it away from the other rail (their
    /// handles with them), so a taper keeps its shape; the angle lines
    /// across reach as much further. `only`: just these points (subpath,
    /// anchor), the rest left where they are.
    pub fn widen_rails(&mut self, i: usize, by_mm: f64, only: Option<&[bezier::AnchorRef]>) -> Result<()> {
        let (mut path, ra, rb) = self.rails_of(i)?;
        // (Points picked only on the angle lines across, none on a rail:
        // the whole satin, as with nothing picked.)
        let only = only.filter(|o| o.iter().any(|&(r, _)| r == ra || r == rb));
        // (A rail N once rounded off her outline: straight, corners sharp,
        // before it's widened — never a curve she didn't draw.)
        self.rails_back_on_outline(i, &mut path, ra, rb);
        let half = by_mm * 10.0 / 2.0;
        let (la, lb) = (rail_line(&path[ra]), rail_line(&path[rb]));
        let mut moved = 0;
        for (r, other) in [(ra, &lb), (rb, &la)] {
            for k in 0..path[r].anchors.len() {
                if only.is_some_and(|o| !o.contains(&(r, k))) {
                    continue;
                }
                let a = path[r].anchors[k];
                let (dist, q) = nearest_on_line(a.p, other);
                if dist < 1e-6 {
                    continue;
                }
                // (Never past the other rail: at least 0.2 mm left.)
                let step = half.max(-(dist - 2.0) / 2.0);
                let m = (a.p - q) * (step / dist);
                path[r].anchors[k] = Anchor { p: a.p + m, h_in: a.h_in + m, h_out: a.h_out + m };
                moved += 1;
            }
        }
        if moved == 0 {
            bail!("pick points on the rails (with Direct Selection) to widen them there");
        }
        // The angle lines across, as much longer at each end (only where
        // the whole satin changes: picked points keep them).
        if only.is_none() {
            for (k, sp) in path.iter_mut().enumerate() {
                if k == ra || k == rb || sp.anchors.len() != 2 {
                    continue;
                }
                let (a, b) = (sp.anchors[0].p, sp.anchors[1].p);
                let len = a.dist(b);
                if len < 1e-6 {
                    continue;
                }
                let u = (b - a) * (1.0 / len);
                let (na, nb) = (a - u * half, b + u * half);
                sp.anchors[0] = Anchor { p: na, h_in: na, h_out: na };
                sp.anchors[1] = Anchor { p: nb, h_in: nb, h_out: nb };
            }
        }
        self.set_path(i, &path)
    }

    /// The stretches of hand-built satin `i`'s rails that bow off the
    /// outline they were built on (the shape whose outline its rail points
    /// sit on): made straight, their points corners. Whether any did.
    pub(crate) fn rails_back_on_outline(&self, i: usize, path: &mut BezPath, ra: usize, rb: usize) -> bool {
        let edge_dist = |rings: &[crate::geom::Polyline], q: P| {
            rings
                .iter()
                .flat_map(|r| (0..r.len()).map(move |j| (r[j], r[(j + 1) % r.len()])))
                .map(|(u, v)| {
                    let e = v - u;
                    let l2 = e.x * e.x + e.y * e.y;
                    let t = if l2 > 0.0 { (((q - u).x * e.x + (q - u).y * e.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
                    u.lerp(v, t).dist(q)
                })
                .fold(f64::INFINITY, f64::min)
        };
        let pts: Vec<P> = [ra, rb].iter().flat_map(|&r| path[r].anchors.iter().map(|a| a.p)).collect();
        if pts.is_empty() {
            return false;
        }
        let base = (0..self.shapes.len()).filter(|&k| k != i).find_map(|k| match &self.shapes[k].geometry {
            Geometry::Fill { rings, .. } => {
                let on = pts.iter().filter(|&&q| edge_dist(rings, q) < 1.5).count();
                (on * 10 >= pts.len() * 9).then(|| rings.clone())
            }
            _ => None,
        });
        let Some(rings) = base else { return false };
        let mut changed = false;
        for r in [ra, rb] {
            let sp = &mut path[r];
            for (a, b) in sp.segments() {
                let off = bezier::sample(&sp.cubic(a, b), 16).into_iter().any(|q| edge_dist(&rings, q) > 1.5);
                if off {
                    let (pa, pb) = (sp.anchors[a].p, sp.anchors[b].p);
                    sp.anchors[a].h_out = pa;
                    sp.anchors[b].h_in = pb;
                    changed = true;
                }
            }
        }
        changed
    }

    /// Hand-built satin `i` cut across at `p`: along the line through `p`
    /// from one rail to the other (each rail's nearest point). Returns both
    /// halves, the second starting on the line.
    pub fn cut_satin_at(&mut self, i: usize, p: P) -> Result<(usize, usize)> {
        let (path, ra, rb) = self.rails_of(i)?;
        let (qa, qb) = (nearest_on_line(p, &rail_line(&path[ra])).1, nearest_on_line(p, &rail_line(&path[rb])).1);
        // (A little past each rail, so the line surely crosses both.)
        let d = qb - qa;
        let len = qa.dist(qb).max(1e-6);
        let over = d * (5.0 / len);
        self.cut_satin(i, qa - over, qb + over)
    }

    /// Uniform, from angle lines (subpaths `rungs` of hand-built satin `i`,
    /// two or more): between the outermost two, both rails redrawn as one
    /// smooth curve, the width flowing evenly from one end of the stretch
    /// to the other — no dips. The rest of the satin stays as it was.
    pub fn even_between_rungs(&mut self, i: usize, rungs: &[usize]) -> Result<()> {
        let (mut path, ra, rb) = self.rails_of(i)?;
        let ends: Vec<(P, P)> = rungs
            .iter()
            .filter(|&&k| k != ra && k != rb)
            .filter_map(|&k| path.get(k))
            .filter(|sp| sp.anchors.len() >= 2)
            .map(|sp| (sp.anchors[0].p, sp.anchors[sp.anchors.len() - 1].p))
            .collect();
        if ends.len() < 2 {
            bail!("pick two angle lines or more (their points, with Direct Selection or the lasso)");
        }
        let (la, lb) = (rail_line(&path[ra]), rail_line(&path[rb]));
        // Where along a line (as a share of its length) a point is nearest.
        let at = |line: &[P], q: P| -> f64 {
            let mut acc = 0.0;
            let total: f64 = line.windows(2).map(|w| w[0].dist(w[1])).sum::<f64>().max(1e-9);
            let mut best = (f64::INFINITY, 0.0);
            for w in line.windows(2) {
                let d = w[1] - w[0];
                let l2 = (d.x * d.x + d.y * d.y).max(1e-12);
                let t = (((q - w[0]).x * d.x + (q - w[0]).y * d.y) / l2).clamp(0.0, 1.0);
                let dist = (w[0] + d * t).dist(q);
                if dist < best.0 {
                    best = (dist, (acc + t * l2.sqrt()) / total);
                }
                acc += l2.sqrt();
            }
            best.1
        };
        let point_at = |line: &[P], s: f64| -> P {
            let total: f64 = line.windows(2).map(|w| w[0].dist(w[1])).sum();
            let mut left = s * total;
            for w in line.windows(2) {
                let l = w[0].dist(w[1]);
                if left <= l && l > 0.0 {
                    return w[0] + (w[1] - w[0]) * (left / l);
                }
                left -= l;
            }
            *line.last().unwrap()
        };
        // Each rung end on its rail: the stretch from the first to the last.
        // (Each by its middle: where it crosses the stroke.)
        let pos_a: Vec<f64> = ends.iter().map(|&(p, q)| at(&la, (p + q) * 0.5)).collect();
        let (a0, a1) = (pos_a.iter().cloned().fold(f64::MAX, f64::min), pos_a.iter().cloned().fold(f64::MIN, f64::max));
        let pos_b: Vec<f64> = ends.iter().map(|&(p, q)| at(&lb, (p + q) * 0.5)).collect();
        let (b0, b1) = (pos_b.iter().cloned().fold(f64::MAX, f64::min), pos_b.iter().cloned().fold(f64::MIN, f64::max));
        if a1 - a0 < 1e-3 || b1 - b0 < 1e-3 {
            bail!("pick angle lines further apart");
        }
        let n = 24;
        let sa: Vec<P> = (0..n).map(|k| point_at(&la, a0 + (a1 - a0) * k as f64 / (n - 1) as f64)).collect();
        let sb: Vec<P> = (0..n).map(|k| point_at(&lb, b0 + (b1 - b0) * k as f64 / (n - 1) as f64)).collect();
        let mut centre: Vec<P> = sa.iter().zip(&sb).map(|(p, q)| (*p + *q) * 0.5).collect();
        for _ in 0..30 {
            let old = centre.clone();
            for k in 1..n - 1 {
                centre[k] = (old[k - 1] + old[k] * 2.0 + old[k + 1]) * 0.25;
            }
        }
        let (w0, w1) = (sa[0].dist(sb[0]), sa[n - 1].dist(sb[n - 1]));
        let mut na = Vec::with_capacity(n);
        let mut nb = Vec::with_capacity(n);
        for k in 0..n {
            let t = k as f64 / (n - 1) as f64;
            let (p, q) = (centre[k.saturating_sub(1)], centre[(k + 1).min(n - 1)]);
            let d = q - p;
            let len = d.x.hypot(d.y).max(1e-9);
            let mut nrm = P::new(-d.y / len, d.x / len);
            if (sa[k] - centre[k]).x * nrm.x + (sa[k] - centre[k]).y * nrm.y < 0.0 {
                nrm = nrm * -1.0;
            }
            let half = (w0 + (w1 - w0) * t) / 2.0;
            na.push(centre[k] + nrm * half);
            nb.push(centre[k] - nrm * half);
        }
        // The rails rebuilt: before the stretch as they were, the stretch
        // smooth, after it as they were.
        let rebuild = |line: &[P], s0: f64, s1: f64, mid: &[P]| -> SubPath {
            let total: f64 = line.windows(2).map(|w| w[0].dist(w[1])).sum::<f64>().max(1e-9);
            let mut acc = 0.0;
            let mut before = vec![line[0]];
            let mut after = Vec::new();
            for w in line.windows(2) {
                acc += w[0].dist(w[1]);
                let s = acc / total;
                if s < s0 - 1e-6 {
                    before.push(w[1]);
                } else if s > s1 + 1e-6 {
                    after.push(w[1]);
                }
            }
            if s0 <= 1e-6 {
                before.clear();
            }
            let pts: Vec<P> = before.into_iter().chain(mid.iter().copied()).chain(after).collect();
            rail(&pts)
        };
        path[ra] = rebuild(&la, a0, a1, &na);
        path[rb] = rebuild(&lb, b0, b1, &nb);
        self.set_path(i, &path)
    }

    /// Shape `i`'s path and its two rails' places in it.
    fn rails_of(&self, i: usize) -> Result<(BezPath, usize, usize)> {
        let s = self.shapes.get(i).ok_or_else(|| anyhow!("no object {i}"))?;
        let (ra, rb) = s.params.rails.ok_or_else(|| anyhow!("not a satin built with rails"))?;
        let path = self.edit_path(i)?;
        let (ra, rb) = (ra as usize - 1, rb as usize - 1);
        if ra >= path.len() || rb >= path.len() || ra == rb {
            bail!("the satin's rails aren't in its path");
        }
        Ok((path, ra, rb))
    }

    /// A closing line (Shift+N on a shape started from scratch): where its
    /// satin's rails may cross from one edge of the outline to another,
    /// keeping a stroke to its own side at a crossing. Kept in `splits`.
    pub fn add_closing_line(&mut self, i: usize, a: P, b: P) -> Result<()> {
        let s = self.shapes.get_mut(i).ok_or_else(|| anyhow!("no such object"))?;
        if a.dist(b) < 1.0 {
            bail!("click two different points");
        }
        let mut lines = s.params.splits.take().unwrap_or_default();
        lines.push([a.x / 10.0, a.y / 10.0, b.x / 10.0, b.y / 10.0]);
        s.params.splits = Some(lines);
        self.sync()
    }

    fn add_path_after(&mut self, i: usize, path: &BezPath, held: &[usize], label: &str) -> Result<usize> {
        let s = &self.shapes[i];
        let uid = s.uid;
        let color = s.color;
        let name = self.name_of(i);
        let mut params = s.params.clone();
        params.kind = Some(Kind::Satin);
        params.rails = Some((1, 2));
        // (Built from scratch: cursive, sewn on forward.)
        if label.contains("scratch") {
            params.fwd = Some(true);
        }
        for clear in [&mut params.border, &mut params.overlap, &mut params.cut, &mut params.mitred] {
            *clear = None;
        }
        (params.width, params.start, params.end) = (None, None, None);
        (params.trim, params.join, params.trim_before, params.stop) = (None, None, None, None);
        (params.order, params.pieces, params.held, params.letters, params.splits) = (None, None, None, None, None);
        {
            let s = &mut self.shapes[i];
            let mut have = s.params.held.take().unwrap_or_default();
            for &c in held {
                if !have.contains(&c) {
                    have.push(c);
                }
            }
            have.sort_unstable();
            s.params.held = Some(have);
            s.params.pieces = None;
        }
        self.sync()?;
        let i = self.shapes.iter().position(|s| s.uid == uid).ok_or_else(|| anyhow!("the object went away"))?;
        let m = self.mm_to_user()?;
        let made_id;
        let edit = {
            let doc = roxmltree::Document::parse(&self.xml).context("parsing document")?;
            let by_id = super::elements_by_id(&doc);
            let tokens = params.tokens().join("_");
            let mut id = format!("{name}_{label}_{tokens}");
            let mut n = 2;
            while by_id.contains_key(id.as_str()) {
                id = format!("{name}_{label}_#{n}_{tokens}");
                n += 1;
            }
            let hex = format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2]);
            let d = bezier::to_svg_d(&bezier::transform(path, [0.1, 0.0, 0.0, 0.1, 0.0, 0.0]));
            let node = *by_id
                .get(self.shapes[i].id.as_str())
                .ok_or_else(|| anyhow!("element {} not found", self.shapes[i].id))?;
            let groups: Vec<_> = node
                .ancestors()
                .skip(1)
                .filter(|a| a.is_element() && *a != doc.root_element())
                .collect();
            let inside = groups
                .iter()
                .rev()
                .filter_map(|g| g.attribute("transform"))
                .fold(IDENTITY, |all, t| affine_mul(all, super::edit::parse_transform(t)));
            let (at, undo) = match affine_inv(inside) {
                Some(out) if groups.iter().all(|g| g.tag_name().name() == "g") => (node.range().end, out),
                _ => {
                    let top = groups.last().copied().unwrap_or(node);
                    (top.range().end, IDENTITY)
                }
            };
            self.next_group += 1;
            let el = format!(
                "\n<g id=\"tl-drawing-{}\" transform=\"{}\"><path id=\"{}\" d=\"{d}\" fill=\"none\" stroke=\"{hex}\" stroke-width=\"0.2\" stroke-linejoin=\"round\"/></g>",
                self.next_group,
                super::edit::fmt_matrix(affine_mul(undo, m)),
                xml_escape(&id)
            );
            made_id = id;
            (at..at, el)
        };
        self.xml = super::apply_edits(&self.xml, vec![edit]);
        let map = self.uid_map(&HashMap::new());
        self.import(&map)?;
        let n = self
            .shapes
            .iter()
            .position(|s| s.id == made_id)
            .ok_or_else(|| anyhow!("the fused satin wasn't made"))?;
        self.shapes[n].color = color;
        Ok(n)
    }

    /// Cut filled satin `i` along the line from `a` to `b` (design units)
    /// before it's cut into columns (its `splits`): Split (Y) at a sharp
    /// point, Shift+N, and a crossing's edges. Each part ends on the line.
    /// Pieces taken over by hand (O) are counted by place among the
    /// columns, which a split changes: split first. One undo step.
    pub fn add_split(&mut self, i: usize, a: P, b: P) -> Result<()> {
        let s = self.shapes.get_mut(i).ok_or_else(|| anyhow!("no such object"))?;
        // Any filled shape: satin, fill, Don't Stitch, every kind alike.
        if !matches!(s.geometry, Geometry::Fill { .. }) {
            bail!("select a filled shape");
        }
        if s.params.held.as_ref().is_some_and(|h| !h.is_empty()) {
            bail!("split it before taking pieces of it over by hand (O)");
        }
        if a.dist(b) < 1.0 {
            bail!("click two different points");
        }
        let mut lines = s.params.splits.take().unwrap_or_default();
        lines.push([a.x / 10.0, a.y / 10.0, b.x / 10.0, b.y / 10.0]);
        s.params.splits = Some(lines);
        // (Its columns are other columns now: an order set for the old
        // ones doesn't fit them.)
        s.params.pieces = None;
        self.sync()
    }

    /// Shape `i`'s split lines and walls with an end at `from` (design
    /// units): that end moved to `to` — a point shared by two lines moves
    /// both, so a line drawn point after point bends there. Returns how
    /// many ends moved.
    pub fn move_split_point(&mut self, i: usize, from: P, to: P) -> Result<usize> {
        let curves = self.wall_curves(i);
        let s = self.shapes.get_mut(i).ok_or_else(|| anyhow!("no such object"))?;
        let mut moved = 0;
        // (A curved wall with an end there: that end and its handle move
        // together, as in Illustrator, and the curve's steps are made again.)
        let d = P::new(to.x - from.x, to.y - from.y);
        let mut remade: Vec<[f64; 8]> = Vec::new();
        if let Some(lines) = s.params.splits.as_mut() {
            for c in &curves {
                let hit0 = c[0].dist(from) < 1.5;
                let hit3 = c[3].dist(from) < 1.5;
                if !hit0 && !hit3 {
                    continue;
                }
                let old = mm8(c);
                lines.retain(|l| !bend_steps(&old).iter().any(|st| same_step(l, st)));
                if let Some(bs) = s.params.bends.as_mut() {
                    bs.retain(|x| !x.iter().zip(old.iter()).all(|(p, q)| (p - q).abs() < 0.02));
                }
                let m = |q: P, on: bool| if on { P::new(q.x + d.x, q.y + d.y) } else { q };
                remade.push(mm8(&[m(c[0], hit0), m(c[1], hit0), m(c[2], hit3), m(c[3], hit3)]));
                moved += 1;
            }
            for l in lines.iter_mut() {
                for e in [0usize, 2] {
                    if P::new(l[e] * 10.0, l[e + 1] * 10.0).dist(from) < 1.5 {
                        (l[e], l[e + 1]) = (to.x / 10.0, to.y / 10.0);
                        moved += 1;
                    }
                }
            }
            for b in &remade {
                lines.extend(bend_steps(b));
            }
        }
        if !remade.is_empty() {
            s.params.bends.get_or_insert_with(Vec::new).extend(remade);
        }
        if moved == 0 {
            bail!("no line ends there");
        }
        s.params.pieces = None;
        self.sync()?;
        Ok(moved)
    }

    /// Object `i`'s curved walls (design units: end, handle, handle, end),
    /// only those still whole among its walls.
    pub fn wall_curves(&self, i: usize) -> Vec<[P; 4]> {
        let Some(s) = self.shapes.get(i) else { return Vec::new() };
        let lines = s.params.splits.as_deref().unwrap_or(&[]);
        s.params
            .bends
            .iter()
            .flatten()
            .filter(|b| bend_steps(b).iter().all(|st| lines.iter().any(|l| same_step(l, st))))
            .map(|b| [0, 2, 4, 6].map(|k| P::new(b[k] * 10.0, b[k + 1] * 10.0)))
            .collect()
    }

    /// Make the wall from `a` to `b` (straight, or one of the curved
    /// ones) the curve with handles `c1` (at `a`) and `c2` (at `b`), as in
    /// Illustrator. Handles back on their ends: straight again.
    pub fn set_wall_curve(&mut self, i: usize, a: P, b: P, c1: P, c2: P) -> Result<()> {
        let curves = self.wall_curves(i);
        let s = self.shapes.get_mut(i).ok_or_else(|| anyhow!("no such object"))?;
        let mut lines = s.params.splits.take().unwrap_or_default();
        let mut bends = s.params.bends.take().unwrap_or_default();
        let (mut a, mut b, mut c1, mut c2) = (a, b, c1, c2);
        let mut found = false;
        if let Some(c) = curves.iter().find(|c| (c[0].dist(a) < 1.5 && c[3].dist(b) < 1.5) || (c[0].dist(b) < 1.5 && c[3].dist(a) < 1.5)) {
            if c[0].dist(b) < 1.5 {
                (c1, c2) = (c2, c1);
            }
            let old = mm8(c);
            lines.retain(|l| !bend_steps(&old).iter().any(|st| same_step(l, st)));
            bends.retain(|x| !x.iter().zip(old.iter()).all(|(p, q)| (p - q).abs() < 0.02));
            (a, b) = (c[0], c[3]);
            found = true;
        } else if let Some(k) = lines.iter().position(|l| {
            let (p, q) = (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0));
            (p.dist(a) < 1.5 && q.dist(b) < 1.5) || (p.dist(b) < 1.5 && q.dist(a) < 1.5)
        }) {
            let l = lines.remove(k);
            let (p, q) = (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0));
            if p.dist(a) < 1.5 {
                (a, b) = (p, q);
            } else {
                (a, b, c1, c2) = (p, q, c2, c1);
            }
            found = true;
        }
        if !found {
            s.params.splits = (!lines.is_empty()).then_some(lines);
            s.params.bends = (!bends.is_empty()).then_some(bends);
            bail!("no wall there");
        }
        if c1.dist(a) < 1.0 && c2.dist(b) < 1.0 {
            lines.push([a.x / 10.0, a.y / 10.0, b.x / 10.0, b.y / 10.0]);
        } else {
            let new = mm8(&[a, c1, c2, b]);
            lines.extend(bend_steps(&new));
            bends.push(new);
        }
        s.params.splits = (!lines.is_empty()).then_some(lines);
        s.params.bends = (!bends.is_empty()).then_some(bends);
        s.params.pieces = None;
        self.sync()
    }

    /// The curved wall of object `i` that `a`–`b` is (its two ends) or is
    /// one short step of.
    pub fn wall_curve_of(&self, i: usize, a: P, b: P) -> Option<[P; 4]> {
        let same = |p: P, q: P| (p.dist(a) < 1.5 && q.dist(b) < 1.5) || (p.dist(b) < 1.5 && q.dist(a) < 1.5);
        self.wall_curves(i).into_iter().find(|c| {
            same(c[0], c[3])
                || bend_steps(&mm8(c)).iter().any(|st| same(P::new(st[0] * 10.0, st[1] * 10.0), P::new(st[2] * 10.0, st[3] * 10.0)))
        })
    }

    /// The points along object `i`'s curved walls between their two ends
    /// (where its short steps meet): not ends to drag or draw from.
    pub fn wall_curve_inner_points(&self, i: usize) -> Vec<P> {
        self.wall_curves(i)
            .iter()
            .flat_map(|c| {
                let st = bend_steps(&mm8(c));
                st[..st.len() - 1].iter().map(|l| P::new(l[2] * 10.0, l[3] * 10.0)).collect::<Vec<_>>()
            })
            .collect()
    }

    /// Bend the wall `a`–`b` of object `i` (a straight one, or a curved
    /// one, by its ends or any step of it) so it goes through `through`
    /// halfway along: a curve with handles, which Y shows to drag after.
    pub fn bend_split(&mut self, i: usize, a: P, b: P, through: P) -> Result<()> {
        if let Some(c) = self.wall_curve_of(i, a, b) {
            let n = curve_through(&c, through);
            return self.set_wall_curve(i, n[0], n[3], n[1], n[2]);
        }
        let n = curve_through(&[a, a, b, b], through);
        self.set_wall_curve(i, a, b, n[1], n[2])
    }

    /// Take away filled satin `i`'s split lines that match `lines` (design
    /// units, either way round).
    pub fn remove_splits(&mut self, i: usize, lines: &[(P, P)]) -> Result<()> {
        // (One step of a curved wall: the whole curve goes.)
        let mut lines: Vec<(P, P)> = lines.to_vec();
        for c in self.wall_curves(i) {
            let steps = bend_steps(&mm8(&c));
            let hit = steps.iter().any(|st| {
                let (p, q) = (P::new(st[0] * 10.0, st[1] * 10.0), P::new(st[2] * 10.0, st[3] * 10.0));
                lines.iter().any(|&(a, b)| (p.dist(a) < 2.0 && q.dist(b) < 2.0) || (p.dist(b) < 2.0 && q.dist(a) < 2.0))
            });
            if hit {
                lines.extend(steps.iter().map(|st| (P::new(st[0] * 10.0, st[1] * 10.0), P::new(st[2] * 10.0, st[3] * 10.0))));
            }
        }
        let lines = &lines[..];
        let s = self.shapes.get_mut(i).ok_or_else(|| anyhow!("no such object"))?;
        let near = |l: &[f64; 4], (a, b): (P, P)| {
            let (p, q) = (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0));
            (p.dist(a) < 2.0 && q.dist(b) < 2.0) || (p.dist(b) < 2.0 && q.dist(a) < 2.0)
        };
        if let Some(mut have) = s.params.splits.take() {
            have.retain(|l| !lines.iter().any(|&x| near(l, x)));
            s.params.splits = (!have.is_empty()).then_some(have);
        }
        s.params.pieces = None;
        self.sync()
    }

    /// Where a traced (filled) satin crosses itself as an X: four sharp
    /// inside corners round a small square of material. Each with its two
    /// ways (the front stroke one way or the other: the two lines along its
    /// edges where the back stroke stops and starts), the one the planner
    /// sews now suggested, and which way, if either, is set (its lines are
    /// among the shape's `splits`).
    pub fn junctions(&self) -> Vec<Junction> {
        self.junctions_of(None)
    }

    /// [`Self::junctions`] of only the objects `only` (all of them: None).
    /// (Working out a big traced satin's columns is slow: only the ones
    /// being worked on, so the window doesn't stop.)
    pub fn junctions_of(&self, only: Option<&[usize]>) -> Vec<Junction> {
        let mut out = Vec::new();
        for (i, s) in self.shapes.iter().enumerate() {
            if only.is_some_and(|o| !o.contains(&i)) {
                continue;
            }
            let Geometry::Fill { rings, rule } = &s.geometry else { continue };
            // (A shape being built from scratch is Don't Stitch: its
            // crossings are asked about too, before strokes go over them.)
            let scratch = s.params.kind == Some(Kind::Skip) && s.params.rails.is_none() && s.params.rail_line != Some(true);
            if !(s.params.kind == Some(Kind::Satin) || scratch) || s.params.hidden() || s.params.is_border() {
                continue;
            }
            // (Where it's sewn as columns now, for the suggestion: none for
            // one built from scratch — working them out is slow.)
            let mut plain = s.clone();
            plain.params.splits = None;
            let columns: Vec<Rails> = if scratch {
                Vec::new()
            } else {
                crate::design::satin_rails(&plain).into_iter().filter_map(|r| r.ok()).collect()
            };
            for comp in crate::stitch::satin::components(rings, *rule) {
                let corners = crate::stitch::columns::inside_corner_points(&comp);
                let mut seen: Vec<[usize; 4]> = Vec::new();
                for c0 in 0..corners.len() {
                    let mut near: Vec<usize> = (0..corners.len()).filter(|&k| k != c0).collect();
                    near.sort_by(|&x, &y| corners[c0].dist(corners[x]).total_cmp(&corners[c0].dist(corners[y])));
                    if near.len() < 3 {
                        continue;
                    }
                    let mut four = [c0, near[0], near[1], near[2]];
                    let mut key = four;
                    key.sort_unstable();
                    if seen.contains(&key) {
                        continue;
                    }
                    seen.push(key);
                    let center = four.iter().fold(P::default(), |a, &k| a + corners[k]) * 0.25;
                    four.sort_by(|&x, &y| {
                        let (u, v) = (corners[x] - center, corners[y] - center);
                        u.y.atan2(u.x).total_cmp(&v.y.atan2(v.x))
                    });
                    let q: Vec<P> = four.iter().map(|&k| corners[k]).collect();
                    let sides: Vec<f64> = (0..4).map(|k| q[k].dist(q[(k + 1) % 4])).collect();
                    let (lo, hi) = sides.iter().fold((f64::INFINITY, 0.0_f64), |(a, b), &x| (a.min(x), b.max(x)));
                    // (A small, squarish quad, inside the material: a crossing.)
                    if hi > 200.0 || lo < 3.0 || hi > lo * 4.0 {
                        continue;
                    }
                    if !crate::geom::point_inside(&comp, FillRule::EvenOdd, center)
                        || (0..4).any(|k| !crate::geom::segment_inside(&comp, FillRule::EvenOdd, q[k], q[(k + 1) % 4], 1.0))
                    {
                        continue;
                    }
                    let ways = [[(q[0], q[1]), (q[2], q[3])], [(q[1], q[2]), (q[3], q[0])]];
                    // Suggested: the way the column sewn through the middle runs.
                    let along = columns.iter().find_map(|r| {
                        let ring = r.outline().into_iter().next()?;
                        crate::geom::point_inside(std::slice::from_ref(&ring), FillRule::EvenOdd, center).then(|| {
                            r.a.windows(2)
                                .min_by(|x, y| seg_d(center, x[0], x[1]).total_cmp(&seg_d(center, y[0], y[1])))
                                .map(|w| w[1] - w[0])
                        })?
                    });
                    let suggested = along.map_or(0, |d| {
                        let par = |(a, b): (P, P)| {
                            let s = b - a;
                            (s.x * d.y - s.y * d.x).abs() / (s.len() * d.len()).max(1e-9)
                        };
                        if par(ways[0][0]) <= par(ways[1][0]) { 0 } else { 1 }
                    });
                    let set_way = |w: usize| {
                        s.params.splits.as_ref().is_some_and(|have| {
                            ways[w].iter().all(|&(a, b)| {
                                have.iter().any(|l| {
                                    let (p, r) = (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0));
                                    (p.dist(a) < 2.0 && r.dist(b) < 2.0) || (p.dist(b) < 2.0 && r.dist(a) < 2.0)
                                })
                            })
                        })
                    };
                    let set = (0..2).find(|&w| set_way(w));
                    out.push(Junction { shape: i, center, corners: q, ways, suggested, set });
                }
            }
        }
        out
    }

    fn columns_of(&mut self, indices: &[usize]) -> Result<Vec<usize>> {
        let uids: Vec<usize> = indices
            .iter()
            .filter_map(|&i| self.shapes.get(i))
            .map(|s| s.uid)
            .collect();
        self.sync()?;
        // (The order each satin's columns are sewn in, as planned now.)
        let planned = self.plan();
        let uid_to_idx: HashMap<usize, usize> = self
            .shapes
            .iter()
            .enumerate()
            .map(|(i, s)| (s.uid, i))
            .collect();
        let order_of = |i: usize| -> Vec<(usize, bool)> {
            planned
                .satin_columns
                .iter()
                .filter(|(s, ..)| *s == i)
                .map(|&(_, c, turned)| (c, turned))
                .collect()
        };
        let orders: HashMap<usize, Vec<(usize, bool)>> = uids
            .iter()
            .filter_map(|uid| uid_to_idx.get(uid).copied())
            .map(|i| (self.shapes[i].uid, order_of(i)))
            .collect();
        let mut why = "select a filled shape sewn in satin";
        let mut seen = std::collections::HashSet::new();
        let mut items: Vec<(usize, Pieces, [u8; 3], String)> = Vec::new();
        for uid in uids {
            if !seen.insert(uid) {
                continue;
            }
            let Some(&i) = uid_to_idx.get(&uid) else {
                continue;
            };
            let s = &self.shapes[i];
            if !matches!(s.geometry, Geometry::Fill { .. })
                || s.part != Part::Fill
                || s.params.kind != Some(Kind::Satin)
                || s.params.is_border()
            {
                continue;
            }
            if self.lettering(i).is_some() {
                why = "turn the text into shapes first (Type › Create Outlines)";
                continue;
            }
            let pieces = pieces_of(
                &self.shapes[i],
                orders.get(&uid).map_or(&[][..], |o| o.as_slice()),
            );
            if pieces.paths.is_empty() {
                why = "that shape has no columns to break into";
                continue;
            }
            items.push((i, pieces, self.shapes[i].color, self.name_of(i)));
        }
        if items.is_empty() {
            bail!("{why}");
        }
        let m = self.mm_to_user()?;
        let mut edits: Vec<(std::ops::Range<usize>, String)> = Vec::with_capacity(items.len());
        let mut to_delete: Vec<usize> = Vec::with_capacity(items.len());
        let mut made_ids: Vec<(String, [u8; 3])> = Vec::new();
        {
            let doc = roxmltree::Document::parse(&self.xml).context("parsing document")?;
            let by_id = super::elements_by_id(&doc);
            let mut taken: std::collections::HashSet<String> =
                by_id.keys().map(|s| (*s).to_string()).collect();
            let mut next_suffix: HashMap<String, usize> = HashMap::new();
            let mut fresh = |base: &str| -> String {
                let k = next_suffix.entry(base.to_string()).or_insert(1);
                let mut id = if *k == 1 {
                    base.to_string()
                } else {
                    format!("{base}_#{}", *k)
                };
                while taken.contains(&id) {
                    *k += 1;
                    id = format!("{base}_#{}", *k);
                }
                *k += 1;
                taken.insert(id.clone());
                id
            };
            for (i, pieces, color, name) in items {
                let hex = format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2]);
                let group = fresh(&format!("{name}_columns"));
                let mut body = String::new();
                for (k, (path, params, what)) in pieces.paths.iter().enumerate() {
                    let tokens = params.tokens().join("_");
                    let id = fresh(&format!("{name}_{what}{}_{tokens}", k + 1));
                    let d = bezier::to_svg_d(&bezier::transform(
                        path,
                        [0.1, 0.0, 0.0, 0.1, 0.0, 0.0],
                    ));
                    let paint = if params.kind == Some(Kind::Fill) {
                        format!("fill=\"{hex}\" fill-rule=\"evenodd\"")
                    } else {
                        format!(
                            "fill=\"none\" stroke=\"{hex}\" stroke-width=\"0.2\" stroke-linejoin=\"round\""
                        )
                    };
                    body.push_str(&format!(
                        "<path id=\"{}\" d=\"{d}\" {paint}/>",
                        xml_escape(&id)
                    ));
                    made_ids.push((id, color));
                }
                let s = &self.shapes[i];
                let n = *by_id
                    .get(s.id.as_str())
                    .ok_or_else(|| anyhow!("element {} not found", s.id))?;
                let groups: Vec<_> = n
                    .ancestors()
                    .skip(1)
                    .filter(|a| a.is_element() && *a != doc.root_element())
                    .collect();
                let inside = groups
                    .iter()
                    .rev()
                    .filter_map(|g| g.attribute("transform"))
                    .fold(IDENTITY, |all, t| {
                        affine_mul(all, super::edit::parse_transform(t))
                    });
                let (at, undo) = match affine_inv(inside) {
                    Some(out) if groups.iter().all(|g| g.tag_name().name() == "g") => {
                        (n.range().start, out)
                    }
                    // (Inside something that isn't a plain group, or one
                    // that can't be undone: before the whole of that.)
                    _ => {
                        let top = groups.last().copied().unwrap_or(n);
                        (top.range().start, IDENTITY)
                    }
                };
                self.next_group += 1;
                let el = format!(
                    "<g id=\"tl-drawing-{}\" transform=\"{}\"><g id=\"{}\">{body}</g></g>\n",
                    self.next_group,
                    super::edit::fmt_matrix(affine_mul(undo, m)),
                    xml_escape(&group)
                );
                edits.push((at..at, el));
                to_delete.push(i);
            }
        }
        self.xml = super::apply_edits(&self.xml, edits);
        self.delete_many(&to_delete)?;
        let map = self.uid_map(&HashMap::new());
        self.import(&map)?;
        let mut id_to_idx: HashMap<&str, usize> = HashMap::with_capacity(self.shapes.len());
        for (i, s) in self.shapes.iter().enumerate() {
            id_to_idx.entry(s.id.as_str()).or_insert(i);
        }
        let mut assigns = Vec::with_capacity(made_ids.len());
        for (id, color) in made_ids {
            if let Some(&n) = id_to_idx.get(id.as_str()) {
                assigns.push((n, color));
            }
        }
        let mut made = Vec::with_capacity(assigns.len());
        for (n, color) in assigns {
            self.shapes[n].color = color;
            made.push(n);
        }
        Ok(made)
    }
}

/// A traced satin crossing itself as an X (see [`Document::junctions`]):
/// the object, the middle, its four corners, the two ways the front stroke
/// can run (each: the two lines along its edges), the one suggested, and
/// the one set, if either.
#[derive(Clone, Debug, PartialEq)]
pub struct Junction {
    pub shape: usize,
    pub center: P,
    pub corners: Vec<P>,
    pub ways: [[(P, P); 2]; 2],
    pub suggested: usize,
    pub set: Option<usize>,
}

fn seg_d(q: P, a: P, b: P) -> f64 {
    let d = b - a;
    let l2 = d.x * d.x + d.y * d.y;
    if l2 < 1e-12 {
        return q.dist(a);
    }
    let t = (((q - a).x * d.x + (q - a).y * d.y) / l2).clamp(0.0, 1.0);
    q.dist(a + d * t)
}

/// The shape's columns as paths, in `order` (each column, by its place
/// among the shape's, and whether it's sewn from its end: as the planner
/// sewed them, [`crate::design::Design::satin_columns`]), any it left out
/// after: each as its two rails and its rungs (sewn together, as one
/// satin's columns, they're lapped where they meet as the shape's were:
/// see `design::joined_satin`); then the parts that couldn't be columns,
/// filled as they were.
fn pieces_of(shape: &crate::svg::Shape, order: &[(usize, bool)]) -> Pieces {
    let parts = crate::design::satin_rails(shape);
    let columns: Vec<Rails> = parts
        .iter()
        .filter_map(|p| p.as_ref().ok())
        .cloned()
        .collect();
    let mut satin_params = shape.params.clone();
    satin_params.kind = Some(Kind::Satin);
    satin_params.rails = Some((1, 2));
    satin_params.border = None;
    satin_params.overlap = None;
    satin_params.cut = None;
    satin_params.mitred = None;
    satin_params.width = None;
    satin_params.start = None;
    satin_params.end = None;
    satin_params.trim = None;
    satin_params.join = None;
    satin_params.trim_before = None;
    satin_params.stop = None;
    satin_params.order = None;
    let mut paths: Vec<(BezPath, Params, &'static str)> = Vec::new();
    let mut order = order.to_vec();
    order.extend(
        (0..columns.len())
            .filter(|c| !order.iter().any(|(o, _)| o == c))
            .map(|c| (c, false))
            .collect::<Vec<_>>(),
    );
    for (c, turned) in order {
        let Some(r) = columns.get(c) else {
            continue;
        };
        let r = if turned {
            satin::reversed(r)
        } else {
            r.clone()
        };
        paths.push((rails_path(&r), satin_params.clone(), "satin"));
    }
    let fill_params = Params {
        kind: Some(Kind::Fill),
        start: None,
        end: None,
        trim: None,
        join: None,
        trim_before: None,
        stop: None,
        keep: None,
        order: None,
        ..shape.params.clone()
    };
    for (rings, _) in parts.iter().filter_map(|p| p.as_ref().err()) {
        let path: BezPath = rings
            .iter()
            .filter(|r| r.len() >= 3)
            .map(|r| SubPath {
                anchors: r.iter().map(|&p| Anchor::corner(p)).collect(),
                closed: true,
            })
            .collect();
        if !path.is_empty() {
            paths.push((path, fill_params.clone(), "fill"));
        }
    }
    if let Some(first) = paths.first_mut() {
        first.1.trim_before = shape.params.trim_before;
    }
    // What the shape said happens after it (a cut, a stop) is after the
    // last of its pieces.
    if let Some(last) = paths.last_mut() {
        (last.1.trim, last.1.stop, last.1.join) =
            (shape.params.trim, shape.params.stop, shape.params.join);
    }
    Pieces { paths }
}

/// A piece of satin as a path: rail a, rail b, then its rungs, each a
/// little longer than the column is wide there.
fn rails_path(r: &Rails) -> BezPath {
    let mut path = vec![rail(&r.a), rail(&r.b)];
    let pairs = satin::pairs(r, RUNG_EVERY);
    for (a, b) in pairs.iter().skip(1).take(pairs.len().saturating_sub(2)) {
        let (x, y) = rung_past(*a, *b);
        path.push(open(&[x, y]));
    }
    path
}

/// A rail as few points as follow it (curves fitted as path operations'
/// results are, corners kept), so it can be reshaped by hand.
fn rail(pts: &[P]) -> SubPath {
    // Smooth where the outline is curved, but never off it: a few points
    // along straight edges (angle lines clicked on corners) fitted as a
    // curve bulge out between them, and the satin sews out of bounds.
    // Then the rail is the outline itself, corners sharp.
    crate::bezier::fit_outline(pts, false, super::paths::RESULT_TOL, 40.0)
        .filter(|sp| sp.anchors.len() >= 2 && stays_on(sp, pts, 1.0))
        .unwrap_or_else(|| open(pts))
}

/// Whether every part of `sp` is within `tol` (design units) of the
/// line through `pts`.
fn stays_on(sp: &SubPath, pts: &[P], tol: f64) -> bool {
    let near = |q: P| {
        pts.windows(2).any(|w| {
            let (u, v) = (w[0], w[1]);
            let e = v - u;
            let l2 = e.x * e.x + e.y * e.y;
            let t = if l2 > 0.0 { (((q - u).x * e.x + (q - u).y * e.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
            u.lerp(v, t).dist(q) <= tol
        })
    };
    sp.segments().into_iter().all(|(a, b)| bezier::sample(&sp.cubic(a, b), 16).into_iter().all(near))
}

/// Two rails, as subpaths; a ring when both come back round to where
/// they began (within `tol`): the O sewn all the way round, no seam,
/// both closed (so an angle line at the seam isn't read as both the start
/// and the end, sending stitches across the whole shape).
fn rails_maybe_ring(rail_a: &[P], rail_b: &[P], tol: f64) -> (SubPath, SubPath) {
    let comes_back = |r: &[P]| r.len() > 3 && r[0].dist(r[r.len() - 1]) <= tol;
    if comes_back(rail_a) && comes_back(rail_b) {
        let ring = |r: &[P]| {
            let mut v = r.to_vec();
            v.pop();
            let mut sp = rail(&v);
            sp.closed = true;
            sp
        };
        return (ring(rail_a), ring(rail_b));
    }
    (rail(rail_a), rail(rail_b))
}

/// How far `x` is from the nearest point of the line through `pts`.
fn dist_to_line(pts: &[P], x: P) -> f64 {
    if pts.len() == 1 {
        return pts[0].dist(x);
    }
    pts.windows(2)
        .map(|w| {
            let e = w[1] - w[0];
            let l2 = e.x * e.x + e.y * e.y;
            let t = if l2 > 1e-12 { (((x - w[0]).x * e.x + (x - w[0]).y * e.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
            w[0].lerp(w[1], t).dist(x)
        })
        .fold(f64::INFINITY, f64::min)
}

fn open(pts: &[P]) -> SubPath {
    SubPath {
        anchors: pts.iter().map(|&p| Anchor::corner(p)).collect(),
        closed: false,
    }
}

/// A rail as a line of points close enough to measure against.
fn rail_line(sp: &SubPath) -> Vec<P> {
    let mut v = Vec::new();
    for (a, b) in sp.segments() {
        let pts = bezier::sample(&sp.cubic(a, b), 16);
        let skip = usize::from(!v.is_empty());
        v.extend(pts.into_iter().skip(skip));
    }
    if v.is_empty() {
        v.extend(sp.anchors.iter().map(|a| a.p));
    }
    v
}

/// How far `p` is from `line`, and the nearest point on it.
fn nearest_on_line(p: P, line: &[P]) -> (f64, P) {
    let mut best = (f64::INFINITY, p);
    if line.len() == 1 {
        return (p.dist(line[0]), line[0]);
    }
    for w in line.windows(2) {
        let (a, b) = (w[0], w[1]);
        let ab = b - a;
        let len2 = ab.x * ab.x + ab.y * ab.y;
        let t = if len2 > 0.0 { (((p - a).x * ab.x + (p - a).y * ab.y) / len2).clamp(0.0, 1.0) } else { 0.0 };
        let q = a + ab * t;
        let d = p.dist(q);
        if d < best.0 {
            best = (d, q);
        }
    }
    best
}

/// Curve `c` (end, handle, handle, end; a straight wall is its ends
/// twice) bent so its middle goes through `through`: a straight one as the
/// arc through it, a curved one with both handles moved along.
pub fn curve_through(c: &[P; 4], through: P) -> [P; 4] {
    let straight = c[1].dist(c[0]) < 0.5 && c[2].dist(c[3]) < 0.5;
    if straight {
        // The quadratic through `through` at t = ½, as a cubic (its
        // handles ⅔ of the way to the quadratic's control point).
        let mid = c[0].lerp(c[3], 0.5);
        let q = P::new(2.0 * through.x - mid.x, 2.0 * through.y - mid.y);
        return [c[0], c[0].lerp(q, 2.0 / 3.0), c[3].lerp(q, 2.0 / 3.0), c[3]];
    }
    // Its middle (t = ½) moved to `through`: both handles by 4/3 of that.
    let mid = curve_at(c, 0.5);
    let d = P::new((through.x - mid.x) * 4.0 / 3.0, (through.y - mid.y) * 4.0 / 3.0);
    let m = |q: P| P::new(q.x + d.x, q.y + d.y);
    [c[0], m(c[1]), m(c[2]), c[3]]
}

/// Where curve `c` is at `t` (0 to 1).
pub fn curve_at(c: &[P; 4], t: f64) -> P {
    let u = 1.0 - t;
    let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
    P::new(
        w[0] * c[0].x + w[1] * c[1].x + w[2] * c[2].x + w[3] * c[3].x,
        w[0] * c[0].y + w[1] * c[1].y + w[2] * c[2].y + w[3] * c[3].y,
    )
}

/// A curved wall (mm: end, handle, handle, end) as the short straight
/// steps it's kept as among the walls (rounded as a saved file keeps them,
/// so they're found again after saving and opening).
pub fn bend_steps(b: &[f64; 8]) -> Vec<[f64; 4]> {
    const STEPS: usize = 16;
    let r = |v: f64| (v * 100.0).round() / 100.0;
    let at = |t: f64| {
        let u = 1.0 - t;
        let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        (
            r(w[0] * b[0] + w[1] * b[2] + w[2] * b[4] + w[3] * b[6]),
            r(w[0] * b[1] + w[1] * b[3] + w[2] * b[5] + w[3] * b[7]),
        )
    };
    let pts: Vec<(f64, f64)> = (0..=STEPS).map(|j| at(j as f64 / STEPS as f64)).collect();
    pts.windows(2).map(|w| [w[0].0, w[0].1, w[1].0, w[1].1]).collect()
}

fn same_step(l: &[f64; 4], m: &[f64; 4]) -> bool {
    let c = |a: f64, b: f64| (a - b).abs() < 0.02;
    (c(l[0], m[0]) && c(l[1], m[1]) && c(l[2], m[2]) && c(l[3], m[3]))
        || (c(l[0], m[2]) && c(l[1], m[3]) && c(l[2], m[0]) && c(l[3], m[1]))
}

/// A curve in design units, in mm as `bends` keeps it (rounded likewise).
fn mm8(c: &[P; 4]) -> [f64; 8] {
    let r = |v: f64| (v / 10.0 * 100.0).round() / 100.0;
    [r(c[0].x), r(c[0].y), r(c[1].x), r(c[1].y), r(c[2].x), r(c[2].y), r(c[3].x), r(c[3].y)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rail_on_a_few_corner_points_never_bulges_off_the_outline() {
        // Her arch top: 45° corner, flat top, 45° corner (N's angle lines
        // clicked on the corners).
        let pts = [P::new(131.0, 229.0), P::new(233.0, 131.0), P::new(497.0, 131.0), P::new(608.0, 229.0)];
        let sp = rail(&pts);
        assert!(stays_on(&sp, &pts, 1.0), "the rail left her outline: {sp:?}");
        // A curve sampled densely is still fitted smooth (few anchors).
        let arc: Vec<P> = (0..=40).map(|k| {
            let a = std::f64::consts::PI * k as f64 / 40.0;
            P::new(300.0 * a.cos(), 300.0 * a.sin())
        }).collect();
        let sa = rail(&arc);
        assert!(sa.anchors.len() < 12, "a smooth arc kept {} points", sa.anchors.len());
        assert!(stays_on(&sa, &arc, 1.0));
    }

    #[test]
    fn a_satin_built_by_hand_cut_at_a_point_is_two_satins_meeting_there() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="40mm" viewBox="0 0 100 40">
            <path id="bar satin rails=1+2" d="M 10 2 L 50 2 M 10 6 L 50 6 M 12 1 L 12 7 M 48 1 L 48 7" fill="none" stroke="#000" stroke-width="0.5"/>
        </svg>"##;
        let mut d = Document::from_svg(svg, "t", None).unwrap();
        let i = d.shapes.iter().position(|s| s.params.rails.is_some()).unwrap();
        let path = d.edit_path(i).unwrap();
        let mid = (path[0].anchors[0].p + path[1].anchors[1].p) * 0.5;
        d.cut_satin_at(i, mid).unwrap();
        assert_eq!(d.shapes.iter().filter(|s| s.params.rails.is_some()).count(), 2);
    }

    #[test]
    fn between_two_angle_lines_the_rails_even_out() {
        // A bar whose top rail dips in the middle; angle lines at each end.
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="40mm" viewBox="0 0 100 40">
            <path id="bar satin rails=1+2" d="M 10 2 L 30 2 L 32 4 L 34 2 L 50 2 M 10 8 L 50 8 M 12 1 L 12 9 M 48 1 L 48 9" fill="none" stroke="#000" stroke-width="0.5"/>
        </svg>"##;
        let mut d = Document::from_svg(svg, "t", None).unwrap();
        let i = d.shapes.iter().position(|s| s.params.rails.is_some()).unwrap();
        d.even_between_rungs(i, &[2, 3]).unwrap();
        let path = d.edit_path(i).unwrap();
        let top: Vec<f64> = path[0].anchors.iter().map(|a| a.p.y).collect();
        let (lo, hi) = (top.iter().cloned().fold(f64::MAX, f64::min), top.iter().cloned().fold(f64::MIN, f64::max));
        assert!(hi - lo < 10.0, "the dip evened out: {top:?}");
    }

    #[test]
    fn rails_widen_evenly_and_only_where_points_are_picked() {
        // Two rails 4 mm apart (one 2 mm and one 6 mm down), and an angle
        // line across.
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="40mm" viewBox="0 0 100 40">
            <path id="bar satin rails=1+2" d="M 10 2 L 50 2 M 10 6 L 50 6 M 30 1 L 30 7" fill="none" stroke="#000" stroke-width="0.5"/>
        </svg>"##;
        let mut d = Document::from_svg(svg, "t", None).unwrap();
        let i = d.shapes.iter().position(|s| s.params.rails.is_some()).unwrap();
        let w = d.rail_width(i).unwrap();
        assert!((w - 4.0).abs() < 0.01, "{w}");
        d.widen_rails(i, 1.0, None).unwrap();
        let i = d.shapes.iter().position(|s| s.params.rails.is_some()).unwrap();
        assert!((d.rail_width(i).unwrap() - 5.0).abs() < 0.01);
        // The angle line still reaches past both rails.
        let path = d.edit_path(i).unwrap();
        let ys: Vec<f64> = path[2].anchors.iter().map(|a| a.p.y).collect();
        let (top, bottom) = (path[0].anchors[0].p.y, path[1].anchors[0].p.y);
        assert!(ys.iter().any(|&y| y < top) && ys.iter().any(|&y| y > bottom), "{ys:?} {top} {bottom}");
        // Narrower again, only at the first point of the top rail.
        d.widen_rails(i, -2.0, Some(&[(0, 0)])).unwrap();
        let path = d.edit_path(i).unwrap();
        let gap = |k: usize| (path[1].anchors[k].p.y - path[0].anchors[k].p.y) / 10.0;
        assert!((gap(0) - 4.0).abs() < 0.01, "picked end narrower: {}", gap(0));
        assert!((gap(1) - 5.0).abs() < 0.01, "the other end as it was: {}", gap(1));
    }

    /// An H, 20 mm tall, its stems 3 mm wide and its bar 2 mm, as one
    /// filled shape sewn in satin.
    const H: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="H_satin" fill="#123456" d="M10 10 L13 10 L13 19 L27 19 L27 10 L30 10 L30 30 L27 30 L27 21 L13 21 L13 30 L10 30 Z"/>
    </svg>"##;

    #[test]
    fn a_hand_built_satin_cuts_across_into_two_that_meet_on_the_line() {
        let mut d = Document::from_svg(H, "t", None).unwrap();
        // A stem of the H, taken over by hand: a two-rail satin.
        let made = d.manual_piece(0, 0).unwrap();
        let path = d.edit_path(made).unwrap();
        // (Halfway along each rail, measured along it: a rail can turn a
        // corner onto the stem's end, so the middle of its two ends needn't
        // lie on it.)
        let mid = |sp: &SubPath| {
            let ps: Vec<P> = sp.anchors.iter().map(|a| a.p).collect();
            let len: f64 = ps.windows(2).map(|w| w[0].dist(w[1])).sum();
            let mut left = len * 0.5;
            for w in ps.windows(2) {
                let l = w[0].dist(w[1]);
                if left <= l && l > 0.0 { return w[0] + (w[1] - w[0]) * (left / l); }
                left -= l;
            }
            ps[ps.len() - 1]
        };
        let (p, q) = (mid(&path[0]), mid(&path[1]));
        let before = d.shapes.len();
        let (x, y) = d.cut_satin(made, p, q).unwrap();
        assert_eq!(d.shapes.len(), before + 1);
        for k in [x, y] {
            assert_eq!(d.shapes[k].params.rails, Some((1, 2)));
            assert_eq!(d.shapes[k].params.kind, Some(Kind::Satin));
        }
        // Each half's rails end (or begin) on the line, and the line is a
        // rung of both.
        let (px, py) = (d.edit_path(x).unwrap(), d.edit_path(y).unwrap());
        // (Within half a unit: the line's ends land on the rail nearest
        // the click, and a stem's rail need not pass exactly through the
        // middle of its two ends.)
        let on = |path: &BezPath, at: P| path.iter().any(|sp| sp.anchors.iter().any(|a| a.p.dist(at) < 0.5));
        let cut = |path: &BezPath| path[2..].iter().any(|sp| sp.anchors.len() == 2);
        assert!(on(&px, p) && on(&px, q) && cut(&px), "{px:?}");
        assert!(on(&py, p) && on(&py, q) && cut(&py));
        // Both sew, as satins.
        let plan = d.plan();
        assert!(plan.per_shape[x] > 0 && plan.per_shape[y] > 0, "{:?}", plan.notes);
        // A line that misses the satin's middle (at an end) is refused.
        let end = path[0].anchors[0].p;
        assert!(d.cut_satin(x, end, end).is_err());
    }

    #[test]
    fn a_point_shared_by_two_walls_moves_both() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
          <rect id="sq skip" x="10" y="10" width="40" height="40" fill="#123456"/>
        </svg>"##;
        let mut d = Document::from_svg(svg, "t", None).unwrap();
        let (a, b, c) = (P::new(-200.0, 0.0), P::new(0.0, 50.0), P::new(200.0, 0.0));
        d.add_closing_line(0, a, b).unwrap();
        d.add_closing_line(0, b, c).unwrap();
        let to = P::new(0.0, 120.0);
        assert_eq!(d.move_split_point(0, b, to).unwrap(), 2, "both walls' ends at the shared point");
        let ends: Vec<P> = d.shapes[0].params.splits.clone().unwrap().iter().flat_map(|l| [P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0)]).collect();
        assert_eq!(ends.iter().filter(|e| e.dist(to) < 1.0).count(), 2);
        assert!(!ends.iter().any(|e| e.dist(b) < 1.0));
    }

    #[test]
    fn a_wall_grabbed_in_the_middle_bends_into_a_curve_with_handles() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
          <rect id="sq skip" x="10" y="10" width="40" height="40" fill="#123456"/>
        </svg>"##;
        let mut d = Document::from_svg(svg, "t", None).unwrap();
        let (a, b) = (P::new(-200.0, 0.0), P::new(200.0, 0.0));
        d.add_closing_line(0, a, b).unwrap();
        let through = P::new(0.0, 80.0);
        d.bend_split(0, a, b, through).unwrap();
        let pts = |d: &Document| -> Vec<P> {
            d.shapes[0].params.splits.clone().unwrap().iter().flat_map(|l| [P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0)]).collect()
        };
        // Still from a to b, and through where it was dragged to.
        let p = pts(&d);
        assert!(p.iter().any(|e| e.dist(a) < 1.0) && p.iter().any(|e| e.dist(b) < 1.0));
        assert!(p.iter().any(|e| e.dist(through) < 1.0), "{p:?}");
        // One curve, as Illustrator keeps it: two ends, two handles.
        let c = d.wall_curves(0);
        assert_eq!(c.len(), 1);
        assert!(c[0][0].dist(a) < 1.0 && c[0][3].dist(b) < 1.0);
        // Grabbed in the middle again: it goes through the new point.
        let again = P::new(0.0, 120.0);
        d.bend_split(0, a, b, again).unwrap();
        assert_eq!(d.wall_curves(0).len(), 1, "still one curve");
        assert!(pts(&d).iter().any(|e| e.dist(again) < 1.5));
        assert_eq!(d.shapes[0].params.splits.as_ref().unwrap().len(), 16, "the old curve's steps gone");
        // A handle dragged: the curve follows it.
        let c = d.wall_curves(0)[0];
        d.set_wall_curve(0, c[0], c[3], P::new(-200.0, 200.0), c[2]).unwrap();
        assert!(d.wall_curves(0)[0][1].dist(P::new(-200.0, 200.0)) < 1.0);
        // An end moved: its handle comes along.
        let c = d.wall_curves(0)[0];
        d.move_split_point(0, a, P::new(-250.0, 0.0)).unwrap();
        let c2 = d.wall_curves(0)[0];
        assert!(c2[0].dist(P::new(-250.0, 0.0)) < 1.0 && c2[1].dist(P::new(c[1].x - 50.0, c[1].y)) < 1.0, "{c2:?}");
        assert_eq!(d.shapes[0].params.splits.as_ref().unwrap().len(), 16);
        // Saved and opened again: still the same curve.
        let text = d.shapes[0].params.tokens().join(" ");
        assert!(text.contains("bends="), "{text}");
        // Both handles back on their ends: straight again, one wall.
        let c = d.wall_curves(0)[0];
        d.set_wall_curve(0, c[0], c[3], c[0], c[3]).unwrap();
        assert!(d.wall_curves(0).is_empty());
        assert_eq!(d.shapes[0].params.splits.as_ref().unwrap().len(), 1);
        // Curved again, then one step of it deleted: the whole curve goes.
        d.bend_split(0, P::new(-250.0, 0.0), b, through).unwrap();
        let st = d.shapes[0].params.splits.clone().unwrap()[5];
        d.remove_splits(0, &[(P::new(st[0] * 10.0, st[1] * 10.0), P::new(st[2] * 10.0, st[3] * 10.0))]).unwrap();
        assert!(d.shapes[0].params.splits.as_ref().is_none_or(|l| l.is_empty()));
        assert!(d.wall_curves(0).is_empty());
    }

    #[test]
    fn a_shape_being_built_from_scratch_is_asked_about_its_crossings_too() {
        const PLUS2: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
          <path id="plus_satin" fill="#123456" d="M28 10 L32 10 L32 28 L50 28 L50 32 L32 32 L32 50 L28 50 L28 32 L10 32 L10 28 L28 28 Z"/>
        </svg>"##;
        let mut d = Document::from_svg(PLUS2, "t", None).unwrap();
        for s in d.shapes.iter_mut() {
            s.params.kind = Some(Kind::Skip);
        }
        assert!(!d.junctions().is_empty(), "the X is found on the Don't Stitch shape being built on");
    }

    #[test]
    fn a_traced_x_is_found_and_a_way_through_it_set_by_its_split_lines() {
        // A plus, one filled shape: two strokes crossing.
        const PLUS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
          <path id="plus_satin" fill="#123456" d="M28 10 L32 10 L32 28 L50 28 L50 32 L32 32 L32 50 L28 50 L28 32 L10 32 L10 28 L28 28 Z"/>
        </svg>"##;
        let mut d = Document::from_svg(PLUS, "t", None).unwrap();
        let found = d.junctions();
        assert_eq!(found.len(), 1, "{found:?}");
        let j = found[0].clone();
        assert_eq!(j.corners.len(), 4);
        assert_eq!(j.set, None);
        // Set the other way than suggested ("No"): its two lines.
        let way = 1 - j.suggested;
        for &(a, b) in &j.ways[way] {
            d.add_split(j.shape, a, b).unwrap();
        }
        assert_eq!(d.junctions()[0].set, Some(way));
        // Sewn: the front stroke whole through the middle, the back stroke
        // in two, each ending on the front's edges: three columns, none
        // over another.
        let plan = d.plan();
        assert!(plan.notes.is_empty(), "{:?}", plan.notes);
        let cols = plan.satin_columns.iter().filter(|c| c.0 == j.shape).count();
        assert_eq!(cols, 3, "front whole, back in two");
        // Kept in the file; and flipped back by taking the lines away.
        let again = Document::from_svg(&d.to_svg().unwrap(), "t", None).unwrap();
        assert_eq!(again.junctions()[0].set, Some(way));
        let lines: Vec<(P, P)> = j.ways[way].to_vec();
        d.remove_splits(j.shape, &lines).unwrap();
        assert_eq!(d.junctions()[0].set, None);
    }

    #[test]
    fn touching_pieces_fuse_into_one_satin_sewn_in_one_pass() {
        // A bar, cut across its middle by a split line: two pieces that
        // touch end to end.
        const BAR: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
          <path id="bar_satin" fill="#123456" d="M10 10 L14 10 L14 50 L10 50 Z"/>
        </svg>"##;
        let mut d = Document::from_svg(BAR, "t", None).unwrap();
        let Geometry::Fill { rings, .. } = &d.shapes[0].geometry else { panic!("filled") };
        let ys: Vec<f64> = rings[0].iter().map(|q| q.y).collect();
        let xs: Vec<f64> = rings[0].iter().map(|q| q.x).collect();
        let mid = (ys.iter().cloned().fold(f64::INFINITY, f64::min) + ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max)) / 2.0;
        let (x0, x1) = (xs.iter().cloned().fold(f64::INFINITY, f64::min), xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
        d.add_split(0, P::new(x0, mid), P::new(x1, mid)).unwrap();
        let plan = d.plan();
        let order: Vec<(usize, bool)> = plan.satin_columns.iter().filter(|c| c.0 == 0).map(|c| (c.1, c.2)).collect();
        assert_eq!(order.len(), 2, "cut in two: {order:?}");
        let made = d.fuse_columns(0, &order).unwrap();
        assert_eq!(d.shapes[made].params.rails, Some((1, 2)));
        let after = d.plan();
        let left: Vec<_> = after.satin_columns.iter().filter(|c| c.0 != made).collect();
        assert!(left.is_empty(), "{left:?}");
        assert_eq!(after.satin_columns.iter().filter(|c| c.0 == made).count(), 1);
        assert_eq!(after.trim_count(), 0);
        assert!(after.per_shape[made] > 0);
    }

    #[test]
    fn two_hand_built_satins_that_touch_fuse_into_one() {
        // A hand-built satin cut across in two (Y on it): fused back.
        let mut d = Document::from_svg(H, "t", None).unwrap();
        let made = d.manual_piece(0, 0).unwrap();
        let path = d.edit_path(made).unwrap();
        let mid = |sp: &SubPath| {
            let n = sp.anchors.len();
            let (a, b) = (sp.anchors[0].p, sp.anchors[n - 1].p);
            a + (b - a) * 0.5
        };
        let (x, y) = d.cut_satin(made, mid(&path[0]), mid(&path[1])).unwrap();
        let n = d.shapes.len();
        let (ux, uy) = (d.shapes[x].uid, d.shapes[y].uid);
        let k = d.fuse_satins(x, y).unwrap();
        assert_eq!(d.shapes.len(), n - 1, "one satin now");
        assert_eq!(d.shapes[k].uid, ux);
        assert!(d.shapes.iter().all(|s| s.uid != uy));
        let plan = d.plan();
        assert_eq!(plan.satin_columns.iter().filter(|c| c.0 == k).count(), 1);
        assert!(plan.per_shape[k] > 0);
    }

    #[test]
    #[ignore = "Y along a stroke's length was reverted at her call (Dec 1): Y runs corner to tip"]
    fn y_along_a_satin_splits_it_into_two_columns_side_by_side() {
        let mut d = Document::from_svg(H, "t", None).unwrap();
        let made = d.manual_piece(0, 0).unwrap();
        let r = crate::design::satin_rails(&d.shapes[made]).into_iter().find_map(|r| r.ok()).unwrap();
        // Down the middle, from near one end to near the other.
        // (On the centre line: a point of the first rail and the point of
        // the second nearest it.)
        let mid = |f: f64| {
            let a = r.a[((r.a.len() - 1) as f64 * f) as usize];
            let b = r.b.iter().copied().min_by(|x, y| x.dist(a).total_cmp(&y.dist(a))).unwrap();
            (a + b) * 0.5
        };
        let (p, q) = (mid(0.1), mid(0.9));
        assert!(d.line_runs_along(made, p, q), "a line down its middle runs along it");
        let (x, y) = d.split_lengthwise(made, p, q).unwrap();
        let plan = d.plan();
        for k in [x, y] {
            assert_eq!(d.shapes[k].params.rails, Some((1, 2)));
            assert_eq!(plan.satin_columns.iter().filter(|c| c.0 == k).count(), 1);
            assert!(plan.per_shape[k] > 0, "{:?}", plan.notes);
        }
        // Across, rail to rail, is not along.
        assert!(!d.line_runs_along(x, r.a[r.a.len() / 2], r.b[r.b.len() / 2]));
    }

    /// Both halves of a split satin stay where it was: in its group, side by
    /// side — not one pasted out at the end of the file in a group of its
    /// own (her pump-jack head, Dec 6). Across and lengthwise alike.
    #[test]
    fn a_split_satins_halves_stay_in_its_group() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <g id="jack"><path id="H_satin" fill="#123456" d="M10 10 L13 10 L13 19 L27 19 L27 10 L30 10 L30 30 L27 30 L27 21 L13 21 L13 30 L10 30 Z"/>
      <path id="other" fill="#654321" d="M60 60 L70 60 L70 70 L60 70 Z"/></g>
      <path id="after" fill="#111111" d="M80 80 L90 80 L90 90 L80 90 Z"/>
    </svg>"##;
        for lengthwise in [false, true] {
            let mut d = Document::from_svg(svg, "t", None).unwrap();
            let made = d.manual_piece(0, 0).unwrap();
            let groups = d.shapes[made].groups.clone();
            assert!(!groups.is_empty(), "the piece is in the group");
            let r = crate::design::satin_rails(&d.shapes[made]).into_iter().find_map(|r| r.ok()).unwrap();
            let (p, q) = (r.a[r.a.len() / 2], r.b[r.b.len() / 2]);
            let (x, y) = if lengthwise {
                let mid = |f: f64| {
                    let a = r.a[((r.a.len() - 1) as f64 * f) as usize];
                    let b = r.b.iter().copied().min_by(|u, v| u.dist(a).total_cmp(&v.dist(a))).unwrap();
                    (a + b) * 0.5
                };
                d.split_lengthwise(made, mid(0.0), mid(1.0)).unwrap()
            } else {
                d.cut_satin(made, p, q).unwrap()
            };
            if !lengthwise {
                // Each half ends on the line: both its ends are points of each.
                let on = |path: &BezPath, at: P| path.iter().any(|sp| sp.anchors.iter().any(|a| a.p.dist(at) < 0.5));
                for k in [x, y] {
                    let pk = d.edit_path(k).unwrap();
                    assert!(on(&pk, p) && on(&pk, q), "half {k} ends on the line: {pk:?}");
                }
            }
            for k in [x, y] {
                assert_eq!(d.shapes[k].groups, groups, "lengthwise {lengthwise}: half {k} in the group");
                assert!(d.shapes[k].params.rails.is_some(), "a satin");
            }
            let n = d.shapes.len();
            assert!(d.shapes[n - 1].id.starts_with("after"), "nothing pasted at the end: {}", d.shapes[n - 1].id);
            let plan = d.plan();
            for k in [x, y] {
                assert!(plan.per_shape[k] > 0, "half {k} sewn: {:?}", plan.notes);
            }
        }
    }

    /// Width + with only an angle line's point picked (no rail point):
    /// the whole satin widens, as with nothing picked.
    #[test]
    fn width_with_only_an_angle_line_point_picked_widens_the_whole_satin() {
        let mut d = Document::from_svg(H, "t", None).unwrap();
        let made = d.manual_piece(0, 0).unwrap();
        let (path, ra, rb) = d.rails_of(made).unwrap();
        let rung = (0..path.len()).find(|&k| k != ra && k != rb).unwrap_or(path.len());
        let before = d.rail_width(made).unwrap();
        let mut whole = d.clone();
        whole.widen_rails(made, 0.4, None).unwrap();
        d.widen_rails(made, 0.4, Some(&[(rung, 0)])).unwrap();
        let after = d.rail_width(made).unwrap();
        assert!(after > before + 0.05, "{before} -> {after}");
        assert!((after - whole.rail_width(made).unwrap()).abs() < 1e-6, "same as nothing picked");
    }

    /// A fan-shaped corner (her pump-jack arm, Dec 6): one rail all but a
    /// point (the inside corner), the other the outer L, its angle lines
    /// spreading out from the corner. 11 mm across at the outer corner.
    const FAN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="corner satin rails=1+2" d="M 19.8 20.2 L 20.2 19.8 M 20 28 L 28 28 L 28 20 M 20 19.7 L 20 28.4 M 19.866 19.732 L 24.179 28.358 M 19.788 19.788 L 28.283 28.283 M 19.732 19.866 L 28.358 24.179 M 19.7 20 L 28.4 20" fill="none" stroke="#000" stroke-width="0.5"/>
    </svg>"##;

    /// Shift+Y through the inside of a fan (Wilcom's split): two satins
    /// side by side, each half as wide — every stitch halved — neither
    /// over the other nor outside the corner, in its group, both sewn.
    #[test]
    fn shift_y_through_a_fan_satin_halves_every_stitch() {
        let mut d = Document::from_svg(FAN, "t", None).unwrap();
        let i = d.shapes.iter().position(|s| s.params.rails.is_some()).unwrap();
        let groups = d.shapes[i].groups.clone();
        let w = d.fan_width(i).expect("a fan");
        assert!((w - 113.1).abs() < 3.0, "{w}");
        let r = crate::design::satin_rails(&d.shapes[i]).into_iter().find_map(|r| r.ok()).unwrap();
        let ring: Vec<P> = r.a.iter().copied().chain(r.b.iter().rev().copied()).collect();
        // (Where a point of the drawing, in mm, is: the outer L's box is
        // 20..28 mm both ways.)
        let (lo, hi) = r.b.iter().fold((P::new(f64::MAX, f64::MAX), P::new(f64::MIN, f64::MIN)), |(lo, hi), z| {
            (P::new(lo.x.min(z.x), lo.y.min(z.y)), P::new(hi.x.max(z.x), hi.y.max(z.y)))
        });
        let at = |x: f64, y: f64| P::new(lo.x + (x - 20.0) / 8.0 * (hi.x - lo.x), lo.y + (y - 20.0) / 8.0 * (hi.y - lo.y));
        // Through the middle, corner to corner of the inside.
        let (p, q) = (at(21.0, 24.5), at(24.5, 21.0));
        assert!(d.line_lies_along(i, p, q), "through its inside: lengthwise");
        assert!(!d.line_lies_along(i, at(20.5, 20.5), at(27.0, 27.0)), "out from the corner, as its angle lines: not");
        let (x, y) = d.split_lengthwise(i, p, q).unwrap();
        assert_ne!(x, y);
        assert_eq!(d.shapes.iter().filter(|s| s.params.rails.is_some()).count(), 2);
        let mut outlines = Vec::new();
        for k in [x, y] {
            assert_eq!(d.shapes[k].groups, groups, "piece {k} in the group");
            let path = d.edit_path(k).unwrap();
            let (r0, r1) = (rail_line(&path[0]), rail_line(&path[1]));
            let wide = r0.iter().map(|&z| dist_to_line(&r1, z)).chain(r1.iter().map(|&z| dist_to_line(&r0, z))).fold(0.0, f64::max);
            assert!(wide > w * 0.4 && wide < w * 0.6, "piece {k} half as wide: {wide} of {w}");
            for z in r0.iter().chain(&r1) {
                let ok = crate::geom::point_inside(&[ring.clone()], FillRule::NonZero, *z) || dist_to_line(&ring, *z) < 1.5;
                assert!(ok, "piece {k} stays in the corner: {z:?}");
            }
            let pr = crate::design::satin_rails(&d.shapes[k]).into_iter().find_map(|r| r.ok()).unwrap();
            outlines.push(pr.a.iter().copied().chain(pr.b.iter().rev().copied()).collect::<Vec<P>>());
        }
        // Neither over the other: the middle of each one's angle lines is
        // outside the other.
        for (n, k) in [x, y].into_iter().enumerate() {
            let path = d.edit_path(k).unwrap();
            let other = &outlines[1 - n];
            let rungs: Vec<&SubPath> = path.iter().skip(2).filter(|sp| sp.anchors.len() >= 2).collect();
            assert!(rungs.len() >= 3, "piece {k} keeps its angle lines: {}", rungs.len());
            for sp in rungs {
                let (u, v) = (sp.anchors[0].p, sp.anchors[sp.anchors.len() - 1].p);
                let m = (u + v) * 0.5;
                assert!(!crate::geom::point_inside(&[other.clone()], FillRule::NonZero, m), "piece {k}'s angle line {u:?}-{v:?} lies in the other");
                assert!(u.dist(v) < w * 0.65, "piece {k}'s angle line halved: {}", u.dist(v));
            }
        }
        let plan = d.plan();
        for k in [x, y] {
            assert!(plan.per_shape[k] > 0, "piece {k} sewn: {:?}", plan.notes);
        }
    }

    /// Her pump-jack head (Dec 5): a satin too wide, Shift+Y down its
    /// length from past its end — two narrower satins side by side.
    #[test]
    fn shift_y_down_a_too_wide_satin_from_past_its_end_splits_it_lengthwise() {
        let mut d = Document::from_svg(H, "t", None).unwrap();
        let made = d.manual_piece(0, 0).unwrap();
        let r = crate::design::satin_rails(&d.shapes[made]).into_iter().find_map(|r| r.ok()).unwrap();
        let mid = |f: f64| {
            let a = r.a[((r.a.len() - 1) as f64 * f) as usize];
            let b = r.b.iter().copied().min_by(|x, y| x.dist(a).total_cmp(&y.dist(a))).unwrap();
            (a + b) * 0.5
        };
        let (m0, m1) = (mid(0.0), mid(0.95));
        let p = m0 + (m0 - m1) * 0.08;
        assert!(d.line_lies_along(made, p, m1), "down its middle from past its end lies along it");
        assert!(!d.line_lies_along(made, r.a[r.a.len() / 2], r.b[r.b.len() / 2]), "rail to rail does not");
        let (x, y) = d.split_lengthwise(made, p, m1).unwrap();
        let plan = d.plan();
        for k in [x, y] {
            assert_eq!(plan.satin_columns.iter().filter(|c| c.0 == k).count(), 1);
            assert!(plan.per_shape[k] > 0, "{:?}", plan.notes);
        }
    }

    /// Her pump-jack head (Dec 6): Shift+Y down only part of a satin — the
    /// head, not the rod below it — splits just that stretch; the rest is
    /// cut off at the line's end and stays one column.
    #[test]
    fn shift_y_down_part_of_a_satin_splits_only_that_part() {
        let mut d = Document::from_svg(H, "t", None).unwrap();
        // (Diagnostic, full-run-only failure: the H's columns as found.)
        for (k, r) in crate::design::satin_rails(&d.shapes[0]).iter().enumerate() {
            match r {
                Ok(r) => eprintln!("H column {k}: a {:?}..{:?} b {:?}..{:?}", r.a.first(), r.a.last(), r.b.first(), r.b.last()),
                Err(e) => eprintln!("H column {k}: filled ({})", e.1),
            }
        }
        let made = d.manual_piece(0, 0).unwrap();
        let r = crate::design::satin_rails(&d.shapes[made]).into_iter().find_map(|r| r.ok()).unwrap();
        eprintln!("made {made}: {:?} rails a {:?} b {:?}", d.shapes[made].geometry, r.a, r.b);
        let mid = |f: f64| {
            let a = r.a[((r.a.len() - 1) as f64 * f) as usize];
            let b = r.b.iter().copied().min_by(|x, y| x.dist(a).total_cmp(&y.dist(a))).unwrap();
            (a + b) * 0.5
        };
        let n = d.shapes.len();
        let (x, y) = d.split_lengthwise(made, mid(0.0), mid(0.5)).unwrap();
        assert_eq!(d.shapes.len(), n + 2, "the rest cut off, and the part split in two");
        let plan = d.plan();
        let sewn = d.shapes.iter().enumerate().filter(|(k, s)| s.params.rails.is_some() && plan.per_shape[*k] > 0).count();
        assert_eq!(sewn, 3, "{:?}", plan.notes);
        // The halves stop at the line's end: neither reaches the far end.
        let far = mid(1.0);
        for k in [x, y] {
            let pk = d.edit_path(k).unwrap();
            assert!(pk.iter().all(|sp| sp.anchors.iter().all(|a| a.p.dist(far) > 1.0)), "half {k} stops short");
        }
    }

    /// (Temporary diagnostic, full-run-only failure: the H's columns,
    /// printed and failed on purpose so the output shows.)
    #[test]
    fn h_columns_alone_diag() {
        let d = Document::from_svg(H, "t", None).unwrap();
        for (k, r) in crate::design::satin_rails(&d.shapes[0]).iter().enumerate() {
            match r {
                Ok(r) => eprintln!("H column {k}: a {:?}..{:?} b {:?}..{:?}", r.a.first(), r.a.last(), r.b.first(), r.b.last()),
                Err(e) => eprintln!("H column {k}: filled ({})", e.1),
            }
        }
        panic!("diagnostic");
    }

    #[test]
    fn one_piece_goes_manual_and_the_rest_stays_automatic() {
        let mut d = Document::from_svg(H, "t", None).unwrap();
        let before = d.plan();
        let columns = before.satin_columns.len();
        assert!(columns >= 3, "an H in pieces: {columns}");
        let made = d.manual_piece(0, 1).unwrap();
        // The H is still there, not sewing that piece; the piece is a
        // two-rail satin of its own, just after it.
        assert_eq!(d.shapes.len(), 2);
        let h = d.shapes.iter().position(|s| s.params.held.is_some()).expect("the H, holding one out");
        assert_eq!(d.shapes[h].params.held, Some(vec![1]));
        assert_eq!(d.shapes[made].params.rails, Some((1, 2)));
        assert_eq!(d.shapes[made].params.kind, Some(Kind::Satin));
        let after = d.plan();
        let of_h: Vec<usize> = after.satin_columns.iter().filter(|c| c.0 == h).map(|c| c.1).collect();
        assert_eq!(of_h.len(), columns - 1, "{of_h:?}");
        assert!(!of_h.contains(&1), "{of_h:?}");
        // Kept through saving and reading back.
        let again = Document::from_svg(&d.to_svg().unwrap(), "t", None).unwrap();
        assert!(again.shapes.iter().any(|s| s.params.held == Some(vec![1])));
        // The same piece twice: refused, and nothing changed.
        let svg = d.to_svg().unwrap();
        assert!(d.manual_piece(h, 1).is_err());
        assert_eq!(d.to_svg().unwrap(), svg);
    }

    #[test]
    fn a_satin_breaks_into_its_columns_and_sews_as_it_did() {
        let mut d = Document::from_svg(H, "t", None).unwrap();
        assert_eq!(d.shapes.len(), 1);
        let made = d.break_into_columns(&[0]).unwrap();
        assert!(made.len() >= 3, "{} objects", made.len());
        assert!(
            d.shapes.iter().all(|s| s.id != "H_satin"),
            "the shape it came from is gone"
        );
        let kinds: Vec<Option<Kind>> = d.shapes.iter().map(|s| s.params.kind).collect();
        assert!(kinds.iter().all(|k| *k == Some(Kind::Satin)), "{kinds:?}");
        assert!(
            d.shapes
                .iter()
                .filter(|s| s.params.kind == Some(Kind::Satin))
                .all(|s| s.params.rails == Some((1, 2))),
            "each piece of satin says which subpaths are its rails"
        );
        assert!(
            d.shapes.iter().all(|s| s.color == [0x12, 0x34, 0x56]),
            "in the shape's thread"
        );
        // The columns are sewn as the shape's were: the letter in one
        // piece of thread.
        let was = Document::from_svg(H, "t", None).unwrap().plan();
        let design = d.plan();
        assert_eq!(
            design.trim_count(),
            was.trim_count(),
            "cut between the columns"
        );
        assert_eq!(design.trim_count(), 0);
        // Saved and opened again, it's the same objects.
        let again = Document::from_svg(&d.to_svg().unwrap(), "t", None).unwrap();
        assert_eq!(again.shapes.len(), d.shapes.len());
        assert_eq!(
            again
                .shapes
                .iter()
                .map(|s| (s.params.kind, s.params.rails))
                .collect::<Vec<_>>(),
            d.shapes
                .iter()
                .map(|s| (s.params.kind, s.params.rails))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn overlapping_columns_break_out_and_sew_as_they_did() {
        let svg = H.replace("H_satin", "H_satin_overlap");
        let was = Document::from_svg(&svg, "t", None).unwrap();
        assert_eq!(was.shapes[0].params.overlap, Some(true));
        let before = was.plan();
        let mut d = was.clone();
        d.break_into_columns(&[0]).unwrap();
        assert!(
            d.shapes.iter().all(|s| s.params.overlap.is_none()),
            "a column has no letter to lay over"
        );
        let after = d.plan();
        assert_eq!(after.trim_count(), before.trim_count());
        let stitches = |x: &crate::design::Design| x.stitch_count() as f64;
        assert!(
            (stitches(&after) - stitches(&before)).abs() <= 0.1 * stitches(&before),
            "{} vs {}",
            stitches(&after),
            stitches(&before)
        );
    }

    #[test]
    fn broken_out_columns_are_sewn_in_the_order_theyre_in() {
        let mut d = Document::from_svg(H, "t", None).unwrap();
        d.break_into_columns(&[0]).unwrap();
        let n = d.shapes.len();
        let first_sewn = |d: &Document| {
            let design = d.plan();
            design.stitch_shapes[0][0][0].1
        };
        assert_eq!(first_sewn(&d), 0);
        // Moved to the front, the last column is sewn first; the thread
        // still travels on under the rest.
        let last = d.shapes.remove(n - 1);
        d.shapes.insert(0, last);
        assert_eq!(first_sewn(&d), 0);
        let design = d.plan();
        let order: Vec<usize> = design.stitch_shapes[0]
            .iter()
            .flatten()
            .map(|&(_, si)| si)
            .fold(Vec::new(), |mut v, si| {
                if v.last() != Some(&si) {
                    v.push(si);
                }
                v
            });
        assert_eq!(order, (0..n).collect::<Vec<_>>(), "in the order they're in");
    }

    #[test]
    fn a_shape_in_a_group_breaks_where_it_is_and_cuts_where_it_did() {
        // An H between two bars in a group that's moved and scaled, the H
        // to be cut after: its columns are sewn between the bars, where
        // the H was, at the size it was, and the cut is after the last.
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
          <g id="set" transform="translate(5 5) scale(1.5)">
            <path id="before_fill" fill="#aa0000" d="M0 0 H6 V6 H0 Z"/>
            <path id="H_satin_trim_trimbefore=1" fill="#123456" d="M10 10 L13 10 L13 19 L27 19 L27 10 L30 10 L30 30 L27 30 L27 21 L13 21 L13 30 L10 30 Z"/>
            <path id="after_fill" fill="#00aa00" d="M40 0 H46 V6 H40 Z"/>
          </g>
        </svg>"##;
        let mut d = Document::from_svg(svg, "t", None).unwrap();
        let was = crate::svg::shapes_bounds(&d.shapes[1..=1]);
        let cuts = d.plan().trim_count();
        let made = d.break_into_columns(&[1]).unwrap();
        let n = d.shapes.len();
        assert_eq!(made, (1..n - 1).collect::<Vec<_>>(), "between the bars");
        assert!(d.shapes[0].id.starts_with("before") && d.shapes[n - 1].id.starts_with("after"));
        // (Its rungs reach a little past its rails.)
        let now = crate::svg::shapes_bounds(&d.shapes[1..n - 1]);
        assert!(
            now.min.dist(was.min) < 8.0 && now.max.dist(was.max) < 8.0,
            "{was:?} {now:?}"
        );
        let trims: Vec<Option<bool>> = made.iter().map(|&i| d.shapes[i].params.trim).collect();
        assert_eq!(trims.last(), Some(&Some(true)), "{trims:?}");
        assert!(
            trims[..trims.len() - 1].iter().all(|t| t.is_none()),
            "{trims:?}"
        );
        assert_eq!(d.shapes[made[0]].params.trim_before, Some(true));
        assert!(
            made.iter()
                .skip(1)
                .all(|&i| d.shapes[i].params.trim_before.is_none())
        );
        // Still one satin up to the cut: as many cuts as before.
        assert_eq!(d.plan().trim_count(), cuts);
    }

    #[test]
    fn a_satin_of_two_threads_breaks_into_each_column_once() {
        let plain = Document::from_svg(H, "t", None)
            .unwrap()
            .clone()
            .break_into_columns(&[0])
            .unwrap()
            .len();
        let svg = H.replace("H_satin", "H_satin_colors=aa0000+0000aa");
        let mut d = Document::from_svg(&svg, "t", None).unwrap();
        assert!(d.shapes[0].params.colors.is_some());
        assert_eq!(d.break_into_columns(&[0]).unwrap().len(), plain);
    }

    #[test]
    fn a_shape_that_isnt_satin_is_left_alone() {
        let svg = H.replace("H_satin", "H_fill");
        let mut d = Document::from_svg(&svg, "t", None).unwrap();
        assert!(d.break_into_columns(&[0]).is_err());
        assert_eq!(d.shapes.len(), 1);
        assert_eq!(d.shapes[0].id, "H_fill");
    }
}

#[cfg(test)]
mod corpus {
    use super::*;

    /// Every `.svg` in the folder `ZIGZAG_BREAK` names, its satin shapes
    /// broken into columns: the trims before and after, and the result
    /// written beside it as `<name>-columns.svg`.
    #[test]
    #[ignore]
    fn designs_broken_into_columns() {
        let Ok(dir) = std::env::var("ZIGZAG_BREAK") else {
            return;
        };
        let mut paths: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.extension().is_some_and(|x| x == "svg")
                    && !p.to_string_lossy().ends_with("-columns.svg")
            })
            .collect();
        paths.sort();
        let (mut before, mut after, mut whole) = (0, 0, 0);
        for p in paths {
            let svg = std::fs::read_to_string(&p).unwrap();
            let Ok(mut d) = Document::from_svg(&svg, "t", None) else {
                continue;
            };
            let was = d.plan().trim_count();
            let satins: Vec<usize> = (0..d.shapes.len())
                .filter(|&i| {
                    d.shapes[i].params.kind == Some(Kind::Satin)
                        && matches!(d.shapes[i].geometry, Geometry::Fill { .. })
                })
                .collect();
            if satins.is_empty() || d.break_into_columns(&satins).is_err() {
                println!("{}: not broken", p.display());
                continue;
            }
            let now = d.plan().trim_count();
            before += was;
            after += now;
            whole += 1;
            println!(
                "{}: trims {was} -> {now}",
                p.file_name().unwrap().to_string_lossy()
            );
            let out = p.with_file_name(format!(
                "{}-columns.svg",
                p.file_stem().unwrap().to_string_lossy()
            ));
            std::fs::write(out, d.to_svg().unwrap()).unwrap();
        }
        println!("{whole} designs: trims {before} -> {after}");
    }
}
