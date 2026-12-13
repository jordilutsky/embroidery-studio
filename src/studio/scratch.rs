//! Start from scratch (N, on a shape shown hollow), as in Embrowser: the
//! shape solid, in its thread, with a pink outline. Click a point on the
//! outline and another across: an angle line. From the second angle line
//! on, the satin is made between them, its rails running along the outline
//! from one angle line's end to the next. Shift+N: a closing line across
//! (at a crossing), or a Y line along a stroke: a wall the rails may take
//! instead of the outline ("keeps the water in"), so a stroke split down
//! its length is two columns, each with its own angle lines from the
//! outline to the wall. Return starts the next stroke.

use crate::app::{Studio, Tool};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use zigzag::geom::P;
use zigzag::i18n::tr;
use zigzag::trn;
use zigzag::params::Kind;

const PINK: Color32 = Color32::from_rgb(236, 72, 153);
const RUNG: Color32 = Color32::from_rgb(40, 110, 255);
const DOT: Color32 = Color32::from_rgb(160, 90, 230);
const REACH: f32 = 10.0;

/// The outlines as a graph: their points (and the extra ones put on them),
/// each joined to the next along its ring, and the closing lines.
struct Graph {
    pts: Vec<P>,
    adj: Vec<Vec<(usize, f64)>>,
}

impl Graph {
    /// `rings` (closed) and `walls` (closing lines and split lines: open,
    /// their ends on the rings), with each of `extra` put on the nearest
    /// edge of either. Returns the graph and where each extra point is.
    fn build(rings: &[Vec<P>], walls: &[(P, P)], extra: &[P]) -> (Graph, Vec<usize>) {
        // Every point to place: the extra ones, then each wall's two ends
        // (on the rings only).
        let mut all: Vec<P> = extra.to_vec();
        for &(a, b) in walls {
            all.push(a);
            all.push(b);
        }
        // Where each goes: (true, ring, seg, t) on a ring, or (false, wall, 0, t).
        let mut on: Vec<(bool, usize, usize, f64)> = Vec::with_capacity(all.len());
        for (k, &q) in all.iter().enumerate() {
            let mut best = (true, usize::MAX, 0usize, 0.0f64, f64::INFINITY);
            for (r, ring) in rings.iter().enumerate() {
                let n = ring.len();
                if n < 2 {
                    continue;
                }
                for s in 0..n {
                    let (t, d) = project(ring[s], ring[(s + 1) % n], q);
                    if d < best.4 {
                        best = (true, r, s, t, d);
                    }
                }
            }
            if k < extra.len() {
                for (w, &(a, b)) in walls.iter().enumerate() {
                    let (t, d) = project(a, b, q);
                    if d < best.4 {
                        best = (false, w, 0, t, d);
                    }
                }
            }
            on.push((best.0, best.1, best.2, best.3));
        }
        let mut pts: Vec<P> = Vec::new();
        let mut adj: Vec<Vec<(usize, f64)>> = Vec::new();
        let mut ids = vec![usize::MAX; all.len()];
        let link = |adj: &mut Vec<Vec<(usize, f64)>>, pts: &[P], v: usize, w: usize| {
            let d = pts[v].dist(pts[w]);
            adj[v].push((w, d));
            adj[w].push((v, d));
        };
        for (r, ring) in rings.iter().enumerate() {
            let n = ring.len();
            if n < 2 {
                continue;
            }
            let first = pts.len();
            for s in 0..n {
                pts.push(ring[s]);
                adj.push(Vec::new());
                let mut here: Vec<(f64, usize)> = on
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| o.0 && o.1 == r && o.2 == s)
                    .map(|(k, o)| (o.3, k))
                    .collect();
                here.sort_by(|a, b| a.0.total_cmp(&b.0));
                for (_, k) in here {
                    ids[k] = pts.len();
                    pts.push(all[k]);
                    adj.push(Vec::new());
                }
            }
            let last = pts.len();
            for v in first..last {
                let w = if v + 1 < last { v + 1 } else { first };
                link(&mut adj, &pts, v, w);
            }
        }
        // Each wall: from its first end, through the points put on it, to
        // its other end.
        for w in 0..walls.len() {
            let (sa, sb) = (ids[extra.len() + 2 * w], ids[extra.len() + 2 * w + 1]);
            if sa == usize::MAX || sb == usize::MAX {
                continue;
            }
            let mut here: Vec<(f64, usize)> = on
                .iter()
                .enumerate()
                .filter(|(_, o)| !o.0 && o.1 == w)
                .map(|(k, o)| (o.3, k))
                .collect();
            here.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut prev = sa;
            for (_, k) in here {
                ids[k] = pts.len();
                pts.push(all[k]);
                adj.push(Vec::new());
                link(&mut adj, &pts, prev, ids[k]);
                prev = ids[k];
            }
            link(&mut adj, &pts, prev, sb);
        }
        ids.truncate(extra.len());
        (Graph { pts, adj }, ids)
    }

    /// How far every point is from `src` along the graph, and the way back.
    fn from(&self, src: usize) -> (Vec<f64>, Vec<usize>) {
        let n = self.pts.len();
        let mut dist = vec![f64::INFINITY; n];
        let mut prev = vec![usize::MAX; n];
        if src >= n {
            return (dist, prev);
        }
        dist[src] = 0.0;
        let mut heap = BinaryHeap::new();
        heap.push(Reverse((0f64.to_bits(), src)));
        while let Some(Reverse((bits, v))) = heap.pop() {
            let d = f64::from_bits(bits);
            if d > dist[v] {
                continue;
            }
            for &(w, len) in &self.adj[v] {
                let nd = d + len;
                if nd < dist[w] {
                    dist[w] = nd;
                    prev[w] = v;
                    heap.push(Reverse((nd.to_bits(), w)));
                }
            }
        }
        (dist, prev)
    }

    /// The points from `src` to `dst`, by `prev` (from [`Graph::from`]).
    fn path(&self, prev: &[usize], src: usize, dst: usize) -> Option<Vec<P>> {
        let mut out = vec![self.pts.get(dst).copied()?];
        let mut v = dst;
        while v != src {
            v = *prev.get(v)?;
            if v == usize::MAX {
                return None;
            }
            out.push(self.pts[v]);
        }
        out.reverse();
        Some(out)
    }
}

/// Where along `a`–`b` (0 to 1) `q` is nearest, and how far it is.
fn project(a: P, b: P, q: P) -> (f64, f64) {
    let ab = b - a;
    let len2 = ab.x * ab.x + ab.y * ab.y;
    let t = if len2 <= 1e-12 {
        0.0
    } else {
        (((q.x - a.x) * ab.x + (q.y - a.y) * ab.y) / len2).clamp(0.0, 1.0)
    };
    (t, (a + ab * t).dist(q))
}

/// The point of `rings` or `walls` nearest `q`, and how far.
fn nearest_on(rings: &[Vec<P>], walls: &[(P, P)], q: P) -> Option<(P, f64)> {
    let mut best = nearest(rings, q);
    for &(a, b) in walls {
        let (t, d) = project(a, b, q);
        if best.is_none_or(|x| d < x.1) {
            best = Some((a + (b - a) * t, d));
        }
    }
    best
}

/// The point of `rings` nearest `q`, and how far.
fn nearest(rings: &[Vec<P>], q: P) -> Option<(P, f64)> {
    let mut best: Option<(P, f64)> = None;
    for ring in rings {
        let n = ring.len();
        if n < 2 {
            continue;
        }
        for s in 0..n {
            let (a, b) = (ring[s], ring[(s + 1) % n]);
            let (t, d) = project(a, b, q);
            if best.is_none_or(|x| d < x.1) {
                best = Some((a + (b - a) * t, d));
            }
        }
    }
    best
}

/// A stroke's angle lines closed round a ring: the last is the first again.
fn scratch_closed(rungs: &[(P, P)]) -> bool {
    rungs.len() >= 4 && {
        let (f, l) = (rungs[0], rungs[rungs.len() - 1]);
        f.0.dist(l.0) < 0.5 && f.1.dist(l.1) < 0.5
    }
}

impl Studio {
    /// Remove the stitching under `tops` (Wilcom's Remove Overlap): what's
    /// sewn behind them loses the part they cover. One undo step; the
    /// selection kept.
    pub(crate) fn remove_stitching_under(&mut self, tops: &[usize]) {
        let keep: Vec<usize> = self.sel_indices().iter().filter_map(|&i| self.doc.shapes.get(i).map(|s| s.uid)).collect();
        let mut n = 0;
        match self.structural(|d| {
            n = d.remove_under(tops)?;
            Ok(())
        }) {
            Ok(()) => self.status = trn!("Stitching under it removed from {n} object.", "Stitching under it removed from {n} objects.", n = n),
            Err(e) => self.status = format!("{e:#}"),
        }
        let back: Vec<usize> = keep.iter().filter_map(|u| self.doc.shapes.iter().position(|s| s.uid == *u)).collect();
        self.set_selection(&back);
    }

    /// Close the loop (N's button, or O in N): the stroke runs from its
    /// last angle line back to its first, all the way round (an O).
    pub(crate) fn close_loop(&mut self) {
        let rungs = &self.view_tools.scratch_rungs;
        if rungs.len() < 3 || scratch_closed(rungs) {
            self.status = tr("Close the loop: draw three angle lines or more round the shape first.").into();
            return;
        }
        let f = rungs[0];
        self.view_tools.scratch_rungs.push(f);
        let srcs = self.scratch_shapes();
        self.scratch_rebuild(&srcs);
        if self.view_tools.scratch_made.is_some() && !self.status.starts_with("Couldn't") && !self.status.starts_with("Those") {
            self.status = tr("Closed all the way round. Click across to add an angle line anywhere; Return starts the next stroke.").into();
        } else {
            self.view_tools.scratch_rungs.pop();
        }
    }

    /// The shapes N builds on from scratch: the selected filled shapes
    /// shown hollow (not sewn).
    pub(crate) fn scratch_shapes(&self) -> Vec<usize> {
        self.sel_indices()
            .into_iter()
            .filter(|&i| {
                self.doc.shapes.get(i).is_some_and(|s| {
                    s.params.kind == Some(Kind::Skip)
                        && matches!(s.geometry, zigzag::svg::Geometry::Fill { .. })
                        && s.params.rail_line != Some(true)
                        && s.params.rails.is_none()
                })
            })
            .collect()
    }

    /// A satin built from scratch, selected, carried on (N): the shape it
    /// was built on picked again, and its angle lines taken up as the
    /// stroke being built, so a new one extends this satin — one section,
    /// not a second.
    pub(crate) fn carry_on_stroke(&mut self, m: usize) -> bool {
        let Some(s) = self.doc.shapes.get(m) else { return false };
        let Some((ra, rb)) = s.params.rails else { return false };
        // Its label: the `scratch…` part of its id.
        let Some(label) = s.id.split(|c: char| c == '_' || c == ' ').find(|w| w.starts_with("scratch")).map(str::to_string) else {
            return false;
        };
        let Ok(path) = self.doc.edit_path(m) else { return false };
        let (ra, rb) = (ra as usize - 1, rb as usize - 1);
        // (Each reaches a little past both rails: back onto them, each end
        // where its line crosses the rail nearest it.)
        let line_of = |sp: &zigzag::bezier::SubPath| -> Vec<P> {
            let mut v: Vec<P> = Vec::new();
            for (a, b) in sp.segments() {
                let pts = zigzag::bezier::sample(&sp.cubic(a, b), 16);
                let skip = usize::from(!v.is_empty());
                v.extend(pts.into_iter().skip(skip));
            }
            v
        };
        let rails: Vec<Vec<P>> = [ra, rb].iter().filter_map(|&r| path.get(r)).map(line_of).collect();
        let onto = |q: P| -> P {
            let mut best = (f64::INFINITY, q);
            for l in &rails {
                for w in l.windows(2) {
                    let (t, d) = project(w[0], w[1], q);
                    if d < best.0 {
                        best = (d, w[0] + (w[1] - w[0]) * t);
                    }
                }
            }
            best.1
        };
        let rungs: Vec<(P, P)> = path
            .iter()
            .enumerate()
            .filter(|(i, sp)| *i != ra && *i != rb && sp.anchors.len() == 2)
            .map(|(_, sp)| (onto(sp.anchors[0].p), onto(sp.anchors[1].p)))
            .collect();
        let mid = path.get(ra).and_then(|r| r.anchors.get(r.anchors.len() / 2)).map(|a| a.p);
        // The shape it was built on: Don't Stitch, under its rail.
        // (Several Don't Stitch shapes can lie side by side or on top of
        // each other — pieces cut apart, all off: the one whose outline
        // its rails run along, nearest on average.)
        let along: Vec<P> = rails.iter().flat_map(|l| l.iter().step_by(4).copied()).collect();
        let src = mid.and_then(|q| {
            (0..self.doc.shapes.len())
                .filter_map(|i| {
                    let x = &self.doc.shapes[i];
                    if x.params.kind != Some(Kind::Skip) || x.params.rails.is_some() {
                        return None;
                    }
                    let zigzag::svg::Geometry::Fill { rings, rule } = &x.geometry else { return None };
                    if !zigzag::geom::point_inside(rings, *rule, q) && !nearest(rings, q).is_some_and(|n| n.1 < 30.0) {
                        return None;
                    }
                    let off: f64 = along.iter().filter_map(|&p| nearest(rings, p).map(|n| n.1)).sum::<f64>() / along.len().max(1) as f64;
                    Some((i, off))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|c| c.0)
        });
        let Some(src) = src else {
            self.status = tr("Couldn't find the shape it was built on.").into();
            return false;
        };
        let made = self.doc.shapes[m].uid;
        self.select_index(Some(src));
        if self.tool != Tool::Rails {
            self.set_tool(Tool::Rails);
        }
        self.view_tools.scratch_made = Some(made);
        self.view_tools.scratch_label = Some(label);
        self.view_tools.scratch_rungs = rungs;
        self.view_tools.scratch_from = None;
        self.status = tr("Carrying on this stroke: click across for more angle lines; it stays one satin.").into();
        true
    }

    /// N: a click (or, while building a stroke, a double-click) on a satin
    /// built by hand that isn't the stroke being built: that one carried
    /// on. Whether it was.
    pub(crate) fn carry_on_click(&mut self, rect: egui::Rect, resp: &egui::Response) -> bool {
        let srcs = self.scratch_shapes();
        let pos = resp.interact_pointer_pos();
        // (As in Wilcom: a click inside a satin already made goes back into
        // it. A click on the outline — within a snap of it — is an angle
        // line's end; while a line's being drawn, double-click.)
        if !srcs.is_empty() && !resp.double_clicked() {
            let on_outline = pos.is_some_and(|p| {
                let q = self.view.to_design(rect, p);
                let px = self.view.scale as f64 / 10.0;
                nearest(&self.scratch_rings(&srcs), q).is_some_and(|n| n.1 * px <= 10.0)
            });
            if self.view_tools.scratch_from.is_some() || on_outline {
                return false;
            }
        }
        let Some((uid, _)) = self.piece_at(rect, pos) else { return false };
        if self.view_tools.scratch_made == Some(uid) {
            return false;
        }
        let Some(m) = self.doc.shapes.iter().position(|s| s.uid == uid) else { return false };
        // (The one selected: its rails are being edited.)
        if self.sel_indices().contains(&m) {
            return false;
        }
        let s = &self.doc.shapes[m];
        if s.params.rails.is_none() || !s.id.contains("scratch") {
            return false;
        }
        // (A double-click right on a wall is the wall's: picked as an end.)
        if let Some(q) = pos.map(|p| self.view.to_design(rect, p))
            && !srcs.is_empty()
            && self.scratch_closes(&srcs).iter().any(|&(a, b)| project(a, b, q).1 < 5.0)
        {
            return false;
        }
        self.view_tools.scratch_from = None;
        self.carry_on_stroke(m)
    }

    /// N's crossing suggestions on `srcs`: where one stroke crosses another,
    /// red lines along the front stroke's edges (where the back one should
    /// stop). No pop-ups. A click picks one (lit); Delete takes it away,
    /// Return keeps it (two green walls). Whether the click was taken.
    #[allow(dead_code)]
    fn crossing_hints(&mut self, resp: &egui::Response, painter: &egui::Painter, rect: Rect, srcs: &[usize]) -> bool {
        let found: Vec<zigzag::document::Junction> = self
            .junctions_now_of(Some(srcs))
            .into_iter()
            .filter(|j| srcs.contains(&j.shape) && j.set.is_none())
            .filter(|j| !self.view_tools.crossing_gone.iter().any(|c| c.dist(j.center) < 2.0))
            .collect();
        let view = self.view;
        let to_s = |q: P| view.to_screen(rect, q);
        let red = Color32::from_rgb(230, 40, 40);
        let pick = self.view_tools.crossing_pick;
        let hover = resp.hover_pos();
        let mut over: Option<P> = None;
        for j in &found {
            let picked = pick.is_some_and(|c| c.dist(j.center) < 2.0);
            for &(a, b) in &j.ways[j.suggested] {
                let (sa, sb) = (to_s(a), to_s(b));
                if picked {
                    painter.line_segment([sa, sb], Stroke::new(6.0, Color32::WHITE));
                }
                painter.add(egui::Shape::dashed_line(&[sa, sb], Stroke::new(if picked { 3.5 } else { 2.0 }, red), 6.0, 4.0));
                if let Some(h) = hover {
                    let ab = sb - sa;
                    let t = if ab.length_sq() > 0.0 { ((h - sa).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
                    if (sa + ab * t).distance(h) <= REACH {
                        over = Some(j.center);
                    }
                }
            }
        }
        let Some(c) = pick.filter(|c| found.iter().any(|j| j.center.dist(*c) < 2.0)) else {
            self.view_tools.crossing_pick = None;
            return self.crossing_click(resp, over);
        };
        let (mut del, mut keep) = resp.ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::Delete) || i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
            )
        });
        // Picked: its two choices right beside it — make it walls, or
        // take it away.
        egui::Area::new(egui::Id::new("tq-crossing-choice"))
            .order(egui::Order::Foreground)
            .fixed_pos(to_s(c) + egui::vec2(14.0, 10.0))
            .show(&resp.ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button(tr("Make walls")).on_hover_text(tr("The stroke underneath stops here (Return)")).clicked() {
                            keep = true;
                        }
                        if ui.button(tr("Delete")).on_hover_text(tr("Not a crossing: take the suggestion away (Delete)")).clicked() {
                            del = true;
                        }
                    });
                });
            });
        if del {
            self.view_tools.crossing_gone.push(c);
            self.view_tools.crossing_pick = None;
            self.status = tr("Suggestion taken away.").into();
            return true;
        }
        if keep && let Some(j) = found.iter().find(|j| j.center.dist(c) < 2.0).cloned() {
            self.view_tools.crossing_pick = None;
            let i = j.shape;
            match self.structural(|d| {
                for &(a, b) in &j.ways[j.suggested] {
                    d.add_split(i, a, b)?;
                }
                Ok(())
            }) {
                Ok(()) => self.status = tr("Kept: two walls there (green); the stroke underneath stops at them.").into(),
                Err(e) => self.status = format!("{e:#}"),
            }
            return true;
        }
        self.crossing_click(resp, over)
    }

    /// A click on a crossing suggestion (with no line being drawn): picked.
    #[allow(dead_code)]
    fn crossing_click(&mut self, resp: &egui::Response, over: Option<P>) -> bool {
        if !resp.clicked() || self.view_tools.scratch_from.is_some() || self.view_tools.close_from.is_some() {
            return false;
        }
        match over {
            Some(c) => {
                self.view_tools.crossing_pick = Some(c);
                self.status = tr("Crossing suggestion picked: Make walls, or Delete (buttons beside it).").into();
                true
            }
            None => {
                self.view_tools.crossing_pick = None;
                false
            }
        }
    }

    /// Other objects sewn under the shapes being built on: filled, stitched
    /// (not Don't Stitch, not built with rails), most of their outline
    /// inside them.
    pub(crate) fn sewn_under(&self, srcs: &[usize]) -> Vec<usize> {
        let areas: Vec<(Vec<Vec<P>>, zigzag::geom::FillRule)> = srcs
            .iter()
            .filter_map(|&i| match &self.doc.shapes[i].geometry {
                zigzag::svg::Geometry::Fill { rings, rule } => Some((rings.clone(), *rule)),
                _ => None,
            })
            .collect();
        let made: Vec<usize> = self.view_tools.scratch_made.into_iter().collect();
        (0..self.doc.shapes.len())
            .filter(|k| !srcs.contains(k))
            .filter(|&k| {
                let s = &self.doc.shapes[k];
                if s.params.hidden() || s.params.kind == Some(Kind::Skip) || s.params.rails.is_some() || made.contains(&s.uid) {
                    return false;
                }
                let zigzag::svg::Geometry::Fill { rings, .. } = &s.geometry else { return false };
                let pts: Vec<P> = rings.iter().flatten().step_by(3).copied().collect();
                if pts.len() < 3 {
                    return false;
                }
                let grow = |q: P| {
                    areas.iter().any(|(r, rule)| {
                        zigzag::geom::point_inside(r, *rule, q) || nearest(r, q).is_some_and(|n| n.1 < 8.0)
                    })
                };
                let inside = pts.iter().filter(|&&q| grow(q)).count();
                inside * 10 >= pts.len() * 8
            })
            .collect()
    }

    fn scratch_rings(&self, srcs: &[usize]) -> Vec<Vec<P>> {
        srcs.iter()
            .flat_map(|&i| match &self.doc.shapes[i].geometry {
                zigzag::svg::Geometry::Fill { rings, .. } => rings.clone(),
                _ => Vec::new(),
            })
            .collect()
    }

    fn scratch_closes(&self, srcs: &[usize]) -> Vec<(P, P)> {
        srcs.iter()
            .flat_map(|&i| {
                self.doc.shapes[i]
                    .params
                    .splits
                    .clone()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|l| (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0)))
            })
            .collect()
    }

    /// Put the selection back on the shapes being built on (by uid).
    fn scratch_reselect(&mut self, uids: &[usize]) {
        let idx: Vec<usize> =
            uids.iter().filter_map(|u| self.doc.shapes.iter().position(|s| s.uid == *u)).collect();
        if !idx.is_empty() {
            self.set_selection(&idx);
        }
    }

    /// Canvas input and drawing for N from scratch on `srcs`.
    pub(crate) fn scratch_canvas(
        &mut self,
        ui: &egui::Ui,
        resp: &egui::Response,
        painter: &egui::Painter,
        rect: Rect,
        srcs: &[usize],
        close_only: bool,
    ) {
        let rings = self.scratch_rings(srcs);
        let closes = self.scratch_closes(srcs);
        let view = self.view;
        let to_s = |q: P| view.to_screen(rect, q);
        let c = self.doc.shapes[srcs[0]].color;
        let fill = Color32::from_rgb(c[0], c[1], c[2]);

        // Solid, no stitches: across, line by line (even-odd, so holes stay open).
        let scr: Vec<Vec<Pos2>> = rings.iter().map(|r| r.iter().map(|&q| to_s(q)).collect()).collect();
        let (mut y0, mut y1) = (f32::INFINITY, f32::NEG_INFINITY);
        for r in &scr {
            for q in r {
                y0 = y0.min(q.y);
                y1 = y1.max(q.y);
            }
        }
        y0 = y0.max(rect.top());
        y1 = y1.min(rect.bottom());
        let step = 1.5f32;
        let mut y = y0.floor() + 0.5;
        let mut xs: Vec<f32> = Vec::new();
        while y <= y1 {
            xs.clear();
            for r in &scr {
                let n = r.len();
                for k in 0..n {
                    let (a, b) = (r[k], r[(k + 1) % n]);
                    if (a.y <= y) != (b.y <= y) {
                        xs.push(a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x));
                    }
                }
            }
            xs.sort_by(f32::total_cmp);
            for w in xs.chunks_exact(2) {
                let (l, r) = (w[0].max(rect.left()), w[1].min(rect.right()));
                if r > l {
                    painter.line_segment([Pos2::new(l, y), Pos2::new(r, y)], Stroke::new(step + 0.4, fill));
                }
            }
            y += step;
        }
        // The satins made on it so far: their stitches, over the solid.
        let made: Vec<usize> = (0..self.doc.shapes.len())
            .filter(|&k| {
                let s = &self.doc.shapes[k];
                s.params.rails.is_some() && s.id.contains("_scratch")
            })
            .collect();
        let d = &self.design;
        let light = Color32::from_gray(215);
        for (b, block) in d.blocks.iter().enumerate() {
            for (r, run) in block.runs.iter().enumerate() {
                let Some(marks) = d.stitch_shapes.get(b).and_then(|x| x.get(r)) else { continue };
                for (k, &(from, s)) in marks.iter().enumerate() {
                    if !made.contains(&s) {
                        continue;
                    }
                    let to = marks.get(k + 1).map_or(run.pts.len(), |m| m.0).min(run.pts.len());
                    let pts: Vec<Pos2> = run.pts[from.min(to)..to].iter().map(|&q| to_s(q)).collect();
                    if pts.len() >= 2 {
                        painter.add(egui::Shape::line(pts, Stroke::new(0.7, light)));
                    }
                }
            }
        }
        // The area the Magic Wand picked: pale pink.
        if let Some((_, area)) = &self.view_tools.wand {
            crate::canvas::paint_solid(painter, rect, &self.view, area, Color32::from_rgba_unmultiplied(255, 140, 190, 120));
            for r in area {
                let pts: Vec<Pos2> = r.iter().map(|&q| to_s(q)).collect();
                if pts.len() >= 2 {
                    painter.add(egui::Shape::closed_line(pts, Stroke::new(2.0, PINK)));
                }
            }
        }
        // Crossings: suggested quietly (red lines, no questions). Click one:
        // Delete takes it away, Return keeps it as a wall.
        // (Crossing suggestions: off — Jordi closes off crossings herself,
        // with Y.)
        // The pink outline, and the closing lines.
        for r in &scr {
            if r.len() >= 2 {
                painter.add(egui::Shape::closed_line(r.clone(), Stroke::new(1.6, PINK)));
            }
        }
        // Walls: bright green, each end a dot to drag.
        let wall = Color32::from_rgb(0, 200, 80);
        // (Along a curved wall, no dots: only its two ends, and its handles.)
        let inner: Vec<P> = srcs.iter().flat_map(|&k| self.doc.wall_curve_inner_points(k)).collect();
        let along = |q: P| inner.iter().any(|x| x.dist(q) < 0.5);
        for &(a, b) in &closes {
            painter.line_segment([to_s(a), to_s(b)], Stroke::new(2.5, wall));
            for e in [a, b] {
                if along(e) {
                    continue;
                }
                painter.circle_filled(to_s(e), 4.0, Color32::WHITE);
                painter.circle_stroke(to_s(e), 4.0, Stroke::new(1.5, wall));
            }
        }
        // The satin being built (or gone back into): lit, so it's plain
        // which one new angle lines go into.
        if let Some(m) = self.view_tools.scratch_made.and_then(|u| self.doc.shapes.iter().position(|s| s.uid == u))
            && let Ok(path) = self.doc.edit_path(m)
            && let Some((ra, rb)) = self.doc.shapes[m].params.rails
        {
            for r in [ra, rb] {
                if let Some(sp) = path.get(r as usize - 1) {
                    let pts: Vec<Pos2> = sp
                        .segments()
                        .iter()
                        .flat_map(|&(a, b)| zigzag::bezier::sample(&sp.cubic(a, b), 12))
                        .map(&to_s)
                        .collect();
                    painter.add(egui::Shape::line(pts.clone(), Stroke::new(5.0, Color32::from_rgba_unmultiplied(255, 60, 170, 110))));
                    painter.add(egui::Shape::line(pts, Stroke::new(1.5, PINK)));
                }
            }
        }
        // The angle lines of the stroke being built.
        for &(a, b) in &self.view_tools.scratch_rungs {
            if self.view_tools.rung_pick.is_some_and(|(p, q)| p.dist(a) < 0.5 && q.dist(b) < 0.5) {
                painter.line_segment([to_s(a), to_s(b)], Stroke::new(7.0, Color32::WHITE));
                painter.line_segment([to_s(a), to_s(b)], Stroke::new(4.5, RUNG));
            }
            painter.line_segment([to_s(a), to_s(b)], Stroke::new(2.0, RUNG));
            painter.circle_filled(to_s(a), 4.0, DOT);
            painter.circle_filled(to_s(b), 4.0, DOT);
        }

        let px = view.scale as f64 / 10.0;
        let tol = REACH as f64 / px;
        let hover = resp.hover_pos().map(|s| view.to_design(rect, s));
        let snap = hover.and_then(|q| nearest_on(&rings, &closes, q)).filter(|x| x.1 <= tol).map(|x| x.0);
        let shift = close_only || ui.input(|i| i.modifiers.shift);
        let from = if shift { self.view_tools.close_from } else { self.view_tools.scratch_from };
        if let Some(a) = from {
            if let Some(h) = hover {
                painter.line_segment(
                    [to_s(a), to_s(snap.unwrap_or(h))],
                    Stroke::new(1.5, if shift { PINK } else { RUNG }),
                );
            }
            painter.circle_filled(to_s(a), 4.5, if shift { PINK } else { DOT });
        }
        if let Some(q) = snap {
            painter.circle_stroke(to_s(q), 5.0, Stroke::new(1.5, Color32::WHITE));
        }
        if ui.input(|i| i.key_pressed(egui::Key::Enter)) && self.view_tools.wand.is_some() {
            // Return with an area picked: Satin, the default.
            self.view_tools.wand_enter = true;
        } else if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            self.view_tools.scratch_rungs.clear();
            self.view_tools.scratch_made = None;
            self.view_tools.scratch_label = None;
            self.view_tools.scratch_from = None;
            self.view_tools.close_from = None;
            self.status = tr("Next stroke: click across the outline for its first angle line.").into();
        }
        // (N's hint, N only: in Y it would hide what a click just did —
        // "Wall drawn", or why nothing was cut.)
        if self.tool == Tool::Rails && resp.hovered() && from.is_none() && self.view_tools.scratch_rungs.is_empty() {
            self.status = tr("Click a point on the pink outline, then one across it: an angle line. Shift+click two points to close off a crossing.").into();
        }
        // Right-click one of this stroke's angle lines: a cut there.
        let on_rung = hover.and_then(|h| {
            self.view_tools
                .scratch_rungs
                .iter()
                .copied()
                .find(|&(a, b)| project(a, b, h).1 <= tol)
        });
        self.view_tools.over_rung = on_rung.is_some();
        self.view_tools.rung_hover = on_rung;
        // A curved wall's handle (or Option on a wall's end): Illustrator's way.
        if self.curve_handles(ui, resp, painter, rect, srcs) {
            return;
        }
        // A wall's end dragged: it moves (and the wall it carries on into).
        if resp.drag_started()
            && self.view_tools.wall_drag.is_none()
            && let Some(pos) = resp.ctx.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos())
            && let Some(&e) = closes.iter().flat_map(|&(a, b)| [a, b]).filter(|&e| !along(e)).collect::<Vec<_>>().iter().find(|&&e| to_s(e).distance(pos) <= REACH)
        {
            self.view_tools.wall_drag = Some((e, e));
            self.view_tools.wall_bend = None;
        } else if resp.drag_started()
            // (Bending a wall is Y's, never N's: with N a wall stays straight.)
            && self.tool == Tool::Split
            && self.view_tools.wall_drag.is_none()
            && let Some(pos) = resp.ctx.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos())
            && let Some(&(a, b)) = closes.iter().find(|&&(a, b)| {
                let q = view.to_design(rect, pos);
                project(a, b, q).1 <= tol && to_s(a).distance(pos) > REACH && to_s(b).distance(pos) > REACH
            })
        {
            // Grabbed in the middle of a straight stretch: it bends. (A
            // step of a curved wall: the whole curve does.)
            let q = view.to_design(rect, pos);
            let l = srcs.iter().find_map(|&k| self.doc.wall_curve_of(k, a, b)).map_or((a, b), |c| (c[0], c[3]));
            self.view_tools.wall_drag = Some((q, q));
            self.view_tools.wall_bend = Some(l);
        }
        if let Some((from, _)) = self.view_tools.wall_drag {
            // While bending, show the arc it'll make.
            if let (Some((a, b)), Some(h)) = (self.view_tools.wall_bend, hover) {
                let c = srcs.iter().find_map(|&k| self.doc.wall_curve_of(k, a, b)).unwrap_or([a, a, b, b]);
                let n = zigzag::document::curve_through(&c, self.bend_through(&c, from, h));
                let pts: Vec<Pos2> = (0..=32).map(|j| to_s(zigzag::document::curve_at(&n, j as f64 / 32.0))).collect();
                painter.add(egui::Shape::line(pts, Stroke::new(2.5, Color32::from_rgb(0, 200, 80))));
            }
            if let Some(h) = hover {
                self.view_tools.wall_drag = Some((from, h));
                painter.circle_filled(to_s(h), 5.0, Color32::from_rgb(0, 200, 80));
            }
            if resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
                if let Some((from, to)) = self.view_tools.wall_drag.take()
                    // (A real drag, not a click that wobbled: 6 px on screen.)
                    && to_s(from).distance(to_s(to)) > 6.0
                {
                    let owners: Vec<usize> = srcs.to_vec();
                    let bend = self.view_tools.wall_bend.take();
                    // (A curved wall: its middle moves as far as the pointer did.)
                    let to = match bend {
                        Some((a, b)) => {
                            let c = srcs.iter().find_map(|&k| self.doc.wall_curve_of(k, a, b)).unwrap_or([a, a, b, b]);
                            self.bend_through(&c, from, to)
                        }
                        None => to,
                    };
                    let done = self.structural(|d| {
                        let mut any = false;
                        for &k in &owners {
                            any |= match bend {
                                Some((a, b)) => d.bend_split(k, a, b, to).is_ok(),
                                None => d.move_split_point(k, from, to).is_ok(),
                            };
                        }
                        if !any {
                            anyhow::bail!("no wall ends there");
                        }
                        Ok(())
                    });
                    self.status = match done {
                        Ok(()) => if bend.is_some() { tr("Wall curved.").into() } else { tr("Wall moved.").into() },
                        Err(e) => format!("{e:#}"),
                    };
                    let srcs = self.scratch_shapes();
                    if self.view_tools.scratch_rungs.len() >= 2 && !srcs.is_empty() {
                        self.scratch_rebuild(&srcs);
                    }
                }
                self.view_tools.wall_bend = None;
            }
            return;
        }
        // A purple dot dragged: that end of the angle line moves (along the
        // outline or a wall), and the satin is made again when let go.
        let dot_at = |pos: Pos2| {
            self.view_tools.scratch_rungs.iter().enumerate().find_map(|(k, &(a, b))| {
                if to_s(a).distance(pos) <= REACH {
                    Some((k, false))
                } else if to_s(b).distance(pos) <= REACH {
                    Some((k, true))
                } else {
                    None
                }
            })
        };
        if resp.drag_started()
            && let Some(pos) = resp.ctx.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos())
            && let Some(d) = dot_at(pos)
        {
            self.view_tools.scratch_dot_drag = Some(d);
        }
        if let Some((k, end)) = self.view_tools.scratch_dot_drag {
            if let (Some(q), Some(r)) = (snap.or(hover), self.view_tools.scratch_rungs.get_mut(k)) {
                if end {
                    r.1 = q;
                } else {
                    r.0 = q;
                }
            }
            if resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
                self.view_tools.scratch_dot_drag = None;
                self.scratch_rebuild(srcs);
                self.status = tr("Angle line moved.").into();
            }
            return;
        }
        if resp.secondary_clicked()
            && let Some((a, b)) = on_rung
            && let Some(m) = self.view_tools.scratch_made.and_then(|u| self.doc.shapes.iter().position(|s| s.uid == u))
        {
            self.view_tools.scratch_rungs.clear();
            self.view_tools.scratch_made = None;
            self.view_tools.scratch_label = None;
            self.view_tools.scratch_from = None;
            self.rung_to_cut(m, a, b);
            return;
        }
        // A wall under the pointer: lit; Delete takes it away. Any green
        // line on the canvas, whichever object it's on (every one is drawn).
        self.view_tools.split_hover = resp.hover_pos().and_then(|h| {
            let order: Vec<usize> = srcs.iter().copied().chain((0..self.doc.shapes.len()).filter(|k| !srcs.contains(k))).collect();
            order.into_iter().find_map(|k| {
                let s = &self.doc.shapes[k];
                if s.params.hidden() {
                    return None;
                }
                // (Not on a wall's end: a click there starts the next line
                // from it, corner to corner. Points along a curved wall
                // aren't ends.)
                let inner = self.doc.wall_curve_inner_points(k);
                let end = |q: P| to_s(q).distance(h) <= REACH && !inner.iter().any(|x| x.dist(q) < 0.5);
                s.params.splits.iter().flatten().find_map(|l| {
                    let (a, b) = (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0));
                    if end(a) || end(b) {
                        return None;
                    }
                    let (sa, sb) = (to_s(a), to_s(b));
                    let ab = sb - sa;
                    let t = if ab.length_sq() > 0.0 { ((h - sa).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
                    ((sa + ab * t).distance(h) <= REACH).then_some((s.uid, (a, b)))
                })
            })
        });
        if resp.double_clicked() && !shift {
            if let Some(q) = snap {
                self.scratch_wall_pick(srcs, q);
            }
            return;
        }
        // Shift+Y: a line across a satin made here cuts it in two (two
        // objects, each ending on the line). Plain Y draws a wall (as
        // Shift+N does).
        if self.tool == Tool::Split && !self.view_tools.split_trim && self.view_tools.split_from.is_some() {
            let cut = Color32::from_rgb(255, 60, 170);
            if let (Some(a), Some(h)) = (self.view_tools.split_from, hover) {
                painter.line_segment([to_s(a), to_s(snap.unwrap_or(h))], Stroke::new(2.5, cut));
                painter.circle_filled(to_s(a), 4.5, cut);
            }
            if !resp.clicked() {
                return;
            }
            let Some(q) = snap.or(hover) else { return };
            match self.view_tools.split_from.take() {
                Some(a) if a.dist(q) > 1.0 => self.y_cut_made(a, q),
                _ => {
                    self.view_tools.split_from = Some(q);
                    self.status = tr("Shift+Y: now click on the other side. It's cut in two along your line (Escape lets go of the point).").into();
                }
            }
            return;
        }
        if !resp.clicked() {
            return;
        }
        // A click on a green line that isn't one of these shapes' own walls
        // (left on another object), with no line being drawn: it's picked
        // (lit), and Delete takes it away.
        if self.view_tools.scratch_from.is_none() && self.view_tools.close_from.is_none() {
            let src_uids: Vec<usize> = srcs.iter().map(|&k| self.doc.shapes[k].uid).collect();
            if let Some(h) = self.view_tools.split_hover.filter(|h| close_only || !src_uids.contains(&h.0)) {
                self.view_tools.split_pick = Some(h);
                self.view_tools.wand = None;
                self.status = tr("Wall picked: Delete takes it away. Escape lets go.").into();
                return;
            }
        }
        // A click on an angle line, with no line being drawn: it's picked
        // (lit), and Delete takes it away — no point dropped there
        // (before the area under it is picked).
        if !shift && self.view_tools.scratch_from.is_none() {
            // Back round to the first angle line (three or more drawn, not
            // closed yet): the loop closes there, as O does.
            let rungs = &self.view_tools.scratch_rungs;
            // (Either end of the stroke: the lines are kept in order along
            // it, so the one she started with can be the last.)
            if let Some(r) = on_rung
                && rungs.len() >= 3
                && (rungs.first() == Some(&r) || rungs.last() == Some(&r))
                && !scratch_closed(rungs)
            {
                self.close_loop();
                return;
            }
            if let Some(r) = on_rung {
                self.view_tools.rung_pick = Some(r);
                self.status = tr("Angle line picked: Delete takes it away. Escape lets go.").into();
                return;
            }
        }
        // (Y and Shift+Y: a line starts, or goes on, anywhere — inside a
        // shape too, to draw a shape to cut out.)
        let Some(q) = snap.or(if close_only { hover } else { None }) else {
            // Inside, away from the outline: the Magic Wand — the area
            // floods up to the outline and the walls, lit pale pink.
            if let Some(h) = hover {
                let walls: Vec<Vec<P>> = closes.iter().map(|&(a, b)| vec![a, b]).collect();
                let found = srcs.iter().find_map(|&k| self.doc.area_at(k, &walls, h).map(|a| (self.doc.shapes[k].uid, a)));
                match found {
                    Some(w) => {
                        self.view_tools.wand = Some(w);
                        self.status = tr("Area picked (pale pink): Return makes it its own object; pick its stitch on the right.").into();
                    }
                    None => self.status = tr("Click on the pink outline, or inside an area to fill it.").into(),
                }
            }
            return;
        };
        self.view_tools.rung_pick = None;
        // Y: a click on a wall, with no line being drawn: it's picked (lit),
        // and Delete takes it away. Every line clickable.
        if close_only && self.view_tools.close_from.is_none() {
            if let Some(h) = self.view_tools.split_hover {
                self.view_tools.split_pick = Some(h);
                self.status = tr("Wall picked: Delete takes it away. Escape lets go.").into();
                return;
            }
        }
        self.view_tools.split_pick = None;
        let alt = ui.input(|i| i.modifiers.alt);
        self.scratch_click_alt(srcs, q, shift, alt);
    }

    /// Y on a satin built by hand: cut along `a`–`b` into two objects, each
    /// ending on the line (the second selected). The stroke being built is
    /// let go of, so a next angle line doesn't make the whole stroke again.
    pub(crate) fn y_cut_made(&mut self, a: P, b: P) {
        let cands: Vec<usize> = (0..self.doc.shapes.len())
            .rev()
            .filter(|&k| {
                let s = &self.doc.shapes[k];
                s.params.rails.is_some() && s.params.kind == Some(Kind::Satin) && !s.params.hidden()
            })
            .collect();
        let mut made = None;
        let done = self.structural(|d| {
            for &k in &cands {
                if let Ok(x) = d.cut_satin(k, a, b) {
                    made = Some(x);
                    return Ok(());
                }
            }
            anyhow::bail!("{}", tr("the line doesn't cross a satin made here"))
        });
        match (done, made) {
            (Ok(()), Some((_, second))) => {
                self.view_tools.scratch_rungs.clear();
                self.view_tools.scratch_made = None;
                self.view_tools.scratch_label = None;
                self.view_tools.scratch_from = None;
                self.select_index(Some(second));
                self.status = tr("Split: two satins now, each ending on your line.").into();
            }
            (Err(_), _) => {
                // No satin made here under the line: the shape itself cut in
                // two (whatever its stitch) — just cut.
                let srcs = self.scratch_shapes();
                let mut made = Vec::new();
                let done = self.structural(|d| {
                    for &k in srcs.iter().rev() {
                        if let Ok(m) = d.cut_shape_along(k, a, b) {
                            made = m;
                            return Ok(());
                        }
                    }
                    anyhow::bail!("{}", tr("the line has to cross the shape from one side to the other"))
                });
                match done {
                    Ok(()) => {
                        self.view_tools.cut_flash = Some(((a, b), std::time::Instant::now()));
                        self.set_selection(&made);
                        self.status = trn!("Cut into {n} object along your line.", "Cut into {n} objects along your line.", n = made.len());
                    }
                    Err(e) => self.status = format!("{}: {e:#}", tr("Couldn't cut it")),
                }
            }
            _ => {}
        }
    }

    /// N from scratch: angle line `rung` of the stroke being built taken
    /// away (Delete on it), and the satin made again from the rest (with
    /// fewer than two left, taken away too).
    pub(crate) fn scratch_remove_rung(&mut self, rung: (P, P)) {
        let before = self.view_tools.scratch_rungs.len();
        self.view_tools
            .scratch_rungs
            .retain(|&(a, b)| !(a.dist(rung.0) < 0.5 && b.dist(rung.1) < 0.5));
        if self.view_tools.scratch_rungs.len() == before {
            return;
        }
        self.view_tools.rung_hover = None;
        if self.view_tools.scratch_rungs.len() >= 2 {
            let srcs = self.scratch_shapes();
            self.scratch_rebuild(&srcs);
            self.status = tr("Angle line taken away.").into();
        } else if let Some(m) = self.view_tools.scratch_made.and_then(|u| self.doc.shapes.iter().position(|s| s.uid == u)) {
            if self.structural(|d| d.delete(m)).is_ok() {
                self.view_tools.scratch_made = None;
                self.status = tr("Angle line taken away: one left, so no satin yet. Click across for another.").into();
            }
        }
    }

    /// A click at `q` (on the outline or a wall) while building from
    /// scratch on `srcs`: one end of an angle line, or (`shift`, and Y) of
    /// a wall.
    pub(crate) fn scratch_click(&mut self, srcs: &[usize], q: P, shift: bool) {
        self.scratch_click_alt(srcs, q, shift, false);
    }

    /// [`Self::scratch_click`]; `alt`: Option held, a wall goes on from
    /// this point instead of letting go.
    pub(crate) fn scratch_click_alt(&mut self, srcs: &[usize], q: P, shift: bool, alt: bool) {
        let uids: Vec<usize> = srcs.iter().map(|&i| self.doc.shapes[i].uid).collect();
        if shift {
            let Some(a) = self.view_tools.close_from.take() else {
                self.view_tools.close_from = Some(q);
                self.view_tools.line_start = Some(q);
                return;
            };
            // Back on the point the line started from (kept going round):
            // the shape is closed — done, it lets go (Shift+Y: cut out).
            let reach = (8.0 / (self.view.scale as f64 / 10.0)).max(1.0);
            let closing = self.view_tools.line_start.is_some_and(|s| s.dist(a) > 1.0 && s.dist(q) <= reach);
            let q = if closing { self.view_tools.line_start.unwrap_or(q) } else { q };
            // Two clicks, one line, let go — unless Option is held.
            let alt = alt && !closing;
            // The same point again: the line is done (as the pen tool).
            if a.dist(q) < 1.0 {
                self.status = tr("Wall done. Click to start another.").into();
                return;
            }
            // On the shape nearest its first end.
            let owner = srcs
                .iter()
                .copied()
                .min_by(|&x, &y| {
                    let dx = nearest(&self.scratch_rings(&[x]), a).map_or(f64::INFINITY, |n| n.1);
                    let dy = nearest(&self.scratch_rings(&[y]), a).map_or(f64::INFINITY, |n| n.1);
                    dx.total_cmp(&dy)
                })
                .unwrap_or(srcs[0]);
            // Y, Shift+Y across a satin built here: that satin is split.
            if self.tool == Tool::Split && !alt && self.view_tools.split_trim && self.split_built_satin(a, q, true) {
                return;
            }
            // Shift+Y: drawn as Y draws a wall; when it lets go, a cut.
            if self.tool == Tool::Split && self.view_tools.split_trim && !alt {
                let mut made = Vec::new();
                let mut waiting = false;
                let done = self.structural(|d| {
                    let before = d.clone();
                    d.add_closing_line(owner, a, q)?;
                    let l = *d.shapes[owner].params.splits.as_ref().and_then(|v| v.last()).ok_or_else(|| anyhow::anyhow!("no line"))?;
                    let line = (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0));
                    match d.cut_at_wall(owner, line) {
                        Ok(m) => made = m,
                        Err(e) => {
                            // Right across one side of a ring (or one
                            // junction of several): nothing parts yet, so
                            // the line stays, pink, and waits for the
                            // others — as it does on a shape with no satin
                            // built on it.
                            *d = before.clone();
                            if !d.spans_across(owner, a, q) {
                                return Err(e);
                            }
                            match d.add_closing_line(owner, a, q).and_then(|()| d.wall_to_cut_or_wait(owner, line)) {
                                Ok(Some(m)) => made = m,
                                Ok(None) => waiting = true,
                                Err(_) => {
                                    *d = before;
                                    return Err(e);
                                }
                            }
                        }
                    }
                    Ok(())
                });
                self.view_tools.close_from = None;
                match done {
                    Ok(()) if waiting => {
                        self.status = tr("Pink: this line waits. Draw the line across the other side (or the other junctions); when they part the shape, it separates.").into();
                        self.scratch_reselect(&uids);
                    }
                    Ok(()) => {
                        self.view_tools.cut_flash = Some(((a, q), std::time::Instant::now()));
                        self.set_selection(&made);
                        self.status = trn!("Cut into {n} object along your line.", "Cut into {n} objects along your line.", n = made.len());
                    }
                    Err(e) => {
                        self.status = format!("{}: {e:#}", tr("Nothing cut"));
                        self.scratch_reselect(&uids);
                    }
                }
                return;
            }
            match self.structural(|d| d.add_closing_line(owner, a, q)) {
                Ok(()) => {
                    // Two clicks, one wall: let go, ready for the next —
                    // unless Option is held: then it goes on from here.
                    // (With Y, grab a wall's middle and drag to curve it.)
                    self.view_tools.close_from = alt.then_some(q);
                    if alt {
                        self.view_tools.last_wall = Some((self.doc.shapes[owner].uid, (a, q)));
                    }
                    self.status = tr("Wall drawn. Click for the next one; click a wall then Delete to take it away; drag its middle to curve it.").into();
                }
                Err(e) => self.status = format!("{e:#}"),
            }
            self.scratch_reselect(&uids);
            let srcs = self.scratch_shapes();
            if self.view_tools.scratch_rungs.len() >= 2 && !srcs.is_empty() {
                self.scratch_rebuild(&srcs);
            }
            return;
        }
        let Some(a) = self.view_tools.scratch_from.take() else {
            self.view_tools.scratch_from = Some(q);
            return;
        };
        if a.dist(q) < 1.0 {
            self.view_tools.scratch_from = Some(a);
            return;
        }
        // Round a ring and back to the first angle line (within 3 mm of
        // it): the ring is closed — the rails run on from the last line to
        // the first, all the way round.
        let rungs = &self.view_tools.scratch_rungs;
        if rungs.len() >= 3 && !scratch_closed(rungs) {
            let f = rungs[0];
            let reach = 30.0;
            if (a.dist(f.0) < reach && q.dist(f.1) < reach) || (a.dist(f.1) < reach && q.dist(f.0) < reach) {
                self.view_tools.scratch_rungs.push(f);
                self.scratch_rebuild(srcs);
                if self.view_tools.scratch_made.is_some() {
                    self.status = tr("Closed all the way round. Click across to add an angle line anywhere; Return starts the next stroke.").into();
                }
                return;
            }
        }
        self.view_tools.scratch_rungs.push((a, q));
        if self.view_tools.scratch_rungs.len() >= 2 {
            self.scratch_order(srcs);
            self.scratch_rebuild(srcs);
        } else {
            self.status = tr("One angle line. Click across the outline again, further along the stroke.").into();
        }
    }

    /// Make (again) the satin of the stroke being built: its rails along
    /// the outline from one angle line's ends to the next one's.
    /// The rails of a stroke with angle lines `rungs` (in order along
    /// it): along the outline (or a wall) from each line's ends to the
    /// next one's. Returns the two rails, the lines turned to match them,
    /// and how long the rails are.
    fn scratch_rails(&self, srcs: &[usize], rungs: &[(P, P)]) -> Option<(Vec<P>, Vec<P>, Vec<(P, P)>, f64)> {
        // One stroke, one shape: the one whose outline the first angle
        // line was clicked on, however many are selected (a whole group
        // selected: its other shapes, an old traced copy under it, never
        // pull a rail onto their outline).
        let one = rungs.first().and_then(|&(a, b)| {
            srcs.iter().copied().min_by(|&x, &y| {
                let d = |k: usize| {
                    let r = self.scratch_rings(&[k]);
                    nearest(&r, a).map_or(f64::INFINITY, |n| n.1) + nearest(&r, b).map_or(f64::INFINITY, |n| n.1)
                };
                d(x).total_cmp(&d(y))
            })
        });
        let only;
        let srcs = match one {
            Some(k) => {
                only = [k];
                &only[..]
            }
            None => srcs,
        };
        let rings = self.scratch_rings(srcs);
        let closes = self.scratch_closes(srcs);
        let mut extra: Vec<P> = Vec::new();
        for &(a, b) in rungs {
            extra.push(a);
            extra.push(b);
        }
        let (g, ids) = Graph::build(&rings, &closes, &extra);
        let mut ends: Vec<(usize, usize)> = (0..rungs.len()).map(|k| (ids[2 * k], ids[2 * k + 1])).collect();
        let mut rail_a = vec![*g.pts.get(ends.first()?.0)?];
        let mut rail_b = vec![*g.pts.get(ends.first()?.1)?];
        let mut oriented = vec![(rail_a[0], rail_b[0])];
        let mut total = 0.0;
        for k in 1..ends.len() {
            let (p, q) = ends[k - 1];
            let (dp, pp) = g.from(p);
            let (dq, pq) = g.from(q);
            let (x, y) = ends[k];
            let at = |v: &[f64], n: usize| v.get(n).copied().unwrap_or(f64::INFINITY);
            let keep = at(&dp, x) + at(&dq, y);
            let swap = at(&dp, y) + at(&dq, x);
            if !keep.is_finite() && !swap.is_finite() {
                return None;
            }
            let (x, y) = if swap < keep { (y, x) } else { (x, y) };
            total += keep.min(swap);
            ends[k] = (x, y);
            let pa = g.path(&pp, p, x)?;
            let pb = g.path(&pq, q, y)?;
            rail_a.extend(pa.into_iter().skip(1));
            rail_b.extend(pb.into_iter().skip(1));
            oriented.push((g.pts[x], g.pts[y]));
        }
        Some((rail_a, rail_b, oriented, total))
    }

    /// The newest angle line put where it belongs along the stroke (the
    /// order that makes the rails shortest), not just after the last.
    fn scratch_order(&mut self, srcs: &[usize]) {
        let rungs = self.view_tools.scratch_rungs.clone();
        if rungs.len() < 3 {
            return;
        }
        let (last, rest) = rungs.split_last().unwrap();
        let mut best: Option<(f64, Vec<(P, P)>)> = None;
        // (A closed ring: the new line goes between two of its lines, never
        // outside the first or last, which are the same line. Otherwise
        // from the end back: a tie goes after the last, the way the stroke
        // is being drawn — not before the first, which left a ring's gap
        // forever one line short of closing.)
        let closed = scratch_closed(rest);
        let spots: Vec<usize> = if closed { (1..rest.len()).rev().collect() } else { (0..=rest.len()).rev().collect() };
        // (Round a ring the new line is next to both ends — after the last
        // and before the first cost about the same. It goes after the last,
        // the way she's drawing, unless another spot adds clearly less:
        // a line added in the middle of the stroke, or before its start.)
        let base = self.scratch_rails(srcs, rest).map(|r| r.3);
        let mut end: Option<(f64, Vec<(P, P)>)> = None;
        for at in spots {
            let mut seq = rest.to_vec();
            seq.insert(at, *last);
            let Some((_, _, _, len)) = self.scratch_rails(srcs, &seq) else { continue };
            if !closed && at == rest.len() {
                end = Some((len, seq));
            } else if best.as_ref().is_none_or(|b| len < b.0 - 1e-6) {
                best = Some((len, seq));
            }
        }
        best = match (best, end) {
            (Some(o), Some(e)) => {
                let add = |l: f64| base.map_or(l, |b| l - b);
                if add(o.0) < add(e.0) - (0.3 * add(e.0).abs()).max(1e-6) { Some(o) } else { Some(e) }
            }
            (o, e) => o.or(e),
        };
        if let Some((_, seq)) = best {
            self.view_tools.scratch_rungs = seq;
        }
    }

    /// Double-click a wall: the whole wall is an angle line of the stroke
    /// (where it starts or ends). Two walls: the satin runs between them,
    /// along the outline, in one piece.
    pub(crate) fn scratch_wall_pick(&mut self, srcs: &[usize], q: P) {
        let closes = self.scratch_closes(srcs);
        let hit = closes
            .iter()
            .copied()
            .map(|(a, b)| (project(a, b, q).1, (a, b)))
            .min_by(|x, y| x.0.total_cmp(&y.0));
        self.view_tools.scratch_from = None;
        let Some((d, wall)) = hit.filter(|h| h.0 < 5.0) else {
            self.status = tr("Double-click right on an orange line (a wall).").into();
            return;
        };
        let _ = d;
        self.view_tools.scratch_rungs.push(wall);
        if self.view_tools.scratch_rungs.len() >= 2 {
            self.scratch_order(srcs);
            self.scratch_rebuild(srcs);
        } else {
            self.status = tr("Start of the stroke picked. Double-click the wall where it ends: the satin runs between them.").into();
        }
    }

    /// Make (again) the satin of the stroke being built: its rails along
    /// the outline from one angle line's ends to the next one's.
    fn scratch_rebuild(&mut self, srcs: &[usize]) {
        let rungs = self.view_tools.scratch_rungs.clone();
        if rungs.len() < 2 {
            return;
        }
        let Some((rail_a, rail_b, oriented, _)) = self.scratch_rails(srcs, &rungs) else {
            self.status = tr("Those angle lines aren't on one outline. Close off the gap with a wall (Y or Shift+N) first.").into();
            return;
        };
        let uids: Vec<usize> = srcs.iter().map(|&i| self.doc.shapes[i].uid).collect();
        let src = uids[0];
        let replace = self.view_tools.scratch_made;
        let label = self
            .view_tools
            .scratch_label
            .get_or_insert_with(|| {
                let n = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis() % 100_000_000);
                format!("scratch{n}")
            })
            .clone();
        let mut made = None;
        let done = self.structural(|d| {
            made = Some(d.satin_from_rungs(src, &rail_a, &rail_b, &oriented, replace, &label)?);
            Ok(())
        });
        match done {
            Ok(()) => {
                self.view_tools.scratch_made = made;
                self.status = tr("Satin made between your lines. Click across to add an angle line anywhere along it; Return starts the next stroke.").into();
            }
            Err(e) => self.status = format!("{}: {e:#}", tr("Couldn't make the satin")),
        }
        self.scratch_reselect(&uids);
    }

    /// N put down (no questions): each shape it started from scratch by
    /// itself that has nothing built on it sews as it did before.
    pub(crate) fn n_put_down(&mut self) {
        self.view_tools.n_seen.clear();
        let uids = std::mem::take(&mut self.view_tools.n_scratched);
        let built_on = |d: &zigzag::document::Document, b: usize| -> bool {
            let zigzag::svg::Geometry::Fill { rings, rule } = &d.shapes[b].geometry else { return true };
            d.shapes.iter().enumerate().any(|(k, x)| {
                if k == b || x.params.rails.is_none() || !x.id.contains("scratch") {
                    return false;
                }
                let zigzag::svg::Geometry::Fill { rings: r, .. } = &x.geometry else {
                    if let zigzag::svg::Geometry::Stroke { lines, .. } = &x.geometry {
                        return lines.iter().flat_map(|(l, _)| l.iter()).any(|&q| zigzag::geom::point_inside(rings, *rule, q));
                    }
                    return false;
                };
                r.iter().flatten().any(|&q| zigzag::geom::point_inside(rings, *rule, q))
            })
        };
        let back: Vec<usize> = uids
            .iter()
            .filter_map(|u| self.doc.shapes.iter().position(|s| s.uid == *u))
            .filter(|&b| {
                let s = &self.doc.shapes[b];
                s.params.kind == Some(Kind::Skip) && s.params.was.is_some() && !built_on(&self.doc, b)
            })
            .map(|b| self.doc.shapes[b].uid)
            .collect();
        if back.is_empty() {
            return;
        }
        let _ = self.structural(|d| {
            for u in &back {
                if let Some(b) = d.shapes.iter().position(|s| s.uid == *u) {
                    let was = d.shapes[b].params.was.take();
                    d.shapes[b].params.kind = was;
                }
            }
            Ok(())
        });
    }

    /// The tool's own small panel, over the canvas's lower left (drag it
    /// out of the way): what N can do with the selection (start from
    /// scratch, or edit), and with the dots showing (D), Switch.
    pub(crate) fn tool_popup(&mut self, ctx: &egui::Context, rect: Rect) {
        let n_or_y = matches!(self.tool, Tool::Rails | Tool::Split);
        let dots = self.view_tools.show_dots;
        if !n_or_y && !dots {
            return;
        }
        let sel = self.sel_indices();
        let fills: Vec<usize> = sel
            .iter()
            .copied()
            .filter(|&i| {
                self.doc.shapes.get(i).is_some_and(|s| {
                    matches!(s.geometry, zigzag::svg::Geometry::Fill { .. })
                        && s.params.rails.is_none()
                        && s.params.rail_line != Some(true)
                })
            })
            .collect();
        let scratch = self.scratch_shapes();
        enum Do {
            Edit,
            Scratch,
            Auto,
            Next,
            Switch(usize),
            HideDots,
            Done,
            Make(Kind),
            CarryOn(usize),
            Hollow(Vec<usize>),
            CloseLoop,
            RemoveUnder(usize),
        }
        let mut act: Option<Do> = None;
        // (Once a plan, not every frame: on a big file it's slow.)
        let under_now: Vec<usize> = match &self.view_tools.sewn_under_memo {
            Some((at, k, found)) if *at == self.replans && *k == scratch => found.clone(),
            _ => {
                let found = self.sewn_under(&scratch);
                self.view_tools.sewn_under_memo = Some((self.replans, scratch.clone(), found.clone()));
                found
            }
        };
        // No questions (Dec 13, the old extras behind their switch): N
        // decides for itself what a question used to ask — a satin built
        // here, selected: carried on; an automatic satin: its rails to
        // edit; any other filled shape: started from scratch (given back
        // its own stitch if N is put down with nothing built on it). What
        // the panel used to say is a short hint in the status bar, and the
        // panel itself only holds buttons, while a satin is being built.
        let quiet = !self.prefs.legacy_cut_tools;
        // (The Magic Wand's pink area: Return makes it its own object.)
        if quiet && n_or_y && self.view_tools.wand.is_some() {
            if std::mem::take(&mut self.view_tools.wand_enter) {
                act = Some(Do::Make(Kind::Satin));
            } else {
                self.status = tr("Pink area picked: Return makes it its own object (pick its stitch on the right). Escape lets go.").into();
            }
        }
        if quiet && act.is_none() && self.tool == Tool::Rails {
            let seen = |s: &Self, i: usize| s.doc.shapes.get(i).is_some_and(|x| s.view_tools.n_seen.contains(&x.uid));
            if scratch.is_empty()
                && let Some(m) = self.sel_index().filter(|&i| {
                    !seen(self, i)
                        && self.doc.shapes.get(i).is_some_and(|x| x.params.rails.is_some() && x.id.contains("scratch"))
                })
            {
                let uid = self.doc.shapes[m].uid;
                self.view_tools.n_seen.push(uid);
                act = Some(Do::CarryOn(m));
            } else if scratch.is_empty() && !fills.is_empty() && fills.iter().all(|&i| !seen(self, i)) {
                for &i in &fills {
                    let uid = self.doc.shapes[i].uid;
                    self.view_tools.n_seen.push(uid);
                }
                let satin = fills.iter().all(|&i| self.doc.shapes[i].params.kind == Some(Kind::Satin));
                act = Some(if satin { Do::Edit } else { Do::Scratch });
            }
            if act.is_none() && !scratch.is_empty() && !under_now.is_empty() {
                let names: Vec<String> = under_now.iter().map(|&k| self.doc.name_of(k)).collect();
                self.status = format!(
                    "{} {} — {}",
                    tr("Also sewn under this:"),
                    names.join(", "),
                    tr("right-click › Remove Stitching Under, once your satin is built.")
                );
            }
        }
        // (An automatic satin opened by N to edit: one button, no question,
        // for the other way — every angle line drawn anew.)
        let editing_auto = self.tool == Tool::Rails
            && scratch.is_empty()
            && fills.iter().any(|&i| self.doc.shapes.get(i).map(|s| s.uid) == self.view_tools.edit_auto);
        let show = !quiet || (n_or_y && (!scratch.is_empty() || editing_auto)) || dots;
        if act.is_none() && show {
        egui::Window::new("tq-tool-popup")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            // In the canvas's top-left corner, out of the way of what's
            // being drawn on (it took clicks meant for the shape when it
            // sat lower down); drag it anywhere.
            .pivot(egui::Align2::LEFT_TOP)
            .default_pos(Pos2::new(rect.left() + 10.0, rect.top() + 10.0))
            .show(ctx, |ui| {
                ui.set_max_width(210.0);
                if n_or_y {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(if self.tool == Tool::Rails { tr("N · Rails") } else { tr("Y · Split") }).strong());
                        if ui
                            .button(tr("Done"))
                            .on_hover_text(tr("Put the tool down: back to the arrow (Esc, or press its key again)"))
                            .clicked()
                        {
                            act = Some(Do::Done);
                        }
                    });
                    if self.view_tools.wand.is_some() {
                        if std::mem::take(&mut self.view_tools.wand_enter) {
                            act = Some(Do::Make(Kind::Satin));
                        }
                        // (No stitch asked for here: Return makes the area its
                        // own object; its stitch is picked in the Stitch panel
                        // like any other.)
                        ui.label(tr("Pink area picked: Return makes it its own object (pick its stitch on the right). Escape lets go."));
                        ui.separator();
                    }
                    // Anything else sewn under the shape being built on
                    // (an old fill or traced satin of the same area): said
                    // plainly, one click makes it Don't Stitch.
                    let under = under_now.clone();
                    if !under.is_empty() && !quiet {
                        let names: Vec<String> = under.iter().map(|&k| self.doc.name_of(k)).collect();
                        ui.label(
                            egui::RichText::new(format!("{} {}", tr("Also sewn under this:"), names.join(", ")))
                                .color(crate::theme::pal(ui.ctx()).error),
                        );
                        if ui.button(tr("Don't stitch those")).on_hover_text(tr("Only your satin is sewn here")).clicked() {
                            act = Some(Do::Hollow(under));
                        }
                        ui.separator();
                    }
                    if !scratch.is_empty() {
                        if !quiet {
                        ui.label(tr("From scratch: click the pink outline, then across it, for each angle line. Y (or Shift+click twice) draws a wall where a stroke should break; Shift+Y across a satin made here cuts it into two objects. Double-click one wall, then the next: one satin between them. Right-click a blue angle line to cut there. Return: next stroke."));
                        }
                        ui.horizontal(|ui| {
                            if ui.button(tr("Next stroke")).clicked() {
                                act = Some(Do::Next);
                            }
                            // A loop (an O): from the last angle line back
                            // to the first, all the way round.
                            // Built over something sewn: take away just the
                            // stitching under it (Wilcom's Remove Overlap).
                            if let Some(m) = self.view_tools.scratch_made.and_then(|u| self.doc.shapes.iter().position(|s| s.uid == u))
                                && ui.button(tr("Remove the stitching under it")).on_hover_text(tr("Whatever is sewn under this satin loses that part; the rest still sews")).clicked()
                            {
                                act = Some(Do::RemoveUnder(m));
                            }
                            let rungs = &self.view_tools.scratch_rungs;
                            if rungs.len() >= 3 && !scratch_closed(rungs)
                                && ui.button(tr("Close the loop (O)")).on_hover_text(tr("All the way round: the satin runs from your last angle line back to your first")).clicked()
                            {
                                act = Some(Do::CloseLoop);
                            }
                            if ui.button(tr("Back to automatic")).clicked() {
                                act = Some(Do::Auto);
                            }
                        });
                    } else if self.tool != Tool::Split && let Some(m) = self.sel_index().filter(|&i| {
                        // (Not while Y / Shift+Y is out: no question in the
                        // way of a split.)
                        self.doc.shapes.get(i).is_some_and(|x| x.params.rails.is_some() && x.id.contains("scratch"))
                    }) {
                        ui.label(tr("A satin you built: carry on its stroke?"));
                        if ui.button(tr("Carry on this stroke")).on_hover_text(tr("New angle lines extend this satin: one section, not a second")).clicked() {
                            act = Some(Do::CarryOn(m));
                        }
                    } else if self.tool == Tool::Split {
                        // (Y and Shift+Y work on any shape straight away: no
                        // question first.)
                        ui.label(if self.view_tools.split_trim {
                            tr("Pink: two clicks across cut. Click a green wall: cut there. Tap Shift for green.")
                        } else {
                            tr("Green: two clicks, a wall. Click a wall for Delete / Make it a cut. Tap Shift for pink.")
                        });
                    } else if quiet && editing_auto {
                        if ui.button(tr("Start from scratch")).on_hover_text(tr("Solid with a pink outline, nothing sewn: you draw every angle line")).clicked() {
                            act = Some(Do::Scratch);
                        }
                    } else if !fills.is_empty() {
                        ui.label(tr("Start this shape from scratch, or edit the satin it has?"));
                        ui.horizontal(|ui| {
                            if ui.button(tr("Start from scratch")).on_hover_text(tr("Solid with a pink outline, nothing sewn: you draw every angle line")).clicked() {
                                act = Some(Do::Scratch);
                            }
                            if ui.button(tr("Edit the automatic satin")).on_hover_text(tr("Its rails and angle lines, to change (can take a moment on a big shape)")).clicked() {
                                act = Some(Do::Edit);
                            }
                        });
                    } else {
                        ui.label(tr("Select a shape: then start it from scratch, or edit its satin."));
                    }
                }
                if dots {
                    if n_or_y {
                        ui.separator();
                    }
                    ui.label(egui::RichText::new(tr("D · Start and end")).strong());
                    ui.horizontal(|ui| {
                        match self.sel_index() {
                            Some(i) => {
                                if ui.button(tr("Switch start and end")).clicked() {
                                    act = Some(Do::Switch(i));
                                }
                            }
                            None => {
                                ui.label(tr("Select a piece to switch it."));
                            }
                        }
                        if ui.button(tr("Hide dots")).clicked() {
                            act = Some(Do::HideDots);
                        }
                    });
                }
            });
        }
        match act {
            None => {}
            Some(Do::CloseLoop) => self.close_loop(),
            Some(Do::RemoveUnder(m)) => self.remove_stitching_under(&[m]),
            Some(Do::Make(kind)) => {
                if let Some((uid, area)) = self.view_tools.wand.take()
                    && let Some(i) = self.doc.shapes.iter().position(|s| s.uid == uid)
                {
                    let mut made = None;
                    match self.structural(|d| {
                        made = Some(d.area_to_shape(i, &area, kind)?);
                        Ok(())
                    }) {
                        Ok(()) => {
                            self.status = tr("Made from the pink area. N to add or angle its lines.").into();
                            if let Some(j) = made {
                                self.select_index(Some(j));
                            }
                        }
                        Err(e) => self.status = format!("{}: {e:#}", tr("Couldn't make it")),
                    }
                }
            }
            Some(Do::Hollow(ks)) => {
                let uids: Vec<usize> = ks.iter().filter_map(|&k| self.doc.shapes.get(k).map(|s| s.uid)).collect();
                let keep = self.sel_indices();
                match self.structural(|d| {
                    for u in &uids {
                        if let Some(k) = d.shapes.iter().position(|s| s.uid == *u) {
                            d.shapes[k].params.kind = Some(Kind::Skip);
                        }
                    }
                    d.sync()
                }) {
                    Ok(()) => self.status = tr("Those are Don't Stitch now: only what you build here is sewn.").into(),
                    Err(e) => self.status = format!("{e:#}"),
                }
                self.set_selection(&keep);
            }
            Some(Do::CarryOn(m)) => {
                self.carry_on_stroke(m);
            }
            Some(Do::Done) => {
                self.drop_half_done();
                self.set_tool(Tool::Select);
                self.status = tr("Tool put down: back to the arrow.").into();
            }
            Some(Do::Edit) => {
                self.view_tools.edit_auto = fills.first().and_then(|&i| self.doc.shapes.get(i)).map(|s| s.uid);
                if quiet {
                    self.status = tr("N: its rails and angle lines, to change. Drag an angle line's dot to move it — or Start from scratch (top left) to draw every line yourself.").into();
                }
            }
            Some(Do::Scratch) => {
                self.view_tools.edit_auto = None;
                let uids: Vec<usize> = fills.iter().map(|&i| self.doc.shapes[i].uid).collect();
                let done = self.structural(|d| {
                    for &i in &fills {
                        // (What it was sewn as, kept: given back if every
                        // satin built on it is deleted.)
                        let was = d.shapes[i].params.kind.unwrap_or(Kind::Fill);
                        if was != Kind::Skip {
                            d.shapes[i].params.was = Some(was);
                        }
                        d.shapes[i].params.kind = Some(Kind::Skip);
                    }
                    Ok(())
                });
                self.scratch_reselect(&uids);
                self.view_tools.scratch_rungs.clear();
                self.view_tools.scratch_made = None;
            self.view_tools.scratch_label = None;
                if done.is_ok() && quiet {
                    self.view_tools.n_scratched.extend(uids.iter().copied());
                }
                self.status = match done {
                    Ok(()) => tr("From scratch: click a point on the pink outline, then one across it, for your first angle line.").into(),
                    Err(e) => format!("{e:#}"),
                };
            }
            Some(Do::Auto) => {
                let uids: Vec<usize> = scratch.iter().map(|&i| self.doc.shapes[i].uid).collect();
                let done = self.structural(|d| {
                    for &i in &scratch {
                        d.shapes[i].params.kind = Some(Kind::Satin);
                    }
                    Ok(())
                });
                self.scratch_reselect(&uids);
                self.status = match done {
                    Ok(()) => tr("Sewn as the automatic satin again.").into(),
                    Err(e) => format!("{e:#}"),
                };
            }
            Some(Do::Next) => {
                self.view_tools.scratch_rungs.clear();
                self.view_tools.scratch_made = None;
            self.view_tools.scratch_label = None;
                self.view_tools.scratch_from = None;
                self.view_tools.close_from = None;
            }
            Some(Do::Switch(i)) => self.switch_direction(i),
            Some(Do::HideDots) => self.view_tools.show_dots = false,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::pieces::tests::{BAR, bounds, studio_with};
    use zigzag::geom::P;
    use zigzag::params::Kind;

    /// The bar, started from scratch and selected.
    fn scratch_bar() -> (crate::app::Studio, P, P) {
        let mut s = studio_with(BAR);
        s.structural(|d| {
            d.shapes[0].params.kind = Some(Kind::Skip);
            Ok(())
        })
        .unwrap();
        s.replan();
        s.select_index(Some(0));
        let (lo, hi) = bounds(&s, 0);
        (s, lo, hi)
    }

    #[test]
    fn a_split_line_picked_or_pointed_at_goes_with_delete() {
        use egui_kittest::Harness;
        let doc = zigzag::document::Document::from_svg(crate::pieces::tests::BAR, "t", None).unwrap();
        let mut h = Harness::builder()
            .with_size(eframe::egui::Vec2::new(1200.0, 800.0))
            .build_ui_state(|ui, s: &mut crate::app::Studio| s.frame(ui), crate::app::Studio::with_file(None, None));
        h.state_mut().set_document(doc);
        h.run_steps(2);
        let (lo, hi) = bounds(h.state(), 0);
        let (a, b) = (P::new((lo.x + hi.x) / 2.0, lo.y), P::new((lo.x + hi.x) / 2.0, hi.y));
        h.state_mut().structural(|d| d.add_closing_line(0, a, b)).unwrap();
        assert_eq!(h.state().doc.shapes[0].params.splits.as_ref().map(|v| v.len()), Some(1));
        let line = h.state().doc.shapes[0].params.splits.clone().unwrap()[0];
        let ends = (P::new(line[0] * 10.0, line[1] * 10.0), P::new(line[2] * 10.0, line[3] * 10.0));
        h.state_mut().set_tool(crate::app::Tool::Split);
        let uid = h.state().doc.shapes[0].uid;
        h.state_mut().view_tools.split_pick = Some((uid, ends));
        h.key_press(eframe::egui::Key::Delete);
        h.run_steps(2);
        assert!(h.state().doc.shapes[0].params.splits.as_ref().is_none_or(|v| v.is_empty()), "{}", h.state().status);
        assert_eq!(h.state().doc.shapes.len(), 1, "the shape itself stays");
    }

    /// N on one shape: a green line left on another object is still
    /// clicked (picked, lit) and goes with Delete.
    #[test]
    fn with_n_a_green_line_on_another_object_is_clicked_and_goes_with_delete() {
        use egui_kittest::Harness;
        const TWO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
          <path id="a_skip" fill="#123456" d="M10 10 L40 10 L40 40 L10 40 Z"/>
          <path id="b_skip" fill="#654321" d="M60 10 L90 10 L90 40 L60 40 Z"/>
        </svg>"##;
        let doc = zigzag::document::Document::from_svg(TWO, "t", None).unwrap();
        let mut h = Harness::builder()
            .with_size(eframe::egui::Vec2::new(1200.0, 800.0))
            .build_ui_state(|ui, s: &mut crate::app::Studio| s.frame(ui), crate::app::Studio::with_file(None, None));
        h.state_mut().set_document(doc);
        h.run_steps(2);
        let (lo, hi) = bounds(h.state(), 1);
        let (a, b) = (P::new((lo.x + hi.x) / 2.0, lo.y), P::new((lo.x + hi.x) / 2.0, hi.y));
        h.state_mut().structural(|d| d.add_closing_line(1, a, b)).unwrap();
        let line = h.state().doc.shapes[1].params.splits.clone().unwrap()[0];
        let (a, b) = (P::new(line[0] * 10.0, line[1] * 10.0), P::new(line[2] * 10.0, line[3] * 10.0));
        h.state_mut().set_selection(&[0]);
        h.state_mut().set_tool(crate::app::Tool::Rails);
        h.run_steps(3);
        assert_eq!(h.state().scratch_shapes(), vec![0], "N is on the first shape");
        let at = h.state().view.to_screen(h.state().canvas_rect, a.lerp(b, 0.4));
        h.hover_at(at);
        h.run_steps(1);
        h.drag_at(at);
        h.run_steps(1);
        h.drop_at(at);
        h.run_steps(2);
        let uid = h.state().doc.shapes[1].uid;
        assert_eq!(h.state().view_tools.split_pick.map(|p| p.0), Some(uid), "{}", h.state().status);
        h.hover_at(h.state().canvas_rect.left_top() + eframe::egui::Vec2::new(5.0, 5.0));
        h.run_steps(1);
        h.key_press(eframe::egui::Key::Delete);
        h.run_steps(2);
        assert!(h.state().doc.shapes[1].params.splits.as_ref().is_none_or(|v| v.is_empty()), "{}", h.state().status);
        assert_eq!(h.state().doc.shapes.len(), 2);
    }

    fn made(s: &crate::app::Studio) -> Vec<usize> {
        (0..s.doc.shapes.len())
            .filter(|&k| s.doc.shapes[k].id.contains("_scratch") && s.doc.shapes[k].params.rails.is_some())
            .collect()
    }

    /// A ring (an octagon round an octagon counter), Don't Stitch.
    const RING: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="ring_skip" fill="#123456" fill-rule="evenodd" d="M80.0000 62.4264 L62.4264 80.0000 L37.5736 80.0000 L20.0000 62.4264 L20.0000 37.5736 L37.5736 20.0000 L62.4264 20.0000 L80.0000 37.5736 Z M74.0000 59.9411 L59.9411 74.0000 L40.0589 74.0000 L26.0000 59.9411 L26.0000 40.0589 L40.0589 26.0000 L59.9411 26.0000 L74.0000 40.0589 Z"/>
    </svg>"##;

    #[test]
    fn angle_lines_all_the_way_round_a_ring_close_it_and_stay_inside_it() {
        let mut s = studio_with(RING);
        s.structural(|d| {
            d.shapes[0].params.kind = Some(Kind::Skip);
            Ok(())
        })
        .unwrap();
        s.replan();
        s.select_index(Some(0));
        // The ring's middle, wherever the document puts it.
        let (lo, hi) = bounds(&s, 0);
        let c = P::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
        let dir = |k: usize| {
            let t = (45.0 * k as f64).to_radians();
            P::new(t.cos(), t.sin())
        };
        // Round the ring, one angle line in the middle of each side; then
        // back across the first one (a little off it, as by hand).
        for k in 0..8 {
            let srcs = s.scratch_shapes();
            s.scratch_click(&srcs, c + dir(k) * 300.0, false);
            s.scratch_click(&srcs, c + dir(k) * 240.0, false);
        }
        let srcs = s.scratch_shapes();
        s.scratch_click(&srcs, c + dir(0) * 300.0 + P::new(0.0, 8.0), false);
        s.scratch_click(&srcs, c + dir(0) * 240.0 + P::new(0.0, 8.0), false);
        assert_eq!(s.view_tools.scratch_rungs.len(), 9, "closed: the first line again at the end");
        s.replan();
        let m = made(&s);
        assert_eq!(m.len(), 1, "one satin: {}", s.status);
        let pts: Vec<P> = s.design.blocks.iter().flat_map(|b| b.runs.iter()).flat_map(|r| r.pts.iter().copied()).collect();
        assert!(pts.len() > 100, "sewn: {}", pts.len());
        // Every stitch inside the band (pull comp aside: 0.5 mm).
        let reach = |q: P| (0..8).map(|k| { let v = q - c; v.x * dir(k).x + v.y * dir(k).y }).fold(f64::MIN, f64::max);
        for &q in &pts {
            let r = reach(q);
            assert!(r <= 300.0 + 5.0, "a stitch outside the ring at {q:?} ({r:.1})");
            assert!(r >= 240.0 - 5.0, "a stitch in the counter at {q:?} ({r:.1})");
        }
        // All the way round: stitches between the last line and the first.
        let gap = pts.iter().any(|&q| {
            let a = (q.y - c.y).atan2(q.x - c.x).to_degrees().rem_euclid(360.0);
            a > 330.0 && a < 355.0
        });
        assert!(gap, "the ring is closed: sewn between the last angle line and the first");
    }

    #[test]
    fn angle_lines_round_a_ring_out_of_order_still_pair_up_and_stay_inside() {
        // As by hand: a few along the top, then the far side, then back.
        let mut s = studio_with(RING);
        s.structural(|d| {
            d.shapes[0].params.kind = Some(Kind::Skip);
            Ok(())
        })
        .unwrap();
        s.replan();
        s.select_index(Some(0));
        // The ring's middle, wherever the document puts it.
        let (lo, hi) = bounds(&s, 0);
        let c = P::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
        let dir = |k: usize| {
            let t = (45.0 * k as f64).to_radians();
            P::new(t.cos(), t.sin())
        };
        let mut said = String::new();
        for k in [6, 7, 5, 0, 1, 4, 2, 3] {
            let srcs = s.scratch_shapes();
            s.scratch_click(&srcs, c + dir(k) * 300.0, false);
            s.scratch_click(&srcs, c + dir(k) * 240.0, false);
            // (What each order would make the rails, for a failure to say.)
            let r = |k: usize| (c + dir(k) * 300.0, c + dir(k) * 240.0);
            if k == 5 {
                for seq in [[5, 6, 7], [6, 5, 7], [6, 7, 5]] {
                    let rs: Vec<(P, P)> = seq.iter().map(|&k| r(k)).collect();
                    let len = s.scratch_rails(&srcs, &rs).map(|x| x.3);
                    said += &format!(" {seq:?}={len:?}");
                }
                said += &format!(" srcs={srcs:?} rungs={}", s.view_tools.scratch_rungs.len());
            }
        }
        // In order round the ring, each next to the one before.
        let ks: Vec<usize> = s
            .view_tools
            .scratch_rungs
            .iter()
            .map(|&(a, _)| ((a.y - c.y).atan2(a.x - c.x).to_degrees().rem_euclid(360.0) / 45.0).round() as usize % 8)
            .collect();
        for w in ks.windows(2) {
            assert!((w[0] + 1) % 8 == w[1] || (w[1] + 1) % 8 == w[0], "out of order round the ring: {ks:?};{said}");
        }
        s.replan();
        let pts: Vec<P> = s.design.blocks.iter().flat_map(|b| b.runs.iter()).flat_map(|r| r.pts.iter().copied()).collect();
        assert!(pts.len() > 100, "sewn: {}", pts.len());
        let reach = |q: P| (0..8).map(|k| { let v = q - c; v.x * dir(k).x + v.y * dir(k).y }).fold(f64::MIN, f64::max);
        for &q in &pts {
            let r = reach(q);
            assert!((240.0 - 5.0..=300.0 + 5.0).contains(&r), "a stitch off the ring at {q:?} ({r:.1}): {ks:?}");
        }
    }

    #[test]
    fn y_across_a_satin_made_from_scratch_cuts_it_into_two_objects() {
        let (mut s, lo, hi) = scratch_bar();
        for y in [lo.y + 50.0, hi.y - 50.0] {
            let srcs = s.scratch_shapes();
            s.scratch_click(&srcs, P::new(lo.x, y), false);
            s.scratch_click(&srcs, P::new(hi.x, y), false);
        }
        assert_eq!(made(&s).len(), 1);
        let mid = (lo.y + hi.y) / 2.0;
        s.y_cut_made(P::new(lo.x, mid), P::new(hi.x, mid));
        let satins: Vec<usize> = (0..s.doc.shapes.len())
            .filter(|&k| s.doc.shapes[k].params.rails.is_some())
            .collect();
        assert_eq!(satins.len(), 2, "two objects: {}", s.status);
        assert!(s.view_tools.scratch_rungs.is_empty(), "the stroke let go of");
    }

    #[test]
    fn a_finished_stroke_carried_on_stays_one_satin() {
        let (mut s, lo, hi) = scratch_bar();
        for y in [lo.y + 50.0, (lo.y + hi.y) / 2.0] {
            let srcs = s.scratch_shapes();
            s.scratch_click(&srcs, P::new(lo.x, y), false);
            s.scratch_click(&srcs, P::new(hi.x, y), false);
        }
        let m = made(&s);
        assert_eq!(m.len(), 1);
        // Left: the stroke let go of, the satin selected.
        s.view_tools.scratch_rungs.clear();
        s.view_tools.scratch_made = None;
        s.view_tools.scratch_label = None;
        s.select_index(Some(m[0]));
        assert!(s.carry_on_stroke(m[0]), "{}", s.status);
        assert_eq!(s.view_tools.scratch_rungs.len(), 2);
        let srcs = s.scratch_shapes();
        assert_eq!(srcs.len(), 1, "back on the shape it was built on");
        s.scratch_click(&srcs, P::new(lo.x, hi.y - 50.0), false);
        let srcs = s.scratch_shapes();
        s.scratch_click(&srcs, P::new(hi.x, hi.y - 50.0), false);
        let m = made(&s);
        assert_eq!(m.len(), 1, "one satin, carried on: {}", s.status);
        assert_eq!(s.doc.edit_path(m[0]).unwrap().len(), 5, "rails and three angle lines");
    }

    #[test]
    fn an_angle_line_deleted_leaves_the_satin_made_from_the_rest() {
        let (mut s, lo, hi) = scratch_bar();
        for y in [lo.y + 50.0, (lo.y + hi.y) / 2.0, hi.y - 50.0] {
            let srcs = s.scratch_shapes();
            s.scratch_click(&srcs, P::new(lo.x, y), false);
            s.scratch_click(&srcs, P::new(hi.x, y), false);
        }
        assert_eq!(s.view_tools.scratch_rungs.len(), 3);
        let middle = s.view_tools.scratch_rungs[1];
        s.scratch_remove_rung(middle);
        assert_eq!(s.view_tools.scratch_rungs.len(), 2, "{}", s.status);
        let m = made(&s);
        assert_eq!(m.len(), 1, "one satin, made again");
        assert_eq!(s.doc.edit_path(m[0]).unwrap().len(), 4, "rails and two angle lines");
        // Down to one: no satin.
        let first = s.view_tools.scratch_rungs[0];
        s.scratch_remove_rung(first);
        assert!(made(&s).is_empty(), "{}", s.status);
    }

    #[test]
    fn two_angle_lines_across_make_a_sewn_satin_between_them() {
        let (mut s, lo, hi) = scratch_bar();
        let srcs = s.scratch_shapes();
        assert_eq!(srcs, vec![0], "the hollow bar is what N builds on");
        let (y1, y2) = (lo.y + 50.0, hi.y - 50.0);
        s.scratch_click(&srcs, P::new(lo.x, y1), false);
        s.scratch_click(&srcs, P::new(hi.x, y1), false);
        assert!(made(&s).is_empty(), "one angle line: nothing yet");
        let srcs = s.scratch_shapes();
        s.scratch_click(&srcs, P::new(lo.x, y2), false);
        s.scratch_click(&srcs, P::new(hi.x, y2), false);
        s.replan();
        let m = made(&s);
        assert_eq!(m.len(), 1, "one satin made: {}", s.status);
        assert_eq!(s.doc.shapes[m[0]].params.kind, Some(Kind::Satin));
        assert!(s.design.per_shape[m[0]] > 20, "it's sewn: {:?}", s.design.per_shape);
        // Just the two angle lines drawn (plus the two rails).
        let path = s.doc.edit_path(m[0]).unwrap();
        assert_eq!(path.len(), 4, "rails and the two angle lines only");
        // A third one carries it on: still one satin, now three lines.
        let srcs = s.scratch_shapes();
        s.scratch_click(&srcs, P::new(lo.x, (y1 + y2) / 2.0 + 60.0), false);
        s.scratch_click(&srcs, P::new(hi.x, (y1 + y2) / 2.0 + 60.0), false);
        s.replan();
        let m = made(&s);
        assert_eq!(m.len(), 1, "the stroke's satin, made again, not a second one");
        assert_eq!(s.doc.edit_path(m[0]).unwrap().len(), 5);
        // The bar itself stays hollow and selected.
        assert_eq!(s.doc.shapes[0].params.kind, Some(Kind::Skip));
        assert_eq!(s.scratch_shapes(), vec![0]);
    }

    #[test]
    fn a_wall_down_the_middle_makes_a_column_on_one_side_of_it() {
        let (mut s, lo, hi) = scratch_bar();
        let mid = (lo.x + hi.x) / 2.0;
        let srcs = s.scratch_shapes();
        // Y (or Shift+N) down the length of the bar: a wall.
        s.scratch_click(&srcs, P::new(mid, lo.y), true);
        s.scratch_click(&srcs, P::new(mid, hi.y), true);
        assert_eq!(s.doc.shapes[0].params.splits.as_ref().map(|v| v.len()), Some(1), "{}", s.status);
        let line = s.doc.shapes[0].params.splits.clone().unwrap()[0];
        assert!((line[0] * 10.0 - mid).abs() < 0.5, "kept exactly where it was drawn: {line:?}");
        // Angle lines from the left edge to the wall.
        let (y1, y2) = (lo.y + 50.0, hi.y - 50.0);
        for y in [y1, y2] {
            let srcs = s.scratch_shapes();
            s.scratch_click(&srcs, P::new(lo.x, y), false);
            s.scratch_click(&srcs, P::new(mid, y), false);
        }
        s.replan();
        let m = made(&s);
        assert_eq!(m.len(), 1, "{}", s.status);
        // Its rails: the left edge and the wall, not round the bar's end.
        let path = s.doc.edit_path(m[0]).unwrap();
        let xs: Vec<f64> = path[0].anchors.iter().chain(path[1].anchors.iter()).map(|a| a.p.x).collect();
        assert!(xs.iter().all(|&x| x <= mid + 1.0), "within the left half: {xs:?}");
        assert!(xs.iter().any(|&x| (x - mid).abs() < 1.0), "one rail on the wall: {xs:?}");
    }

    #[test]
    fn double_clicking_two_walls_fills_one_satin_between_them() {
        let (mut s, lo, hi) = scratch_bar();
        let (y1, y2) = (lo.y + 50.0, hi.y - 50.0);
        for y in [y1, y2] {
            let srcs = s.scratch_shapes();
            s.scratch_click(&srcs, P::new(lo.x, y), true);
            s.scratch_click(&srcs, P::new(hi.x, y), true);
            // (Two clicks, one wall: it lets go by itself.)
        }
        assert_eq!(s.doc.shapes[0].params.splits.as_ref().map(|v| v.len()), Some(2), "{}", s.status);
        let srcs = s.scratch_shapes();
        s.scratch_wall_pick(&srcs, P::new((lo.x + hi.x) / 2.0, y1));
        let srcs = s.scratch_shapes();
        s.scratch_wall_pick(&srcs, P::new((lo.x + hi.x) / 2.0, y2));
        s.replan();
        let m = made(&s);
        assert_eq!(m.len(), 1, "{}", s.status);
        // Between the walls only.
        let path = s.doc.edit_path(m[0]).unwrap();
        let ys: Vec<f64> = path[0].anchors.iter().chain(path[1].anchors.iter()).map(|a| a.p.y).collect();
        assert!(ys.iter().all(|&y| y >= y1 - 1.0 && y <= y2 + 1.0), "{ys:?}");
        assert!(s.design.per_shape[m[0]] > 20);
    }

    #[test]
    fn an_angle_line_added_in_the_middle_goes_in_the_middle() {
        let (mut s, lo, hi) = scratch_bar();
        let (y1, y2, y3) = (lo.y + 50.0, hi.y - 50.0, (lo.y + hi.y) / 2.0);
        for y in [y1, y2, y3] {
            let srcs = s.scratch_shapes();
            s.scratch_click(&srcs, P::new(lo.x, y), false);
            s.scratch_click(&srcs, P::new(hi.x, y), false);
        }
        let ys: Vec<f64> = s.view_tools.scratch_rungs.iter().map(|r| r.0.y).collect();
        assert!(ys[1] > ys[0].min(ys[2]) && ys[1] < ys[0].max(ys[2]), "in order along the bar: {ys:?}");
    }

    #[test]
    fn a_rung_made_a_cut_splits_and_trims_and_the_new_piece_starts_where_clicked() {
        let (mut s, lo, hi) = scratch_bar();
        let (y1, y2, y3) = (lo.y + 50.0, (lo.y + hi.y) / 2.0, hi.y - 50.0);
        for y in [y1, y2, y3] {
            let srcs = s.scratch_shapes();
            s.scratch_click(&srcs, P::new(lo.x, y), false);
            s.scratch_click(&srcs, P::new(hi.x, y), false);
        }
        s.replan();
        let m = made(&s);
        assert_eq!(m.len(), 1);
        let trims = s.design.trim_count();
        s.rung_to_cut(m[0], P::new(lo.x, y2), P::new(hi.x, y2));
        s.replan();
        let m = made(&s);
        assert_eq!(m.len(), 2, "two pieces now: {}", s.status);
        assert!(m.iter().any(|&k| s.doc.shapes[k].params.trim_before == Some(true)), "the thread's cut there");
        assert!(s.design.trim_count() > trims, "a trim more");
        let second = s.sel_index().unwrap();
        assert_eq!(s.view_tools.pick_start, None, "no question where it starts (she does it by hand)");
        // Click the end it doesn't start at now: it starts there.
        let (a, b) = s.piece_span(second).unwrap();
        let uid = s.doc.shapes[second].uid;
        s.pick_start_at(second, b);
        s.replan();
        let second = s.doc.shapes.iter().position(|x| x.uid == uid).unwrap();
        let (a2, _) = s.piece_span(second).unwrap();
        assert!(a2.dist(b) < a2.dist(a), "starts at the end clicked: {a2:?} (was {a:?}, clicked {b:?})");
        // And the machine really sews it from there: its first satin stitch
        // is nearer that end.
        let d = &s.design;
        let mut first: Option<P> = None;
        let mut last_pt: Option<P> = None;
        'find: for (bk, block) in d.blocks.iter().enumerate() {
            for (rk, run) in block.runs.iter().enumerate() {
                for (k, &(from, sh)) in d.stitch_shapes[bk][rk].iter().enumerate() {
                    if sh == second {
                        let to = d.stitch_shapes[bk][rk].get(k + 1).map_or(run.pts.len(), |m| m.0);
                        // (Cut before it: its first needle point is its own.)
                        first = run.pts[from..to].first().copied();
                        last_pt = run.pts[from..to].last().copied();
                        break 'find;
                    }
                }
            }
        }
        let f = first.expect("it's sewn");
        let l = last_pt.unwrap();
        assert!(f.dist(b) < f.dist(a), "sewn from the end clicked: begins {f:?}, ends {l:?}; clicked {b:?}, other end {a:?}");
        assert!(l.dist(a) < l.dist(b), "on to the other end (sewn forward): begins {f:?}, ends {l:?}");
        assert_eq!(s.view_tools.pick_start, None);
    }

    #[test]
    fn an_undo_then_another_angle_line_never_leaves_a_second_satin() {
        let (mut s, lo, hi) = scratch_bar();
        let ys = [lo.y + 50.0, lo.y + 150.0, hi.y - 50.0];
        for y in &ys[..2] {
            let srcs = s.scratch_shapes();
            s.scratch_click(&srcs, P::new(lo.x, *y), false);
            s.scratch_click(&srcs, P::new(hi.x, *y), false);
        }
        let srcs = s.scratch_shapes();
        s.scratch_click(&srcs, P::new(lo.x, ys[2]), false);
        s.scratch_click(&srcs, P::new(hi.x, ys[2]), false);
        assert_eq!(made(&s).len(), 1);
        // Undo the last line (its satin as it was before comes back), then
        // carry on: still one satin.
        assert!(s.apply_history(crate::app::History::Undo));
        s.replan();
        s.select_index(Some(0));
        let srcs = s.scratch_shapes();
        s.scratch_click(&srcs, P::new(lo.x, ys[2] - 20.0), false);
        s.scratch_click(&srcs, P::new(hi.x, ys[2] - 20.0), false);
        s.replan();
        assert_eq!(made(&s).len(), 1, "one satin for the stroke, not two layers");
    }
}
