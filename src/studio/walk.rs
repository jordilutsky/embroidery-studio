//! Walking (W): the needle walks, in small running stitches, from where
//! one stroke ends to where the next begins, inside the letter, and the
//! satin sewn next covers it: no cut, no jump. As cursive is digitized.
//!
//! - W, then click out the path, then W again (or Return): it's the way
//!   the thread comes into the satin it ends in (that satin's `via`, the
//!   planner's hand-drawn travel): sewn through those points, uncut. It
//!   isn't closed into a loop. Backspace takes the last point back; Esc
//!   lets it go.
//! - Shift+W: the selected points of a path (Direct Selection), in order,
//!   made a walking path the same way.
//!
//! Its yellow route can be dragged afterwards like any route. One left in
//! sight (not under the satin sewn over it) is a warning before export.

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
        let snap_to = |pos: Pos2| -> P {
            let mut best: Option<(f32, P)> = None;
            for (e, &(_, _, _)) in self.design.satin_columns.iter().enumerate() {
                if let Some(&(a, b)) = self.design.column_ends.get(e) {
                    for q in [a, b] {
                        let d = self.view.to_screen(rect, q).distance(pos);
                        if d <= SNAP && best.is_none_or(|(bd, _)| d < bd) {
                            best = Some((d, q));
                        }
                    }
                }
            }
            best.map_or(self.view.to_design(rect, pos), |(_, q)| q)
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

    /// The walking path drawn: the way the thread comes into the satin it
    /// ends in, uncut. One undo step.
    pub fn finish_walk(&mut self) {
        let pts = std::mem::take(&mut self.view_tools.walk);
        if pts.len() < 2 {
            self.status = tr("A walking path needs two points or more.").into();
            return;
        }
        // The satin it walks into: under its last point, or (none) under
        // the point nearest the end that's under one.
        let into = pts.iter().rev().find_map(|&q| {
            (0..self.doc.shapes.len()).rev().find(|&k| {
                let s = &self.doc.shapes[k];
                s.params.kind == Some(zigzag::params::Kind::Satin)
                    && zigzag::checks::satin_area(s)
                        .is_some_and(|(rings, rule)| zigzag::geom::point_inside(&rings, rule, q))
            })
        });
        let Some(k) = into else {
            self.view_tools.walk = pts;
            self.status = tr("End the walk inside the satin it leads into, so the satin covers it.").into();
            return;
        };
        let via: Vec<(f64, f64)> = pts.iter().map(|q| (q.x / 10.0, q.y / 10.0)).collect();
        match self.structural(|d| {
            d.shapes[k].params.via = Some(via);
            Ok(())
        }) {
            Ok(()) => {
                self.status = tr("Walking path set: the needle walks there in running stitches, uncut, and the satin covers it.").into();
            }
            Err(e) => self.status = format!("{}: {e}", tr("Couldn't set the walking path")),
        }
    }
}
