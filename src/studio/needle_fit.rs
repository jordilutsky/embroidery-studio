//! Needle-Point Fit (X; Shift+X for gaps): lasso where two shapes meet. The one sewn first
//! (the back) is shown where it would change: Delete trims it back to
//! where the front one's needle points land (plus the overlap set in the
//! bar over the canvas); with Shift held while lassoing, it's a gap, and
//! Return grows the back across it to the front. Swap switches which is back.

use crate::app::{Studio, Tool};
use crate::cursors::Glyph;
use crate::icons::Icon;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use zigzag::geom::{P, Polyline};
use zigzag::i18n::tr;
use zigzag::tr;
use zigzag::svg::Geometry;

/// The two shapes a lasso is round, (back, front): the filled, shown
/// shapes most of whose area inside it is largest, the one sewn first
/// the back.
pub(crate) fn fit_pair(s: &Studio, area: &[P]) -> Option<(usize, usize)> {
    if area.len() < 3 {
        return None;
    }
    let lasso = vec![area.to_vec()];
    let mut found: Vec<(f64, usize)> = Vec::new();
    for (i, sh) in s.doc.shapes.iter().enumerate() {
        if sh.params.hidden() {
            continue;
        }
        let Geometry::Fill { rings, rule } = &sh.geometry else { continue };
        let inside = zigzag::boolean::pathfinder(
            &[(rings.clone(), *rule), (lasso.clone(), zigzag::geom::FillRule::EvenOdd)],
            zigzag::boolean::PathOp::Intersect,
        );
        let a: f64 = inside.iter().map(|r| zigzag::boolean::ring_area(r).abs()).sum();
        if a > 4.0 {
            found.push((a, i));
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (a, b) = (found.first()?.1, found.get(1)?.1);
    // Sewn first: earlier in the plan's order (or the document's).
    let at = |i: usize| s.design.sew_order.iter().position(|&k| k == i).unwrap_or(i);
    Some(if at(a) <= at(b) { (a, b) } else { (b, a) })
}

impl Studio {
    pub(crate) fn needle_fit_canvas(&mut self, ui: &egui::Ui, resp: &egui::Response, painter: &egui::Painter, rect: Rect) {
        self.want_cursor(Glyph::Cross(Some(Icon::PathEraser)));
        let px = self.view.scale as f64 / 10.0;
        let to_s = |q: P| self.view.to_screen(rect, q);
        // The loop, drawn as it's dragged.
        if resp.drag_started_by(egui::PointerButton::Primary)
            && let Some(at) = ui.input(|i| i.pointer.press_origin())
        {
            self.view_tools.fit_lasso = vec![self.view.to_design(rect, at)];
            self.view_tools.fit_area.clear();
            self.view_tools.fit_preview = None;
        }
        if resp.dragged_by(egui::PointerButton::Primary)
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let q = self.view.to_design(rect, pos);
            if self.view_tools.fit_lasso.last().is_none_or(|l| l.dist(q) * px >= 1.5) {
                self.view_tools.fit_lasso.push(q);
            }
            ui.ctx().request_repaint();
        }
        if resp.drag_stopped() && self.view_tools.fit_lasso.len() >= 3 {
            self.view_tools.fit_area = std::mem::take(&mut self.view_tools.fit_lasso);
            self.view_tools.fit_close = self.view_tools.fit_gap_mode || ui.input(|i| i.modifiers.shift);
            self.view_tools.fit_swap = false;
            self.view_tools.fit_preview = None;
        }
        // Yellow circles: spots that may sew lumpy (overlaps past the
        // overlap asked for) or leave fabric showing (small gaps), to lasso.
        let (rev, ov) = (self.doc.rev(), self.view_tools.fit_overlap_mm);
        let fresh = |r: u64, o: f64| r == rev && (o - ov).abs() < 1e-9;
        if let Some((r, o, rx)) = self.view_tools.uneven_job.take() {
            match rx.try_recv() {
                Ok(spots) => {
                    if fresh(r, o) {
                        self.view_tools.uneven = Some((r, o, spots));
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.view_tools.uneven_job = Some((r, o, rx));
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                }
                Err(_) => {}
            }
        }
        let have = self.view_tools.uneven.as_ref().is_some_and(|(r, o, _)| fresh(*r, *o));
        let going = self.view_tools.uneven_job.as_ref().is_some_and(|(r, o, _)| fresh(*r, *o));
        if !have && !going {
            let doc = self.doc.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(doc.uneven_spots(ov));
            });
            self.view_tools.uneven_job = Some((rev, ov, rx));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some((_, _, spots)) = &self.view_tools.uneven {
            let yellow = Color32::from_rgb(255, 204, 0);
            for &(c, size, gap) in spots {
                let r = (size * px) as f32 + 6.0;
                painter.circle_stroke(to_s(c), r, Stroke::new(2.5, yellow));
                if gap {
                    painter.circle_stroke(to_s(c), r - 4.0, Stroke::new(1.0, yellow));
                }
            }
            if resp.hovered() && self.view_tools.fit_area.is_empty() && self.view_tools.fit_lasso.is_empty() && !spots.is_empty() {
                self.status = tr!("{n} yellow spots may sew uneven (single ring: overlap, double ring: gap). Lasso one: Delete trims, Shift+X then Return closes a gap.", n = spots.len());
            }
        }
        let ring: &[P] = if self.view_tools.fit_lasso.is_empty() { &self.view_tools.fit_area } else { &self.view_tools.fit_lasso };
        if ring.len() > 1 {
            let mut pts: Vec<Pos2> = ring.iter().map(|&q| to_s(q)).collect();
            if self.view_tools.fit_lasso.is_empty() {
                pts.push(pts[0]);
            }
            painter.add(egui::Shape::line(pts, Stroke::new(2.0, Color32::from_white_alpha(200))));
        }
        // What would change: red where it's trimmed, green where a gap's
        // filled; the back shape outlined.
        if !self.view_tools.fit_area.is_empty() {
            let rev = self.doc.rev();
            let key = (rev, self.view_tools.fit_close, self.view_tools.fit_swap, self.view_tools.fit_overlap_mm.to_bits());
            if self.view_tools.fit_preview.as_ref().is_none_or(|p| p.0 != key) {
                let made = fit_pair(self, &self.view_tools.fit_area).map(|(b, f)| {
                    let (b, f) = if self.view_tools.fit_swap { (f, b) } else { (b, f) };
                    let rings = self
                        .doc
                        .needle_fit_preview(b, f, &self.view_tools.fit_area, self.view_tools.fit_overlap_mm, self.view_tools.fit_close)
                        .unwrap_or_default();
                    (b, f, rings)
                });
                self.view_tools.fit_preview = Some((key, made));
            }
            if let Some((_, Some((b, _, rings)))) = &self.view_tools.fit_preview {
                if let Some(sh) = self.doc.shapes.get(*b) {
                    crate::canvas::draw_outline(painter, rect, &self.view, sh, Stroke::new(1.5, Color32::WHITE));
                }
                let c = if self.view_tools.fit_close {
                    Color32::from_rgba_unmultiplied(40, 200, 90, 150)
                } else {
                    Color32::from_rgba_unmultiplied(230, 40, 40, 150)
                };
                for r in rings.iter().filter(|r| r.len() >= 3) {
                    let pts: Vec<Pos2> = r.iter().map(|&q| to_s(q)).collect();
                    painter.add(egui::Shape::closed_line(pts.clone(), Stroke::new(2.0, c)));
                    // (Filled as a fan from its first point: rough, but
                    // the outline over it says where it is.)
                    for w in pts.windows(2).skip(1) {
                        painter.add(egui::Shape::convex_polygon(vec![pts[0], w[0], w[1]], c.gamma_multiply(0.5), Stroke::NONE));
                    }
                }
            }
        }
        // The bar over the canvas: the overlap, swap, and what the keys do.
        let mut swap = false;
        egui::Area::new(ui.make_persistent_id("needle-fit-bar"))
            .pivot(egui::Align2::CENTER_TOP)
            .fixed_pos(rect.center_top() + Vec2::new(0.0, crate::theme::space::M))
            .constrain_to(rect)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(tr("Needle-Point Fit")).strong());
                        ui.label(tr("Overlap"));
                        ui.add(
                            egui::DragValue::new(&mut self.view_tools.fit_overlap_mm)
                                .range(0.0..=5.0)
                                .speed(0.05)
                                .fixed_decimals(2)
                                .suffix(" mm"),
                        )
                        .on_hover_text(tr("How far the back shape still reaches in under the front one's stitches. 0: they just meet."));
                        if ui
                            .button(tr("Swap"))
                            .on_hover_text(tr("Swap which shape is cut back (the one sewn first, normally)"))
                            .clicked()
                        {
                            swap = true;
                        }
                        let hint = if self.view_tools.fit_area.is_empty() {
                            tr("Lasso where two shapes meet · Shift+lasso a gap")
                        } else if self.view_tools.fit_close {
                            tr("Return: close the gap · Esc: let go")
                        } else {
                            tr("Delete: trim to the needle points · Esc: let go")
                        };
                        ui.label(egui::RichText::new(hint).weak());
                    });
                });
            });
        if swap {
            self.view_tools.fit_swap = !self.view_tools.fit_swap;
        }
        let _ = Tool::NeedleFit;
    }

    /// The lassoed spot fitted (Delete: trim; Return: close the gap).
    pub(crate) fn needle_fit_apply(&mut self, close: bool) {
        let area = self.view_tools.fit_area.clone();
        let Some((b, f)) = fit_pair(self, &area) else {
            self.status = tr("Lasso a spot where two filled shapes meet.").into();
            return;
        };
        let (b, f) = if self.view_tools.fit_swap { (f, b) } else { (b, f) };
        let overlap = self.view_tools.fit_overlap_mm;
        match self.structural(|d| d.needle_fit(b, f, &area, overlap, close)) {
            Ok(()) => {
                self.view_tools.fit_area.clear();
                self.view_tools.fit_preview = None;
                self.status = if close {
                    tr!("Gap closed: it reaches {mm} mm under the front shape's stitches.", mm = format!("{overlap:.2}"))
                } else {
                    tr!("Trimmed to the needle points ({mm} mm overlap).", mm = format!("{overlap:.2}"))
                };
            }
            Err(e) => self.status = format!("{}: {e:#}", tr("Couldn't fit it")),
        }
    }
}

/// (Kept for the preview's type.)
pub(crate) type FitPreview = ((u64, bool, bool, u64), Option<(usize, usize, Vec<Polyline>)>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lassoed_overlap_is_trimmed_with_delete_and_undone_in_one_step() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="40mm" viewBox="0 0 100 40">
            <rect id="back fill pc=0" x="0" y="5" width="20" height="20" fill="#c00000"/>
            <rect id="front fill pc=0" x="16" y="5" width="20" height="20" fill="#0000c0"/>
        </svg>"##;
        let mut s = crate::pieces::tests::studio_with(svg);
        let xs = |s: &Studio, i: usize| match &s.doc.shapes[i].geometry {
            Geometry::Fill { rings, .. } => rings.iter().flatten().map(|p| p.x).fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x))),
            _ => unreachable!(),
        };
        let (front_left, _) = xs(&s, 1);
        let (lo, hi) = (xs(&s, 0).0 - 20.0, xs(&s, 1).1 + 20.0);
        let ys: Vec<f64> = match &s.doc.shapes[0].geometry {
            Geometry::Fill { rings, .. } => rings.iter().flatten().map(|p| p.y).collect(),
            _ => unreachable!(),
        };
        let (top, bottom) = (ys.iter().cloned().fold(f64::MAX, f64::min) - 20.0, ys.iter().cloned().fold(f64::MIN, f64::max) + 20.0);
        s.set_tool(Tool::NeedleFit);
        s.view_tools.fit_area = vec![P::new(lo, top), P::new(hi, top), P::new(hi, bottom), P::new(lo, bottom)];
        assert_eq!(fit_pair(&s, &s.view_tools.fit_area), Some((0, 1)), "the one sewn first is the back");
        s.view_tools.fit_overlap_mm = 0.5;
        let undos = s.undo.len();
        s.needle_fit_apply(false);
        assert!((xs(&s, 0).1 - (front_left + 5.0)).abs() < 1.5, "{}: {:?}", s.status, xs(&s, 0));
        assert_eq!(s.undo.len(), undos + 1);
        assert!(s.view_tools.fit_area.is_empty(), "let go of once done");
    }
}
