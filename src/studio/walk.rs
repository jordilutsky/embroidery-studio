//! Walking (W): the needle walks, in small running stitches, from where
//! one stroke ends to where the next begins, inside the letter, and the
//! satin sewn next covers it: no cut, no jump. As cursive is digitized.
//!
//! - W, then click out the path, then W again (or Return): a line of
//!   running stitches of its own, sewn uncut into the satin it ends under,
//!   just before it. It isn't closed into a loop, and needn't end under a
//!   satin yet. Backspace takes the last point back; Esc lets it go.
//! - Shift+W: the selected points of a path (Direct Selection), in order,
//!   made a walking path the same way.
//!
//! Its points can be moved and deleted like any path's (Direct Selection).
//! One left in sight (not under satin sewn after it) is a warning before
//! export.

use crate::app::Studio;
use crate::cursors::Glyph;
use crate::icons::Icon;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use zigzag::geom::P;
use zigzag::i18n::tr;

/// Snap (screen points) to a piece's dot or a path's point.
const SNAP: f32 = 9.0;

impl Studio {
    /// Canvas input and drawing for Walking.
    pub fn walk_canvas(&mut self, ui: &egui::Ui, resp: &egui::Response, painter: &egui::Painter, rect: Rect) {
        self.want_cursor(Glyph::Cross(Some(Icon::Walk)));
        let [r, g, b] = crate::tools::ROUTE_RGB;
        let yellow = Color32::from_rgb(r, g, b);
        let edge = Color32::from_rgba_unmultiplied(0, 0, 0, 150);
        let (enter, esc, back) = ui.ctx().input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
                !self.view_tools.walk.is_empty()
                    && (i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)),
            )
        });
        if esc {
            self.view_tools.walk.clear();
            self.status = tr("Walking path let go.").into();
        }
        if back {
            self.view_tools.walk.pop();
        }
        if enter {
            self.finish_walk();
            return;
        }
        // Where a click would go: snapped to a piece's dot near the pointer.
        // (The dots to snap to, taken first: the closure then holds no
        // borrow of the studio.)
        let mut dots: Vec<P> = self.design.column_ends.iter().flat_map(|&(a, b)| [a, b]).collect();
        dots.extend(self.sections().iter().flat_map(|s| [s.start, s.end]));
        let view = self.view;
        let snap_to = |pos: Pos2| -> P {
            let mut best: Option<(f32, P)> = None;
            for &q in &dots {
                let d = view.to_screen(rect, q).distance(pos);
                if d <= SNAP && best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, q));
                }
            }
            best.map_or(view.to_design(rect, pos), |(_, q)| q)
        };
        let mut pts: Vec<Pos2> = self.view_tools.walk.iter().map(|&q| self.view.to_screen(rect, q)).collect();
        if let Some(h) = resp.hover_pos() {
            pts.push(self.view.to_screen(rect, snap_to(h)));
        }
        if pts.len() >= 2 {
            painter.add(egui::Shape::line(pts.clone(), Stroke::new(5.0, edge)));
            painter.add(egui::Shape::dashed_line(&pts, Stroke::new(2.5, yellow), 4.0, 3.0));
        }
        for q in &pts[..self.view_tools.walk.len()] {
            painter.circle_filled(*q, 4.0, edge);
            painter.circle_filled(*q, 2.8, yellow);
        }
        // An end of a walking path already made, dragged: let go on a dot,
        // it snaps on there.
        if self.view_tools.walk.is_empty() {
            let ends: Vec<(usize, bool, P)> = self
                .doc
                .shapes
                .iter()
                .filter(|s| s.params.walk == Some(true))
                .filter_map(|s| {
                    let zigzag::svg::Geometry::Stroke { lines, .. } = &s.geometry else { return None };
                    let l = &lines.last()?.0;
                    Some([(s.uid, false, *lines.first()?.0.first()?), (s.uid, true, *l.last()?)])
                })
                .flatten()
                .collect();
            for &(_, _, q) in &ends {
                painter.circle_stroke(self.view.to_screen(rect, q), 6.0, Stroke::new(2.0, yellow));
            }
            if resp.drag_started()
                && let Some(pos) = resp.interact_pointer_pos()
                && let Some(&(uid, last, _)) =
                    ends.iter().find(|e| self.view.to_screen(rect, e.2).distance(pos) <= SNAP)
            {
                self.view_tools.walk_drag = Some((uid, last));
            }
            if let Some((uid, last)) = self.view_tools.walk_drag {
                if let Some(pos) = resp.interact_pointer_pos() {
                    painter.circle_filled(self.view.to_screen(rect, snap_to(pos)), 5.0, yellow);
                }
                if resp.drag_stopped() {
                    self.view_tools.walk_drag = None;
                    if let (Some(pos), Some(k)) =
                        (resp.interact_pointer_pos(), self.doc.shapes.iter().position(|s| s.uid == uid))
                        && let Ok(mut path) = self.doc.edit_path(k)
                    {
                        let at = snap_to(pos);
                        let sp = if last { path.last_mut() } else { path.first_mut() };
                        if let Some(sp) = sp {
                            let a = if last { sp.anchors.last_mut() } else { sp.anchors.first_mut() };
                            if let Some(a) = a {
                                let d = at - a.p;
                                a.p = at;
                                a.h_in = a.h_in + d;
                                a.h_out = a.h_out + d;
                            }
                        }
                        if self.structural(|d| d.set_path(k, &path)).is_ok() {
                            self.status = tr("Walking path's end moved there.").into();
                        }
                    }
                }
                return;
            }
        }
        if resp.clicked()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            self.view_tools.walk.push(snap_to(pos));
            self.status = tr("Walking: click the next point; W again (or Return) when the walk's done.").into();
        }
    }

    /// Shift+W: the selected points of the path being edited, in order,
    /// as a walking path.
    pub fn walk_from_selected_points(&mut self) {
        let Some(uid) = self.path_edit.points_of else {
            self.status = tr("Select points on a path first (Direct Selection, A), then Shift+W.").into();
            return;
        };
        let Some(i) = self.doc.shapes.iter().position(|s| s.uid == uid) else { return };
        let Ok(path) = self.doc.edit_path(i) else { return };
        let mut sel = self.path_edit.selected.clone();
        sel.sort_unstable();
        let pts: Vec<P> = sel
            .iter()
            .filter_map(|&(s, k)| path.get(s)?.anchors.get(k).map(|a| a.p))
            .collect();
        if pts.len() < 2 {
            self.status = tr("Select two or more points in a row, then Shift+W.").into();
            return;
        }
        self.view_tools.walk = pts;
        self.finish_walk();
    }

    /// The walking path drawn: a line of running stitches of its own (the
    /// `walk` setting), sewn uncut into what's sewn next, and just before
    /// the satin it ends under (the planner sees to that), so that satin
    /// covers it. It needn't end under one yet: build the satin over it
    /// later (a warning says so until then). Its points can be moved or
    /// deleted like any path's. One undo step.
    pub fn finish_walk(&mut self) {
        let pts = std::mem::take(&mut self.view_tools.walk);
        if pts.len() < 2 {
            self.status = tr("A walking path needs two points or more.").into();
            return;
        }
        // Its thread: the satin it ends under's, else what's selected, else
        // the first object's.
        let end = *pts.last().unwrap();
        let under = (0..self.doc.shapes.len()).rev().find(|&k| {
            let s = &self.doc.shapes[k];
            s.params.kind == Some(zigzag::params::Kind::Satin)
                && zigzag::checks::satin_area(s).is_some_and(|(rings, rule)| zigzag::geom::point_inside(&rings, rule, end))
        });
        let color = under
            .or(self.sel_index())
            .or((!self.doc.shapes.is_empty()).then_some(0))
            .and_then(|k| self.doc.shapes.get(k))
            .map_or([0, 0, 0], |s| s.color);
        let path: zigzag::bezier::BezPath = vec![zigzag::bezier::SubPath {
            anchors: pts.iter().map(|&q| zigzag::bezier::Anchor::corner(q)).collect(),
            closed: false,
        }];
        let mut made = None;
        let done = self.structural(|d| {
            let k = d.add_drawing_path(&path, color, zigzag::params::Kind::Run)?;
            let uid = d.shapes[k].uid;
            d.shapes[k].params.walk = Some(true);
            d.shapes[k].params.join = Some(zigzag::params::Join::Run);
            d.sync()?;
            made = Some(uid);
            Ok(())
        });
        // (Found by its uid, once the step's done: saving can move it.)
        let made = made.and_then(|u| self.doc.shapes.iter().position(|s| s.uid == u));
        match (done, made) {
            (Ok(()), Some(k)) => {
                self.select_index(Some(k));
                self.status = if under.is_some() {
                    tr("Walking path made: sewn just before the satin it ends under, uncut, and covered by it.").into()
                } else {
                    tr("Walking path made. It isn't under a satin yet: build one over it (N), and it's covered.").into()
                };
            }
            (Err(e), _) => self.status = format!("{}: {e}", tr("Couldn't make the walking path")),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::pieces::tests::{TWO_BARS, bounds, studio_with};
    use zigzag::geom::P;

    #[test]
    fn a_walking_path_needn_t_connect_and_shows_a_warning_till_covered() {
        let mut s = studio_with(TWO_BARS);
        let n = s.doc.shapes.len();
        // Out on the cloth, under nothing.
        s.view_tools.walk = vec![P::new(-300.0, 600.0), P::new(-200.0, 650.0), P::new(-150.0, 700.0)];
        s.finish_walk();
        s.replan();
        assert_eq!(s.doc.shapes.len(), n + 1, "kept: {}", s.status);
        let w = s.sel_index().unwrap();
        let what: Vec<String> = s.doc.shapes.iter().map(|x| format!("{} walk={:?} kind={:?}", x.id, x.params.walk, x.params.kind)).collect();
        assert_eq!(s.doc.shapes[w].params.walk, Some(true), "selected {w}: {what:?}; {}", s.status);
        let issues = zigzag::checks::check(&s.doc.shapes, &s.design, &s.doc.plan_options(), None);
        assert!(issues.iter().any(|i| i.shape == Some(w) && i.message.contains("walking path shows")), "{issues:?}");
    }

    #[test]
    fn a_walking_path_is_sewn_just_before_the_satin_it_ends_under() {
        let mut s = studio_with(TWO_BARS);
        // From the first bar's foot up inside the second bar.
        let (a, b) = bounds(&s, 0);
        let x2 = a.x + (b.x - a.x) * 0.95;
        let y = (a.y + b.y) * 0.5;
        s.view_tools.walk = vec![P::new(x2, b.y - 5.0), P::new(x2, y)];
        s.finish_walk();
        s.replan();
        let w = s.sel_index().unwrap();
        let pos = |k: usize| s.design.sew_order.iter().position(|&x| x == k).unwrap();
        assert!(pos(w) < pos(0), "walk {} before the satin {}", pos(w), pos(0));
        let issues = zigzag::checks::check(&s.doc.shapes, &s.design, &s.doc.plan_options(), None);
        assert!(!issues.iter().any(|i| i.shape == Some(w) && i.message.contains("walking path shows")), "{issues:?}");
    }
}
