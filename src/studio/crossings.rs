//! Crossings: where two satins cross as an X, the faux overpass. Satin is
//! never sewn over satin: the stroke in front is sewn whole; the one behind
//! stops at its edge and starts again at its other edge, the stretch under
//! it not sewn. The crossings are found by themselves, each with the stroke
//! suggested in front (the one sewn later), answered:
//!
//! - Yes: as suggested.
//! - No: the other way round, the other stroke in front.
//! - Manual: the stroke behind selected, in Rails, to set where it stops and
//!   starts by hand (Shift+N, corner to corner across the X).

use crate::app::{Studio, Tool};
use eframe::egui::{self, Rect, Stroke};
use zigzag::document::Crossing;
use zigzag::i18n::tr;

impl Studio {
    /// The crossings in the plan as it is (worked out once a plan).
    fn crossings_now(&mut self) -> Vec<Crossing> {
        if let Some((at, found)) = &self.view_tools.crossings
            && *at == self.replans
        {
            return found.clone();
        }
        let found = self.doc.crossings(&self.design.sew_order);
        self.view_tools.crossings = Some((self.replans, found.clone()));
        found
    }

    /// Canvas drawing and the Yes / No / Manual answers for Crossings.
    pub fn crossings_canvas(&mut self, ui: &egui::Ui, painter: &egui::Painter, rect: Rect) {
        let found = self.crossings_now();
        if found.is_empty() {
            self.status = tr("Crossings: no two satins cross here. (A crossing inside one traced shape: take each stroke over by hand with O first.)").into();
            return;
        }
        let p = crate::theme::pal(ui.ctx());
        let mut answer: Option<(Crossing, u8)> = None;
        for (n, c) in found.iter().enumerate() {
            let at = self.view.to_screen(rect, c.center);
            for &q in &c.corners {
                painter.circle_filled(self.view.to_screen(rect, q), 3.0, p.error);
            }
            painter.circle_stroke(at, 14.0, Stroke::new(2.0, p.error));
            let front = self.names.get(c.front.0).cloned().unwrap_or_default();
            egui::Area::new(ui.id().with(("crossing", n)))
                .fixed_pos(at + egui::vec2(18.0, -12.0))
                .order(egui::Order::Foreground)
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).corner_radius(8).show(ui, |ui| {
                        ui.label(egui::RichText::new(format!("{} {front}?", tr("In front:"))).size(12.0));
                        ui.horizontal(|ui| {
                            if ui.button(tr("Yes")).clicked() {
                                answer = Some((c.clone(), 0));
                            }
                            if ui.button(tr("No")).on_hover_text(tr("The other stroke in front")).clicked() {
                                answer = Some((c.clone(), 1));
                            }
                            if ui.button(tr("Manual")).on_hover_text(tr("Set where the back stroke stops and starts yourself")).clicked() {
                                answer = Some((c.clone(), 2));
                            }
                        });
                    });
                });
        }
        let Some((c, how)) = answer else { return };
        match how {
            0 | 1 => {
                let (front, back) = if how == 0 { (c.front, c.back) } else { (c.back, c.front) };
                match self.structural(|d| d.overpass(front, back)) {
                    Ok(()) => self.status = tr("Crossing set: the front stroke is sewn whole; the back one stops at its edge and starts again past it.").into(),
                    Err(e) => self.status = format!("{}: {e}", tr("Couldn't set the crossing")),
                }
            }
            _ => {
                // The back stroke, by hand: taken over first, then Rails.
                let mut made = None;
                let (bi, bc) = c.back;
                let done = if self.doc.shapes.get(bi).is_some_and(|s| s.params.rails.is_some()) {
                    made = Some(bi);
                    Ok(())
                } else {
                    self.structural(|d| {
                        made = Some(d.manual_piece(bi, bc)?);
                        Ok(())
                    })
                };
                if let (Ok(()), Some(k)) = (done, made) {
                    self.select_index(Some(k));
                    self.set_tool(Tool::Rails);
                    self.status = tr("Shift+N: click a corner of the X on one rail, then the corner across on the other. Do it for both edges of the front stroke, then delete the piece in between.").into();
                }
            }
        }
    }
}

