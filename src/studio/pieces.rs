//! Join Pieces (J): a satin's pieces (the columns it's cut into) on the
//! canvas, each with a green dot where it's begun and a red dot where it's
//! finished, as sewn.
//!
//! - Click a piece's red dot, then another piece's green dot: the second
//!   is sewn straight on from the first, uncut (put right after it in the
//!   object's order, the thread run on to it).
//! - Drag a piece's green dot to its other end: it's sewn the other way.
//!
//! Each is set on the object as its `pieces` (the order sewn now, so the
//! rest isn't sewn another way round to make up for it), in one undo step.
//! The planner's own pieces and pieces set by hand are the same to it.

use crate::app::Studio;
use crate::cursors::Glyph;
use zigzag::i18n::tr;
use crate::icons::Icon;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use zigzag::geom::P;
use zigzag::params::{Link, PieceStep};

/// How near (screen points) a click must be to a dot to take it.
const REACH: f32 = 9.0;

/// A piece's dot on the canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Dot {
    /// The object, by index, and by uid.
    i: usize,
    uid: usize,
    /// Which of its columns.
    column: usize,
    /// Its start (green) or its end (red).
    start: bool,
    at: Pos2,
    /// The piece's other end, on screen.
    other: Pos2,
}

/// The start dot's green (as the Start marker's), the end dot's red.
fn dot_color(start: bool, p: &crate::theme::Pal) -> Color32 {
    if start {
        Color32::from_rgb(52, 199, 89)
    } else {
        p.error
    }
}

impl Studio {
    /// Every piece's dots: of the selected objects, or (nothing selected)
    /// of every object sewn in pieces.
    fn piece_dots(&self, rect: Rect) -> Vec<Dot> {
        let d = &self.design;
        let sel = self.sel_indices();
        let mut out = Vec::new();
        for (e, &(i, column, _)) in d.satin_columns.iter().enumerate() {
            if !sel.is_empty() && !sel.contains(&i) {
                continue;
            }
            if !self.has_pieces(i) {
                continue;
            }
            let (Some(&(a, b)), Some(s)) = (d.column_ends.get(e), self.doc.shapes.get(i)) else {
                continue;
            };
            if a == P::default() && b == P::default() {
                continue;
            }
            let (sa, sb) = (self.view.to_screen(rect, a), self.view.to_screen(rect, b));
            out.push(Dot { i, uid: s.uid, column, start: true, at: sa, other: sb });
            out.push(Dot { i, uid: s.uid, column, start: false, at: sb, other: sa });
        }
        out
    }

    /// Canvas input and drawing for Join Pieces.
    pub fn join_pieces_canvas(
        &mut self,
        ui: &egui::Ui,
        resp: &egui::Response,
        painter: &egui::Painter,
        rect: Rect,
    ) {
        self.want_cursor(Glyph::Cross(Some(Icon::JoinPieces)));
        let p = crate::theme::pal(ui.ctx());
        let dots = self.piece_dots(rect);
        if dots.is_empty() {
            self.status = tr("Join Pieces: no satin here is sewn in pieces. Select one that is, or plan the design first.").into();
            return;
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.view_tools.join_from = None;
            self.view_tools.piece_turn = None;
        }
        let hover = resp.hover_pos();
        let nearest = |pos: Option<Pos2>, start: Option<bool>| -> Option<Dot> {
            let pos = pos?;
            dots.iter()
                .filter(|d| start.is_none_or(|s| d.start == s))
                .map(|d| (d.at.distance(pos), *d))
                .filter(|(dist, _)| *dist <= REACH)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, d)| d)
        };
        let from = self.view_tools.join_from;
        // Before a red dot's picked, any dot (a green one to drag); after,
        // only the green dots, to join to.
        let hot = nearest(hover, from.map(|_| true));

        // The pieces' ends and the line each runs along between them.
        for d in &dots {
            if d.start {
                painter.line_segment([d.at, d.other], Stroke::new(1.0, p.secondary.gamma_multiply(0.6)));
            }
        }
        for d in &dots {
            let picked = from == Some((d.uid, d.column)) && !d.start;
            let lit = hot == Some(*d) || picked;
            let r = if lit { 6.5 } else { 5.0 };
            painter.circle_filled(d.at, r, dot_color(d.start, &p));
            painter.circle_stroke(d.at, r, Stroke::new(1.5, Color32::WHITE));
        }

        // Dragging a green dot: drawn at the pointer, and let go at the
        // piece's other end, it's sewn from there.
        if let Some((uid, column)) = self.view_tools.piece_turn {
            if let Some(pos) = resp.interact_pointer_pos().or(hover) {
                painter.circle_filled(pos, 6.0, dot_color(true, &p));
            }
            if resp.drag_stopped() {
                self.view_tools.piece_turn = None;
                let dot = dots.iter().find(|d| d.uid == uid && d.column == column && d.start).copied();
                let at = resp.interact_pointer_pos().or(hover);
                if let (Some(dot), Some(at)) = (dot, at)
                    && at.distance(dot.other) < at.distance(dot.at)
                {
                    self.turn_piece(dot.i, column);
                }
            }
            return;
        }
        if resp.drag_started()
            && let Some(d) = nearest(resp.interact_pointer_pos(), Some(true))
        {
            self.view_tools.piece_turn = Some((d.uid, d.column));
            self.view_tools.join_from = None;
            return;
        }

        // The line from the end picked to the pointer, while one is.
        if let Some((uid, column)) = from
            && let Some(end) = dots.iter().find(|d| d.uid == uid && d.column == column && !d.start)
            && let Some(pos) = hover
        {
            painter.line_segment([end.at, hot.map_or(pos, |h| h.at)], Stroke::new(1.5, p.accent));
        }

        if !resp.clicked() {
            return;
        }
        let Some(d) = nearest(resp.interact_pointer_pos(), None) else {
            self.view_tools.join_from = None;
            return;
        };
        match from {
            None if !d.start => {
                self.view_tools.join_from = Some((d.uid, d.column));
                self.status = tr("Now click the green dot of the piece to sew straight on to.").into();
            }
            None => {
                self.status = tr("Click a red dot first: where a piece ends. Drag a green dot to the other end to sew that piece the other way.").into();
            }
            Some((uid, column)) if d.start => {
                self.view_tools.join_from = None;
                if uid != d.uid {
                    self.status = tr("Join Pieces joins the pieces of one object.").into();
                } else if column == d.column {
                    self.status = tr("That's the same piece.").into();
                } else {
                    self.join_pieces(d.i, column, d.column);
                }
            }
            Some(_) => {
                // Another red dot: that's the one picked now.
                self.view_tools.join_from = Some((d.uid, d.column));
            }
        }
    }

    /// The cuts between the pieces of each object whose pieces are listed
    /// (its row open in Layers), and of everything in Join Pieces: a red
    /// dot on the canvas where the thread is cut. Click one to pick it,
    /// then Delete takes it away (see `Studio::shortcuts`). True when the
    /// press was on a dot (the Select tool then leaves it alone).
    pub fn cuts_canvas(&mut self, ctx: &egui::Context, resp: &egui::Response, rect: Rect) -> bool {
        let shown: Vec<usize> = if self.tool == crate::app::Tool::JoinPieces {
            self.dock_ui.pieces.keys().copied().collect::<Vec<_>>()
                .into_iter()
                .chain((0..self.doc.shapes.len()).filter(|&i| self.has_pieces(i)).map(|i| self.doc.shapes[i].uid))
                .collect()
        } else {
            self.dock_ui.open_texts.iter().copied().collect()
        };
        let mut dots: Vec<(usize, usize, Pos2)> = Vec::new();
        for uid in shown {
            let Some(i) = self.doc.shapes.iter().position(|s| s.uid == uid) else {
                continue;
            };
            let visits = match self.dock_ui.pieces.get(&uid) {
                Some((_, v)) => v.as_ref().clone(),
                None => self.piece_visits(i),
            };
            for (k, v) in visits.iter().enumerate() {
                if let Some(at) = v.cut_at
                    && !dots.iter().any(|d| d.0 == uid && d.1 == k)
                {
                    dots.push((uid, k, self.view.to_screen(rect, at)));
                }
            }
        }
        if dots.is_empty() {
            return false;
        }
        let p = crate::theme::pal(ctx);
        let painter = ctx.layer_painter(resp.layer_id).with_clip_rect(rect);
        let hover = resp.hover_pos();
        let near = |pos: Option<Pos2>| {
            let pos = pos?;
            dots.iter()
                .map(|d| (d.2.distance(pos), *d))
                .filter(|(dist, _)| *dist <= REACH)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, d)| d)
        };
        let hot = near(hover);
        let edge = Color32::from_rgba_unmultiplied(0, 0, 0, 170);
        for &(uid, k, at) in &dots {
            let picked = self.dock_ui.cut_picked == Some((uid, k));
            let lit = picked || hot.is_some_and(|h| h.0 == uid && h.1 == k);
            let r = if lit { 6.5 } else { 4.5 };
            painter.circle_filled(at, r + 2.0, edge);
            painter.circle_filled(at, r, p.error);
            if picked {
                painter.circle_stroke(at, r + 4.0, Stroke::new(1.5, p.error));
            }
        }
        if hot.is_some() {
            self.want_cursor(Glyph::Cross(None));
        }
        if resp.clicked()
            && let Some((uid, k, _)) = near(resp.interact_pointer_pos())
        {
            self.dock_ui.cut_picked = Some((uid, k));
            self.dock_ui.cut_click_frame = ctx.cumulative_frame_nr();
            self.status = tr("Cut picked. Press Delete to take it away.").into();
            return true;
        }
        hot.is_some()
    }

    /// Canvas input and drawing for Manual (O): each piece of an automatic
    /// satin shown as the line from where it starts to where it ends;
    /// click one to take it over by hand.
    pub fn manual_canvas(
        &mut self,
        ui: &egui::Ui,
        resp: &egui::Response,
        painter: &egui::Painter,
        rect: Rect,
    ) {
        self.want_cursor(Glyph::Cross(Some(Icon::Manual)));
        let p = crate::theme::pal(ui.ctx());
        // (Each piece once: its start dot, with its other end.)
        let pieces: Vec<Dot> = self.piece_dots(rect).into_iter().filter(|d| d.start).collect();
        if pieces.is_empty() {
            self.status = tr("Manual: no satin here is sewn in pieces. Select one that is, or plan the design first.").into();
            return;
        }
        let near = |pos: Option<Pos2>| -> Option<Dot> {
            let pos = pos?;
            pieces
                .iter()
                .map(|d| (segment_dist(pos, d.at, d.other), *d))
                .filter(|(dist, _)| *dist <= 12.0)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, d)| d)
        };
        let hot = near(resp.hover_pos());
        for d in &pieces {
            let lit = hot == Some(*d);
            let (w, c) = if lit { (4.0, p.accent) } else { (1.5, p.secondary) };
            painter.line_segment([d.at, d.other], Stroke::new(w, c));
            painter.circle_filled(d.at, 3.5, dot_color(true, &p));
            painter.circle_filled(d.other, 3.5, dot_color(false, &p));
        }
        if resp.clicked()
            && let Some(d) = near(resp.interact_pointer_pos())
        {
            let mut made = None;
            let done = self.structural(|doc| {
                made = Some(doc.manual_piece(d.i, d.column)?);
                Ok(())
            });
            match (done, made) {
                (Ok(_), Some(n)) => {
                    self.select_index(Some(n));
                    self.status = tr("That piece is manual now: a satin of its own, with its rails and rungs to change. The rest stays automatic.").into();
                }
                (Err(e), _) => self.status = format!("{}: {e}", tr("Couldn't make it manual")),
                _ => {}
            }
        }
    }

    /// Sew object `i`'s column `to` straight on from column `from`: right
    /// after it, the thread run on to it uncut. One undo step.
    pub(crate) fn join_pieces(&mut self, i: usize, from: usize, to: usize) {
        let mut steps = self.piece_steps(i);
        let Some(b) = steps.iter().position(|s| s.column == to) else {
            return;
        };
        let moving = steps.remove(b);
        let Some(a) = steps.iter().position(|s| s.column == from) else {
            return;
        };
        steps.insert(a + 1, moving);
        steps[a].after = Some(Link::Run);
        if self.set_pieces(i, steps) {
            self.status = tr("Joined: the second piece is sewn straight on from the first, uncut.").into();
        }
    }

    /// Sew object `i`'s column `column` from its other end. One undo step.
    pub(crate) fn turn_piece(&mut self, i: usize, column: usize) {
        let mut steps = self.piece_steps(i);
        let Some(s) = steps.iter_mut().find(|s| s.column == column) else {
            return;
        };
        s.turned = !s.turned;
        if self.set_pieces(i, steps) {
            self.status = tr("That piece now starts from the other end.").into();
        }
    }

    /// Set object `i`'s pieces, in one undo step.
    fn set_pieces(&mut self, i: usize, steps: Vec<PieceStep>) -> bool {
        self.structural(|d| {
            d.shapes[i].params.pieces = Some(steps);
            Ok(())
        })
        .is_ok()
    }
}


/// Distance from `p` to the segment `a`–`b`, on screen.
fn segment_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    if len2 <= f32::EPSILON {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}
