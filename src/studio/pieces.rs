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
use zigzag::tr;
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

/// A section: a stretch of stitching between one cut and the next.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Section {
    /// Its color block and run in the plan.
    pub b: usize,
    pub r: usize,
    pub start: P,
    pub end: P,
    /// The objects it sews, in order.
    pub shapes: Vec<usize>,
    /// The satin pieces it sews (places in the plan's `satin_columns`).
    pub entries: Vec<usize>,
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

    /// The design's sections: each stretch of stitching between one cut
    /// and the next, in sewing order, with the satin pieces (columns) it
    /// sews and the objects it's of.
    pub(crate) fn sections(&self) -> Vec<Section> {
        // (Worked out once a plan: the Layers list asks for every row.)
        if let Some((at, kept)) = self.view_tools.sections_kept.borrow().as_ref()
            && *at == self.replans
        {
            return kept.clone();
        }
        let out = self.sections_now();
        *self.view_tools.sections_kept.borrow_mut() = Some((self.replans, out.clone()));
        out
    }

    fn sections_now(&self) -> Vec<Section> {
        let d = &self.design;
        let mut out = Vec::new();
        for (b, block) in d.blocks.iter().enumerate() {
            for (r, run) in block.runs.iter().enumerate() {
                let (Some(&start), Some(&end)) = (run.pts.first(), run.pts.last()) else { continue };
                let mut shapes: Vec<usize> = Vec::new();
                for &(_, s) in d.stitch_shapes.get(b).and_then(|x| x.get(r)).map(|v| v.as_slice()).unwrap_or(&[]) {
                    if shapes.last() != Some(&s) {
                        shapes.push(s);
                    }
                }
                // (A piece is in the section its first stitch is in.)
                let entries: Vec<usize> = (0..d.satin_columns.len())
                    .filter(|&e| {
                        d.column_ends.get(e).is_some_and(|&(a, _)| run.pts.iter().any(|q| q.dist(a) < 1e-6))
                    })
                    .collect();
                out.push(Section { b, r, start, end, shapes, entries });
            }
        }
        out
    }

    /// Canvas input and drawing for Join Pieces (J): every section, numbered
    /// in sewing order, a green dot where it starts and a red one where it
    /// ends. Click sections (again: off) and press J again or Return: they're
    /// merged, sewn one straight on from the next in the order clicked, the
    /// cuts between them gone. Or click one's red end, then another's green
    /// start. Drag a green dot to its section's other end to sew it the other
    /// way.
    pub fn join_pieces_canvas(
        &mut self,
        ui: &egui::Ui,
        resp: &egui::Response,
        painter: &egui::Painter,
        rect: Rect,
    ) {
        self.want_cursor(Glyph::Cross(Some(Icon::JoinPieces)));
        let p = crate::theme::pal(ui.ctx());
        let sections = self.sections();
        if sections.is_empty() {
            self.status = tr("Join Pieces: nothing is sewn yet. Plan the design first.").into();
            return;
        }
        // (What's picked is of one plan: a new plan, a new pick.)
        if self.view_tools.join_pick.0 != self.replans {
            self.view_tools.join_pick = (self.replans, Vec::new());
        }
        let (enter, esc) = ui.ctx().input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        if esc {
            self.view_tools.join_pick.1.clear();
            self.view_tools.join_from = None;
            self.view_tools.join_open = None;
            self.view_tools.join_end = None;
        }
        if enter {
            self.merge_picked();
            return;
        }
        let to_s = |q: P| self.view.to_screen(rect, q);
        let picked = self.view_tools.join_pick.1.clone();
        let hover = resp.hover_pos();
        let section_at = |pos: Option<Pos2>| -> Option<usize> {
            let pos = pos?;
            let mut best: Option<(f32, usize)> = None;
            for (k, s) in sections.iter().enumerate() {
                let pts = &self.design.blocks[s.b].runs[s.r].pts;
                let step = (pts.len() / 400).max(1);
                for w in pts.iter().step_by(step).collect::<Vec<_>>().windows(2) {
                    let d = segment_dist(pos, to_s(*w[0]), to_s(*w[1]));
                    if d <= 8.0 && best.is_none_or(|(bd, _)| d < bd) {
                        best = Some((d, k));
                    }
                }
            }
            best.map(|(_, k)| k)
        };
        let dot_at = |pos: Option<Pos2>, start: Option<bool>| -> Option<(usize, bool)> {
            let pos = pos?;
            sections
                .iter()
                .enumerate()
                .flat_map(|(k, s)| [(k, true, s.start), (k, false, s.end)])
                .filter(|(_, st, _)| start.is_none_or(|w| w == *st))
                .map(|(k, st, q)| (to_s(q).distance(pos), k, st))
                .filter(|(d, _, _)| *d <= REACH)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, k, st)| (k, st))
        };
        // Pen points: each open end of a path, a square. Click one, then
        // another: joined there, one shape.
        let ends = self.joinable_ends();
        let end_at = |pos: Option<Pos2>| -> Option<(usize, zigzag::pathtools::End, P)> {
            let pos = pos?;
            ends.iter()
                .map(|e| (to_s(e.2).distance(pos), *e))
                .filter(|(d, _)| *d <= REACH)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, e)| e)
        };
        let hot_end = end_at(hover);
        for e in &ends {
            let picked = self.view_tools.join_open.is_some_and(|o| (o.0, o.1) == (e.0, e.1));
            let lit = picked || hot_end.is_some_and(|h| (h.0, h.1) == (e.0, e.1));
            let sq = Rect::from_center_size(to_s(e.2), egui::Vec2::splat(if lit { 10.0 } else { 7.0 }));
            painter.rect_filled(sq, 0.0, if picked { p.accent } else { Color32::WHITE });
            painter.rect_stroke(sq, 0.0, Stroke::new(1.2, p.accent), egui::StrokeKind::Inside);
        }
        if let (Some(o), Some(h)) = (self.view_tools.join_open, hover) {
            painter.line_segment([to_s(o.2), h], Stroke::new(1.5, p.accent));
        }
        if resp.clicked()
            && let Some(e) = end_at(resp.interact_pointer_pos())
        {
            match self.view_tools.join_open.take() {
                Some(o) if (o.0, o.1) != (e.0, e.1) => {
                    let find = |s: &Studio, uid| s.doc.shapes.iter().position(|x| x.uid == uid);
                    if let (Some(a), Some(b)) = (find(self, o.0), find(self, e.0)) {
                        let mut joined = 0;
                        let px = self.view.scale as f64 / 10.0;
                        match self.structural(|d| {
                            joined = d.join_ends(a, o.1, b, e.1, 4.0 / px)?;
                            Ok(())
                        }) {
                            Ok(()) => {
                                self.set_selection(&[joined]);
                                self.status = tr("Joined: one shape, sewn through with no cut.").into();
                            }
                            Err(err) => {
                                self.undo.pop();
                                self.status = format!("{}: {err:#}", tr("Couldn't join"));
                            }
                        }
                    }
                }
                _ => {
                    self.view_tools.join_open = Some(e);
                    self.status = tr("Now click the pen point to join it to.").into();
                }
            }
            return;
        }
        let hot = section_at(hover);
        let hot_dot = dot_at(hover, None);
        // Each section: lit when picked or pointed at, numbered.
        for (k, s) in sections.iter().enumerate() {
            let at = picked.iter().position(|&(b, r)| (b, r) == (s.b, s.r));
            let lit = at.is_some() || hot == Some(k);
            if lit {
                let pts: Vec<Pos2> = self.design.blocks[s.b].runs[s.r].pts.iter().map(|&q| to_s(q)).collect();
                let c = if at.is_some() { p.accent } else { p.accent.gamma_multiply(0.45) };
                painter.add(egui::Shape::line(pts, Stroke::new(4.0, c)));
            }
            for (q, start) in [(s.start, true), (s.end, false)] {
                let r = if hot_dot == Some((k, start)) { 6.5 } else { 4.5 };
                painter.circle_filled(to_s(q), r + 1.5, Color32::WHITE);
                painter.circle_filled(to_s(q), r, dot_color(start, &p));
            }
            let label = match at {
                Some(n) => format!("{}", n + 1),
                None => format!("{}", k + 1),
            };
            let pos = to_s(s.start) + egui::vec2(8.0, -14.0);
            let bg = if at.is_some() { p.accent } else { Color32::from_black_alpha(150) };
            let g = painter.layout_no_wrap(label, egui::FontId::proportional(11.0), Color32::WHITE);
            let r = Rect::from_min_size(pos, g.size() + egui::vec2(8.0, 4.0));
            painter.rect_filled(r, 4.0, bg);
            painter.galley(r.min + egui::vec2(4.0, 2.0), g, Color32::WHITE);
        }
        // A red end picked: the line to the pointer.
        if let Some((b, r)) = self.view_tools.join_end
            && let Some(s) = sections.iter().find(|s| (s.b, s.r) == (b, r))
            && let Some(h) = hover
        {
            painter.line_segment([to_s(s.end), h], Stroke::new(1.5, p.accent));
        }
        // Dragging a green dot: let go at its section's other end to turn it.
        if let Some((b, r)) = self.view_tools.section_turn {
            if let Some(pos) = resp.interact_pointer_pos().or(hover) {
                painter.circle_filled(pos, 6.0, dot_color(true, &p));
            }
            if resp.drag_stopped() {
                self.view_tools.section_turn = None;
                if let (Some(s), Some(at)) =
                    (sections.iter().find(|s| (s.b, s.r) == (b, r)), resp.interact_pointer_pos().or(hover))
                    && at.distance(to_s(s.end)) < at.distance(to_s(s.start))
                {
                    let s = s.clone();
                    self.turn_section(&s);
                }
            }
            return;
        }
        if resp.drag_started()
            && let Some((k, true)) = dot_at(resp.interact_pointer_pos(), Some(true))
        {
            self.view_tools.section_turn = Some((sections[k].b, sections[k].r));
            return;
        }
        if !resp.clicked() {
            if !picked.is_empty() {
                self.status = tr!("{n} picked: click more, then press J again (or Return) to merge them.", n = picked.len());
            }
            return;
        }
        let pos = resp.interact_pointer_pos();
        // A dot: a red end, then a green start, joins those two.
        if let Some((k, start)) = dot_at(pos, None) {
            match (self.view_tools.join_end, start) {
                (None, false) => {
                    self.view_tools.join_end = Some((sections[k].b, sections[k].r));
                    self.status = tr("Now click the green dot where the next section starts.").into();
                    return;
                }
                (Some(from), true) => {
                    self.view_tools.join_end = None;
                    if let Some(a) = sections.iter().position(|s| (s.b, s.r) == from)
                        && a != k
                    {
                        self.view_tools.join_pick.1 = vec![from, (sections[k].b, sections[k].r)];
                        self.merge_picked();
                    }
                    return;
                }
                _ => {}
            }
        }
        // A section: picked, or let go of.
        if let Some(k) = section_at(pos) {
            let key = (sections[k].b, sections[k].r);
            let list = &mut self.view_tools.join_pick.1;
            match list.iter().position(|&x| x == key) {
                Some(at) => {
                    list.remove(at);
                }
                None => list.push(key),
            }
        } else {
            self.view_tools.join_pick.1.clear();
        }
    }

    /// Merge the sections picked in Join Pieces, in the order picked: each
    /// sewn straight on from the one before, the cuts between them gone.
    pub(crate) fn merge_picked(&mut self) {
        let sections = self.sections();
        let picked: Vec<Section> = self
            .view_tools
            .join_pick
            .1
            .iter()
            .filter_map(|&(b, r)| sections.iter().find(|s| (s.b, s.r) == (b, r)).cloned())
            .collect();
        self.view_tools.join_pick.1.clear();
        if picked.len() < 2 {
            self.status = tr("Pick two sections or more to merge.").into();
            return;
        }
        // All of one object's pieces (a traced word, say): one order set on
        // it, in one undo step.
        let shapes: std::collections::BTreeSet<usize> = picked.iter().flat_map(|s| s.shapes.iter().copied()).collect();
        if shapes.len() == 1 && picked.iter().all(|s| !s.entries.is_empty()) {
            let i = *shapes.iter().next().unwrap();
            let mut steps = self.piece_steps(i);
            let cols = |s: &Section| -> Vec<usize> {
                s.entries.iter().filter_map(|&e| self.design.satin_columns.get(e).map(|c| c.1)).collect()
            };
            let mut merged: Vec<PieceStep> = Vec::new();
            for s in &picked {
                for c in cols(s) {
                    if let Some(at) = steps.iter().position(|x| x.column == c) {
                        merged.push(steps.remove(at));
                    }
                }
            }
            let n = merged.len();
            for (k, st) in merged.iter_mut().enumerate() {
                if k + 1 < n {
                    st.after = Some(Link::Run);
                }
            }
            // Where the first picked was, the merged run; the rest as they were.
            let first = merged.first().map(|s| s.column);
            let at = self.piece_steps(i).iter().position(|x| Some(x.column) == first).unwrap_or(0).min(steps.len());
            for (k, st) in merged.into_iter().enumerate() {
                steps.insert(at + k, st);
            }
            if self.set_pieces(i, steps) {
                self.status = tr("Merged: those sections sew as one run now, with no cuts between them.").into();
            }
            return;
        }
        // Sections of different objects: each object sews straight on into
        // the next, uncut, and the next is put right after it.
        let mut done = 0;
        for w in picked.windows(2) {
            let (Some(&a), Some(&b)) = (w[0].shapes.last(), w[1].shapes.first()) else { continue };
            if a == b {
                continue;
            }
            let ok = self
                .structural(|d| {
                    d.shapes[a].params.join = Some(zigzag::params::Join::Run);
                    d.shapes[a].params.trim = None;
                    d.shapes[b].params.trim_before = None;
                    Ok(())
                })
                .is_ok();
            let order = self.sequence_order();
            if let Some(pos) = order.iter().position(|&x| x == a) {
                let before = order.get(pos + 1).copied().unwrap_or(self.doc.shapes.len());
                if before != b {
                    self.sequence_move(&[b], before);
                }
            }
            done += ok as usize;
        }
        self.status = if done > 0 {
            tr("Merged: each sews straight on into the next, with no cut between.").into()
        } else {
            tr("Couldn't merge those sections.").into()
        };
    }

    /// Sew a section the other way: its pieces in the other order, each from
    /// its other end. (A section of one object's pieces.)
    fn turn_section(&mut self, s: &Section) {
        let [i] = s.shapes[..] else {
            self.status = tr("That section is of more than one object: turn each object's own.").into();
            return;
        };
        let cols: Vec<usize> = s.entries.iter().filter_map(|&e| self.design.satin_columns.get(e).map(|c| c.1)).collect();
        if cols.is_empty() {
            self.status = tr("Only a satin's sections can be turned here.").into();
            return;
        }
        let mut steps = self.piece_steps(i);
        let first = steps.iter().position(|x| cols.contains(&x.column)).unwrap_or(0);
        let mut part: Vec<PieceStep> = Vec::new();
        steps.retain(|x| {
            if cols.contains(&x.column) {
                part.push(*x);
                false
            } else {
                true
            }
        });
        part.reverse();
        let n = part.len();
        let afters: Vec<Option<Link>> = part.iter().map(|x| x.after).collect();
        for (k, st) in part.iter_mut().enumerate() {
            st.turned = !st.turned;
            // (The links between them, turned with them.)
            st.after = if k + 1 < n { afters[k + 1].or(Some(Link::Run)) } else { afters[0] };
        }
        for (k, st) in part.into_iter().enumerate() {
            steps.insert((first + k).min(steps.len()), st);
        }
        if self.set_pieces(i, steps) {
            self.status = tr("That section now sews from its other end.").into();
        }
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
