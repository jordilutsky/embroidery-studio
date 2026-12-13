//! Cut (Shift+Y) and Wall (Y), Jordi's own two tools (Dec 13 untangle):
//! each its own tool, here, with nothing shared with Rails (N) or Angle
//! lines (Z), no mode flag, no Shift tap, no waiting.
//!
//! Both are clicked out like the pen: each click a point, snapped onto
//! the target shape's corners and edges within 9 px. The target is the
//! topmost shown, sewn filled shape under the first click (or the one
//! whose edge it's on): never one hidden, never Don't Stitch, and the
//! selection doesn't change which. The path ends:
//!
//! - on an edge, after going inside or across the shape: open;
//! - with a click back on its first point: a loop;
//! - with Return: open, where it is.
//!
//! Escape lets the path go; Backspace takes back the last point.
//!
//! - **Cut**: open, the shape is cut along the path into separate objects
//!   at once (ZigZag's Knife, the ends reached half a millimetre past the
//!   edge; a satin built by hand is cut as a satin). A loop cuts the
//!   inside out as its own object, the outside keeping a hole. With
//!   several shapes selected, every one of them the path crosses is cut.
//! - **Wall**: the path is a wall in the shape: the stitches stop and
//!   start again at it, on every fill type. A loop is a wall all the way
//!   round, and the inside fills on its own.

use crate::app::{Studio, Tool};
use crate::cursors::Glyph;
use crate::icons::Icon;
use eframe::egui::{self, Color32, Key, Pos2, Rect, Stroke};
use zigzag::document::{CUT_REACH, Document, reach_past};
use zigzag::geom::{FillRule, P, Polyline, point_inside};
use zigzag::svg::Geometry;
use zigzag::params::Kind;
use zigzag::{i18n::tr, trn};

/// How near (screen points) a click snaps onto a corner or an edge, or
/// closes the loop on the first point: the pen's reach.
const REACH: f32 = 9.0;
const CUT_INK: Color32 = Color32::from_rgb(255, 60, 170);
const WALL_INK: Color32 = Color32::from_rgb(0, 200, 80);
/// How wide a line is to click across, at least (design units: 1 mm).
const LINE_BAND: f64 = 10.0;

/// The path being clicked out with Cut or Wall.
#[derive(Clone, Debug, Default)]
pub struct CutWall {
    /// Its points so far (design units).
    pub pts: Vec<P>,
    /// The shape it's on (its uid), picked by the first click.
    pub target: Option<usize>,
    /// The first click snapped onto the shape's edge.
    pub first_on_edge: bool,
    /// The shapes the first point may be for (uids, first choice first):
    /// those whose edge it's on, when it's on more than one (an edge two
    /// shapes share); or, with shapes selected and the click on none of
    /// them, those. The second click settles which: the first of them the
    /// line runs into.
    pub cands: Vec<usize>,
    /// The first click wasn't on any shape: the second settles it, the
    /// shape the line runs into (else the target, if it has one).
    pub pending: bool,
}

impl CutWall {
    pub fn clear(&mut self) {
        *self = CutWall::default();
    }
}

/// An area's size: each part's outline less its holes.
fn area_size(rings: &[Polyline], rule: FillRule) -> f64 {
    zigzag::boolean::parts(rings, rule)
        .iter()
        .map(|part| {
            let mut a = part.iter().map(|r| zigzag::boolean::ring_area(r));
            let outer = a.next().unwrap_or(0.0);
            outer - a.sum::<f64>()
        })
        .sum()
}

/// The nearest point to `q` on the segment `a`–`b`.
fn nearest_on(q: P, a: P, b: P) -> P {
    let ab = b - a;
    let l2 = ab.dot(ab);
    let t = if l2 > 0.0 { ((q - a).dot(ab) / l2).clamp(0.0, 1.0) } else { 0.0 };
    a + ab * t
}

/// Whether the segment `a`–`b` goes into the area `rings`: crosses one of
/// its edges strictly between its ends, or has a point inside it (just
/// past each end, or along it).
fn segment_enters(rings: &[Polyline], rule: FillRule, a: P, b: P) -> bool {
    let d = b - a;
    let len = d.len();
    if len < 1e-9 {
        return false;
    }
    let crosses = rings.iter().any(|r| {
        let n = r.len();
        (0..n).any(|k| {
            let (p, q) = (r[k], r[(k + 1) % n]);
            let e = q - p;
            let den = d.x * e.y - d.y * e.x;
            if den.abs() < 1e-12 {
                return false;
            }
            let w = p - a;
            let t = (w.x * e.y - w.y * e.x) / den;
            let u = (w.x * d.y - w.y * d.x) / den;
            let eps = 0.05 / len;
            t > eps && t < 1.0 - eps && (0.0..=1.0).contains(&u)
        })
    });
    let near = (0.3 / len).min(0.5);
    crosses
        || [near, 1.0 - near].iter().any(|&t| point_inside(rings, rule, a.lerp(b, t)))
        || (1..32).any(|k| point_inside(rings, rule, a.lerp(b, k as f64 / 32.0)))
}

/// A satin built by hand: cut across, or split down its length, whichever
/// the line does (the design as it was for the second try).
fn cut_built_satin(d: &mut Document, i: usize, a: P, b: P) -> anyhow::Result<(usize, usize)> {
    let start = d.clone();
    let along = d.line_lies_along(i, a, b);
    let mut tries = if along { [true, false] } else { [false, true] }.into_iter();
    let mut last = Err(anyhow::anyhow!("the line has to go from edge to edge across the satin"));
    for lengthwise in tries.by_ref() {
        *d = start.clone();
        last = if lengthwise { d.split_lengthwise(i, a, b) } else { d.cut_satin(i, a, b) };
        if last.is_ok() {
            return last;
        }
    }
    *d = start;
    last
}

impl Studio {
    /// Which of these tools' shapes object `i` is, if it's one at all
    /// (shown, free, in the group entered): 0, a sewn filled shape (for
    /// Cut, a satin built by hand too); 1, for Cut, a sewn line (running
    /// stitch, an outline); 2, a Don't Stitch shape. A click takes the
    /// lowest there is under it; one selected comes first, whichever.
    fn cut_wall_tier(&self, i: usize) -> Option<u8> {
        let s = self.doc.shapes.get(i)?;
        if !self.in_scope(i) || !self.free(i) {
            return None;
        }
        let cut = self.tool == Tool::Cut;
        let skip = s.params.kind == Some(Kind::Skip);
        let tier = if self.doc.builds(i) {
            0
        } else if cut && s.params.rail_line != Some(true) && matches!(s.geometry, Geometry::Stroke { .. }) {
            if s.params.rails.is_some() {
                0
            } else if self.doc.lettering(i).is_none() {
                1
            } else {
                return None;
            }
        } else {
            return None;
        };
        Some(if skip { 2 } else { tier })
    }

    /// Whether Cut or Wall works on object `i` without its being picked
    /// out: a sewn filled shape (for Cut, a satin built by hand too).
    fn cut_wall_can(&self, i: usize) -> bool {
        self.cut_wall_tier(i) == Some(0)
    }

    /// A line these tools work on: running stitch or an outline, not a
    /// satin built by hand.
    fn cut_wall_line(&self, i: usize) -> bool {
        self.doc
            .shapes
            .get(i)
            .is_some_and(|s| matches!(s.geometry, Geometry::Stroke { .. }) && s.params.rails.is_none())
    }

    /// Object `i`'s area, as Cut and Wall see it (a line: a band along it
    /// at least a millimetre wide, to click across).
    fn cut_wall_area(&self, i: usize) -> Option<(Vec<Polyline>, FillRule)> {
        let s = self.doc.shapes.get(i)?;
        if let Geometry::Stroke { lines, width } = &s.geometry
            && s.params.rails.is_none()
        {
            let rings = zigzag::boolean::stroke_area(lines, width.max(LINE_BAND));
            return (!rings.is_empty()).then_some((rings, FillRule::NonZero));
        }
        zigzag::checks::satin_area(s)
    }

    /// Every shape these tools work on, in the order a click looks for
    /// one: those selected (topmost first, sewn filled shapes before lines
    /// before Don't Stitch), then the rest the same way.
    fn cut_wall_order(&self) -> Vec<Vec<usize>> {
        let sel = self.sel_indices();
        let mut groups: Vec<Vec<usize>> = vec![Vec::new(); 4];
        let mut picked: Vec<Vec<usize>> = vec![Vec::new(); 3];
        for i in (0..self.doc.shapes.len()).rev() {
            if let Some(t) = self.cut_wall_tier(i) {
                if sel.contains(&i) {
                    picked[t as usize].push(i);
                } else {
                    groups[1 + t as usize].push(i);
                }
            }
        }
        groups[0] = picked.concat();
        groups
    }

    /// Whether `q` is inside shape `i` and not on its edge (within
    /// `tol`, design units).
    fn cut_wall_deep(&self, i: usize, q: P, tol: f64) -> bool {
        self.cut_wall_area(i).is_some_and(|(rings, rule)| {
            point_inside(&rings, rule, q)
                && rings.iter().all(|r| {
                    let n = r.len();
                    (0..n).all(|k| nearest_on(q, r[k], r[(k + 1) % n]).dist(q) > tol)
                })
        })
    }

    /// Whether the line from `a` to `b` goes into shape `i`: crosses its
    /// edge between its ends, or runs inside it (a band however narrow,
    /// on a line however long).
    fn cut_wall_enters(&self, i: usize, a: P, b: P) -> bool {
        self.cut_wall_area(i).is_some_and(|(rings, rule)| segment_enters(&rings, rule, a, b))
    }

    /// The point a click at `at` puts down: onto a corner of the shape in
    /// reach (else onto its edge), of `only` or of any shape these tools
    /// work on; and whose corner or edge it snapped onto, if it did.
    fn cut_wall_snap(&self, rect: Rect, at: Pos2, only: Option<usize>) -> (P, Option<usize>) {
        let cands: Vec<usize> = match only {
            Some(i) => vec![i],
            None => self.cut_wall_order().concat(),
        };
        self.cut_wall_snap_among(rect, at, &cands)
    }

    /// [`Self::cut_wall_snap`] onto the shapes `cands`.
    fn cut_wall_snap_among(&self, rect: Rect, at: Pos2, cands: &[usize]) -> (P, Option<usize>) {
        self.cut_wall_snap_with(rect, at, cands, true)
    }

    /// [`Self::cut_wall_snap_among`], onto corners too or (`corners`
    /// false) only onto edges.
    fn cut_wall_snap_with(&self, rect: Rect, at: Pos2, cands: &[usize], corners: bool) -> (P, Option<usize>) {
        let q = self.view.to_design(rect, at);
        let px = self.view.scale as f64 / 10.0;
        let reach = REACH as f64 / px.max(1e-9);
        let mut corner: Option<(f64, P, usize)> = None;
        let mut edge: Option<(f64, P, usize)> = None;
        for &i in cands {
            let b = crate::app::shape_bounds(&self.doc.shapes[i]);
            if q.x < b.min.x - reach || q.x > b.max.x + reach || q.y < b.min.y - reach || q.y > b.max.y + reach {
                continue;
            }
            if let Ok(path) = self.doc.edit_path(i) {
                for a in path.iter().flat_map(|sp| sp.anchors.iter()).filter(|a| !a.is_smooth()) {
                    let d = a.p.dist(q);
                    if d <= reach && corner.is_none_or(|c| d < c.0) {
                        corner = Some((d, a.p, i));
                    }
                }
            }
            if let Some((rings, _)) = self.cut_wall_area(i) {
                for r in &rings {
                    let n = r.len();
                    // (A sharp turn of the outline is a corner too, though
                    // it be where two curves meet.)
                    for k in 0..n {
                        let (a, v, b) = (r[(k + n - 1) % n], r[k], r[(k + 1) % n]);
                        let (u, w) = (v - a, b - v);
                        let turn = (u.x * w.y - u.y * w.x).abs() / (u.len() * w.len()).max(1e-12);
                        let d = v.dist(q);
                        if (turn > 0.42 || u.dot(w) < 0.0) && d <= reach && corner.is_none_or(|c| d < c.0) {
                            corner = Some((d, v, i));
                        }
                    }
                    for k in 0..n {
                        let p = nearest_on(q, r[k], r[(k + 1) % n]);
                        let d = p.dist(q);
                        if d <= reach && edge.is_none_or(|e| d < e.0) {
                            edge = Some((d, p, i));
                        }
                    }
                }
            }
        }
        // (A corner in reach wins over the edge unless the click is right
        // on the edge and the corner a good way off along it.)
        let corner = corner.filter(|c| corners && edge.is_none_or(|e| c.0 <= e.0 + reach * 0.5));
        match corner.or(edge) {
            Some((_, p, i)) => (p, Some(i)),
            None => (q, None),
        }
    }

    /// A first click at `pos`: where its point goes, and the shape it
    /// starts on (and whether it snapped onto that shape's edge), and
    /// whether that's one selected. Those selected first, then sewn filled
    /// shapes, lines, Don't Stitch: of the first of those with the click
    /// on one, the topmost shape under the click, its own edge first, else
    /// the shape whose edge or corner it's on.
    fn cut_wall_first(&self, rect: Rect, pos: Pos2) -> (P, Option<usize>, bool, bool) {
        let raw = self.view.to_design(rect, pos);
        for (g, group) in self.cut_wall_order().into_iter().enumerate() {
            if let Some(&u) = group.iter().find(|&&i| {
                let b = crate::app::shape_bounds(&self.doc.shapes[i]);
                raw.x >= b.min.x
                    && raw.x <= b.max.x
                    && raw.y >= b.min.y
                    && raw.y <= b.max.y
                    && self.cut_wall_area(i).is_some_and(|(rings, rule)| point_inside(&rings, rule, raw))
            }) {
                let (q, owner) = self.cut_wall_snap(rect, pos, Some(u));
                return if owner.is_some() { (q, Some(u), true, g == 0) } else { (raw, Some(u), false, g == 0) };
            }
            if let (q, Some(o)) = self.cut_wall_snap_among(rect, pos, &group) {
                return (q, Some(o), true, g == 0);
            }
        }
        (raw, None, false, false)
    }

    /// The shapes these tools work on whose edge runs within reach of `q`
    /// (design units), topmost first.
    fn cut_wall_edges_at(&self, q: P) -> Vec<usize> {
        let px = self.view.scale as f64 / 10.0;
        let reach = REACH as f64 / px.max(1e-9);
        (0..self.doc.shapes.len())
            .rev()
            .filter(|&i| {
                let b = crate::app::shape_bounds(&self.doc.shapes[i]);
                q.x >= b.min.x - reach
                    && q.x <= b.max.x + reach
                    && q.y >= b.min.y - reach
                    && q.y <= b.max.y + reach
                    && self.cut_wall_can(i)
                    && self.cut_wall_area(i).is_some_and(|(rings, _)| {
                        rings.iter().any(|r| {
                            let n = r.len();
                            (0..n).any(|k| nearest_on(q, r[k], r[(k + 1) % n]).dist(q) <= reach)
                        })
                    })
            })
            .collect()
    }

    /// The target's index, if the path being clicked has one still there.
    /// (Settled by the second click: none yet.)
    fn cut_wall_target(&self) -> Option<usize> {
        let uid = self.view_tools.cut_wall.target?;
        self.doc.shapes.iter().position(|s| s.uid == uid)
    }

    /// Canvas input and drawing for Cut and Wall.
    pub fn cut_wall_canvas(
        &mut self,
        ui: &egui::Ui,
        resp: &egui::Response,
        painter: &egui::Painter,
        rect: Rect,
    ) {
        let cut = self.tool == Tool::Cut;
        let ink = if cut { CUT_INK } else { WALL_INK };
        self.want_cursor(Glyph::Cross(Some(if cut { Icon::Knife } else { Icon::Split })));
        // (The shape it was on gone, by undo or otherwise: start again.)
        let target = self.cut_wall_target();
        let started = !self.view_tools.cut_wall.pts.is_empty();
        let pending = started && (self.view_tools.cut_wall.pending || !self.view_tools.cut_wall.cands.is_empty());
        if target.is_none() && started && !pending {
            self.view_tools.cut_wall.clear();
        }
        let started = !self.view_tools.cut_wall.pts.is_empty();
        let hover = resp.hover_pos();
        let snap = if started { hover.map(|h| self.cut_wall_snap(rect, h, if pending { None } else { target })) } else { None };
        // The shape it works on: the target, or before the first click the
        // one it would be.
        let first = if !started { hover.map(|h| self.cut_wall_first(rect, h)) } else { None };
        let shown = target.or(first.and_then(|f| f.1));
        let snap = match first {
            Some((q, t, on, _)) => Some((q, if on { t } else { None })),
            None => snap,
        };
        let to_s = |p: P| self.view.to_screen(rect, p);
        if let Some(i) = shown
            && let Some((rings, _)) = self.cut_wall_area(i)
        {
            for r in &rings {
                let pts: Vec<Pos2> = r.iter().map(|&p| to_s(p)).collect();
                if pts.len() >= 2 {
                    painter.add(egui::Shape::closed_line(pts, Stroke::new(1.5, ink.gamma_multiply(0.7))));
                }
            }
        }
        // Wall: the walls already there, on the shape in hand.
        if !cut {
            let on: Vec<usize> = match shown {
                Some(i) => vec![i],
                None => self.sel_indices(),
            };
            for i in on {
                for l in self.doc.shapes[i].params.splits.iter().flatten() {
                    let (a, b) = (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0));
                    painter.line_segment([to_s(a), to_s(b)], Stroke::new(2.5, WALL_INK));
                }
            }
        }
        // The path so far, and on to the pointer.
        let pts: Vec<Pos2> = self.view_tools.cut_wall.pts.iter().map(|&p| to_s(p)).collect();
        let first_hot = pts.len() >= 3 && hover.is_some_and(|h| pts[0].distance(h) <= REACH);
        if pts.len() >= 2 {
            painter.add(egui::Shape::line(pts.clone(), Stroke::new(2.5, ink)));
        }
        if let (Some(&last), Some((q, _))) = (pts.last(), snap) {
            let to = if first_hot { pts[0] } else { to_s(q) };
            painter.line_segment([last, to], Stroke::new(1.5, ink.gamma_multiply(0.8)));
        }
        for (k, &p) in pts.iter().enumerate() {
            if k == 0 && first_hot {
                painter.circle_filled(p, 7.0, Color32::WHITE);
                painter.circle_stroke(p, 7.0, Stroke::new(2.5, ink));
            } else {
                painter.circle_filled(p, 4.0, ink);
            }
        }
        if !first_hot && let Some((q, Some(_))) = snap {
            let at = to_s(q);
            painter.circle_filled(at, 5.0, Color32::WHITE);
            painter.circle_stroke(at, 5.0, Stroke::new(2.0, ink));
        }
        if hover.is_some() || !pts.is_empty() {
            ui.ctx().request_repaint();
        }
        if resp.clicked()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            self.cut_wall_click(rect, pos);
        }
        self.hud(
            painter,
            rect,
            match (cut, self.view_tools.cut_wall.pts.is_empty()) {
                (true, true) => tr("Cut: click on a shape's edge, then points across it · end on the far edge to cut, or on the first point to cut a piece out"),
                (false, true) => tr("Wall: click on a shape's edge, then points across it · end on an edge, or on the first point for a wall all round"),
                _ => tr("Click the next point · the far edge or the first point ends it · Return ends here · Backspace takes a point back · Esc cancels"),
            },
        );
    }

    /// A click with Cut or Wall at `pos`: the path's first point (picking
    /// the shape), or its next, which may end it.
    fn cut_wall_click(&mut self, rect: Rect, pos: Pos2) {
        let px = self.view.scale as f64 / 10.0;
        let target = self.cut_wall_target();
        let cw = &self.view_tools.cut_wall;
        if cw.pts.is_empty() || (target.is_none() && !cw.pending && cw.cands.is_empty()) {
            // The first point: on a shape selected, else the shape whose
            // edge it's on or the topmost one under it (sewn filled shapes,
            // then lines, then Don't Stitch); never one hidden. Off every
            // shape (or, with shapes selected, off them), the second click
            // settles which: the one the line runs into.
            let (q, t, on_edge, on_sel) = self.cut_wall_first(rect, pos);
            let sel: Vec<usize> = self.cut_wall_order().swap_remove(0);
            let mut cands: Vec<usize> = if on_edge {
                self.cut_wall_edges_at(q).into_iter().map(|i| self.doc.shapes[i].uid).collect()
            } else {
                Vec::new()
            };
            // (On a shape selected: only the selected ones sharing that
            // edge are in question.)
            if on_sel {
                cands.retain(|u| sel.iter().any(|&i| self.doc.shapes[i].uid == *u));
            }
            if cands.len() < 2 {
                cands.clear();
            }
            if !on_sel && !sel.is_empty() {
                let mut first: Vec<usize> = sel.iter().map(|&i| self.doc.shapes[i].uid).collect();
                first.extend(cands);
                first.extend(t.map(|i| self.doc.shapes[i].uid));
                cands = first;
            }
            self.view_tools.cut_wall = CutWall {
                pts: vec![q],
                target: t.map(|i| self.doc.shapes[i].uid),
                first_on_edge: on_edge,
                cands,
                pending: t.is_none(),
            };
            self.status = tr("Click the next point.").into();
            return;
        }
        let first = self.view_tools.cut_wall.pts[0];
        // The second click settles the shape, when the first left it open:
        // the first choice the line runs into from there, else the one the
        // first click was on, else (off every shape) any it runs into.
        let t = if self.view_tools.cut_wall.pts.len() == 1
            && (self.view_tools.cut_wall.pending || !self.view_tools.cut_wall.cands.is_empty())
        {
            let to = self.view.to_design(rect, pos);
            let cands = std::mem::take(&mut self.view_tools.cut_wall.cands);
            self.view_tools.cut_wall.pending = false;
            let into = cands
                .iter()
                .filter_map(|u| self.doc.shapes.iter().position(|s| s.uid == *u))
                .find(|&i| self.cut_wall_enters(i, first, to))
                .or(target)
                .or_else(|| self.cut_wall_order().concat().into_iter().find(|&i| self.cut_wall_enters(i, first, to)));
            match into {
                Some(i) => {
                    self.view_tools.cut_wall.target = Some(self.doc.shapes[i].uid);
                    i
                }
                None => {
                    self.view_tools.cut_wall.clear();
                    self.status = tr("Start on a shape (inside it, or on its edge).").into();
                    return;
                }
            }
        } else {
            match target {
                Some(t) => t,
                None => {
                    self.view_tools.cut_wall.clear();
                    return;
                }
            }
        };
        if self.view_tools.cut_wall.pts.len() >= 3 && self.view.to_screen(rect, first).distance(pos) <= REACH {
            self.finish_cut_wall(true);
            return;
        }
        let (q, owner) = self.cut_wall_snap(rect, pos, Some(t));
        let q = if owner.is_some() { q } else { self.view.to_design(rect, pos) };
        // (Snapped onto a corner, the line from the last point would miss
        // the shape where, onto the edge under the click, it goes across:
        // the edge, where she clicked.)
        let last = *self.view_tools.cut_wall.pts.last().unwrap_or(&first);
        let q = match self.cut_wall_snap_with(rect, pos, &[t], false) {
            (e, Some(_)) if owner.is_some() && !self.cut_wall_enters(t, last, q) && self.cut_wall_enters(t, last, e) => e,
            _ => q,
        };
        if self.view_tools.cut_wall.pts.last().is_some_and(|l| l.dist(q) * px < 2.0) {
            return;
        }
        self.view_tools.cut_wall.pts.push(q);
        // On the edge again (or off the shape), having gone inside or
        // across from its edge (or from off it): it's done. (Along each
        // segment, not only its middle: across a shape with a hole, the
        // middle may be in the hole.)
        let went_in = self.cut_wall_area(t).is_some_and(|(rings, rule)| {
            let pts = &self.view_tools.cut_wall.pts;
            pts.windows(2).any(|w| segment_enters(&rings, rule, w[0], w[1]))
                || pts[1..pts.len() - 1].iter().any(|&p| point_inside(&rings, rule, p))
        });
        // (Within two screen points of the edge is on it.)
        let tol = 2.0 / px.max(1e-9);
        let out = |p: P| !self.cut_wall_deep(t, p, tol);
        if (owner == Some(t) || out(q)) && out(first) && went_in {
            self.finish_cut_wall(false);
        } else {
            self.status = tr("Point added. End on the far edge, or on the first point; Return ends here.").into();
        }
    }

    /// End the path: open (`closed` false) or a loop. Cut cuts, Wall adds
    /// the wall. Done, the path goes; if nothing could be done, it stays,
    /// to add to.
    fn finish_cut_wall(&mut self, closed: bool) {
        let Some(t) = self.cut_wall_target() else {
            self.view_tools.cut_wall.clear();
            return;
        };
        let pts = self.view_tools.cut_wall.pts.clone();
        if pts.len() < if closed { 3 } else { 2 } {
            self.status = tr("Click at least two points across the shape.").into();
            return;
        }
        let done = if self.tool == Tool::Cut {
            self.finish_cut(t, &pts, closed)
        } else {
            self.finish_wall(t, &pts, closed)
        };
        if done {
            self.view_tools.cut_wall.clear();
        }
    }

    /// Cut along `pts`: the shape `t` (and the other shapes selected, when
    /// several are, that the path crosses). One undo step.
    fn finish_cut(&mut self, t: usize, pts: &[P], closed: bool) -> bool {
        let built = self.doc.shapes[t].params.rails.is_some();
        if built && closed {
            self.status = tr("A loop cuts filled shapes: cut a satin with a line across it.").into();
            return false;
        }
        if built {
            let path = reach_past(pts, CUT_REACH);
            let (a, b) = (path[0], path[path.len() - 1]);
            let mut made = None;
            let r = self.structural(|d| {
                made = Some(cut_built_satin(d, t, a, b)?);
                Ok(())
            });
            return match (r, made) {
                (Ok(()), Some((first, second))) => {
                    self.select_index(Some(second));
                    self.status = if first == second {
                        tr("Cut: the ring opened here, one satin starting and ending on your line.").into()
                    } else {
                        trn!("Cut into {n} object.", "Cut into {n} objects.", n = 2)
                    };
                    true
                }
                _ => {
                    self.status = tr("The line has to go from edge to edge across the shape.").into();
                    false
                }
            };
        }
        if self.cut_wall_line(t) {
            if closed {
                self.status = tr("The line has to go from edge to edge across the shape.").into();
                return false;
            }
            let mut pieces = Vec::new();
            return match self.structural(|d| {
                pieces = d.cut_line_along(t, &reach_past(pts, CUT_REACH))?;
                Ok(())
            }) {
                Ok(()) => {
                    self.set_selection(&pieces);
                    self.status = trn!("Cut into {n} object.", "Cut into {n} objects.", n = pieces.len());
                    true
                }
                Err(_) => {
                    self.status = tr("The line has to go from edge to edge across the shape.").into();
                    false
                }
            };
        }
        let mut targets = vec![t];
        let sel = self.sel_indices();
        if sel.len() >= 2 {
            targets.extend(sel.into_iter().filter(|&i| i != t && self.cut_wall_tier(i).is_some() && self.doc.builds(i)));
        }
        if closed {
            let mut got = (Vec::new(), Vec::new());
            match self.structural(|d| {
                got = d.cut_out(&targets, pts)?;
                Ok(())
            }) {
                Ok(()) => {
                    let n = got.0.len() + got.1.len();
                    self.set_selection(&got.0);
                    self.status = trn!("Cut into {n} object.", "Cut into {n} objects.", n = n);
                    true
                }
                Err(_) => {
                    self.status = tr("The loop has to go round part of the shape.").into();
                    false
                }
            }
        } else {
            let uids: Vec<usize> = targets.iter().map(|&i| self.doc.shapes[i].uid).collect();
            let mut pieces = Vec::new();
            match self.structural(|d| {
                // (Each shape exactly where it can be; else the Knife.)
                let mut made = Vec::new();
                for u in &uids {
                    if let Some(i) = d.shapes.iter().position(|s| s.uid == *u)
                        && let Ok(got) = d.cut_along(i, pts)
                    {
                        made.extend(got.into_iter().map(|k| d.shapes[k].uid));
                    }
                }
                if made.is_empty() {
                    anyhow::bail!("the cut has to go right across a filled shape");
                }
                pieces = made.iter().filter_map(|u| d.shapes.iter().position(|s| s.uid == *u)).collect();
                Ok(())
            }) {
                Ok(()) => {
                    // The new piece selected: the smaller.
                    let size = |i: usize| self.cut_wall_area(i).map_or(f64::MAX, |(r, rule)| area_size(&r, rule));
                    let small = pieces.iter().copied().min_by(|&a, &b| size(a).total_cmp(&size(b)));
                    self.set_selection(&small.into_iter().collect::<Vec<_>>());
                    self.status = trn!("Cut into {n} object.", "Cut into {n} objects.", n = pieces.len());
                    true
                }
                Err(_) => {
                    self.status = tr("The line has to go from edge to edge across the shape.").into();
                    false
                }
            }
        }
    }

    /// A wall along `pts` in shape `t` (a loop: all the way round). One
    /// undo step.
    fn finish_wall(&mut self, t: usize, pts: &[P], closed: bool) -> bool {
        let mut segs: Vec<(P, P)> = pts.windows(2).map(|w| (w[0], w[1])).collect();
        if closed {
            segs.push((pts[pts.len() - 1], pts[0]));
        } else if let Some(n) = segs.len().checked_sub(1) {
            // (Ends clicked off the shape: brought back to where the wall
            // meets its outline.)
            segs[0].0 = self.doc.clip_to_outline(t, segs[0].0, segs[0].1).0;
            segs[n].1 = self.doc.clip_to_outline(t, segs[n].0, segs[n].1).1;
        }
        segs.retain(|(a, b)| a.dist(*b) >= 1.0);
        let across = segs.iter().any(|(a, b)| self.cut_wall_enters(t, *a, *b));
        if !across {
            self.status = tr("Draw the wall across the shape.").into();
            return false;
        }
        let uid = self.doc.shapes[t].uid;
        match self.structural(|d| {
            for (a, b) in &segs {
                d.add_split(t, *a, *b)?;
            }
            Ok(())
        }) {
            Ok(()) => {
                if let Some(i) = self.doc.shapes.iter().position(|s| s.uid == uid) {
                    self.set_selection(&[i]);
                }
                self.status = if closed {
                    tr("Wall added all the way round: the inside fills on its own.").into()
                } else {
                    tr("Wall added").into()
                };
                true
            }
            Err(e) => {
                self.status = format!("{e:#}");
                false
            }
        }
    }

    /// Return, Backspace and Escape while a path is being clicked with Cut
    /// or Wall. Whether a key was used.
    pub fn cut_wall_keys(&mut self, ctx: &egui::Context) -> bool {
        if !matches!(self.tool, Tool::Cut | Tool::Wall)
            || ctx.egui_wants_keyboard_input()
            || self.view_tools.cut_wall.pts.is_empty()
        {
            return false;
        }
        let (enter, back, esc) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, Key::Enter),
                i.consume_key(egui::Modifiers::NONE, Key::Backspace)
                    || i.consume_key(egui::Modifiers::NONE, Key::Delete),
                i.consume_key(egui::Modifiers::NONE, Key::Escape),
            )
        });
        if esc {
            self.view_tools.cut_wall.clear();
            self.status = tr("Let go: nothing done. Click to start again (Escape again leaves the tool).").into();
            return true;
        }
        if back {
            self.view_tools.cut_wall.pts.pop();
            if self.view_tools.cut_wall.pts.is_empty() {
                self.view_tools.cut_wall.clear();
            }
            self.status = tr("Point taken back.").into();
            return true;
        }
        if enter {
            self.finish_cut_wall(false);
            return true;
        }
        false
    }
}
