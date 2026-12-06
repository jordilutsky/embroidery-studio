//! Hand-built satin, as in the rail tool Jordi works from: a two-rail
//! satin's rails (pink) and its rungs (blue, a red dot where each meets
//! the first rail and a green dot where it meets the second). The stitches
//! tilt to each rung and blend between one and the next.
//!
//! - Rails (N): click a point on one rail, then on the other: a rung there.
//! - Angle lines (Z): drag a rung's dot along its rail; click a rail to add
//!   a rung there (across to the nearest point of the other rail);
//!   Option-click a rung to take it away.
//!
//! - Shift+N, and Split (Y): click a point on one rail, then on the other:
//!   the satin is cut across along that line, two satins each ending on it
//!   (a rung of both). Y splits a sharp point; Shift+N, twice, marks where
//!   a crossing's back stroke stops and starts again. Each cut lets go, for
//!   the next pair.
//!
//! On an automatic satin both show its pieces: click one to take it over
//! by hand first (Manual, O), then work on its rails and rungs.

use crate::app::{Studio, Tool};
use crate::cursors::Glyph;
use crate::icons::Icon;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use zigzag::bezier::{Anchor, BezPath, SubPath, cubic_at, hit_segment};
use zigzag::geom::P;
use zigzag::i18n::tr;
use zigzag::trn;

/// How near (screen points) the pointer must be to take a dot or a rail.
const REACH: f32 = 9.0;
const RAIL: Color32 = Color32::from_rgb(236, 72, 153);
/// The start dot's green.
const START: Color32 = Color32::from_rgb(52, 199, 89);
/// Split lines (Y, Shift+N): orange, where they were drawn.
/// Split lines and walls: bright green, apart from the pink outline and
/// the yellow travel lines.
const SPLIT: Color32 = Color32::from_rgb(0, 200, 80);
/// How near (screen px) a wall is to be pointed at: easy to hit.
const WALL_REACH: f32 = 10.0;
/// A cut line (Shift+Y, or a wall Shift-clicked): pink.
const CUT: Color32 = Color32::from_rgb(255, 60, 170);
const RUNG: Color32 = Color32::from_rgb(37, 99, 235);
/// An angle line's end: purple (not the red and green of a start and end).
const ANGLE_DOT: Color32 = Color32::from_rgb(160, 90, 230);

/// The selected two-rail satin: its object, its outline, and which of its
/// subpaths are the rails (from 0).
struct Railed {
    i: usize,
    path: BezPath,
    a: usize,
    b: usize,
}

/// Where on a rail: the point, and which rail (0: the first).
#[derive(Clone, Copy, Debug)]
pub struct RailPoint {
    pub at: P,
    pub rail: usize,
}

impl Railed {
    fn rungs(&self) -> impl Iterator<Item = (usize, &SubPath)> {
        self.path
            .iter()
            .enumerate()
            .filter(move |(s, sp)| *s != self.a && *s != self.b && sp.anchors.len() >= 2)
    }

    /// The point on rail `which` (its subpath) nearest `q`, within `tol`.
    fn on_rail(&self, which: usize, q: P, tol: f64) -> Option<P> {
        let one: BezPath = vec![self.path.get(which)?.clone()];
        let (_, a, t) = hit_segment(&one, q, tol)?;
        let sp = &one[0];
        let b = if a + 1 < sp.anchors.len() { a + 1 } else { 0 };
        Some(cubic_at(&sp.cubic(a, b), t))
    }

    /// Rung `s`'s end on the first rail and on the second.
    fn ends(&self, s: usize) -> Option<(P, P)> {
        let sp = self.path.get(s)?;
        let (p0, p1) = (sp.anchors.first()?.p, sp.anchors.last()?.p);
        let d = |q: P, rail: usize| self.on_rail(rail, q, f64::INFINITY).map_or(f64::INFINITY, |r| r.dist(q));
        Some(if d(p0, self.a) + d(p1, self.b) <= d(p1, self.a) + d(p0, self.b) {
            (p0, p1)
        } else {
            (p1, p0)
        })
    }
}

fn rung(p: P, q: P) -> SubPath {
    SubPath { anchors: vec![Anchor::corner(p), Anchor::corner(q)], closed: false }
}

impl Studio {
    /// The selected object, when it's a two-rail satin.
    fn railed(&self) -> Option<Railed> {
        let i = self.sel_index()?;
        let (a, b) = self.doc.shapes.get(i)?.params.rails?;
        let path = self.doc.edit_path(i).ok()?;
        let (a, b) = (a as usize - 1, b as usize - 1);
        (a < path.len() && b < path.len() && a != b).then_some(Railed { i, path, a, b })
    }

    /// Canvas input and drawing for Rails (N, `adding`) and Angle lines (Z).
    pub fn rails_canvas(
        &mut self,
        ui: &egui::Ui,
        resp: &egui::Response,
        painter: &egui::Painter,
        rect: Rect,
    ) {
        self.rails_canvas_inner(ui, resp, painter, rect);
    }

    fn rails_canvas_inner(
        &mut self,
        ui: &egui::Ui,
        resp: &egui::Response,
        painter: &egui::Painter,
        rect: Rect,
    ) {
        let n_tool = self.tool == Tool::Rails;
        self.view_tools.over_rung = false;
        // The artwork's own outlines (the lines the design is drawn in), in
        // blue, under what's built on them.
        self.artwork_outlines(ui, painter, rect);
        self.split_lines(painter, rect);
        self.picked_line_buttons(ui.ctx(), rect);
        // A cut just made: pink a moment, so it's plain where it was cut.
        if let Some(((a, b), when)) = self.view_tools.cut_flash {
            if when.elapsed().as_secs_f32() < 2.0 {
                let ends = [self.view.to_screen(rect, a), self.view.to_screen(rect, b)];
                painter.line_segment(ends, Stroke::new(3.0, CUT));
                ui.ctx().request_repaint();
            } else {
                self.view_tools.cut_flash = None;
            }
        }
        // On a shape started from scratch: N draws angle lines on its
        // outline; Shift+N, and Y, close off a crossing.
        // N: a click on a satin built by hand earlier (not the stroke being
        // built) carries that one on — new angle lines extend it. (While
        // building another, double-click it: a single click is an angle
        // line's end.)
        if n_tool && (resp.double_clicked() || resp.clicked()) && self.carry_on_click(rect, resp) {
            return;
        }
        // N with a group selected (several objects), nothing built yet: a
        // click on a filled shape of it takes just that one (as Cmd+click,
        // as Illustrator's Direct Selection), so N works on the shape she
        // points at — never another one hiding in the group.
        if n_tool
            && resp.clicked()
            && self.sel_indices().len() > 1
            && self.view_tools.scratch_from.is_none()
            && self.view_tools.scratch_rungs.is_empty()
            && let Some(h) = self.hovered
            && !self.scratch_shapes().contains(&h)
            && self.doc.shapes.get(h).is_some_and(|s| matches!(s.geometry, zigzag::svg::Geometry::Fill { .. }))
        {
            self.click_select(h, false, true);
            self.status = tr("This shape picked: N works on it.").into();
            return;
        }
        // Y, Shift+Y: any green wall lights up under the pointer and is
        // easy to click (picked for Delete; with Shift+Y or Shift, a cut).
        if self.tool == Tool::Split && self.wall_click(ui, resp, rect) {
            return;
        }
        // (Shift+Y is Y exactly — the same points, the same look — but the
        // line is pink and, once it lets go, it cuts.)
        // (Y here draws walls snapped onto the outline, as before.)
        if n_tool || self.tool == Tool::Split {
            let srcs = self.scratch_shapes();
            if !srcs.is_empty() {
                self.scratch_canvas(ui, resp, painter, rect, &srcs, self.tool == Tool::Split);
                return;
            }
        }
        // Cutting across, not adding a rung: Split, or Rails with Shift.
        let cutting = self.tool == Tool::Split || (n_tool && ui.input(|i| i.modifiers.shift));
        // Y or Shift+N on a traced (filled) satin: a line from one of its
        // points to another, cut along before it's cut into columns.
        // (The traced satin selected, or else the one under the pointer, or
        // the one a line's being drawn on.)
        // (Shift+Y cuts any filled shape; Y splits a satin.)
        let any_fill = self.tool == Tool::Split || self.view_tools.split_trim;
        let filled_satin = |s: &zigzag::svg::Shape| {
            (s.params.kind == Some(zigzag::params::Kind::Satin) || any_fill)
                && s.params.rails.is_none()
                && matches!(s.geometry, zigzag::svg::Geometry::Fill { .. })
        };
        let reach = REACH as f64 / (self.view.scale as f64 / 10.0);
        // (Where the pointer is: hovering, or the click itself — the first
        // click on a shape counts even before it's known to be hovered.)
        let pointer = resp
            .hover_pos()
            .or(resp.interact_pointer_pos())
            .or_else(|| ui.input(|i| i.pointer.latest_pos()).filter(|p| rect.contains(*p)));
        let under = pointer.map(|q| self.view.to_design(rect, q)).and_then(|at| {
            (0..self.doc.shapes.len())
                .rev()
                .find(|&k| {
                    filled_satin(&self.doc.shapes[k])
                        && zigzag::checks::satin_area(&self.doc.shapes[k])
                            .is_some_and(|(rings, rule)| zigzag::geom::point_inside(&rings, rule, at))
                })
                // (Or just outside one, on its edge: a line starts there.)
                .or_else(|| {
                    (0..self.doc.shapes.len()).rev().find(|&k| {
                        filled_satin(&self.doc.shapes[k])
                            && zigzag::checks::satin_area(&self.doc.shapes[k]).is_some_and(|(rings, _)| {
                                rings.iter().any(|r| {
                                    let n = r.len();
                                    (0..n).any(|j| {
                                        let (a, b) = (r[j], r[(j + 1) % n]);
                                        let ab = b - a;
                                        let l2 = ab.x * ab.x + ab.y * ab.y;
                                        let t = if l2 > 0.0 { (((at - a).x * ab.x + (at - a).y * ab.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
                                        (a + ab * t).dist(at) <= reach
                                    })
                                })
                            })
                    })
                })
        });
        // A satin built by hand selected, or on top under the pointer: Y and
        // Shift+Y work on IT (rail to rail), never on the shape it was built
        // on beneath (her pump-jack head, Dec 5).
        let built_here = self.sel_index().is_some_and(|i| self.doc.shapes.get(i).is_some_and(|s| s.params.rails.is_some()))
            || pointer.map(|q| self.view.to_design(rect, q)).is_some_and(|at| {
                (0..self.doc.shapes.len())
                    .rev()
                    .find(|&k| {
                        let s = &self.doc.shapes[k];
                        !s.params.hidden()
                            && zigzag::checks::satin_area(s).is_some_and(|(rings, rule)| zigzag::geom::point_inside(&rings, rule, at))
                    })
                    .is_some_and(|k| self.doc.shapes[k].params.rails.is_some())
            });
        let under = if built_here && self.view_tools.split_on.is_none() { None } else { under };
        let cut_on = self
            .view_tools
            .split_on
            .and_then(|u| self.doc.shapes.iter().position(|s| s.uid == u))
            .filter(|&k| self.doc.shapes.get(k).is_some_and(filled_satin))
            .or(self.sel_index().filter(|&i| self.doc.shapes.get(i).is_some_and(filled_satin)))
            // (Whatever's selected: the satin under the pointer, so its
            // split lines light up and Delete takes them away.)
            .or(under);
        // Y over a satin built by hand, with nothing else under the
        // pointer: that satin taken up, and this click is its line's first
        // point.
        if self.tool == Tool::Split
            && cut_on.is_none()
            && self.railed().is_none()
            && resp.clicked()
            && let Some(at) = resp.interact_pointer_pos().map(|q| self.view.to_design(rect, q))
            && let Some(k) = (0..self.doc.shapes.len()).rev().find(|&k| {
                let s = &self.doc.shapes[k];
                s.params.rails.is_some()
                    && !s.params.hidden()
                    && zigzag::checks::satin_area(s).is_some_and(|(rings, rule)| zigzag::geom::point_inside(&rings, rule, at))
            })
        {
            self.select_index(Some(k));
        }
        if cutting
            && self.railed().is_none()
            && let Some(i) = cut_on
        {
            self.split_canvas(ui, resp, painter, rect, i);
            return;
        }
        // Y, Shift+Y across a line (running stitch, an outline): cut there.
        if self.tool == Tool::Split && self.railed().is_none() && self.line_cut_canvas(ui, resp, painter, rect, pointer) {
            return;
        }
        // Shift+N with no satin selected: draw rail lines (outside edges)
        // point to point; N with no satin selected: rail line to rail line
        // makes a satin between them.
        let on_satin = self.sel_index().is_some_and(|i| {
            self.doc.shapes.get(i).is_some_and(|s| s.params.kind == Some(zigzag::params::Kind::Satin))
        });
        // N or Z on a traced satin: its own rails and angle lines (the
        // purple ones), to change straight away. The one selected, or else
        // the one under the pointer: no selecting first.
        let traced = |s: &zigzag::svg::Shape| {
            s.params.kind == Some(zigzag::params::Kind::Satin)
                && s.params.rails.is_none()
                && matches!(s.geometry, zigzag::svg::Geometry::Fill { .. })
        };
        let target = self.sel_index().filter(|&i| self.doc.shapes.get(i).is_some_and(traced)).or_else(|| {
            if self.sel_index().is_some() {
                return None;
            }
            let at = resp.hover_pos().map(|q| self.view.to_design(rect, q))?;
            // (A satin built by hand on top, under the pointer: that's
            // the one — not the shape it was taken over from, beneath.)
            // (On an edge shared with a traced satin beside it, the one
            // built by hand wins: it's the one she's working on.)
            // (Clicked inside a traced satin, away from any built one's
            // edge: that traced one, as before.)
            let built = |near: bool| {
                (0..self.doc.shapes.len()).any(|k| {
                    let s = &self.doc.shapes[k];
                    s.params.rails.is_some()
                        && !s.params.hidden()
                        && zigzag::checks::satin_area(s).is_some_and(|(rings, rule)| {
                            zigzag::geom::point_inside(&rings, rule, at) || near && near_rings(&rings, at, reach)
                        })
                })
            };
            let in_traced = (0..self.doc.shapes.len()).any(|k| {
                traced(&self.doc.shapes[k])
                    && zigzag::checks::satin_area(&self.doc.shapes[k])
                        .is_some_and(|(rings, rule)| zigzag::geom::point_inside(&rings, rule, at) && !near_rings(&rings, at, reach))
            });
            if built(false) || (!in_traced && built(true)) {
                return None;
            }
            (0..self.doc.shapes.len())
                .rev()
                .find(|&k| {
                    traced(&self.doc.shapes[k])
                        && zigzag::checks::satin_area(&self.doc.shapes[k])
                            .is_some_and(|(rings, rule)| zigzag::geom::point_inside(&rings, rule, at))
                })
                // (Or on its edge, just outside: its rail is clicked there.)
                .or_else(|| {
                    (0..self.doc.shapes.len()).rev().find(|&k| {
                        traced(&self.doc.shapes[k])
                            && zigzag::checks::satin_area(&self.doc.shapes[k]).is_some_and(|(rings, _)| near_rings(&rings, at, reach))
                    })
                })
        });
        // Z over a satin built by hand, nothing selected: that satin taken
        // up, and this click goes on to it.
        if self.tool == Tool::AngleLines
            && target.is_none()
            && self.railed().is_none()
            && resp.clicked()
            && let Some(at) = resp.interact_pointer_pos().map(|q| self.view.to_design(rect, q))
            && let Some(k) = (0..self.doc.shapes.len()).rev().find(|&k| {
                let s = &self.doc.shapes[k];
                s.params.rails.is_some()
                    && !s.params.hidden()
                    && zigzag::checks::satin_area(s).is_some_and(|(rings, rule)| zigzag::geom::point_inside(&rings, rule, at) || near_rings(&rings, at, reach))
            })
        {
            self.select_index(Some(k));
        }
        // N, nothing selected, a click inside a satin built from scratch:
        // back into it, to add angle lines (as with it selected) — not a
        // rail line started on top of it.
        if n_tool
            && !cutting
            && self.sel_indices().is_empty()
            && resp.clicked()
            && let Some(at) = resp.interact_pointer_pos().map(|q| self.view.to_design(rect, q))
            && let Some(k) = (0..self.doc.shapes.len()).rev().find(|&k| {
                let s = &self.doc.shapes[k];
                s.params.rails.is_some()
                    && s.id.contains("scratch")
                    && !s.params.hidden()
                    && zigzag::checks::satin_area(s).is_some_and(|(rings, rule)| zigzag::geom::point_inside(&rings, rule, at))
            })
            && self.carry_on_stroke(k)
        {
            return;
        }
        if self.tool == Tool::Rails && !on_satin && (cutting || target.is_none()) {
            self.free_rails_canvas(ui, resp, painter, rect, cutting);
            return;
        }
        // N on an automatic satin: nothing worked out (it can take a
        // while on a big traced shape) till "Edit the automatic satin" is
        // picked in the pop-up; Z, straight away.
        let target = target.filter(|&i| !n_tool || self.view_tools.edit_auto == self.doc.shapes.get(i).map(|s| s.uid));
        if n_tool && !cutting && self.railed().is_none() && target.is_none() {
            return;
        }
        if !cutting
            && self.railed().is_none()
            && let Some(i) = target
        {
            self.auto_rails_canvas(ui, resp, painter, rect, i, n_tool);
            return;
        }
        let Some(r) = self.railed() else {
            // An automatic satin: its pieces, to take one over first.
            self.view_tools.rail_from = None;
            self.manual_canvas(ui, resp, painter, rect);
            if self.tool != Tool::Manual && self.railed().is_none() && resp.hovered() {
                self.status = tr("Click a piece to work on its rails and angle lines by hand.").into();
            }
            return;
        };
        self.want_cursor(Glyph::Cross(Some(if cutting {
            Icon::Split
        } else if n_tool {
            Icon::Rails
        } else {
            Icon::AngleLines
        })));
        let px = self.view.scale as f64 / 10.0;
        let tol = REACH as f64 / px;
        let to_s = |q: P| self.view.to_screen(rect, q);
        let to_d = |s: Pos2| self.view.to_design(rect, s);
        let p = crate::theme::pal(ui.ctx());
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.view_tools.rail_from = None;
            self.view_tools.rung_drag = None;
        }

        // The rails, and the rungs across them.
        for s in [r.a, r.b] {
            for (x, y) in r.path[s].segments() {
                let pts: Vec<Pos2> = zigzag::bezier::sample(&r.path[s].cubic(x, y), 16).into_iter().map(to_s).collect();
                painter.add(egui::Shape::line(pts, Stroke::new(2.0, RAIL)));
            }
        }
        let hover = resp.hover_pos();
        // (A drag is only known once the pointer has gone a few pixels:
        // what it grabbed is what was under the press, not under it now.)
        let grab = if resp.drag_started() { ui.input(|i| i.pointer.press_origin()).or(hover) } else { hover };
        let mut hot_end: Option<(usize, bool)> = None;
        let mut hot_rung: Option<usize> = None;
        for (s, _) in r.rungs() {
            let Some((ea, eb)) = r.ends(s) else { continue };
            let (sa, sb) = (to_s(ea), to_s(eb));
            if let Some(h) = grab {
                if h.distance(sa) <= REACH {
                    hot_end = Some((s, true));
                } else if h.distance(sb) <= REACH {
                    hot_end = Some((s, false));
                } else if seg_dist(h, sa, sb) <= 6.0 {
                    hot_rung = Some(s);
                }
            }
            let lit = hot_rung == Some(s) || hot_end.is_some_and(|e| e.0 == s);
            painter.line_segment([sa, sb], Stroke::new(if lit { 3.0 } else { 1.8 }, RUNG));
            for q in [sa, sb] {
                painter.circle_filled(q, if lit { 5.5 } else { 4.0 }, ANGLE_DOT);
            }
        }

        self.view_tools.over_rung = hot_rung.is_some() || hot_end.is_some();
        // After a rung was made a cut: which end the new piece starts at.
        if self.view_tools.pick_start == Some(self.doc.shapes[r.i].uid) {
            if let Some((a, b)) = self.piece_span(r.i) {
                for q in [a, b] {
                    let near = hover.is_some_and(|h| h.distance(to_s(q)) <= 14.0);
                    painter.circle_filled(to_s(q), if near { 10.0 } else { 7.5 }, START);
                    painter.circle_stroke(to_s(q), if near { 10.0 } else { 7.5 }, Stroke::new(1.5, Color32::WHITE));
                }
                self.status = tr("Where should this piece start? Click the end for its green start dot.").into();
                if resp.clicked()
                    && let Some(at) = resp.interact_pointer_pos()
                {
                    let q = to_d(at);
                    if q.dist(a).min(q.dist(b)) <= 14.0 / px {
                        self.pick_start_at(r.i, q);
                    }
                }
                return;
            }
            self.view_tools.pick_start = None;
        }
        // Right-click an angle line: it's a cut now (red), the satin split
        // there and the thread trimmed; then where the new piece starts.
        if resp.secondary_clicked()
            && let Some(s) = hot_rung.or(hot_end.map(|e| e.0))
            && let Some((ea, eb)) = r.ends(s)
        {
            self.rung_to_cut(r.i, ea, eb);
            return;
        }

        // N and Z: a rung's dot dragged along its rail.
        if !cutting {
            if resp.drag_started()
                && let Some((s, first)) = hot_end
            {
                self.view_tools.rung_drag = Some((s, first));
            }
            if let Some((s, first)) = self.view_tools.rung_drag {
                let rail = if first { r.a } else { r.b };
                let at = resp.interact_pointer_pos().or(hover).and_then(|q| r.on_rail(rail, to_d(q), f64::INFINITY));
                if let (Some(at), Some((ea, eb))) = (at, r.ends(s)) {
                    let (na, nb) = if first { (at, eb) } else { (ea, at) };
                    painter.line_segment([to_s(na), to_s(nb)], Stroke::new(3.0, RUNG));
                    if resp.drag_stopped() {
                        self.view_tools.rung_drag = None;
                        let mut path = r.path.clone();
                        path[s] = rung(na, nb);
                        self.set_rails_path(r.i, path, tr("Angle line moved: the stitches follow it."));
                    }
                }
                return;
            }
        }

        if !resp.clicked() {
            // The rung to be, from the first point picked.
            if let (Some(from), Some(h)) = (self.view_tools.rail_from, hover) {
                let c = if cutting { p.error } else { RUNG };
                painter.line_segment([to_s(from.at), h], Stroke::new(if cutting { 2.5 } else { 1.5 }, c));
                painter.circle_filled(to_s(from.at), 4.0, c);
            }
            return;
        }
        let Some(q) = resp.interact_pointer_pos().map(to_d) else { return };
        let alt = ui.input(|i| i.modifiers.alt);
        // Z: Option-click a rung takes it away.
        if !n_tool && !cutting && alt {
            if let Some(s) = hot_rung.or(hot_end.map(|e| e.0)) {
                let mut path = r.path.clone();
                path.remove(s);
                self.set_rails_path(r.i, path, tr("Angle line taken away."));
            }
            return;
        }
        // Z: a click on an angle line picks it (Delete beside it).
        if !n_tool && !cutting {
            self.view_tools.rail_rung_pick = None;
            if let Some(s) = hot_rung
                && let Some(sp) = r.path.get(s)
                && sp.anchors.len() >= 2
            {
                let line = (sp.anchors[0].p, sp.anchors[sp.anchors.len() - 1].p);
                self.view_tools.rail_rung_pick = Some((self.doc.shapes[r.i].uid, line));
                self.view_tools.rail_from = None;
                self.status = tr("Angle line picked: Delete beside it takes it away.").into();
                return;
            }
        }
        let on = |which: usize| r.on_rail(which, q, tol).map(|at| RailPoint { at, rail: which });
        // (Y: a point anywhere in the satin will do; along it, it splits it
        // lengthwise. Elsewhere, a rail.)
        let anywhere = (self.tool == Tool::Split).then_some(RailPoint { at: q, rail: usize::MAX });
        let Some(hit) = on(r.a).or_else(|| on(r.b)).or(anywhere) else {
            self.view_tools.rail_from = None;
            return;
        };
        let other = if hit.rail == r.a { r.b } else { r.a };
        if cutting {
            // Y, Shift+N: one rail, then the other; cut across there.
            match self.view_tools.rail_from {
                // (Both clicks on one rail — the two ends of a satin, say —
                // with the line between them down its middle, off both rails:
                // it's sliced lengthwise, point to point.)
                Some(from)
                    if from.rail != hit.rail
                        || hit.rail == usize::MAX
                        || (self.tool == Tool::Split && from.at.dist(hit.at) > 1.0 && {
                            let mid = (from.at + hit.at) * 0.5;
                            r.on_rail(r.a, mid, tol).is_none()
                                && r.on_rail(r.b, mid, tol).is_none()
                                && (self.doc.line_runs_along(r.i, from.at, hit.at) || self.doc.line_lies_along(r.i, from.at, hit.at))
                        }) =>
                {
                    self.view_tools.rail_from = None;
                    let mut made = None;
                    // Y and Shift+N: each half ends on the line (a mitred
                    // corner). Shift+Y: the thread trimmed there too (the
                    // second half's trim before).
                    let split = self.tool == Tool::Split;
                    let trim = split && self.view_tools.split_trim;
                    // Plain Y only ever draws a wall — it never separates
                    // anything (Shift+Y does). A wall is drawn in a filled
                    // shape: this one's built from lines, so nothing here.
                    if split && !trim {
                        self.status = tr("Y draws walls in filled shapes. Shift+Y splits this one in two there.").into();
                        return;
                    }
                    // (Point to point: a line between two points inside it,
                    // on neither edge, cuts nothing — unless it runs down its
                    // middle, end to end.)
                    let between = |at: P| -> bool {
                        let Some(sr) = zigzag::design::satin_rails(&self.doc.shapes[r.i]).into_iter().find_map(|x| x.ok()) else {
                            return false;
                        };
                        if sr.closed {
                            zigzag::geom::point_inside(&[sr.a.clone(), sr.b.clone()], zigzag::geom::FillRule::EvenOdd, at)
                        } else {
                            let ring: Vec<P> = sr.a.iter().copied().chain(sr.b.iter().rev().copied()).collect();
                            zigzag::geom::point_inside(&[ring], zigzag::geom::FillRule::NonZero, at)
                        }
                    };
                    if from.rail == usize::MAX
                        && hit.rail == usize::MAX
                        && between(from.at)
                        && between(hit.at)
                        && !(self.doc.line_runs_along(r.i, from.at, hit.at) || self.doc.line_lies_along(r.i, from.at, hit.at))
                    {
                        self.status = tr("Nothing cut: click on one edge, then on the other.").into();
                        return;
                    }
                    let done = self.structural(|d| {
                        // (Shift+Y down a too-wide satin's length: two
                        // narrower ones side by side, as Wilcom's knife.)
                        let along = split && (d.line_runs_along(r.i, from.at, hit.at) || d.line_lies_along(r.i, from.at, hit.at));
                        let (x, y) = if along {
                            d.split_lengthwise(r.i, from.at, hit.at)?
                        } else {
                            d.cut_satin(r.i, from.at, hit.at)?
                        };
                        if trim {
                            d.shapes[y].params.trim_before = Some(true);
                        }
                        made = Some((x, y));
                        Ok(())
                    });
                    match (done, made) {
                        (Ok(()), Some((first, second))) => {
                            self.select_index(Some(second));
                            self.status = if first == second {
                                // (A ring cut once: opened there, still one.)
                                tr("Ring opened here: one satin, starting and ending on your line. Cut again to make two.").into()
                            } else if trim {
                                tr("Split and trimmed: two columns, each ending on the line, the thread cut there.").into()
                            } else if split {
                                tr("Split: two columns, each ending on the line. J fuses them back into one run.").into()
                            } else {
                                tr("Rail line drawn across: two satins, each ending on it. Click the next pair.").into()
                            };
                        }
                        (Err(e), _) => self.status = format!("{}: {e}", tr("Couldn't cut it")),
                        _ => {}
                    }
                }
                _ => {
                    self.view_tools.rail_from = Some(hit);
                    self.status = if self.tool == Tool::Split {
                        tr("Now click the other side: across, it's cut in two there; at the far end, it's sliced in half lengthwise.").into()
                    } else {
                        tr("Now click the point on the other rail, where the cut ends.").into()
                    };
                }
            }
        } else if n_tool {
            // N: one rail, then the other.
            match self.view_tools.rail_from {
                Some(from) if from.rail != hit.rail => {
                    self.view_tools.rail_from = None;
                    let mut path = r.path.clone();
                    path.push(rung(from.at, hit.at));
                    self.set_rails_path(r.i, path, tr("Rung added: the satin follows it. Click the next pair."));
                }
                _ => {
                    self.view_tools.rail_from = Some(hit);
                    self.status = tr("Now click the point on the other rail.").into();
                }
            }
        } else if let Some(across) = r.on_rail(other, hit.at, f64::INFINITY) {
            // Z: a click on a rail adds an angle line across from there.
            let mut path = r.path.clone();
            path.push(rung(hit.at, across));
            self.set_rails_path(r.i, path, tr("Angle line added. Drag its dots to tilt it."));
        }
    }

    /// Rails drawn by hand, from nothing. Shift+N: click a point (any path's
    /// point, or a rail line's end), then another: a rail line between them
    /// (from a rail line's end: that line goes on). Lets go after each.
    /// N: click a point on one rail line, then on another: a satin between
    /// them, its first angle line there (the two lines are its rails).
    fn free_rails_canvas(
        &mut self,
        ui: &egui::Ui,
        resp: &egui::Response,
        painter: &egui::Painter,
        rect: Rect,
        drawing: bool,
    ) {
        self.want_cursor(Glyph::Cross(Some(Icon::Rails)));
        let to_s = |q: P| self.view.to_screen(rect, q);
        let to_d = |s: Pos2| self.view.to_design(rect, s);
        let px = self.view.scale as f64 / 10.0;
        let tol = REACH as f64 / px;
        // The rail lines drawn so far.
        let lines: Vec<(usize, BezPath)> = self
            .doc
            .shapes
            .iter()
            .enumerate()
            .filter(|(_, s)| s.params.rail_line == Some(true))
            .filter_map(|(k, _)| Some((k, self.doc.edit_path(k).ok()?)))
            .collect();
        for (_, path) in &lines {
            for sp in path {
                for (x, y) in sp.segments() {
                    let pts: Vec<Pos2> = zigzag::bezier::sample(&sp.cubic(x, y), 12).into_iter().map(to_s).collect();
                    painter.add(egui::Shape::line(pts, Stroke::new(2.5, RAIL)));
                }
            }
        }
        if ui.input(|k| k.key_pressed(egui::Key::Escape)) {
            self.view_tools.rail_draw_from = None;
            self.view_tools.rail_from = None;
        }
        let hover = resp.hover_pos();
        if drawing {
            // Points to draw from and to: every path's points.
            let mut points: Vec<P> = Vec::new();
            for k in 0..self.doc.shapes.len() {
                if let Ok(path) = self.doc.edit_path(k) {
                    points.extend(path.iter().flat_map(|sp| sp.anchors.iter().map(|a| a.p)));
                }
            }
            let near = |pos: Option<Pos2>| -> Option<P> {
                let pos = pos?;
                points
                    .iter()
                    .map(|&q| (to_s(q).distance(pos), q))
                    .filter(|(d, _)| *d <= REACH)
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, q)| q)
            };
            let hot = near(hover);
            if let Some(h) = hot {
                painter.rect_stroke(Rect::from_center_size(to_s(h), egui::Vec2::splat(10.0)), 0.0, Stroke::new(1.5, RAIL), egui::StrokeKind::Inside);
            }
            if let (Some(a), Some(h)) = (self.view_tools.rail_draw_from, hover) {
                painter.line_segment([to_s(a), hot.map_or(h, to_s)], Stroke::new(2.5, RAIL));
            }
            if !resp.clicked() {
                return;
            }
            // (A point, or anywhere: a rail line needn't start on one.)
            let Some(q) = resp.interact_pointer_pos().map(|s| near(Some(s)).unwrap_or(to_d(s))) else { return };
            let Some(a) = self.view_tools.rail_draw_from.take() else {
                self.view_tools.rail_draw_from = Some(q);
                self.status = tr("Rail line: now click where it goes to.").into();
                return;
            };
            if a.dist(q) < 1.0 {
                return;
            }
            // From a rail line's end: that line goes on. Else a new one.
            let goes_on = lines.iter().find_map(|(k, path)| {
                let sp = path.first()?;
                let (s, e) = (sp.anchors.first()?.p, sp.anchors.last()?.p);
                if e.dist(a) < 1.0 {
                    Some((*k, true))
                } else if s.dist(a) < 1.0 {
                    Some((*k, false))
                } else {
                    None
                }
            });
            let color = self.sel_index().and_then(|k| self.doc.shapes.get(k)).map_or([0, 0, 0], |s| s.color);
            let done = self.structural(|d| {
                if let Some((k, at_end)) = goes_on {
                    let mut path = d.edit_path(k)?;
                    if let Some(sp) = path.first_mut() {
                        if at_end {
                            sp.anchors.push(Anchor::corner(q));
                        } else {
                            sp.anchors.insert(0, Anchor::corner(q));
                        }
                    }
                    d.set_path(k, &path)
                } else {
                    let k = d.add_drawing_path(&vec![rung(a, q)], color, zigzag::params::Kind::Skip)?;
                    d.shapes[k].params.rail_line = Some(true);
                    d.sync()
                }
            });
            self.status = match done {
                Ok(()) => tr("Rail line drawn. Click its end to go on, or start another. N: join two rail lines into a satin.").into(),
                Err(e) => format!("{}: {e}", tr("Couldn't draw it")),
            };
            return;
        }
        // N with Option on a filled shape's outline (Don't Stitch, to see
        // just the outline): its edges as rails, the satin between them.
        if resp.clicked()
            && ui.input(|k| k.modifiers.alt)
            && let Some(i) = self.sel_index()
            && matches!(self.doc.shapes.get(i).map(|s| &s.geometry), Some(zigzag::svg::Geometry::Fill { .. }))
            && let Some(q) = resp.interact_pointer_pos().map(to_d)
        {
            let Some(edge) = self.outline_edge(i, q, tol * 2.0) else {
                self.status = tr("Option-click right on the outline's edge.").into();
                return;
            };
            match self.view_tools.edge_first.take() {
                Some(first) => {
                    let mut made = None;
                    match self.structural(|d| {
                        made = Some(d.satin_from_edges(i, &first, &edge)?);
                        Ok(())
                    }) {
                        Ok(()) => {
                            if let Some(k) = made {
                                self.select_index(Some(k));
                            }
                            self.status = tr("Satin made between those two edges. N adds angle lines, Z turns them.").into();
                        }
                        Err(e) => {
                            // (A failed edit adds no undo step: nothing to take back.)
                            self.status = format!("{}: {e}", tr("Couldn't make it"));
                        }
                    }
                }
                None => {
                    self.view_tools.edge_first = Some(edge);
                    self.status = tr("First rail picked. Option-click the edge across from it.").into();
                }
            }
            return;
        }
        if let Some(first) = &self.view_tools.edge_first {
            let pts: Vec<Pos2> = first.iter().map(|&q| to_s(q)).collect();
            painter.add(egui::Shape::line(pts, Stroke::new(4.0, RAIL)));
        }
        // N: a point on one rail line, then on another.
        if let (Some(from), Some(h)) = (self.view_tools.rail_from, hover) {
            painter.line_segment([to_s(from.at), h], Stroke::new(1.5, RUNG));
        }
        if !resp.clicked() {
            if lines.is_empty() && resp.hovered() {
                self.status = tr("Rails: Shift+N to draw rail lines, or select a satin.").into();
            }
            return;
        }
        let Some(q) = resp.interact_pointer_pos().map(to_d) else { return };
        let hit = lines.iter().find_map(|(k, path)| {
            let (_, a, t) = hit_segment(path, q, tol)?;
            let sp = &path[0];
            let b = if a + 1 < sp.anchors.len() { a + 1 } else { 0 };
            Some((*k, cubic_at(&sp.cubic(a, b), t)))
        });
        let Some((k, at)) = hit else {
            self.view_tools.rail_from = None;
            return;
        };
        let uid = self.doc.shapes[k].uid;
        match self.view_tools.rail_from {
            Some(from) if from.rail != uid => {
                self.view_tools.rail_from = None;
                let first_uid = from.rail;
                let mut made = None;
                let done = self.structural(|d| {
                    let find = |d: &zigzag::document::Document, u: usize| {
                        d.shapes.iter().position(|s| s.uid == u).ok_or_else(|| anyhow::anyhow!("lost"))
                    };
                    let (a, b) = (find(d, first_uid)?, find(d, uid)?);
                    let ra = d.edit_path(a)?.into_iter().next().ok_or_else(|| anyhow::anyhow!("empty"))?;
                    let mut rb = d.edit_path(b)?.into_iter().next().ok_or_else(|| anyhow::anyhow!("empty"))?;
                    // The second the same way round as the first.
                    let (a0, a1) = (ra.anchors[0].p, ra.anchors[ra.anchors.len() - 1].p);
                    let (b0, b1) = (rb.anchors[0].p, rb.anchors[rb.anchors.len() - 1].p);
                    if a0.dist(b0) + a1.dist(b1) > a0.dist(b1) + a1.dist(b0) {
                        rb.anchors.reverse();
                        for an in rb.anchors.iter_mut() {
                            std::mem::swap(&mut an.h_in, &mut an.h_out);
                        }
                    }
                    let s = &mut d.shapes[a].params;
                    s.kind = Some(zigzag::params::Kind::Satin);
                    s.rails = Some((1, 2));
                    s.rail_line = None;
                    d.sync()?;
                    let a = find(d, first_uid)?;
                    d.set_path(a, &vec![ra, rb, rung(from.at, at)])?;
                    let b = find(d, uid)?;
                    d.delete(b)?;
                    made = Some(find(d, first_uid)?);
                    Ok(())
                });
                match (done, made) {
                    (Ok(()), Some(n)) => {
                        self.select_index(Some(n));
                        self.status = tr("Satin made between the two rail lines. Keep clicking rail to rail to add angle lines.").into();
                    }
                    (Err(e), _) => {
                        // (A failed edit adds no undo step: nothing to take back.)
                        self.status = format!("{}: {e}", tr("Couldn't make the satin"));
                    }
                    _ => {}
                }
            }
            _ => {
                self.view_tools.rail_from = Some(RailPoint { at, rail: uid });
                self.status = tr("Now click a point on the other rail line.").into();
            }
        }
    }

    /// N and Z on a traced (automatic) satin: the rails and angle lines it
    /// was worked out with (purple, as the canvas shows a selected satin's).
    /// Z: drag an angle line's end along its rail to turn it, or click a
    /// rail to add one. N: click a point on one rail, then the other. The
    /// first change takes that column over by hand (O), its angle lines as
    /// they were, then makes the change: one undo step. The rest stays
    /// automatic.
    fn auto_rails_canvas(
        &mut self,
        ui: &egui::Ui,
        resp: &egui::Response,
        painter: &egui::Painter,
        rect: Rect,
        i: usize,
        n_tool: bool,
    ) {
        self.want_cursor(Glyph::Cross(Some(if n_tool { Icon::Rails } else { Icon::AngleLines })));
        let Some(info) = self.satin_info_shown(i) else {
            self.status = tr("Planning… the rails show in a moment.").into();
            return;
        };
        let held = self.doc.shapes[i].params.held.clone().unwrap_or_default();
        let purple = Color32::from_rgb(200, 120, 255);
        let to_s = |q: P| self.view.to_screen(rect, q);
        let to_d = |s: Pos2| self.view.to_design(rect, s);
        // Each column's rails (by its place among the columns), and the
        // angle lines across them, each to the column it's nearest.
        let columns: Vec<(usize, &(Vec<P>, Vec<P>))> =
            info.rails.iter().enumerate().filter(|(c, _)| !held.contains(c)).collect();
        if columns.is_empty() {
            return;
        }
        let rungs: Vec<(usize, P, P)> = info
            .rungs
            .iter()
            .filter_map(|&(a, b)| {
                let mid = (a + b) * 0.5;
                columns
                    .iter()
                    .map(|(c, (ra, rb))| (near_on(ra, mid).1.min(near_on(rb, mid).1), *c))
                    .min_by(|x, y| x.0.total_cmp(&y.0))
                    .map(|(_, c)| {
                        // (Its end on the column's first rail, then on its second.)
                        let (ra, _) = &info.rails[c];
                        if near_on(ra, a).1 <= near_on(ra, b).1 { (c, a, b) } else { (c, b, a) }
                    })
            })
            .collect();
        if ui.input(|k| k.key_pressed(egui::Key::Escape)) {
            self.view_tools.rail_from = None;
            self.view_tools.auto_rung = None;
        }
        let hover = resp.hover_pos();
        // The rails: pink, as hand-built rails are (the rail tool's look).
        for (_, (ra, rb)) in &columns {
            for rail in [ra, rb] {
                let pts: Vec<Pos2> = rail.iter().map(|&q| to_s(q)).collect();
                painter.add(egui::Shape::line(pts, Stroke::new(2.0, RAIL)));
            }
        }
        // The angle lines, their ends: the one under the pointer lit.
        let mut hot: Option<(usize, bool)> = None;
        // (A drag: what was under the press, not under the pointer now.)
        let grab = if resp.drag_started() { resp.ctx.input(|i| i.pointer.press_origin()).or(hover) } else { hover };
        for (k, &(_, a, b)) in rungs.iter().enumerate() {
            if let Some(h) = grab {
                if h.distance(to_s(a)) <= REACH {
                    hot = Some((k, true));
                } else if h.distance(to_s(b)) <= REACH {
                    hot = Some((k, false));
                }
            }
        }
        for (k, &(_, a, b)) in rungs.iter().enumerate() {
            let lit = hot.is_some_and(|h| h.0 == k);
            painter.line_segment([to_s(a), to_s(b)], Stroke::new(if lit { 3.0 } else { 1.5 }, RUNG));
            for q in [a, b] {
                painter.circle_filled(to_s(q), if lit { 5.5 } else { 4.0 }, ANGLE_DOT);
            }
        }
        // N and Z: an end dragged along its rail (the angle tilts).
        {
            if resp.drag_started()
                && let Some((k, first)) = hot
            {
                self.view_tools.auto_rung = Some((k, first));
            }
            if let Some((k, first)) = self.view_tools.auto_rung {
                let Some(&(c, a, b)) = rungs.get(k) else {
                    self.view_tools.auto_rung = None;
                    return;
                };
                let (ra, rb) = &info.rails[c];
                let rail = if first { ra } else { rb };
                if let Some(at) = resp.interact_pointer_pos().or(hover).map(|q| near_on(rail, to_d(q)).0) {
                    let (na, nb) = if first { (at, b) } else { (a, at) };
                    painter.line_segment([to_s(na), to_s(nb)], Stroke::new(3.0, purple));
                    if resp.drag_stopped() {
                        self.view_tools.auto_rung = None;
                        self.rung_by_hand(i, c, Some((a, b)), (na, nb));
                    }
                }
                return;
            }
        }
        if let Some(first) = &self.view_tools.edge_first {
            let pts: Vec<Pos2> = first.iter().map(|&q| to_s(q)).collect();
            painter.add(egui::Shape::line(pts, Stroke::new(4.0, RAIL)));
        }
        if !resp.clicked() {
            if let (Some(from), Some(h)) = (self.view_tools.rail_from, hover) {
                painter.line_segment([to_s(from.at), h], Stroke::new(1.5, purple));
            }
            return;
        }
        let Some(q) = resp.interact_pointer_pos().map(to_d) else { return };
        let px = self.view.scale as f64 / 10.0;
        let tol = REACH as f64 / px;
        // Z with Option: an angle line clicked is taken away (that column
        // taken over by hand, without it).
        if !n_tool && ui.input(|k| k.modifiers.alt) {
            let at = to_s(q);
            if let Some(&(c, a, b)) = rungs.iter().find(|&&(_, a, b)| seg_dist(at, to_s(a), to_s(b)) <= REACH) {
                self.rung_remove_by_hand(i, c, (a, b));
            }
            return;
        }
        // Z: a click on an angle line picks it (Delete beside it).
        if !n_tool {
            self.view_tools.auto_rung_pick = None;
            let at = to_s(q);
            if let Some(&(c, a, b)) = rungs.iter().find(|&&(_, a, b)| seg_dist(at, to_s(a), to_s(b)) <= REACH) {
                self.view_tools.auto_rung_pick = Some((self.doc.shapes[i].uid, c, (a, b)));
                self.view_tools.rail_from = None;
                self.status = tr("Angle line picked: Delete beside it takes it away.").into();
                return;
            }
        }
        // N with Option: pick the rails yourself, each an edge of the
        // outline (between two of its corners); the second makes the satin.
        if n_tool && ui.input(|k| k.modifiers.alt) {
            let Some(edge) = self.outline_edge(i, q, tol * 2.0) else {
                self.status = tr("Option-click right on the outline's edge.").into();
                return;
            };
            match self.view_tools.edge_first.take() {
                Some(first) => {
                    let mut made = None;
                    match self.structural(|d| {
                        made = Some(d.satin_from_edges(i, &first, &edge)?);
                        Ok(())
                    }) {
                        Ok(()) => {
                            if let Some(k) = made {
                                self.select_index(Some(k));
                            }
                            self.status = tr("Rails set: a satin between those two edges, by hand. N adds rungs, Z turns them.").into();
                        }
                        Err(e) => {
                            // (A failed edit adds no undo step: nothing to take back.)
                            self.status = format!("{}: {e}", tr("Couldn't make it"));
                        }
                    }
                }
                None => {
                    self.view_tools.edge_first = Some(edge);
                    self.status = tr("First rail picked. Option-click the edge across from it for the second.").into();
                }
            }
            return;
        }
        // Which rail was clicked: (column, first rail or second, where).
        let hit = columns
            .iter()
            .flat_map(|(c, (ra, rb))| [(*c, 0usize, near_on(ra, q)), (*c, 1usize, near_on(rb, q))])
            .filter(|(_, _, (_, d))| *d <= tol)
            .min_by(|x, y| x.2.1.total_cmp(&y.2.1));
        let Some((c, side, (at, _))) = hit else {
            self.view_tools.rail_from = None;
            return;
        };
        if n_tool {
            match self.view_tools.rail_from {
                Some(from) if from.rail == c * 2 + (1 - side) => {
                    self.view_tools.rail_from = None;
                    let (a, b) = if side == 1 { (from.at, at) } else { (at, from.at) };
                    self.rung_by_hand(i, c, None, (a, b));
                }
                _ => {
                    self.view_tools.rail_from = Some(RailPoint { at, rail: c * 2 + side });
                    self.status = tr("Now click the point on the other rail.").into();
                }
            }
        } else {
            // Z: a click on a rail adds an angle line across from there.
            let (ra, rb) = &info.rails[c];
            let across = near_on(if side == 0 { rb } else { ra }, at).0;
            let (a, b) = if side == 0 { (at, across) } else { (across, at) };
            self.rung_by_hand(i, c, None, (a, b));
        }
    }

    /// The edge of filled satin `i`'s outline at `q` (within `tol`): the
    /// stretch of it either side, up to the nearest sharp inside corner, or
    /// round to where it turns back on itself (a stroke's end).
    pub(crate) fn outline_edge(&self, i: usize, q: P, tol: f64) -> Option<Vec<P>> {
        let zigzag::svg::Geometry::Fill { rings, rule } = &self.doc.shapes.get(i)?.geometry else { return None };
        let corners: Vec<P> = zigzag::stitch::satin::components(rings, *rule)
            .iter()
            .flat_map(|c| zigzag::stitch::columns::inside_corner_points(c))
            .collect();
        let (ring, at) = rings
            .iter()
            .flat_map(|r| (0..r.len()).map(move |k| (r, k)))
            .min_by(|x, y| x.0[x.1].dist(q).total_cmp(&y.0[y.1].dist(q)))?;
        if ring[at].dist(q) > tol {
            return None;
        }
        let n = ring.len();
        let is_corner = |p: P| corners.iter().any(|c| c.dist(p) < 1.5);
        // Walk one way until a corner, or until it has turned back on itself.
        let walk = |dir: isize| -> Vec<P> {
            let mut out = vec![ring[at]];
            let mut k = at as isize;
            let mut turned = 0.0_f64;
            let mut prev_dir: Option<P> = None;
            for _ in 0..n {
                k = (k + dir).rem_euclid(n as isize);
                let p = ring[k as usize];
                let last = *out.last().unwrap();
                let d = p - last;
                if d.len() > 1e-9 {
                    if let Some(pd) = prev_dir {
                        turned += (pd.x * d.y - pd.y * d.x).atan2(pd.x * d.x + pd.y * d.y).abs();
                    }
                    prev_dir = Some(d);
                }
                out.push(p);
                if is_corner(p) || turned > 2.4 {
                    break;
                }
            }
            out
        };
        let mut back = walk(-1);
        back.reverse();
        let fwd = walk(1);
        back.extend_from_slice(&fwd[1..]);
        (back.len() >= 2).then_some(back)
    }

    /// Traced satin `i`'s column `c` taken over by hand (O), its angle lines
    /// as they were, then `old` (the line nearest it) put where `new` is, or
    /// (no `old`) `new` added. One undo step.
    /// Automatic satin `i`'s column `c` taken over by hand without its
    /// angle line `old`.
    pub(crate) fn rung_remove_by_hand(&mut self, i: usize, c: usize, old: (P, P)) {
        let mut made = None;
        let done = self.structural(|d| {
            let j = d.manual_piece(i, c)?;
            let mut path = d.edit_path(j)?;
            let (ra, rb) = d.shapes[j].params.rails.ok_or_else(|| anyhow::anyhow!("no rails"))?;
            let mid = (old.0 + old.1) * 0.5;
            let s = (0..path.len())
                .filter(|&s| s != ra as usize - 1 && s != rb as usize - 1 && path[s].anchors.len() >= 2)
                .min_by(|&x, &y| {
                    let m = |s: usize| {
                        let sp = &path[s];
                        (sp.anchors[0].p + sp.anchors[sp.anchors.len() - 1].p) * 0.5
                    };
                    m(x).dist(mid).total_cmp(&m(y).dist(mid))
                })
                .ok_or_else(|| anyhow::anyhow!("no angle line there"))?;
            path.remove(s);
            d.set_path(j, &path)?;
            made = Some(j);
            Ok(())
        });
        match (done, made) {
            (Ok(()), Some(j)) => {
                self.select_index(Some(j));
                self.status = tr("Angle line taken away. That column is by hand now; the rest stays automatic.").into();
            }
            (Err(e), _) => self.status = format!("{}: {e}", tr("Couldn't take it away")),
            _ => {}
        }
    }

    pub(crate) fn rung_by_hand(&mut self, i: usize, c: usize, old: Option<(P, P)>, new: (P, P)) {
        let mut made = None;
        let done = self.structural(|d| {
            let j = d.manual_piece(i, c)?;
            let mut path = d.edit_path(j)?;
            if let Some((oa, ob)) = old {
                let mid = (oa + ob) * 0.5;
                if let Some(s) = (2..path.len())
                    .filter(|&s| path[s].anchors.len() >= 2)
                    .min_by(|&x, &y| {
                        let m = |s: usize| {
                            let sp = &path[s];
                            (sp.anchors[0].p + sp.anchors[sp.anchors.len() - 1].p) * 0.5
                        };
                        m(x).dist(mid).total_cmp(&m(y).dist(mid))
                    })
                {
                    path.remove(s);
                }
            }
            path.push(rung(new.0, new.1));
            d.set_path(j, &path)?;
            made = Some(j);
            Ok(())
        });
        match (done, made) {
            (Ok(()), Some(j)) => {
                self.select_index(Some(j));
                self.status = tr("Angle line set: the stitches follow it. That column is by hand now; the rest stays automatic.").into();
            }
            (Err(e), _) => {
                // (A failed edit adds no undo step: nothing to take back.)
                self.status = format!("{}: {e}", tr("Couldn't change it"));
            }
            _ => {}
        }
    }

    /// Y and Shift+N on a traced satin: its points (pen points, and its
    /// sharp inside corners) as squares; click one, then another: a line
    /// between them it's cut along, each part ending on it. Lets go after
    /// each line, for the next.
    fn split_canvas(&mut self, ui: &egui::Ui, resp: &egui::Response, painter: &egui::Painter, rect: Rect, i: usize) {
        self.want_cursor(Glyph::Cross(Some(Icon::Split)));
        let p = crate::theme::pal(ui.ctx());
        let view = self.view;
        let to_s = move |q: P| view.to_screen(rect, q);
        // (Only the inside corners pull the line to them: anywhere else
        // it goes exactly where it's clicked.)
        let mut points: Vec<P> = Vec::new();
        if let zigzag::svg::Geometry::Fill { rings, rule } = &self.doc.shapes[i].geometry {
            for comp in zigzag::stitch::satin::components(rings, *rule) {
                points.extend(zigzag::stitch::columns::inside_corner_points(&comp));
            }
        }
        // (And the ends of its walls: a wall goes on from one, or closes
        // back onto it, exactly.)
        // (Not the points along a curved wall: only its two ends.)
        let inner = self.doc.wall_curve_inner_points(i);
        let along = |q: P| inner.iter().any(|x| x.dist(q) < 0.5);
        for l in self.doc.shapes[i].params.splits.iter().flatten() {
            for q in [P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0)] {
                if !along(q) {
                    points.push(q);
                }
            }
        }
        let hover = resp.hover_pos();
        let near = |pos: Option<Pos2>| -> Option<P> {
            let pos = pos?;
            points
                .iter()
                .map(|&q| (to_s(q).distance(pos), q))
                .filter(|(d, _)| *d <= REACH)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, q)| q)
        };
        let hot = near(hover);
        // A split line under the pointer (not on a corner): lit, and
        // Delete takes it away.
        let lines: Vec<(P, P)> = self.doc.shapes[i]
            .params
            .splits
            .iter()
            .flatten()
            .map(|l| (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0)))
            .collect();
        let line_at = |pos: Option<Pos2>| {
            let pos = pos?;
            lines.iter().copied().find(|&(a, b)| seg_dist(pos, to_s(a), to_s(b)) <= REACH)
        };
        let uid_i = self.doc.shapes[i].uid;
        if self.tool != Tool::Split {
            self.view_tools.split_hover = if hot.is_none() && self.view_tools.split_from.is_none() {
                line_at(hover).map(|l| (uid_i, l))
            } else {
                None
            };
        }
        for &q in &points {
            let lit = hot == Some(q) || self.view_tools.split_from == Some(q);
            let sq = Rect::from_center_size(to_s(q), egui::Vec2::splat(if lit { 9.0 } else { 6.0 }));
            painter.rect_filled(sq, 0.0, if lit { p.error } else { Color32::WHITE });
            painter.rect_stroke(sq, 0.0, Stroke::new(1.0, p.error), egui::StrokeKind::Inside);
        }
        if let (Some(a), Some(h)) = (self.view_tools.split_from, hover) {
            let ink = if self.view_tools.split_trim { CUT } else { SPLIT };
            painter.line_segment([to_s(a), hot.map_or(h, to_s)], Stroke::new(2.5, ink));
        }
        // A split line's point dragged: it moves; grabbed in the middle of
        // a straight bit: it bends into a curve (as walls do).
        for &(a, b) in &lines {
            for e in [a, b] {
                if along(e) {
                    continue;
                }
                painter.circle_filled(to_s(e), 3.5, Color32::WHITE);
                painter.circle_stroke(to_s(e), 3.5, Stroke::new(1.5, SPLIT));
            }
        }
        // A curved wall's handle (or Option on a wall's end): Illustrator's way.
        if self.curve_handles(ui, resp, painter, rect, &[i]) {
            return;
        }
        if self.view_tools.split_from.is_none()
            && self.view_tools.wall_drag.is_none()
            && resp.drag_started()
            && let Some(pos) = resp.ctx.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos())
        {
            let q = self.view.to_design(rect, pos);
            if let Some(e) = lines.iter().flat_map(|&(a, b)| [a, b]).filter(|&e| !along(e)).find(|&e| to_s(e).distance(pos) <= REACH) {
                self.view_tools.wall_drag = Some((e, e));
                self.view_tools.wall_bend = None;
            } else if let Some((a, b)) = line_at(Some(pos)) {
                // (A step of a curved wall: the whole curve bends.)
                let l = self.doc.wall_curve_of(i, a, b).map_or((a, b), |c| (c[0], c[3]));
                self.view_tools.wall_drag = Some((q, q));
                self.view_tools.wall_bend = Some(l);
            }
        }
        if let Some((from, _)) = self.view_tools.wall_drag {
            if let Some(h) = hover {
                let h = self.view.to_design(rect, h);
                self.view_tools.wall_drag = Some((from, h));
                painter.circle_filled(to_s(h), 5.0, SPLIT);
                if let Some((a, b)) = self.view_tools.wall_bend {
                    let c = self.doc.wall_curve_of(i, a, b).unwrap_or([a, a, b, b]);
                    let n = zigzag::document::curve_through(&c, self.bend_through(&c, from, h));
                    let pts: Vec<Pos2> = (0..=32).map(|j| to_s(zigzag::document::curve_at(&n, j as f64 / 32.0))).collect();
                    painter.add(egui::Shape::line(pts, Stroke::new(2.0, SPLIT)));
                }
            }
            if resp.drag_stopped() || !ui.input(|k| k.pointer.primary_down()) {
                let bend = self.view_tools.wall_bend.take();
                if let Some((from, to)) = self.view_tools.wall_drag.take()
                    // (A real drag, not a click that wobbled: 6 px on screen.)
                    && to_s(from).distance(to_s(to)) > 6.0
                {
                    // (A curved wall: its middle moves as far as the pointer did.)
                    let to = match bend {
                        Some((a, b)) => self.bend_through(&self.doc.wall_curve_of(i, a, b).unwrap_or([a, a, b, b]), from, to),
                        None => to,
                    };
                    let done = self.structural(|d| match bend {
                        Some((a, b)) => d.bend_split(i, a, b, to),
                        None => d.move_split_point(i, from, to).map(|_| ()),
                    });
                    self.status = match done {
                        Ok(()) => tr("Split line moved.").into(),
                        Err(e) => format!("{e:#}"),
                    };
                }
            }
            return;
        }
        if !resp.clicked() {
            return;
        }
        let Some(at) = resp.interact_pointer_pos() else { return };
        // A wall (green) clicked in pink Y: it turns into a cut — the shape
        // separated there into objects of their own.
        // (Pink Y — Shift tapped once — a green wall clicked: it's a cut now.
        // No holding Shift: that's a mode, not a key held.)
        if self.view_tools.split_trim && self.view_tools.split_from.is_none() {
            let lines: Vec<(P, P)> = self.doc.shapes[i]
                .params
                .splits
                .iter()
                .flatten()
                .map(|l| (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0)))
                .collect();
            // (Not on its end: a line starts there, or closes onto it.)
            if let Some(line) = lines
                .into_iter()
                .find(|&(a, b)| seg_dist(at, to_s(a), to_s(b)) <= REACH && to_s(a).distance(at) > REACH && to_s(b).distance(at) > REACH)
            {
                let mut made = Vec::new();
                match self.structural(|d| {
                    made = d.cut_at_wall(i, line)?;
                    Ok(())
                }) {
                    Ok(()) => {
                        self.view_tools.split_pick = None;
                        self.view_tools.split_hover = None;
                        self.view_tools.cut_flash = Some((line, std::time::Instant::now()));
                        self.set_selection(&made);
                        self.status = trn!("Cut line: separated into {n} object there.", "Cut line: separated into {n} objects there.", n = made.len());
                    }
                    Err(e) => self.status = format!("{}: {e:#}", tr("Couldn't cut there")),
                }
                return;
            }
        }
        // Option-click a split line (no wall being drawn): it's taken away.
        if ui.input(|k| k.modifiers.alt) && self.view_tools.split_from.is_none() && {
            let lines: Vec<(P, P)> = self.doc.shapes[i]
                .params
                .splits
                .iter()
                .flatten()
                .map(|l| (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0)))
                .collect();
            lines.iter().any(|&(a, b)| seg_dist(at, to_s(a), to_s(b)) <= REACH)
        } {
            let lines: Vec<(P, P)> = self.doc.shapes[i]
                .params
                .splits
                .iter()
                .flatten()
                .map(|l| (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0)))
                .collect();
            let hit = lines.into_iter().find(|&(a, b)| seg_dist(at, to_s(a), to_s(b)) <= REACH);
            if let Some(line) = hit {
                match self.structural(|d| d.remove_splits(i, &[line])) {
                    Ok(()) => self.status = tr("Split line taken away.").into(),
                    Err(e) => self.status = format!("{e:#}"),
                }
            }
            return;
        }
        // A click on a split line (not starting one): it's picked, lit;
        // Delete takes it away.
        if self.view_tools.split_from.is_none()
            && near(Some(at)).is_none()
            && let Some(line) = line_at(Some(at))
        {
            self.view_tools.split_pick = Some((uid_i, line));
            self.status = tr("Split line picked: press Delete to take it away (back to how it was), Escape to let go.").into();
            return;
        }
        self.view_tools.split_pick = None;
        // (Point to point: the first click, on an edge two shapes share,
        // may have taken the one beside. A line whose middle isn't in that
        // shape can't cut it: it belongs to the shape it runs through — its
        // middle inside, both ends on its edge — as if that one had been
        // selected.)
        if let Some(a) = self.view_tools.split_from {
            let b = self.view.to_design(rect, at);
            let mid = (a + b) * 0.5;
            let inside = |k: usize| {
                matches!(&self.doc.shapes[k].geometry, zigzag::svg::Geometry::Fill { rings, rule } if zigzag::geom::point_inside(rings, *rule, mid))
            };
            if a.dist(b) > 1.0 && !inside(i) {
                let tol = (REACH as f64 / (self.view.scale as f64 / 10.0)).max(0.5);
                let fits = |k: usize| k != i && !self.doc.shapes[k].params.hidden() && inside(k) && self.doc.on_outline(k, a, tol) && self.doc.on_outline(k, b, tol);
                // (One that's sewn first; one set not to stitch only if
                // that's all there is.)
                let sewn = |k: usize| self.doc.shapes[k].params.kind != Some(zigzag::params::Kind::Skip);
                if let Some(j) = (0..self.doc.shapes.len()).rev().find(|&k| fits(k) && sewn(k)).or_else(|| (0..self.doc.shapes.len()).rev().find(|&k| fits(k))) {
                    self.view_tools.split_on = Some(self.doc.shapes[j].uid);
                    return self.split_canvas(ui, resp, painter, rect, j);
                }
            }
        }
        // Near an inside corner: there; else just where it was clicked.
        // Else a click within reach of the outline jumps onto it (as
        // Illustrator snaps to a path): a wall starts and ends exactly on
        // the edge, never a few pixels short.
        let on_edge = |pos: Pos2| -> Option<P> {
            let zigzag::svg::Geometry::Fill { rings, .. } = &self.doc.shapes[i].geometry else { return None };
            let at = self.view.to_design(rect, pos);
            let mut best: Option<(f32, P)> = None;
            for r in rings {
                let n = r.len();
                for k in 0..n {
                    let (u, v) = (r[k], r[(k + 1) % n]);
                    let e = v - u;
                    let l2 = e.x * e.x + e.y * e.y;
                    let t = if l2 > 0.0 { (((at - u).x * e.x + (at - u).y * e.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
                    let c = u.lerp(v, t);
                    let d = to_s(c).distance(pos);
                    if d <= REACH && best.is_none_or(|b| d < b.0) {
                        best = Some((d, c));
                    }
                }
            }
            best.map(|b| b.1)
        };
        // (A corner point: exactly on the outline's own point there.)
        let exact = |q: P| -> P {
            let zigzag::svg::Geometry::Fill { rings, .. } = &self.doc.shapes[i].geometry else { return q };
            rings.iter().flatten().copied().filter(|v| v.dist(q) < 3.0).min_by(|a, b| a.dist(q).total_cmp(&b.dist(q))).unwrap_or(q)
        };
        let q = near(Some(at)).map(exact).or_else(|| on_edge(at)).unwrap_or_else(|| self.view.to_design(rect, at));
        // Back on the point the line started from (kept going round): the
        // shape is closed — done, it lets go (with Shift+Y: cut out).
        let reach = (8.0 / (self.view.scale as f64 / 10.0)).max(1.0);
        let closing = self.view_tools.split_from.is_some()
            && self.view_tools.split_from.is_some_and(|a| self.view_tools.line_start.is_some_and(|s| s.dist(a) > 1.0))
            && self.view_tools.line_start.is_some_and(|s| s.dist(q) <= reach);
        let q = if closing { self.view_tools.line_start.unwrap_or(q) } else { q };
        // Two clicks, one line, let go — unless Option is held: then it goes
        // on from here (her way to put corners in a wall). Nothing else keeps
        // a line going.
        let going = ui.input(|k| k.modifiers.alt) && !closing;
        let uid = self.doc.shapes[i].uid;
        if self.view_tools.split_from.is_none() {
            self.view_tools.split_on = Some(uid);
        } else {
            self.view_tools.split_on = None;
        }
        // The last point clicked again: the line is done (as the pen tool).
        if self.view_tools.split_from.is_some_and(|a| a.dist(q) <= 1.0) {
            self.view_tools.split_from = None;
            self.view_tools.split_on = None;
            self.status = tr("Line done. Click to start another.").into();
            return;
        }
        // A satin built by hand under the line: that's what's split (Y and
        // Shift+Y alike), not the shape underneath.
        if let Some(a) = self.view_tools.split_from
            && a.dist(q) > 1.0
            && self.tool == Tool::Split
            && !going
            && self.view_tools.split_trim
            && self.split_built_satin(a, q, true)
        {
            return;
        }
        match self.view_tools.split_from.take() {
            Some(a) if a.dist(q) > 1.0 && self.tool == Tool::Split && !self.view_tools.split_trim => {
                // Y: exactly the line drawn, kept where it is (orange): the
                // shape is cut along it before it's made columns, each side
                // ending on it.
                match self.structural(|d| d.add_split(i, a, q)) {
                    Ok(()) if going => {
                        // Option held (or Keep the line going): the wall goes
                        // on from here (a wall of several stretches).
                        self.view_tools.split_from = Some(q);
                        self.view_tools.split_on = Some(uid);
                        self.view_tools.last_wall = Some((uid, (a, q)));
                        self.status = tr("Wall goes on (Option held): click the next point. A click without Option ends it.").into();
                    }
                    Ok(()) => {
                        // Two clicks, one wall: let go, ready for the next.
                        self.view_tools.split_from = None;
                        self.view_tools.split_on = None;
                        self.status = tr("Wall drawn (green). Click for the next one; click a wall for Delete / Make it a cut. Tap Shift for pink cuts.").into();
                    }
                    Err(e) => self.status = format!("{}: {e}", tr("Couldn't split it")),
                }
            }
            Some(a) if a.dist(q) > 1.0 && self.tool == Tool::Split && self.view_tools.split_trim => {
                // Shift+Y: drawn just as Y draws a wall (Option keeps it
                // going); when the line lets go it's a cut — the shape
                // separated along it (and along the walls it carries on
                // from: a closed shape drawn inside is cut out).
                let alt = going;
                let mut made = Vec::new();
                let mut waiting = false;
                let done = self.structural(|d| {
                    if alt {
                        return d.add_split(i, a, q);
                    }
                    let before = d.clone();
                    let first = d.add_split(i, a, q).and_then(|()| d.cut_at_wall(i, (a, q)));
                    match first {
                        Ok(m) => made = m,
                        Err(e) => {
                            // Point to point, an end short of the edge (an
                            // inside corner): carried on to the edge, then cut.
                            *d = before.clone();
                            // (Only from a point on the outline — a corner
                            // point clicked: a short line in the middle of a
                            // shape, touching no edge, cuts nothing.)
                            let from_edge = d.on_outline(i, a, 1.5) || d.on_outline(i, q, 1.5);
                            let far = if from_edge { d.reach_to_far_edge(i, a, q) } else { None };
                            let (a2, q2) = far.unwrap_or((a, q));
                            // (Through a corner point exactly, the cut can
                            // read as only touching there: a hair to one side
                            // of it then — 0.05 mm, nothing to see.)
                            let l = a2.dist(q2).max(1e-9);
                            let n = P::new(-(q2.y - a2.y) / l, (q2.x - a2.x) / l);
                            let mut got = None;
                            for off in if far.is_some() { &[0.0, 0.5, -0.5][..] } else { &[][..] } {
                                let off = *off;
                                *d = before.clone();
                                let (x, y) = (a2 + n * off, q2 + n * off);
                                if let Ok(m) = d.add_split(i, x, y).and_then(|()| d.cut_at_wall(i, (x, y))) {
                                    got = Some(m);
                                    break;
                                }
                            }
                            let Some(m) = got else {
                                // Right across one side of a ring (or one
                                // junction of several): nothing parts yet,
                                // so the line stays, pink, and waits for the
                                // others — as a wall turned pink does.
                                *d = before.clone();
                                if d.spans_across(i, a, q) {
                                    match d.add_split(i, a, q).and_then(|()| d.wall_to_cut_or_wait(i, (a, q))) {
                                        Ok(Some(m)) => {
                                            made = m;
                                            return Ok(());
                                        }
                                        Ok(None) => {
                                            waiting = true;
                                            return Ok(());
                                        }
                                        Err(_) => *d = before,
                                    }
                                } else {
                                    *d = before;
                                }
                                return Err(e);
                            };
                            made = m;
                        }
                    }
                    Ok(())
                });
                match done {
                    Ok(()) if alt => {
                        self.view_tools.split_from = Some(q);
                        self.view_tools.split_on = Some(uid);
                        self.view_tools.last_wall = Some((uid, (a, q)));
                        self.status = tr("Line goes on (Option held): click the next point. A click without Option cuts.").into();
                    }
                    Ok(()) if waiting => {
                        self.view_tools.split_from = None;
                        self.view_tools.split_on = None;
                        self.status = tr("Pink: this line waits. Draw the line across the other side (or the other junctions); when they part the shape, it separates.").into();
                    }
                    Ok(()) => {
                        self.view_tools.split_from = None;
                        self.view_tools.split_on = None;
                        self.view_tools.cut_flash = Some(((a, q), std::time::Instant::now()));
                        self.set_selection(&made);
                        self.status = trn!("Cut into {n} object along your line.", "Cut into {n} objects along your line.", n = made.len());
                    }
                    Err(e) => {
                        self.view_tools.split_from = None;
                        self.view_tools.split_on = None;
                        self.status = format!("{}: {e:#}", tr("Nothing cut"));
                    }
                }
            }
            Some(a) if a.dist(q) > 1.0 && self.tool == Tool::Split => {
                // Y: the piece the line is in, taken over by hand, then cut
                // along it, each half ending on it (a mitred corner).
                let mid = (a + q) * 0.5;
                let column = zigzag::design::satin_rails(&self.doc.shapes[i])
                    .into_iter()
                    .filter_map(|r| r.ok())
                    .position(|r| {
                        r.outline().first().is_some_and(|ring| {
                            zigzag::geom::point_inside(std::slice::from_ref(ring), zigzag::geom::FillRule::EvenOdd, mid)
                        })
                    });
                let Some(c) = column else {
                    self.status = tr("Draw the line inside the point: from its inner corner to its tip.").into();
                    return;
                };
                let mut made = None;
                let trim = self.view_tools.split_trim;
                match self.structural(|d| {
                    let j = d.manual_piece(i, c)?;
                    // Along the stroke: two columns side by side; across it
                    // (inner corner to tip): each half ending on the line.
                    let (x, y) = if d.line_runs_along(j, a, q) {
                        d.split_lengthwise(j, a, q)?
                    } else {
                        d.cut_satin(j, a, q)?
                    };
                    if trim {
                        d.shapes[y].params.trim_before = Some(true);
                    }
                    made = Some((x, y));
                    Ok(())
                }) {
                    Ok(()) => {
                        if let Some((_, second)) = made {
                            self.select_index(Some(second));
                        }
                        self.status = if trim {
                            tr("Split and trimmed: two columns, each ending on the line, the thread cut there.").into()
                        } else {
                            tr("Split: two columns, each ending on the line. J fuses them back into one run.").into()
                        };
                    }
                    Err(e) => {
                        // (A failed edit adds no undo step: nothing to take back.)
                        self.status = format!("{}: {e}", tr("Couldn't split it"));
                    }
                }
            }
            Some(a) if a.dist(q) > 1.0 => match self.structural(|d| d.add_split(i, a, q)) {
                Ok(()) => self.status = tr("Rail line drawn: an edge there now (at an X, the front stroke runs between your two lines and the other stops on them). Click the next pair.").into(),
                Err(e) => self.status = format!("{}: {e}", tr("Couldn't draw the rail line")),
            },
            _ => {
                self.view_tools.split_from = Some(q);
                self.view_tools.line_start = Some(q);
                self.status = tr("Now click the point the line goes to.").into();
            }
        }
    }

    /// Y and Shift+Y on lines (running stitch, outlines), as on shapes:
    /// two clicks across a line → it's cut exactly there into pieces of
    /// their own (Shift+Y: the thread trimmed there too), then it lets go.
    /// Whether this handled it (a line under the pointer, or one being cut).
    fn line_cut_canvas(&mut self, ui: &egui::Ui, resp: &egui::Response, painter: &egui::Painter, rect: Rect, pointer: Option<Pos2>) -> bool {
        let view = self.view;
        let to_s = |q: P| view.to_screen(rect, q);
        let px = self.view.scale as f64 / 10.0;
        let reach = REACH as f64 / px;
        let is_line = |s: &zigzag::svg::Shape| matches!(s.geometry, zigzag::svg::Geometry::Stroke { .. }) && !s.params.hidden();
        let near_line = |at: P| -> Option<usize> {
            (0..self.doc.shapes.len()).rev().find(|&k| {
                let s = &self.doc.shapes[k];
                is_line(s)
                    && match &s.geometry {
                        zigzag::svg::Geometry::Stroke { lines, .. } => lines.iter().any(|(l, _)| near_rings(std::slice::from_ref(l), at, reach)),
                        _ => false,
                    }
            })
        };
        let on = self
            .view_tools
            .split_on
            .and_then(|u| self.doc.shapes.iter().position(|s| s.uid == u))
            .filter(|&k| is_line(&self.doc.shapes[k]));
        // (A line goes across: its first click is beside the line, not on
        // it — a line within reach of the pointer is the one to cut.)
        let far = (REACH as f64 * 30.0) / px;
        let beside_line = |at: P| -> Option<usize> {
            near_line(at).or_else(|| {
                (0..self.doc.shapes.len()).rev().find(|&k| {
                    let s = &self.doc.shapes[k];
                    is_line(s)
                        && match &s.geometry {
                            zigzag::svg::Geometry::Stroke { lines, .. } => lines.iter().any(|(l, _)| near_rings(std::slice::from_ref(l), at, far)),
                            _ => false,
                        }
                })
            })
        };
        let at = pointer.map(|p| self.view.to_design(rect, p));
        if on.is_none() && at.and_then(beside_line).is_none() {
            return false;
        }
        let ink = if self.view_tools.split_trim { CUT } else { SPLIT };
        if let (Some(a), Some(h)) = (self.view_tools.split_from, pointer) {
            painter.line_segment([to_s(a), h], Stroke::new(2.0, ink));
            painter.circle_filled(to_s(a), 4.0, ink);
        }
        if !resp.clicked() {
            return true;
        }
        let Some(q) = resp.interact_pointer_pos().map(|p| self.view.to_design(rect, p)) else { return true };
        match (self.view_tools.split_from, on) {
            (Some(a), Some(i)) if a.dist(q) > 1.0 => {
                self.view_tools.split_from = None;
                self.view_tools.split_on = None;
                let trim = self.view_tools.split_trim;
                // Plain Y never separates anything: a wall goes in a filled
                // shape. Shift+Y cuts a line.
                if !trim {
                    self.status = tr("Y draws walls in filled shapes: this line stays as it is. Shift+Y cuts it there.").into();
                    return true;
                }
                let mut made = Vec::new();
                match self.structural(|d| {
                    made = d.cut_lines_along(i, a, q, trim)?;
                    Ok(())
                }) {
                    Ok(()) => {
                        self.view_tools.cut_flash = Some(((a, q), std::time::Instant::now()));
                        self.set_selection(&made);
                        self.status = trn!("Line cut into {n} piece.", "Line cut into {n} pieces.", n = made.len());
                    }
                    Err(e) => self.status = format!("{}: {e:#}", tr("Nothing cut")),
                }
            }
            _ => {
                let Some(k) = beside_line(q).or(on) else { return true };
                self.view_tools.split_from = Some(q);
                self.view_tools.split_on = Some(self.doc.shapes[k].uid);
                self.view_tools.line_start = Some(q);
                self.status = tr("Now click on the other side of the line: it's cut there.").into();
            }
        }
        let _ = ui;
        true
    }

    /// Buttons beside a line that's picked: a green wall (Delete, Make it a
    /// cut), an angle line (Delete). Her choices shown, not hidden keys.
    fn picked_line_buttons(&mut self, ctx: &egui::Context, rect: Rect) {
        enum B {
            DelWall(usize, (P, P)),
            CutWall(usize, (P, P)),
            DelRung((P, P)),
            DelAuto(usize, usize, (P, P)),
            DelRail(usize, (P, P)),
            JoinCut(usize, (P, P)),
        }
        let view = self.view;
        let to_s = |q: P| view.to_screen(rect, q);
        let mut act: Option<B> = None;
        let beside = |id: &str, line: (P, P), act: &mut Option<B>, make: &dyn Fn(&mut egui::Ui) -> Option<B>| {
            let at = to_s((line.0 + line.1) * 0.5) + egui::vec2(14.0, 12.0);
            egui::Area::new(egui::Id::new(id)).order(egui::Order::Foreground).fixed_pos(at).show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if let Some(b) = make(ui) {
                            *act = Some(b);
                        }
                    });
                });
            });
        };
        if let Some((uid, line)) = self.view_tools.split_pick {
            beside("tq-wall-buttons", line, &mut act, &|ui: &mut egui::Ui| {
                let mut b = None;
                if ui.button(tr("Delete")).on_hover_text(tr("Take this wall away")).clicked() {
                    b = Some(B::DelWall(uid, line));
                }
                if ui.button(tr("Make it a cut")).on_hover_text(tr("Cut the shape here into separate objects (as Shift+Y)")).clicked() {
                    b = Some(B::CutWall(uid, line));
                }
                b
            });
        }
        if let Some((uid, line)) = self.view_tools.cut_pick {
            beside("tq-cut-buttons", line, &mut act, &|ui: &mut egui::Ui| {
                ui.button(tr("Make it a wall"))
                    .on_hover_text(tr("Join the two pieces again, with a green wall here"))
                    .clicked()
                    .then_some(B::JoinCut(uid, line))
            });
        }
        if let Some(r) = self.view_tools.rung_pick {
            beside("tq-rung-buttons", r, &mut act, &|ui: &mut egui::Ui| {
                ui.button(tr("Delete")).on_hover_text(tr("Take this angle line away")).clicked().then_some(B::DelRung(r))
            });
        }
        if let Some((uid, c, r)) = self.view_tools.auto_rung_pick {
            beside("tq-auto-rung-buttons", r, &mut act, &|ui: &mut egui::Ui| {
                ui.button(tr("Delete")).on_hover_text(tr("Take this angle line away")).clicked().then_some(B::DelAuto(uid, c, r))
            });
        }
        if let Some((uid, r)) = self.view_tools.rail_rung_pick {
            beside("tq-rail-rung-buttons", r, &mut act, &|ui: &mut egui::Ui| {
                ui.button(tr("Delete")).on_hover_text(tr("Take this angle line away")).clicked().then_some(B::DelRail(uid, r))
            });
        }
        // The picked angle line, lit up.
        let lit = egui::Stroke::new(4.0, egui::Color32::from_rgb(255, 150, 30));
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("tq-picked-line")));
        for r in [self.view_tools.auto_rung_pick.map(|x| x.2), self.view_tools.rail_rung_pick.map(|x| x.1)].into_iter().flatten() {
            painter.line_segment([to_s(r.0), to_s(r.1)], lit);
        }
        let at = |s: &Self, uid: usize| s.doc.shapes.iter().position(|x| x.uid == uid);
        match act {
            Some(B::DelWall(uid, line)) => {
                self.view_tools.split_pick = None;
                self.view_tools.split_hover = None;
                if let Some(i) = at(self, uid) {
                    match self.structural(|d| d.remove_splits(i, &[line])) {
                        Ok(()) => self.status = tr("Wall taken away.").into(),
                        Err(e) => self.status = format!("{e:#}"),
                    }
                }
            }
            Some(B::CutWall(uid, line)) => self.wall_to_cut(uid, line),
            Some(B::JoinCut(uid, line)) => {
                self.view_tools.cut_pick = None;
                self.view_tools.cut_hover = None;
                if let Some(i) = at(self, uid) {
                    let mut joined = None;
                    match self.structural(|d| {
                        joined = Some(d.join_at_cut(i, line)?);
                        Ok(())
                    }) {
                        Ok(()) => {
                            if let Some(j) = joined {
                                self.set_selection(&[j]);
                            }
                            self.status = tr("Joined again: one object, a green wall where the cut was.").into();
                        }
                        Err(e) => self.status = format!("{}: {e:#}", tr("Couldn't join them")),
                    }
                }
            }
            Some(B::DelRung(r)) => {
                self.view_tools.rung_pick = None;
                self.scratch_remove_rung(r);
            }
            Some(B::DelAuto(..)) | Some(B::DelRail(..)) => self.delete_picked_angle_line(),
            None => {}
        }
    }

    /// The angle line picked with Z, taken away (automatic or built by hand).
    pub(crate) fn delete_picked_angle_line(&mut self) {
        let at = |s: &Self, uid: usize| s.doc.shapes.iter().position(|x| x.uid == uid);
        if let Some((uid, c, r)) = self.view_tools.auto_rung_pick.take() {
            if let Some(i) = at(self, uid) {
                self.rung_remove_by_hand(i, c, r);
            }
        }
        if let Some((uid, r)) = self.view_tools.rail_rung_pick.take() {
            {
                if let Some(i) = at(self, uid)
                    && let Ok(mut path) = self.doc.edit_path(i)
                    && let Some(s) = (0..path.len()).find(|&s| {
                        let sp = &path[s];
                        sp.anchors.len() >= 2
                            && sp.anchors[0].p.dist(r.0) < 0.5
                            && sp.anchors[sp.anchors.len() - 1].p.dist(r.1) < 0.5
                    })
                {
                    path.remove(s);
                    self.set_rails_path(i, path, tr("Angle line taken away."));
                }
            }
        }
    }

    /// Y and Shift+Y across a satin built by hand (N), the topmost the line
    /// crosses: it's split there, two satins each ending on the line (the
    /// thread trimmed there too with Shift+Y), the second selected.
    /// Whether one was.
    pub(crate) fn split_built_satin(&mut self, a: P, b: P, trim: bool) -> bool {
        let built = |k: usize| {
            let s = &self.doc.shapes[k];
            s.params.rails.is_some() && !s.params.hidden() && s.params.rail_line != Some(true)
        };
        // The one selected, if it's one; else the topmost the line crosses
        // (a satin built here, the shape it's built on selected).
        let picked = self.sel_indices();
        let sel: Vec<usize> = picked.iter().copied().filter(|&k| built(k)).collect();
        // Something else selected (a filled shape): only a satin built on
        // it counts (lying over it), never one elsewhere in the design.
        let on_picked = |k: usize| -> bool {
            let Some(r) = zigzag::design::satin_rails(&self.doc.shapes[k]).into_iter().find_map(|r| r.ok()) else {
                return false;
            };
            let mid = (r.a[r.a.len() / 2] + r.b[r.b.len() / 2]) * 0.5;
            picked.iter().any(|&p| matches!(&self.doc.shapes[p].geometry, zigzag::svg::Geometry::Fill { rings, rule } if zigzag::geom::point_inside(rings, *rule, mid)))
        };
        // Only a satin the line really crosses: over both its rails. (Its
        // ends reach a hair past where they were clicked: a click snapped
        // onto the edge can land a hair inside the rail there.)
        let (ea, eb) = {
            let d = b - a;
            let l = d.len().max(1e-9);
            (a - d * (1.0 / l), b + d * (1.0 / l))
        };
        let crosses = |k: usize| -> bool {
            let (a, b) = (ea, eb);
            let Some(r) = zigzag::design::satin_rails(&self.doc.shapes[k]).into_iter().find_map(|r| r.ok()) else {
                return false;
            };
            let seg_hits = |rail: &[P], closed: bool| -> bool {
                let n = rail.len();
                let m = if closed { n } else { n.saturating_sub(1) };
                (0..m).any(|j| {
                    let (c, d) = (rail[j], rail[(j + 1) % n]);
                    let cr = |o: P, u: P, v: P| (u.x - o.x) * (v.y - o.y) - (u.y - o.y) * (v.x - o.x);
                    let (d1, d2) = (cr(a, b, c), cr(a, b, d));
                    let (d3, d4) = (cr(c, d, a), cr(c, d, b));
                    (d1 * d2 <= 0.0) && (d3 * d4 <= 0.0)
                })
            };
            seg_hits(&r.a, r.closed) && seg_hits(&r.b, r.closed)
        };
        // (Or down its length, from past an end — her too-wide satin
        // sliced in half: it crosses no rail, only the end.)
        let over = |k: usize| -> bool {
            // (Its middle over the satin: between the rails.)
            let Some(r) = zigzag::design::satin_rails(&self.doc.shapes[k]).into_iter().find_map(|r| r.ok()) else {
                return false;
            };
            let ring: Vec<P> = r.a.iter().copied().chain(r.b.iter().rev().copied()).collect();
            zigzag::geom::point_inside(&[ring], zigzag::geom::FillRule::NonZero, (a + b) * 0.5)
        };
        let crosses = |k: usize| -> bool { crosses(k) || (over(k) && self.doc.line_lies_along(k, a, b)) };
        let cands: Vec<usize> = if !sel.is_empty() {
            sel.into_iter().filter(|&k| crosses(k)).collect()
        } else if !picked.is_empty() {
            (0..self.doc.shapes.len()).rev().filter(|&k| built(k) && crosses(k) && on_picked(k)).collect()
        } else {
            (0..self.doc.shapes.len()).rev().filter(|&k| built(k) && crosses(k)).collect()
        };
        if cands.is_empty() {
            return false;
        }
        let mut made = None;
        let done = self.structural(|d| {
            for &k in &cands {
                // Along the satin (a too-wide one split into two narrower
                // ones side by side, as Wilcom's knife does): lengthwise;
                // across it: cut there. Whichever the line does.
                let along = d.line_lies_along(k, a, b);
                // (Each try starts from the design as it was: one that fails
                // half-way never leaves a half-made piece for the next.)
                let start = d.clone();
                let lengthwise = |d: &mut zigzag::document::Document| {
                    let r = d.split_lengthwise(k, a, b);
                    if r.is_err() { *d = start.clone(); }
                    r
                };
                let across = |d: &mut zigzag::document::Document| {
                    let r = d.cut_satin(k, a, b);
                    if r.is_err() { *d = start.clone(); }
                    r
                };
                let tried = if along {
                    lengthwise(d).or_else(|_| across(d))
                } else {
                    across(d).or_else(|_| lengthwise(d))
                };
                if let Ok((x, y)) = tried {
                    if trim {
                        d.shapes[y].params.trim_before = Some(true);
                    }
                    made = Some((x, y));
                    return Ok(());
                }
            }
            anyhow::bail!("no satin built by hand under the line")
        });
        match (done, made) {
            (Ok(()), Some((first, second))) => {
                self.view_tools.split_from = None;
                self.view_tools.split_on = None;
                self.view_tools.close_from = None;
                self.view_tools.rail_from = None;
                self.view_tools.scratch_rungs.clear();
                self.view_tools.scratch_made = None;
                self.view_tools.scratch_label = None;
                self.view_tools.scratch_from = None;
                self.view_tools.cut_flash = Some(((a, b), std::time::Instant::now()));
                self.select_index(Some(second));
                self.status = if first == second {
                    tr("Ring opened here: one satin, starting and ending on your line. Cut again to make two.").into()
                } else if trim {
                    tr("Split and trimmed: two satins, each ending on your line, the thread cut there.").into()
                } else {
                    tr("Split: two satins, each ending on your line. J fuses them back into one.").into()
                };
                true
            }
            _ => false,
        }
    }

    /// Y and Shift+Y: the green wall under the pointer (any object's; not
    /// at its ends, where a new line starts) lit; a click picks it — or,
    /// with Shift+Y on or Shift held, makes it a cut. Whether the click
    /// was taken.
    fn wall_click(&mut self, ui: &egui::Ui, resp: &egui::Response, rect: Rect) -> bool {
        let v = &self.view_tools;
        let idle = v.cut_pts.is_empty() && v.split_from.is_none() && v.close_from.is_none() && v.wall_drag.is_none() && v.scratch_from.is_none();
        let view = self.view;
        let to_s = |q: P| view.to_screen(rect, q);
        // Any wall's end, on any shape (selected or not): a dot to drag, as
        // a point in Illustrator — it moves. (Option on an end is the
        // curve handle's; along a curved wall there are no ends.)
        if let Some((uid, from, _)) = self.view_tools.end_drag {
            if let Some(pos) = resp.interact_pointer_pos().or(resp.hover_pos()) {
                let to = view.to_design(rect, pos);
                self.view_tools.end_drag = Some((uid, from, to));
                ui.painter().circle_filled(pos, 5.0, SPLIT);
            }
            if resp.drag_stopped() || !ui.input(|k| k.pointer.primary_down()) {
                if let Some((uid, from, to)) = self.view_tools.end_drag.take()
                    && to_s(from).distance(to_s(to)) > 3.0
                    && let Some(i) = self.doc.shapes.iter().position(|s| s.uid == uid)
                {
                    let done = self.structural(|d| d.move_split_point(i, from, to).map(|_| ()));
                    self.view_tools.split_pick = None;
                    self.status = match done {
                        Ok(()) => tr("Wall moved.").into(),
                        Err(e) => format!("{e:#}"),
                    };
                }
            }
            return true;
        }
        // A wall grabbed in its middle: it bends into a curve as it's
        // dragged, as a segment does in Illustrator — any object's wall.
        if let Some((uid, (a, b), from, _)) = self.view_tools.wall_mid_drag {
            let Some(i) = self.doc.shapes.iter().position(|s| s.uid == uid) else {
                self.view_tools.wall_mid_drag = None;
                return true;
            };
            let c = self.doc.wall_curve_of(i, a, b).unwrap_or([a, a, b, b]);
            if let Some(pos) = resp.interact_pointer_pos().or(resp.hover_pos()) {
                let to = view.to_design(rect, pos);
                self.view_tools.wall_mid_drag = Some((uid, (a, b), from, to));
                let n = zigzag::document::curve_through(&c, self.bend_through(&c, from, to));
                let pts: Vec<Pos2> = (0..=32).map(|j| to_s(zigzag::document::curve_at(&n, j as f64 / 32.0))).collect();
                ui.painter().add(egui::Shape::line(pts, Stroke::new(2.0, SPLIT)));
            }
            if resp.drag_stopped() || !ui.input(|k| k.pointer.primary_down()) {
                if let Some((_, _, from, to)) = self.view_tools.wall_mid_drag.take()
                    // (A real drag, not a click that wobbled: 6 px on screen.)
                    && to_s(from).distance(to_s(to)) > 6.0
                {
                    let through = self.bend_through(&c, from, to);
                    let done = self.structural(|d| d.bend_split(i, a, b, through));
                    self.view_tools.split_pick = None;
                    self.status = match done {
                        Ok(()) => tr("Wall curved.").into(),
                        Err(e) => format!("{e:#}"),
                    };
                }
            }
            return true;
        }
        if idle
            && resp.drag_started()
            && !ui.input(|k| k.modifiers.alt)
            && let Some(pos) = resp.ctx.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos())
        {
            let mut best: Option<(f32, usize, P)> = None;
            let sel = self.sel_indices();
            for (k, s) in self.doc.shapes.iter().enumerate() {
                if s.params.hidden() || s.params.splits.is_none() {
                    continue;
                }
                // (Only walls that are shown: the selected shapes'.)
                if !sel.is_empty() && !sel.contains(&k) && self.view_tools.split_on != Some(s.uid) {
                    continue;
                }
                let inner = self.doc.wall_curve_inner_points(k);
                for l in s.params.splits.iter().flatten() {
                    for e in [P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0)] {
                        if inner.iter().any(|x| x.dist(e) < 0.5) {
                            continue;
                        }
                        let d = to_s(e).distance(pos);
                        if d <= 7.0 && best.is_none_or(|b| d < b.0) {
                            best = Some((d, s.uid, e));
                        }
                    }
                }
            }
            if let Some((_, uid, e)) = best {
                self.view_tools.end_drag = Some((uid, e, e));
                return true;
            }
            // (Grabbed in the middle, away from its ends: it bends.)
            let mut mid: Option<(f32, usize, usize, (P, P))> = None;
            for (k, s) in self.doc.shapes.iter().enumerate() {
                if s.params.hidden() || s.params.splits.is_none() {
                    continue;
                }
                if !sel.is_empty() && !sel.contains(&k) && self.view_tools.split_on != Some(s.uid) {
                    continue;
                }
                for l in s.params.splits.iter().flatten() {
                    let (a, b) = (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0));
                    if to_s(a).distance(pos) <= 7.0 || to_s(b).distance(pos) <= 7.0 {
                        continue;
                    }
                    let d = seg_dist(pos, to_s(a), to_s(b));
                    if d <= WALL_REACH && mid.is_none_or(|m| d < m.0) {
                        mid = Some((d, s.uid, k, (a, b)));
                    }
                }
            }
            if let Some((_, uid, k, (a, b))) = mid {
                let l = self.doc.wall_curve_of(k, a, b).map_or((a, b), |c| (c[0], c[3]));
                let q = view.to_design(rect, pos);
                self.view_tools.wall_mid_drag = Some((uid, l, q, q));
                return true;
            }
        }
        let shown_sel = self.sel_indices();
        let hit = |pos: Pos2| -> Option<(usize, (P, P))> {
            let mut best: Option<(f32, usize, (P, P))> = None;
            for (k, s) in self.doc.shapes.iter().enumerate() {
                if s.params.hidden() {
                    continue;
                }
                // (Only walls that are shown: the selected shapes'.)
                if !shown_sel.is_empty() && !shown_sel.contains(&k) && self.view_tools.split_on != Some(s.uid) {
                    continue;
                }
                for l in s.params.splits.iter().flatten() {
                    let (a, b) = (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0));
                    if to_s(a).distance(pos) <= 6.0 || to_s(b).distance(pos) <= 6.0 {
                        continue;
                    }
                    let d = seg_dist(pos, to_s(a), to_s(b));
                    if d <= WALL_REACH && best.is_none_or(|x| d < x.0) {
                        best = Some((d, s.uid, (a, b)));
                    }
                }
            }
            best.map(|x| (x.1, x.2))
        };
        // (Pink lines too: where an object was cut from its neighbour.)
        let hit_cut = |pos: Pos2| -> Option<(usize, (P, P))> {
            let mut best: Option<(f32, usize, (P, P))> = None;
            for s in &self.doc.shapes {
                if s.params.hidden() {
                    continue;
                }
                for l in s.params.cuts.iter().flatten() {
                    let (a, b) = (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0));
                    if to_s(a).distance(pos) <= 6.0 || to_s(b).distance(pos) <= 6.0 {
                        continue;
                    }
                    let d = seg_dist(pos, to_s(a), to_s(b));
                    if d <= WALL_REACH && best.is_none_or(|x| d < x.0) {
                        best = Some((d, s.uid, (a, b)));
                    }
                }
            }
            best.map(|x| (x.1, x.2))
        };
        let hov = if idle { resp.hover_pos().and_then(hit) } else { None };
        self.view_tools.split_hover = hov;
        let hov_cut = if idle && hov.is_none() { resp.hover_pos().and_then(hit_cut) } else { None };
        self.view_tools.cut_hover = hov_cut;
        if !(idle && resp.clicked()) {
            return false;
        }
        if resp.interact_pointer_pos().and_then(hit).is_none()
            && let Some((uid, line)) = resp.interact_pointer_pos().and_then(hit_cut)
        {
            self.view_tools.split_pick = None;
            self.view_tools.cut_pick = Some((uid, line));
            self.status = tr("Cut picked: Make it a wall (beside it) joins the two again. Escape lets go.").into();
            return true;
        }
        self.view_tools.cut_pick = None;
        let Some((uid, line)) = resp.interact_pointer_pos().and_then(hit) else { return false };
        if self.view_tools.split_trim {
            self.wall_to_cut(uid, line);
        } else {
            self.view_tools.split_pick = Some((uid, line));
            self.status = tr("Wall picked: Delete or Make it a cut, beside it. Escape lets go.").into();
        }
        true
    }

    /// The wall `line` on object `uid` (and the walls joined end to end
    /// with it) made a cut: the object separated there into objects of
    /// their own.
    pub(crate) fn wall_to_cut(&mut self, uid: usize, line: (P, P)) {
        let Some(i) = self.doc.shapes.iter().position(|s| s.uid == uid) else { return };
        let mut made = Vec::new();
        let mut waiting = false;
        match self.structural(|d| {
            match d.wall_to_cut_or_wait(i, line)? {
                Some(m) => made = m,
                None => waiting = true,
            }
            Ok(())
        }) {
            Ok(()) if waiting => {
                self.view_tools.split_pick = None;
                self.view_tools.split_hover = None;
                self.status = tr("Pink: this line waits. Turn the other junction lines pink too; when they part the shape, it separates.").into();
            }
            Ok(()) => {
                self.view_tools.split_pick = None;
                self.view_tools.split_hover = None;
                self.view_tools.cut_flash = Some((line, std::time::Instant::now()));
                self.set_selection(&made);
                self.status = trn!("Cut line: separated into {n} object there.", "Cut line: separated into {n} objects there.", n = made.len());
            }
            Err(e) => self.status = format!("{}: {e:#}", tr("Couldn't cut there")),
        }
    }

    /// Hand-built satin `i` cut along its angle line from `a` to `b`, the
    /// thread trimmed there; the second piece picked, to say where it
    /// starts.
    pub(crate) fn rung_to_cut(&mut self, i: usize, a: P, b: P) {
        let mut made = None;
        let done = self.structural(|d| {
            let (x, y) = d.cut_satin(i, a, b)?;
            d.shapes[y].params.trim_before = Some(true);
            made = Some((x, y));
            Ok(())
        });
        match (done, made) {
            (Ok(()), Some((_, second))) => {
                self.select_index(Some(second));
                // (No question where it starts: she sets that herself, by
                // hand, when she wants to.)
                self.status = tr("Cut there (red): two pieces, the thread trimmed between them.").into();
            }
            (Err(e), _) => self.status = format!("{}: {e}", tr("Couldn't cut it")),
            _ => {}
        }
    }

    /// Where object `i` is sewn from and to now (its first piece's first
    /// stitch, its last piece's last).
    pub(crate) fn piece_span(&self, i: usize) -> Option<(P, P)> {
        // A hand-built satin: the ends of its rails (it's sewn from their
        // starts to their ends).
        if let Some((ra, rb)) = self.doc.shapes.get(i).and_then(|s| s.params.rails)
            && let Ok(path) = self.doc.edit_path(i)
            && let (Some(a), Some(b)) = (path.get(ra as usize - 1), path.get(rb as usize - 1))
            && let (Some(a0), Some(a1), Some(b0), Some(b1)) =
                (a.anchors.first(), a.anchors.last(), b.anchors.first(), b.anchors.last())
        {
            return Some(((a0.p + b0.p) * 0.5, (a1.p + b1.p) * 0.5));
        }
        let d = &self.design;
        let entries: Vec<usize> = (0..d.satin_columns.len()).filter(|&e| d.satin_columns[e].0 == i).collect();
        let first = d.column_ends.get(*entries.first()?)?.0;
        let last = d.column_ends.get(*entries.last()?)?.1;
        Some((first, last))
    }

    /// Piece `i` made to start at the end nearest `q` (sewn the other way
    /// if that's where it ends now).
    pub(crate) fn pick_start_at(&mut self, i: usize, q: P) {
        self.view_tools.pick_start = None;
        let Some((a, b)) = self.piece_span(i) else { return };
        if q.dist(b) < q.dist(a) {
            self.switch_direction(i);
        }
        self.status = tr("It starts there now (green).").into();
    }

    /// Every split line drawn (Y, Shift+N), in orange, exactly where it was
    /// drawn.
    fn split_lines(&self, painter: &egui::Painter, rect: Rect) {
        // Only the walls of what she's working on (the selected shapes, the
        // one a line is being drawn in), as Wilcom shows only the object in
        // hand — never lines scattered over the whole design. Nothing
        // selected: all of them, to find one.
        let sel = self.sel_indices();
        let on = self.view_tools.split_on;
        for (k, s) in self.doc.shapes.iter().enumerate() {
            if s.params.hidden() {
                continue;
            }
            if !sel.is_empty() && !sel.contains(&k) && on != Some(s.uid) {
                continue;
            }
            // (Along a curved wall, no dots: only its two ends.)
            let inner = if self.tool == Tool::Split && s.params.splits.is_some() { self.doc.wall_curve_inner_points(k) } else { Vec::new() };
            for l in s.params.splits.iter().flatten() {
                let (a, b) = (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0));
                let ends = [self.view.to_screen(rect, a), self.view.to_screen(rect, b)];
                let same = |x: Option<(usize, (P, P))>| x.is_some_and(|(u, (p, q))| u == s.uid && p.dist(a) < 1.0 && q.dist(b) < 1.0);
                if same(self.view_tools.split_pick) || same(self.view_tools.split_hover) {
                    // Picked (or pointed at): lit, for Delete.
                    painter.line_segment(ends, Stroke::new(7.0, Color32::WHITE));
                    painter.line_segment(ends, Stroke::new(4.5, SPLIT));
                } else {
                    painter.line_segment(ends, Stroke::new(2.5, SPLIT));
                }
                // In Y: each end a dot, to drag (any wall, any shape).
                if self.tool == Tool::Split {
                    for (e, q) in ends.into_iter().zip([a, b]) {
                        if inner.iter().any(|x| x.dist(q) < 0.5) {
                            continue;
                        }
                        painter.circle_filled(e, 4.0, Color32::WHITE);
                        painter.circle_stroke(e, 4.0, Stroke::new(1.5, SPLIT));
                    }
                }
            }
            // Where it was cut from its neighbour: pink, clickable (Make it
            // a wall joins the two again).
            for l in s.params.cuts.iter().flatten() {
                let (a, b) = (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0));
                let ends = [self.view.to_screen(rect, a), self.view.to_screen(rect, b)];
                let same = |x: Option<(usize, (P, P))>| x.is_some_and(|(u, (p, q))| u == s.uid && p.dist(a) < 1.0 && q.dist(b) < 1.0);
                if same(self.view_tools.cut_pick) || same(self.view_tools.cut_hover) {
                    painter.line_segment(ends, Stroke::new(7.0, Color32::WHITE));
                    painter.line_segment(ends, Stroke::new(4.5, CUT));
                } else {
                    painter.line_segment(ends, Stroke::new(2.5, CUT));
                }
            }
        }
    }

    /// Every filled shape's outline, thin and blue: the drawing satin is
    /// built inside (N, Z, Y, Shift+N).
    fn artwork_outlines(&self, ui: &egui::Ui, painter: &egui::Painter, rect: Rect) {
        let blue = crate::theme::pal(ui.ctx()).accent;
        for s in &self.doc.shapes {
            if s.params.hidden() {
                continue;
            }
            if let zigzag::svg::Geometry::Fill { rings, .. } = &s.geometry {
                for ring in rings {
                    let pts: Vec<Pos2> = ring.iter().map(|&q| self.view.to_screen(rect, q)).collect();
                    if pts.len() >= 2 {
                        painter.add(egui::Shape::closed_line(pts, Stroke::new(1.2, blue)));
                    }
                }
            }
        }
    }

    /// Write object `i`'s rails and rungs, in one undo step.
    fn set_rails_path(&mut self, i: usize, path: BezPath, said: &str) {
        match self.structural(|d| d.set_path(i, &path)) {
            Ok(()) => self.status = said.into(),
            Err(e) => self.status = format!("{}: {e}", tr("Couldn't change it")),
        }
    }
}

/// Whether `q` is within `reach` of one of `rings`' edges.
fn near_rings(rings: &[Vec<P>], q: P, reach: f64) -> bool {
    rings.iter().any(|r| {
        let n = r.len();
        (0..n).any(|j| {
            let (a, b) = (r[j], r[(j + 1) % n]);
            let ab = b - a;
            let l2 = ab.x * ab.x + ab.y * ab.y;
            let t = if l2 > 0.0 { (((q - a).x * ab.x + (q - a).y * ab.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
            (a + ab * t).dist(q) <= reach
        })
    })
}

impl Studio {
    /// Y: the curved walls of objects `owners`, as Illustrator shows a
    /// curve — its two ends and a handle out of each, on a thin line. A
    /// handle dragged: the curve follows it. Option on a wall's end and
    /// dragged: a handle pulled out of it (a straight wall starts to
    /// curve). Both handles back on their ends: straight again. True while
    /// a handle is in hand (nothing else on the canvas acts then).
    /// Where a wall grabbed at `from` and dragged to `to` should go
    /// through halfway along: a straight one right where the pointer is;
    /// a curved one, its middle moved as far as the pointer moved.
    pub(crate) fn bend_through(&self, c: &[P; 4], from: P, to: P) -> P {
        if c[1].dist(c[0]) < 0.5 && c[2].dist(c[3]) < 0.5 {
            return to;
        }
        let m = zigzag::document::curve_at(c, 0.5);
        P::new(m.x + to.x - from.x, m.y + to.y - from.y)
    }

    pub(crate) fn curve_handles(&mut self, ui: &egui::Ui, resp: &egui::Response, painter: &egui::Painter, rect: Rect, owners: &[usize]) -> bool {
        if self.tool != Tool::Split {
            self.view_tools.handle_drag = None;
            return false;
        }
        let view = self.view;
        let to_s = |q: P| view.to_screen(rect, q);
        let curves: Vec<(usize, [P; 4])> = owners
            .iter()
            .flat_map(|&k| self.doc.wall_curves(k).into_iter().map(move |c| (k, c)))
            .collect();
        let held = self.view_tools.handle_drag;
        for &(k, c) in &curves {
            if held.is_some_and(|(hk, hc, ..)| hk == k && hc == c) {
                continue;
            }
            for (e, h) in [(c[0], c[1]), (c[3], c[2])] {
                if e.dist(h) > 0.5 {
                    painter.line_segment([to_s(e), to_s(h)], Stroke::new(1.0, SPLIT));
                    painter.circle_filled(to_s(h), 4.0, Color32::WHITE);
                    painter.circle_stroke(to_s(h), 4.0, Stroke::new(1.5, SPLIT));
                }
            }
        }
        if held.is_none()
            && self.view_tools.wall_drag.is_none()
            && self.view_tools.split_from.is_none()
            && resp.drag_started()
            && let Some(pos) = resp.ctx.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos())
        {
            let at = view.to_design(rect, pos);
            // A handle grabbed.
            let mut hit = curves.iter().find_map(|&(k, c)| {
                [(1u8, c[1]), (2u8, c[2])]
                    .into_iter()
                    .find(|&(w, h)| to_s(h).distance(pos) <= REACH && h.dist(if w == 1 { c[0] } else { c[3] }) > 0.5)
                    .map(|(w, _)| (k, c, w))
            });
            // Option on a wall's end: a handle pulled out of it.
            if hit.is_none() && ui.input(|i| i.modifiers.alt) {
                'find: for &k in owners {
                    for &(hk, c) in curves.iter().filter(|(hk, _)| *hk == k) {
                        let _ = hk;
                        if to_s(c[0]).distance(pos) <= REACH {
                            hit = Some((k, c, 1));
                            break 'find;
                        }
                        if to_s(c[3]).distance(pos) <= REACH {
                            hit = Some((k, c, 2));
                            break 'find;
                        }
                    }
                    let inner = self.doc.wall_curve_inner_points(k);
                    for l in self.doc.shapes[k].params.splits.iter().flatten() {
                        let (a, b) = (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0));
                        if self.doc.wall_curve_of(k, a, b).is_some() || inner.iter().any(|q| q.dist(a) < 0.5 || q.dist(b) < 0.5) {
                            continue;
                        }
                        if to_s(a).distance(pos) <= REACH {
                            hit = Some((k, [a, a, b, b], 1));
                            break 'find;
                        }
                        if to_s(b).distance(pos) <= REACH {
                            hit = Some((k, [a, a, b, b], 2));
                            break 'find;
                        }
                    }
                }
            }
            if let Some((k, c, w)) = hit {
                self.view_tools.handle_drag = Some((k, c, w, at));
            }
        }
        let Some((k, c, w, _)) = self.view_tools.handle_drag else { return false };
        let mut now = resp.hover_pos().map(|h| view.to_design(rect, h)).unwrap_or(self.view_tools.handle_drag.unwrap().3);
        // (Brought back near its end: onto it — that side straight again.)
        let end = if w == 1 { c[0] } else { c[3] };
        if to_s(now).distance(to_s(end)) <= REACH {
            now = end;
        }
        self.view_tools.handle_drag = Some((k, c, w, now));
        let mut n = c;
        n[w as usize] = now;
        let pts: Vec<Pos2> = (0..=32).map(|j| to_s(zigzag::document::curve_at(&n, j as f64 / 32.0))).collect();
        painter.add(egui::Shape::line(pts, Stroke::new(2.5, SPLIT)));
        for (e, h) in [(n[0], n[1]), (n[3], n[2])] {
            if e.dist(h) > 0.5 {
                painter.line_segment([to_s(e), to_s(h)], Stroke::new(1.0, SPLIT));
                painter.circle_filled(to_s(h), 4.5, SPLIT);
            }
        }
        self.status = tr("Curving the wall: let go where it's right.").into();
        if resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
            self.view_tools.handle_drag = None;
            if to_s(now).distance(to_s(c[w as usize])) > 3.0 {
                let done = self.structural(|d| d.set_wall_curve(k, n[0], n[3], n[1], n[2]));
                self.status = match done {
                    Ok(()) => tr("Wall curved. Drag a handle to shape it; both back on their ends: straight.").into(),
                    Err(e) => format!("{e:#}"),
                };
            }
        }
        true
    }
}

fn seg_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    if len2 <= f32::EPSILON {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// The point of polyline `pts` nearest `q`, and how far.
fn near_on(pts: &[P], q: P) -> (P, f64) {
    let mut best = (pts.first().copied().unwrap_or(q), f64::INFINITY);
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let d = b - a;
        let l2 = d.x * d.x + d.y * d.y;
        let t = if l2 > 1e-12 { (((q - a).x * d.x + (q - a).y * d.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let at = a + d * t;
        let dist = at.dist(q);
        if dist < best.1 {
            best = (at, dist);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use crate::pieces::tests::{L, studio_with};
    use zigzag::geom::P;

    #[test]
    fn z_on_a_traced_satin_takes_that_column_over_with_the_line_set() {
        let mut s = studio_with(L);
        let info = s.satin_info(0);
        let (ra, rb) = info.rails[0].clone();
        let (a, b) = (ra[ra.len() / 2], rb[rb.len() / 2]);
        let moved = (a, b + (b - a) * 0.0 + P::new(0.0, 15.0));
        s.rung_by_hand(0, 0, Some((a, b)), moved);
        s.replan();
        let k = s.sel_index().expect("the column, by hand, selected");
        assert_eq!(s.doc.shapes[k].params.rails, Some((1, 2)), "{}", s.status);
        assert_eq!(s.doc.shapes[0].params.held, Some(vec![0]), "the rest stays automatic");
        let path = s.doc.edit_path(k).unwrap();
        assert!(
            path.iter().skip(2).any(|sp| sp.anchors.len() == 2 && sp.anchors[1].p.dist(moved.1) < 1.0),
            "the angle line where it was put"
        );
        assert!(s.design.per_shape[k] > 0);
    }

    #[test]
    fn n_on_a_traced_satin_adds_a_rung_rail_to_rail() {
        let mut s = studio_with(L);
        let info = s.satin_info(0);
        let (ra, rb) = info.rails[0].clone();
        s.rung_by_hand(0, 0, None, (ra[1], rb[rb.len() - 2]));
        s.replan();
        let k = s.sel_index().unwrap();
        assert_eq!(s.doc.shapes[k].params.rails, Some((1, 2)), "{}", s.status);
    }
}
