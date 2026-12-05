//! Crossings: where a traced satin crosses itself as an X, the faux
//! overpass. Satin is never sewn over satin: the front stroke is sewn whole
//! through the middle; the back stroke stops at its edge and starts again
//! at its other edge. Found by themselves, each with the way it's sewn now
//! suggested, answered:
//!
//! - Yes: as suggested. No: the other stroke in front. (Each: two lines
//!   along the front stroke's edges, the shape cut along them before it's
//!   cut into columns, so the back stroke's two parts end on them.)
//! - Manual: Rails with Shift: connect the X's corners yourself, a pair at
//!   a time, each pair one of those lines.
//! - Once set: Flip, or Undo.

use crate::app::{Studio, Tool};
use eframe::egui::{self, Rect, Stroke};
use zigzag::document::Junction;
use zigzag::geom::P;
use zigzag::i18n::tr;

enum Answer {
    Set(usize),
    Flip(usize),
    Clear(usize),
    Manual,
    /// Bad recognition: not a junction at all. Its lines go (and any set).
    NotOne(Option<usize>),
}

impl Studio {
    /// The crossings, worked out once a plan.
    pub(crate) fn junctions_now(&mut self) -> Vec<Junction> {
        self.junctions_now_of(None)
    }

    /// The crossings of only the objects `only` (all: None), worked out
    /// once a plan (and once for each set of objects asked about).
    pub(crate) fn junctions_now_of(&mut self, only: Option<&[usize]>) -> Vec<Junction> {
        let key: Option<Vec<usize>> = only.map(|o| o.to_vec());
        if let Some((at, k, found)) = &self.view_tools.crossings
            && *at == self.replans
            && *k == key
        {
            return found.clone();
        }
        let found = self.doc.junctions_of(only);
        self.view_tools.crossings = Some((self.replans, key, found.clone()));
        found
    }

    /// N from scratch: the crossings of the shapes being built on asked
    /// about right there (which stroke is in front), so the back one stops
    /// at the front one's edges — no satin on satin.
    #[allow(dead_code)]
    pub(crate) fn scratch_crossings(&mut self, ui: &egui::Ui, painter: &egui::Painter, rect: Rect, srcs: &[usize]) {
        let found = self.junctions_now();
        if !found.iter().any(|j| srcs.contains(&j.shape)) {
            return;
        }
        self.crossings_canvas(ui, painter, rect);
    }

    /// Canvas drawing and the answers for Crossings.
    pub fn crossings_canvas(&mut self, ui: &egui::Ui, painter: &egui::Painter, rect: Rect) {
        let gone = self.view_tools.crossing_gone.clone();
        let found: Vec<Junction> = self
            .junctions_now()
            .into_iter()
            .filter(|j| !gone.iter().any(|c| c.dist(j.center) < 2.0))
            .collect();
        if found.is_empty() {
            self.status = tr("Crossings: no satin here crosses itself. (Set a traced shape to satin first.)").into();
            return;
        }
        let p = crate::theme::pal(ui.ctx());
        let to_s = |q: P| self.view.to_screen(rect, q);
        let mut answer: Option<(Junction, Answer)> = None;
        for (n, j) in found.iter().enumerate() {
            let way = j.set.unwrap_or(j.suggested);
            for &q in &j.corners {
                painter.circle_filled(to_s(q), 3.5, p.error);
            }
            for &(a, b) in &j.ways[way] {
                painter.line_segment([to_s(a), to_s(b)], Stroke::new(if j.set.is_some() { 3.0 } else { 2.0 }, p.error));
            }
            egui::Area::new(egui::Id::new(("tq-crossing", n)))
                .fixed_pos(to_s(j.center) + egui::vec2(18.0, -12.0))
                .order(egui::Order::Foreground)
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).corner_radius(8).show(ui, |ui| {
                        match j.set {
                            None => {
                                ui.label(egui::RichText::new(tr("This stroke in front? (red: where the other one stops)")).size(12.0));
                                ui.horizontal(|ui| {
                                    if ui.button(tr("Yes")).clicked() {
                                        answer = Some((j.clone(), Answer::Set(j.suggested)));
                                    }
                                    if ui.button(tr("No")).on_hover_text(tr("The other stroke in front")).clicked() {
                                        answer = Some((j.clone(), Answer::Set(1 - j.suggested)));
                                    }
                                    if ui.button(tr("Manual")).on_hover_text(tr("Connect the X's corners yourself with Shift+N")).clicked() {
                                        answer = Some((j.clone(), Answer::Manual));
                                    }
                                    if ui.button(tr("Not a junction")).on_hover_text(tr("Wrongly spotted: its red lines go away")).clicked() {
                                        answer = Some((j.clone(), Answer::NotOne(None)));
                                    }
                                });
                            }
                            Some(w) => {
                                ui.label(egui::RichText::new(tr("Set: this stroke is in front.")).size(12.0));
                                ui.horizontal(|ui| {
                                    if ui.button(tr("Flip")).on_hover_text(tr("The other stroke in front")).clicked() {
                                        answer = Some((j.clone(), Answer::Flip(w)));
                                    }
                                    if ui.button(tr("Undo")).clicked() {
                                        answer = Some((j.clone(), Answer::Clear(w)));
                                    }
                                    if ui.button(tr("Not a junction")).on_hover_text(tr("Wrongly spotted: its lines go away")).clicked() {
                                        answer = Some((j.clone(), Answer::NotOne(Some(w))));
                                    }
                                });
                            }
                        }
                    });
                });
        }
        let Some((j, how)) = answer else { return };
        let i = j.shape;
        let done = match how {
            Answer::Set(w) => self.structural(|d| {
                for &(a, b) in &j.ways[w] {
                    d.add_split(i, a, b)?;
                }
                Ok(())
            }),
            Answer::Flip(w) => self.structural(|d| {
                d.remove_splits(i, &j.ways[w])?;
                for &(a, b) in &j.ways[1 - w] {
                    d.add_split(i, a, b)?;
                }
                Ok(())
            }),
            Answer::Clear(w) => self.structural(|d| d.remove_splits(i, &j.ways[w])),
            Answer::NotOne(set) => {
                if let Some(w) = set {
                    let _ = self.structural(|d| d.remove_splits(i, &j.ways[w]));
                }
                self.view_tools.crossing_gone.push(j.center);
                self.status = tr("Not a junction: its lines are gone.").into();
                return;
            }
            Answer::Manual => {
                self.select_index(Some(i));
                self.set_tool(Tool::Rails);
                self.status = tr("Hold Shift and click two corners of the X: that's one edge of the front stroke. Then the other two.").into();
                return;
            }
        };
        self.status = match done {
            Ok(()) => tr("Crossing set: the front stroke is sewn whole; the other stops at its edge and starts again past it.").into(),
            Err(e) => format!("{}: {e}", tr("Couldn't set the crossing")),
        };
    }
}
