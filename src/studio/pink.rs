//! Pink select (Shift+S): point at a piece and it lights up pink — just
//! that piece: an object, or the part of one its walls close off (a square
//! cut out of a shape lights up on its own, and so does the ring round
//! it). A click selects it.

use crate::app::Studio;
use crate::cursors::Glyph;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use zigzag::geom::P;
use zigzag::i18n::tr;

const PINK: Color32 = Color32::from_rgb(255, 60, 170);

impl Studio {
    /// The piece of the design under `q`: the topmost filled object there,
    /// and the part of it its walls close off. (Its uid, that area.)
    pub(crate) fn pink_piece_at(&mut self, q: P) -> Option<(usize, Vec<Vec<P>>)> {
        for k in (0..self.doc.shapes.len()).rev() {
            let s = &self.doc.shapes[k];
            if s.params.hidden() {
                continue;
            }
            let zigzag::svg::Geometry::Fill { rings, rule } = &s.geometry else { continue };
            if !zigzag::geom::point_inside(rings, *rule, q) {
                continue;
            }
            let uid = s.uid;
            let parts = match &self.view_tools.pink_parts {
                Some((at, u, parts)) if *at == self.replans && *u == uid => parts.clone(),
                _ => {
                    let parts = self.doc.walled_pieces(k).unwrap_or_default();
                    self.view_tools.pink_parts = Some((self.replans, uid, parts.clone()));
                    parts
                }
            };
            let area = parts
                .into_iter()
                .find(|p| zigzag::geom::point_inside(p, zigzag::geom::FillRule::EvenOdd, q))
                .unwrap_or_else(|| rings.clone());
            return Some((uid, area));
        }
        None
    }

    /// Canvas input and drawing for Pink select.
    pub(crate) fn pink_select_canvas(&mut self, _ui: &egui::Ui, resp: &egui::Response, painter: &egui::Painter, rect: Rect) {
        self.want_cursor(Glyph::Cross(None));
        let view = self.view;
        let hover = resp.hover_pos().map(|h| view.to_design(rect, h));
        self.view_tools.pink_hover = hover.and_then(|q| self.pink_piece_at(q));
        if let Some((_, area)) = &self.view_tools.pink_hover {
            crate::canvas::paint_solid(painter, rect, &view, area, Color32::from_rgba_unmultiplied(255, 60, 170, 110));
            for r in area {
                let pts: Vec<Pos2> = r.iter().map(|&q| view.to_screen(rect, q)).collect();
                if pts.len() >= 2 {
                    painter.add(egui::Shape::closed_line(pts, Stroke::new(2.0, PINK)));
                }
            }
        }
        // A walled-off part picked: lit, till Return or a click elsewhere.
        if let Some((_, area)) = &self.view_tools.wand {
            for r in area {
                let pts: Vec<Pos2> = r.iter().map(|&q| view.to_screen(rect, q)).collect();
                if pts.len() >= 2 {
                    painter.add(egui::Shape::closed_line(pts, Stroke::new(3.0, PINK)));
                }
            }
        }
        if resp.hovered() && self.view_tools.pink_hover.is_none() {
            self.status = tr("Pink select: point at a piece — it lights up pink. Click to select it.").into();
        }
        // Return with a walled-off part picked: it's its own object.
        if resp.ctx.input(|i| i.key_pressed(egui::Key::Enter))
            && let Some((uid, area)) = self.view_tools.wand.clone()
            && let Some(i) = self.doc.shapes.iter().position(|s| s.uid == uid)
        {
            let kind = self.doc.shapes[i].params.kind.unwrap_or(zigzag::params::Kind::Fill);
            let mut made = None;
            match self.structural(|d| {
                made = Some(d.area_to_shape(i, &area, kind)?);
                Ok(())
            }) {
                Ok(()) => {
                    self.view_tools.wand = None;
                    if let Some(j) = made {
                        self.set_selection(&[j]);
                    }
                    self.status = tr("That part is its own object now.").into();
                }
                Err(e) => self.status = format!("{e:#}"),
            }
            return;
        }
        if !resp.clicked() {
            return;
        }
        let Some((uid, area)) = self.view_tools.pink_hover.clone() else {
            self.view_tools.wand = None;
            self.set_selection(&[]);
            return;
        };
        let Some(i) = self.doc.shapes.iter().position(|s| s.uid == uid) else { return };
        self.set_selection(&[i]);
        let whole = match &self.doc.shapes[i].geometry {
            zigzag::svg::Geometry::Fill { rings, .. } => rings.len() == area.len() && self.doc.shapes[i].params.splits.as_ref().is_none_or(|v| v.is_empty()),
            _ => true,
        };
        if whole {
            self.view_tools.wand = None;
            self.status = format!("{} {}", tr("Selected:"), self.doc.name_of(i));
        } else {
            self.view_tools.wand = Some((uid, area));
            self.status = tr("A part its walls close off, picked: Return makes it its own object.").into();
        }
    }
}
