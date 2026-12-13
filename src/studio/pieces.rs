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

/// A run of pieces sewn from its other end: the same pieces in the
/// opposite order, each turned round, and what the thread does between
/// two pieces (a cut, a jump, sewn on, or the planner's choice) kept with
/// that same gap — the stitching is the same, it only starts where it
/// used to end. (The thread after the last stays after the last.)
pub(crate) fn start_from_other_end(part: &mut Vec<PieceStep>) {
    let n = part.len();
    let old = part.clone();
    for k in 0..n {
        let mut st = old[n - 1 - k];
        st.turned = !st.turned;
        // Between new k and new k+1 is the gap between old n-2-k and
        // old n-1-k: its link was the one after old n-2-k.
        st.after = if k + 1 < n { old[n - 2 - k].after } else { old[n - 1].after };
        part[k] = st;
    }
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

    pub(crate) fn sections_now(&self) -> Vec<Section> {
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
                // Its dots: where its satin begins and ends (its first piece's
                // first stitch, its last piece's last), not the travel that
                // may lead into it.
                let (start, end) = match (entries.first(), entries.last()) {
                    (Some(&f), Some(&l)) => (
                        d.column_ends.get(f).map_or(start, |x| x.0),
                        d.column_ends.get(l).map_or(end, |x| x.1),
                    ),
                    _ => (start, end),
                };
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
        let open = self.joinable_ends();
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
            self.view_tools.join_point = None;
            self.view_tools.join_end = None;
        }
        if enter {
            if self.view_tools.join_pieces.is_empty() {
                self.merge_picked();
            } else {
                self.fuse_picked_pieces();
            }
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
        let dots_on = self.view_tools.show_dots;
        let dot_at = |pos: Option<Pos2>, start: Option<bool>| -> Option<(usize, bool)> {
            let pos = pos.filter(|_| dots_on)?;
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
        // Pen points: every point of the selected shapes' paths (of every
        // shape, nothing selected), as squares, as Direct Selection shows
        // them. Click one, then another:
        // - two open ends of lines: joined there, one shape;
        // - else: the sections at those points merged, sewn one on from the
        //   other.
        // (Of what's selected, as Direct Selection shows them; with nothing
        // selected, just the loose ends of lines: a traced design has
        // thousands of points.)
        // The objects whose pen points show: every object of the sections
        // picked, and what's selected; each in a color of its own (so two
        // objects to join are told apart, and one color once they're one).
        let picked_now = self.view_tools.join_pick.1.clone();
        let mut idx: Vec<usize> = Vec::new();
        for &(b, r) in &picked_now {
            if let Some(s) = sections.iter().find(|s| (s.b, s.r) == (b, r)) {
                for &k in &s.shapes {
                    if !idx.contains(&k) {
                        idx.push(k);
                    }
                }
            }
        }
        for k in self.sel_indices() {
            if !idx.contains(&k) {
                idx.push(k);
            }
        }
        let object_colors = [
            Color32::from_rgb(250, 204, 21),
            Color32::from_rgb(52, 199, 89),
            Color32::from_rgb(56, 189, 248),
            Color32::from_rgb(244, 114, 182),
        ];
        let color_of: std::collections::HashMap<usize, Color32> = idx
            .iter()
            .enumerate()
            .filter_map(|(n, &k)| Some((self.doc.shapes.get(k)?.uid, object_colors[n % object_colors.len()])))
            .collect();
        let mut pens: Vec<(usize, P)> = open.iter().map(|e| (e.0, e.2)).collect();
        for i in idx {
            if let Ok(path) = self.doc.edit_path(i) {
                let uid = self.doc.shapes[i].uid;
                pens.extend(path.iter().flat_map(|sp| sp.anchors.iter().map(move |a| (uid, a.p))));
            }
        }
        let pen_at = |pos: Option<Pos2>| -> Option<(usize, P)> {
            let pos = pos?;
            pens.iter()
                .map(|&(u, q)| (to_s(q).distance(pos), (u, q)))
                .filter(|(d, _)| *d <= REACH)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, x)| x)
        };
        let hot_pen = pen_at(hover);
        for &(u, q) in &pens {
            let picked = self.view_tools.join_point.is_some_and(|(pu, pq)| pu == u && pq.dist(q) < 1e-6);
            let lit = picked || hot_pen.is_some_and(|(hu, hq)| hu == u && hq.dist(q) < 1e-6);
            let c = color_of.get(&u).copied().unwrap_or(p.accent);
            let sq = Rect::from_center_size(to_s(q), egui::Vec2::splat(if lit { 10.0 } else { 6.0 }));
            painter.rect_filled(sq, 0.0, if picked { c } else { Color32::WHITE });
            painter.rect_stroke(sq, 0.0, Stroke::new(if lit { 2.0 } else { 1.4 }, c), egui::StrokeKind::Inside);
        }
        if let (Some((_, q)), Some(h)) = (self.view_tools.join_point, hover) {
            painter.line_segment([to_s(q), h], Stroke::new(1.5, p.accent));
        }
        if resp.clicked()
            && let Some((u, q)) = pen_at(resp.interact_pointer_pos())
        {
            match self.view_tools.join_point.take() {
                Some((pu, pq)) if !(pu == u && pq.dist(q) < 1e-6) => {
                    let end_of = |uid: usize, at: P| {
                        open.iter().find(|e| e.0 == uid && e.2.dist(at) < 1e-6).map(|e| e.1)
                    };
                    if let (Some(ea), Some(eb)) = (end_of(pu, pq), end_of(u, q)) {
                        // Two open ends of lines: one shape.
                        let find = |s: &Studio, uid| s.doc.shapes.iter().position(|x| x.uid == uid);
                        if let (Some(a), Some(b)) = (find(self, pu), find(self, u)) {
                            let px = self.view.scale as f64 / 10.0;
                            let mut joined = 0;
                            match self.structural(|d| {
                                joined = d.join_ends(a, ea, b, eb, 4.0 / px)?;
                                Ok(())
                            }) {
                                Ok(()) => {
                                    self.set_selection(&[joined]);
                                    self.status = tr("Joined: one shape, sewn through with no cut.").into();
                                }
                                Err(err) => {
                                    // (A failed edit adds no undo step: nothing to take back.)
                                    self.status = format!("{}: {err:#}", tr("Couldn't join"));
                                }
                            }
                        }
                    } else {
                        // Points of shapes: the sections sewn nearest them,
                        // merged.
                        let near = |at: P| {
                            sections
                                .iter()
                                .enumerate()
                                .map(|(k, s)| {
                                    let pts = &self.design.blocks[s.b].runs[s.r].pts;
                                    (pts.iter().map(|x| x.dist(at)).fold(f64::INFINITY, f64::min), k)
                                })
                                .min_by(|a, b| a.0.total_cmp(&b.0))
                                .map(|(_, k)| k)
                        };
                        match (near(pq), near(q)) {
                            (Some(a), Some(b)) if a != b => {
                                self.view_tools.join_pick.1 =
                                    vec![(sections[a].b, sections[a].r), (sections[b].b, sections[b].r)];
                                self.merge_picked();
                            }
                            _ => self.status = tr("Those points are in the same section already.").into(),
                        }
                    }
                }
                _ => {
                    self.view_tools.join_point = Some((u, q));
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
            // (The start and end dots only with D: J is click the pieces,
            // then J again; the app works out the ends.)
            if self.view_tools.show_dots {
                for (q, start) in [(s.start, true), (s.end, false)] {
                    let r = if hot_dot == Some((k, start)) { 6.5 } else { 4.5 };
                    painter.circle_filled(to_s(q), r + 1.5, Color32::WHITE);
                    painter.circle_filled(to_s(q), r, dot_color(start, &p));
                }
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
        // Pieces picked (lit, numbered in the order picked), and the one
        // under the pointer.
        let hover_piece = self.piece_at(rect, hover);
        for (n, &(uid, c)) in self.view_tools.join_pieces.clone().iter().enumerate() {
            if let Some(ring) = self.piece_outline(uid, c) {
                let pts: Vec<Pos2> = ring.iter().map(|&q| to_s(q)).collect();
                painter.add(egui::Shape::closed_line(pts.clone(), Stroke::new(4.0, p.accent)));
                let mid = pts.iter().fold(egui::Vec2::ZERO, |a, q| a + q.to_vec2()) / pts.len().max(1) as f32;
                let g = painter.layout_no_wrap(format!("{}", n + 1), egui::FontId::proportional(12.0), Color32::WHITE);
                let r = Rect::from_center_size(mid.to_pos2(), g.size() + egui::vec2(10.0, 4.0));
                painter.rect_filled(r, 4.0, p.accent);
                painter.galley(r.min + egui::vec2(5.0, 2.0), g, Color32::WHITE);
            }
        }
        if let Some((uid, c)) = hover_piece
            && !self.view_tools.join_pieces.contains(&(uid, c))
            && let Some(ring) = self.piece_outline(uid, c)
        {
            let pts: Vec<Pos2> = ring.iter().map(|&q| to_s(q)).collect();
            painter.add(egui::Shape::closed_line(pts, Stroke::new(2.0, p.accent.gamma_multiply(0.6))));
        }
        // A red end picked: the line to the pointer.
        if let Some((b, r)) = self.view_tools.join_end
            && let Some(s) = sections.iter().find(|s| (s.b, s.r) == (b, r))
            && let Some(h) = hover
        {
            painter.line_segment([to_s(s.end), h], Stroke::new(1.5, p.accent));
        }
        // Dragging a dot: green (its start) or red (its end); let go at the
        // section's other end to turn it.
        if let Some((b, r, start)) = self.view_tools.section_turn {
            if let Some(pos) = resp.interact_pointer_pos().or(hover) {
                painter.circle_filled(pos, 6.0, dot_color(start, &p));
            }
            if resp.drag_stopped() {
                self.view_tools.section_turn = None;
                if let (Some(s), Some(at)) =
                    (sections.iter().find(|s| (s.b, s.r) == (b, r)).cloned(), resp.interact_pointer_pos().or(hover))
                {
                    self.drop_dot(&s, start, self.view.to_design(rect, at));
                }
            }
            return;
        }
        if resp.drag_started()
            && let Some((k, start)) = dot_at(resp.interact_pointer_pos(), None)
        {
            self.view_tools.section_turn = Some((sections[k].b, sections[k].r, start));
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
        // A piece (the shape of it, as Layers pictures it): picked, or let
        // go of. Pieces, not sections: two pieces sewn on into each other
        // with a run between are one section, and still two to fuse.
        if let Some(piece) = self.piece_at(rect, pos) {
            let list = &mut self.view_tools.join_pieces;
            match list.iter().position(|&x| x == piece) {
                Some(at) => {
                    list.remove(at);
                }
                None => list.push(piece),
            }
            let n = self.view_tools.join_pieces.len();
            self.status = tr!("{n} picked: click more, then press J again (or Return) to fuse them into one satin.", n = n);
            return;
        }
        // A section (not a satin's pieces: a fill, say): picked, or let go of.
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

    /// Every cut, on the canvas: a red line from where the thread is cut
    /// (one section's end) to where sewing starts again (the next one's
    /// start). Click one to pick it, then Delete takes it away (the two
    /// sections merged; see `Studio::shortcuts`). Shown for objects whose
    /// sections are listed in Layers, and for everything in Join Pieces.
    /// True when the press was on one (the Select tool leaves it be).
    pub fn cuts_canvas(&mut self, ctx: &egui::Context, resp: &egui::Response, rect: Rect) -> bool {
        let p = crate::theme::pal(ctx);
        let painter = ctx.layer_painter(resp.layer_id).with_clip_rect(rect);
        // The piece pointed at in the Layers list (else the one clicked), lit.
        if let Some(ring) = self.dock_ui.piece_hover.take().or_else(|| self.dock_ui.piece_lit.clone()) {
            let pts: Vec<Pos2> = ring.iter().map(|&q| self.view.to_screen(rect, q)).collect();
            painter.add(egui::Shape::closed_line(pts.clone(), Stroke::new(5.0, Color32::from_black_alpha(120))));
            painter.add(egui::Shape::closed_line(pts, Stroke::new(3.0, p.accent)));
        }
        let shown: Vec<usize> = if self.tool == crate::app::Tool::JoinPieces {
            (0..self.doc.shapes.len()).filter(|&i| self.has_pieces(i)).collect()
        } else {
            self.dock_ui
                .open_texts
                .iter()
                .filter_map(|uid| self.doc.shapes.iter().position(|s| s.uid == *uid))
                .collect()
        };
        // Each cut: (object uid, its place in the object's list, from, to).
        let mut cuts: Vec<(usize, usize, Pos2, Pos2)> = Vec::new();
        for i in shown {
            let uid = self.doc.shapes[i].uid;
            for (k, v) in self.piece_visits(i).iter().enumerate() {
                if let (Some(a), Some(b)) = (v.cut_at, v.start)
                    && k > 0
                {
                    cuts.push((uid, k, self.view.to_screen(rect, a), self.view.to_screen(rect, b)));
                }
            }
        }
        if cuts.is_empty() {
            return false;
        }
        let near = |pos: Option<Pos2>| {
            let pos = pos?;
            cuts.iter()
                .map(|c| (segment_dist(pos, c.2, c.3), *c))
                .filter(|(d, _)| *d <= 6.0)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, c)| c)
        };
        let hot = near(resp.hover_pos());
        for &(uid, k, a, b) in &cuts {
            let lit = hot.is_some_and(|h| (h.0, h.1) == (uid, k)) || self.dock_ui.cut_picked == Some((uid, k));
            painter.add(egui::Shape::dashed_line(&[a, b], Stroke::new(if lit { 3.0 } else { 1.8 }, p.error), 6.0, 4.0));
        }
        if hot.is_some() {
            self.want_cursor(Glyph::Cross(None));
        }
        if resp.clicked()
            && let Some((uid, k, _, _)) = near(resp.interact_pointer_pos())
        {
            self.dock_ui.cut_picked = Some((uid, k));
            self.dock_ui.cut_click_frame = ctx.cumulative_frame_nr();
            self.status = tr("Cut picked. Press Delete to take it away: the thread sews straight on.").into();
            return true;
        }
        hot.is_some()
    }

    /// D: each section's start (green) and end (red), of what's selected
    /// (everything, nothing selected).
    /// Where a section's green (`start`) or red dot is shown: in the middle
    /// of the path where it begins or ends (between its first two stitches
    /// or its last two: across a satin, its centre), not on its edge.
    pub(crate) fn dot_point(&self, s: &Section, start: bool) -> P {
        let q = if start { s.start } else { s.end };
        let Some(pts) = self.design.blocks.get(s.b).and_then(|b| b.runs.get(s.r)).map(|r| &r.pts) else {
            return q;
        };
        let Some(k) = pts.iter().position(|x| x.dist(q) < 1e-6) else { return q };
        let other = if start { pts.get(k + 1) } else { k.checked_sub(1).and_then(|j| pts.get(j)) };
        match other {
            Some(&o) if o.dist(q) < 150.0 => (q + o) * 0.5,
            _ => q,
        }
    }

    /// D: every section's green start and red end, each a handle: drag the
    /// green to where the section is to start, the red to where it's to end
    /// (a satin: its other end turns it round; a fill or a run: anywhere on
    /// its outline).
    pub(crate) fn dot_handles(&mut self, ui: &mut egui::Ui, painter: &egui::Painter, rect: Rect) {
        let sel = self.sel_indices();
        let mut dropped: Option<(Section, bool, P)> = None;
        for s in self.sections() {
            if !sel.is_empty() && !s.shapes.iter().any(|k| sel.contains(k)) {
                continue;
            }
            for start in [true, false] {
                let at = self.view.to_screen(rect, self.dot_point(&s, start));
                let resp = ui
                    .interact(
                        Rect::from_center_size(at, egui::Vec2::splat(14.0)),
                        ui.make_persistent_id(("section-dot", s.b, s.r, start)),
                        egui::Sense::drag(),
                    )
                    .on_hover_cursor(egui::CursorIcon::Grab)
                    .on_hover_text(if start { tr("Drag to where this section starts") } else { tr("Drag to where this section ends") });
                let key = (s.b, s.r, start);
                if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.dragged()) {
                    let q = self.view.to_design(rect, p);
                    self.view_tools.dot_drag = Some((key, q));
                    let c = dot_color(start, &crate::theme::pal(ui.ctx()));
                    painter.line_segment([at, p], Stroke::new(1.5, c));
                    painter.circle_filled(p, 7.0, Color32::WHITE);
                    painter.circle_filled(p, 5.5, c);
                } else if resp.drag_stopped()
                    && let Some((k, q)) = self.view_tools.dot_drag.take()
                    && k == key
                {
                    dropped = Some((s.clone(), start, q));
                }
            }
        }
        if let Some((s, start, q)) = dropped {
            self.drop_dot(&s, start, q);
        }
    }

    pub fn section_dots(&self, ui: &egui::Ui, painter: &egui::Painter, rect: Rect) {
        if !self.view_tools.show_dots {
            return;
        }
        let p = crate::theme::pal(ui.ctx());
        let sel = self.sel_indices();
        for s in self.sections() {
            if !sel.is_empty() && !s.shapes.iter().any(|k| sel.contains(k)) {
                continue;
            }
            for start in [true, false] {
                let at = self.view.to_screen(rect, self.dot_point(&s, start));
                painter.circle_filled(at, 6.0, Color32::WHITE);
                painter.circle_filled(at, 4.5, dot_color(start, &p));
            }
        }
    }

    /// Switch start and end (the Stitch panel, dots showing): the green and
    /// red of object `i` swapped, so it sews the other way. A section picked
    /// in Join Pieces: that one; else each of the object's sections. A fill
    /// or run: its start and end points swapped. One undo step.
    pub(crate) fn switch_direction(&mut self, i: usize) {
        let all = self.sections();
        let picked: Vec<Section> = self
            .view_tools
            .join_pick
            .1
            .iter()
            .filter_map(|&(b, r)| all.iter().find(|s| (s.b, s.r) == (b, r) && s.shapes == vec![i]).cloned())
            .collect();
        let mine: Vec<Section> = if picked.is_empty() {
            all.iter().filter(|s| s.shapes.contains(&i) && !s.entries.is_empty()).cloned().collect()
        } else {
            picked
        };
        let is_satin = self.doc.shapes.get(i).is_some_and(|s| s.params.kind == Some(zigzag::params::Kind::Satin));
        if is_satin && self.doc.shapes[i].params.rails.is_none() && !mine.is_empty() {
            let mut steps = self.piece_steps(i);
            for s in &mine {
                let cols: Vec<usize> = s
                    .entries
                    .iter()
                    .filter_map(|&e| self.design.satin_columns.get(e))
                    .filter(|c| c.0 == i)
                    .map(|c| c.1)
                    .collect();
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
                start_from_other_end(&mut part);
                for (k, st) in part.into_iter().enumerate() {
                    steps.insert((first + k).min(steps.len()), st);
                }
            }
            if self.set_pieces(i, steps) {
                self.status = tr("Switched: it starts where it ended, and sews the other way.").into();
            }
            return;
        }
        // A hand-built satin: its rails turned round, so it's sewn from the
        // other end.
        if is_satin && let Some((ra, rb)) = self.doc.shapes[i].params.rails {
            let Ok(mut path) = self.doc.edit_path(i) else { return };
            let (ra, rb) = (ra as usize - 1, rb as usize - 1);
            if ra >= path.len() || rb >= path.len() {
                return;
            }
            path[ra] = zigzag::bezier::reversed(&path[ra]);
            path[rb] = zigzag::bezier::reversed(&path[rb]);
            if self.structural(|d| d.set_path(i, &path)).is_ok() {
                self.status = tr("Switched: it starts where it ended, and sews the other way.").into();
            }
            return;
        }
        let Some(sec) = all.iter().find(|s| s.shapes.contains(&i)) else { return };
        let last = all.iter().rev().find(|s| s.shapes.contains(&i)).unwrap_or(sec);
        let (from, to) = (sec.start, last.end);
        let done = self.structural(|d| {
            let s = &mut d.shapes[i];
            let at = |q: P| zigzag::design::outline_param(&s.geometry, q);
            let (start, end) = (s.params.start.or_else(|| at(from)), s.params.end.or_else(|| at(to)));
            s.params.start = end;
            s.params.end = start;
            Ok(())
        });
        if done.is_ok() {
            self.status = tr("Switched: it starts where it ended, and sews the other way.").into();
        }
    }

    /// A travel line's two pieces (the one it leaves, the one it comes to),
    /// fused into one satin sewn on through, with no travel between: Delete
    /// on the yellow line.
    pub(crate) fn fuse_at_route(&mut self, uid: usize) {
        let ways = self.connections();
        let Some(c) = ways.iter().find(|c| c.uid == uid) else { return };
        let (Some(&from), Some(&to)) = (c.way.first(), c.way.last()) else { return };
        let d = &self.design;
        let at = |want_end: bool, q: P| {
            (0..d.satin_columns.len())
                .filter_map(|e| {
                    let (s, f) = *d.column_ends.get(e)?;
                    Some(((if want_end { f } else { s }).dist(q), e))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .filter(|(dist, _)| *dist < 5.0)
                .map(|(_, e)| e)
        };
        let (Some(e1), Some(e2)) = (at(true, from), at(false, to)) else {
            self.cut_instead_of_route(uid, None);
            return;
        };
        let ((s1, c1, t1), (s2, c2, t2)) = (d.satin_columns[e1], d.satin_columns[e2]);
        let mut made = None;
        let done = if s1 == s2 {
            self.structural(|doc| {
                made = Some(doc.fuse_columns(s1, &[(c1, t1), (c2, t2)])?);
                Ok(())
            })
        } else {
            // (Two objects: each piece taken over by hand, then fused.)
            let (ua, ub) = (self.doc.shapes[s1].uid, self.doc.shapes[s2].uid);
            self.structural(|doc| {
                let find = |doc: &zigzag::document::Document, u: usize| {
                    doc.shapes.iter().position(|s| s.uid == u).ok_or_else(|| anyhow::anyhow!("lost"))
                };
                let ka = find(doc, ua)?;
                let ma = if doc.shapes[ka].params.rails.is_some() { ua } else { let m = doc.manual_piece(ka, c1)?; doc.shapes[m].uid };
                let kb = find(doc, ub)?;
                let mb = if doc.shapes[kb].params.rails.is_some() { ub } else { let m = doc.manual_piece(kb, c2)?; doc.shapes[m].uid };
                let (a, b) = (find(doc, ma)?, find(doc, mb)?);
                made = Some(doc.fuse_satins(a, b)?);
                Ok(())
            })
        };
        match done {
            Ok(()) => {
                if let Some(n) = made {
                    self.select_index(Some(n));
                }
                self.route_active = None;
                self.status = tr("Fused: one satin through there, no travel line. Z changes its angle lines.").into();
            }
            Err(_) => {
                // They don't touch: no fusing them. The travel goes, and the
                // thread is cut there instead (it stops, and starts again).
                // (A failed edit adds no undo step: nothing to take back.)
                self.cut_instead_of_route(uid, Some(e1));
            }
        }
    }

    /// A travel line's end (`end`, where the next piece starts now) moved
    /// to `at`: that piece starts there (a satin at whichever of its ends
    /// is nearer; a fill or a run, anywhere on its outline).
    pub(crate) fn move_route_end(&mut self, end: P, at: P) {
        let d = &self.design;
        // The satin piece the line arrives at.
        let piece = (0..d.satin_columns.len())
            .filter_map(|e| d.column_ends.get(e).map(|&(s, f)| (s.dist(end), e, s, f)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|x| x.0 < 5.0);
        if let Some((_, e, s, _)) = piece {
            let (i, column, _) = d.satin_columns[e];
            // (A satin starts at one of its two ends, and may end where it
            // started, its underlay out and the satin back: dropped well
            // away from where it starts, it's the other end.)
            let (_, far) = d.column_ends[e];
            let rails = self.doc.shapes.get(i).is_some_and(|x| x.params.rails.is_some());
            // Dropped in the middle of a satin built by hand: it's cut
            // there, and the new piece starts on the cut.
            if rails && at.dist(s) > 20.0 && at.dist(far) > 20.0 {
                let mut made = None;
                if self.structural(|doc| {
                    made = Some(doc.cut_satin_at(i, at)?);
                    Ok(())
                }).is_ok()
                    && let Some((_, second)) = made
                {
                    self.select_index(Some(second));
                    self.status = tr("Cut there: the new piece starts where you dropped the green dot.").into();
                    return;
                }
            }
            if at.dist(s) > 20.0 {
                if self.doc.shapes.get(i).is_some_and(|x| x.params.rails.is_some()) {
                    self.switch_direction(i);
                } else {
                    let mut steps = self.piece_steps(i);
                    if let Some(st) = steps.iter_mut().find(|x| x.column == column) {
                        st.turned = !st.turned;
                    }
                    self.set_pieces(i, steps);
                }
            }
            self.status = tr("It starts there now; the travel line follows.").into();
            return;
        }
        // A fill or a run: anywhere on its outline.
        let all = self.sections();
        if let Some(sec) = all.iter().find(|s| s.shapes.len() == 1 && s.start.dist(end) < 5.0).cloned() {
            self.drop_dot(&sec, true, at);
            self.status = tr("It starts there now; the travel line follows.").into();
        }
    }

    /// A travel line's red start (where the thread leaves the piece before,
    /// at `start`) let go at `at`: that piece ends there instead (a satin:
    /// sewn the other way when dropped at its other end; a fill or a run:
    /// anywhere on its outline).
    pub(crate) fn move_route_start(&mut self, start: P, at: P) {
        let d = &self.design;
        let piece = (0..d.satin_columns.len())
            .filter_map(|e| d.column_ends.get(e).map(|&(s, f)| (f.dist(start), e, s, f)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|x| x.0 < 5.0);
        if let Some((_, e, s, f)) = piece {
            let (i, column, _) = d.satin_columns[e];
            if at.dist(s) < at.dist(f) {
                if self.doc.shapes.get(i).is_some_and(|x| x.params.rails.is_some()) {
                    self.switch_direction(i);
                } else {
                    let mut steps = self.piece_steps(i);
                    if let Some(st) = steps.iter_mut().find(|x| x.column == column) {
                        st.turned = !st.turned;
                    }
                    self.set_pieces(i, steps);
                }
                self.status = tr("It ends there now; the travel line leaves from there.").into();
            }
            return;
        }
        let all = self.sections();
        if let Some(sec) = all.iter().find(|s| s.shapes.len() == 1 && s.end.dist(start) < 5.0).cloned() {
            self.drop_dot(&sec, false, at);
            self.status = tr("It ends there now; the travel line leaves from there.").into();
        }
    }

    /// The travel line to object `uid` taken away, the thread cut there
    /// instead: after satin piece `e` (its place in the plan's columns),
    /// when it's in the same object; else before the object it leads to.
    pub(crate) fn cut_instead_of_route(&mut self, uid: usize, e: Option<usize>) {
        let Some(dest) = self.doc.shapes.iter().position(|s| s.uid == uid) else { return };
        let same = e.and_then(|e| self.design.satin_columns.get(e).copied()).filter(|c| c.0 == dest);
        let done = if let Some((i, column, _)) = same {
            let mut steps = self.piece_steps(i);
            let Some(k) = steps.iter().position(|s| s.column == column) else { return };
            steps[k].after = Some(zigzag::params::Link::Trim);
            self.set_pieces(i, steps)
        } else {
            self.structural(|d| {
                let s = &mut d.shapes[dest].params;
                s.via = None;
                s.trim_before = Some(true);
                Ok(())
            })
            .is_ok()
        };
        if done {
            self.route_active = None;
            self.status = tr("Travel line gone: the thread is cut there instead, and starts again on the next piece.").into();
        }
    }

    /// A section's dot let go at `at` (design units): a satin's, at its
    /// other end, turns it (a satin starts at one of its ends); a fill's or
    /// a run's, anywhere on its outline, is where it starts (green) or
    /// ends (red) now. One undo step.
    pub(crate) fn drop_dot(&mut self, s: &Section, start: bool, at: P) {
        if !s.entries.is_empty() {
            let (from, other) = if start { (s.start, s.end) } else { (s.end, s.start) };
            if at.dist(other) < at.dist(from) {
                // (A hand-built satin: its rails turned round.)
                match s.shapes[..] {
                    [i] if self.doc.shapes.get(i).is_some_and(|x| x.params.rails.is_some()) => self.switch_direction(i),
                    _ => self.turn_section(s),
                }
            }
            return;
        }
        let Some(&i) = s.shapes.first() else { return };
        let Some(t) = self.doc.shapes.get(i).and_then(|x| zigzag::design::outline_param(&x.geometry, at)) else {
            return;
        };
        let done = self.structural(|d| {
            if start {
                d.shapes[i].params.start = Some(t);
            } else {
                d.shapes[i].params.end = Some(t);
            }
            Ok(())
        });
        if done.is_ok() {
            self.status = if start {
                tr("It starts there now.").into()
            } else {
                tr("It ends there now.").into()
            };
        }
    }

    /// D, in any tool: the dots shown can be dragged (as in Join Pieces).
    /// True while the pointer is busy with one (the tool leaves it be).
    pub fn dots_canvas(&mut self, ctx: &egui::Context, resp: &egui::Response, rect: Rect) -> bool {
        if !self.view_tools.show_dots || self.tool == crate::app::Tool::JoinPieces {
            return false;
        }
        let sel = self.sel_indices();
        let sections: Vec<Section> = self
            .sections()
            .into_iter()
            .filter(|s| sel.is_empty() || s.shapes.iter().any(|k| sel.contains(k)))
            .collect();
        let to_s = |q: P| self.view.to_screen(rect, q);
        let shown: Vec<(P, P)> = sections.iter().map(|s| (self.dot_point(s, true), self.dot_point(s, false))).collect();
        let dot_at = |pos: Option<Pos2>| -> Option<(usize, bool)> {
            let pos = pos?;
            shown
                .iter()
                .enumerate()
                .flat_map(|(k, &(a, b))| [(k, true, a), (k, false, b)])
                .map(|(k, st, q)| (to_s(q).distance(pos), k, st))
                .filter(|(d, _, _)| *d <= REACH)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, k, st)| (k, st))
        };
        if let Some((b, r, start)) = self.view_tools.section_turn {
            let p = crate::theme::pal(ctx);
            if let Some(pos) = resp.interact_pointer_pos().or(resp.hover_pos()) {
                ctx.layer_painter(resp.layer_id).circle_filled(pos, 6.0, dot_color(start, &p));
            }
            if resp.drag_stopped() {
                self.view_tools.section_turn = None;
                if let (Some(s), Some(at)) = (
                    sections.iter().find(|s| (s.b, s.r) == (b, r)).cloned(),
                    resp.interact_pointer_pos().or(resp.hover_pos()),
                ) {
                    self.drop_dot(&s, start, self.view.to_design(rect, at));
                }
            }
            return true;
        }
        if resp.drag_started()
            && let Some((k, start)) = dot_at(resp.interact_pointer_pos())
        {
            self.view_tools.section_turn = Some((sections[k].b, sections[k].r, start));
            return true;
        }
        let hot = dot_at(resp.hover_pos()).is_some();
        if hot {
            self.want_cursor(Glyph::Cross(None));
        }
        hot
    }

    /// Everything half done in the satin-by-hand tools let go of: sections
    /// picked, a point or end picked, a line half drawn, a dot or angle line
    /// being dragged, a walking path being drawn, a cut picked.
    /// Anything half done in the satin-by-hand tools (a line started, a
    /// point picked): the first Escape lets go of just that.
    pub(crate) fn half_done(&self) -> bool {
        let v = &self.view_tools;
        !v.join_pick.1.is_empty()
            || !v.join_pieces.is_empty()
            || v.join_point.is_some()
            || v.join_end.is_some()
            || v.join_from.is_some()
            || v.rail_from.is_some()
            || v.scratch_from.is_some()
            || v.close_from.is_some()
            || v.pick_start.is_some()
            || v.rail_draw_from.is_some()
            || v.rung_drag.is_some()
            || v.split_from.is_some()
            || !v.cut_pts.is_empty()
            || v.split_pick.is_some()
            || v.cut_pick.is_some()
            || v.edge_first.is_some()
            || !v.walk.is_empty()
            || !v.fit_area.is_empty()
            || v.rung_pick.is_some()
            || v.crossing_pick.is_some()
            || v.wand.is_some()
            || !v.scratch_rungs.is_empty()
            || !v.cut_wall.pts.is_empty()
    }

    /// Escape: what's half done let go of, and the stroke being built with
    /// N let go of too (its satin stays; click it to carry it on).
    pub(crate) fn let_go(&mut self) {
        self.drop_half_done();
        let v = &mut self.view_tools;
        v.scratch_rungs.clear();
        v.scratch_made = None;
        v.scratch_label = None;
        v.rung_pick = None;
    }

    pub(crate) fn drop_half_done(&mut self) {
        let v = &mut self.view_tools;
        v.join_pick.1.clear();
        v.join_pieces.clear();
        v.join_point = None;
        v.join_end = None;
        v.join_from = None;
        v.section_turn = None;
        v.piece_turn = None;
        v.rail_from = None;
        v.scratch_from = None;
        v.close_from = None;
        v.pick_start = None;
        v.rail_draw_from = None;
        v.rung_drag = None;
        v.auto_rung = None;
        v.split_from = None;
        v.cut_pts.clear();
        v.split_on = None;
        v.split_pick = None;
        v.cut_pick = None;
        v.cut_hover = None;
        v.rung_pick = None;
        v.auto_rung_pick = None;
        v.rail_rung_pick = None;
        v.last_wall = None;
        v.crossing_pick = None;
        v.fit_area.clear();
        v.edge_first = None;
        v.walk.clear();
        v.walk_drag = None;
        v.wand = None;
        v.cut_wall.clear();
        self.dock_ui.cut_picked = None;
    }

    /// The satin piece at `pos` on the canvas: (object uid, its column).
    pub(crate) fn piece_at(&self, rect: Rect, pos: Option<Pos2>) -> Option<(usize, usize)> {
        let at = self.view.to_design(rect, pos?);
        let d = &self.design;
        // (The topmost: sewn last.)
        d.satin_columns.iter().rev().find_map(|&(i, c, _)| {
            let uid = self.doc.shapes.get(i)?.uid;
            let ring = self.piece_outline(uid, c)?;
            zigzag::geom::point_inside(std::slice::from_ref(ring.as_ref()), zigzag::geom::FillRule::NonZero, at)
                .then_some((uid, c))
        })
    }

    /// Satin piece (object uid, column)'s outline: between its rails.
    pub(crate) fn piece_outline(&self, uid: usize, c: usize) -> Option<std::rc::Rc<Vec<P>>> {
        let i = self.doc.shapes.iter().position(|s| s.uid == uid)?;
        let info = self.satin_info_shown(i)?;
        let (a, b) = info.rails.get(c)?;
        let mut ring = a.clone();
        ring.extend(b.iter().rev().copied());
        Some(std::rc::Rc::new(ring))
    }

    /// J: the pieces picked fused into one satin, in the order picked, the
    /// app working out where they touch and which way round. Of one traced
    /// object: fused there; of several (or hand-built): each taken over by
    /// hand and fused. Pieces that don't touch: sewn one on to the next,
    /// uncut. One undo step.
    pub(crate) fn fuse_picked_pieces(&mut self) {
        let picks = std::mem::take(&mut self.view_tools.join_pieces);
        if picks.len() < 2 {
            self.status = tr("Pick two pieces or more to fuse.").into();
            return;
        }
        let find = |d: &zigzag::document::Document, u: usize| {
            d.shapes.iter().position(|s| s.uid == u).ok_or_else(|| anyhow::anyhow!("lost"))
        };
        let one_object = picks.iter().all(|p| p.0 == picks[0].0);
        let turned_of = |s: &Studio, u: usize, c: usize| {
            let i = s.doc.shapes.iter().position(|x| x.uid == u);
            s.design.satin_columns.iter().find(|x| Some(x.0) == i && x.1 == c).map_or(false, |x| x.2)
        };
        let mut made = None;
        let fused = if one_object && self.doc.shapes.iter().find(|s| s.uid == picks[0].0).is_some_and(|s| s.params.rails.is_none()) {
            let order: Vec<(usize, bool)> = picks.iter().map(|&(u, c)| (c, turned_of(self, u, c))).collect();
            let u = picks[0].0;
            self.structural(|d| {
                let i = find(d, u)?;
                made = Some(d.fuse_columns(i, &order)?);
                Ok(())
            })
        } else {
            self.structural(|d| {
                // Each piece taken over by hand (a hand-built one as it is).
                let mut by_hand: Vec<usize> = Vec::new();
                for &(u, c) in &picks {
                    let k = find(d, u)?;
                    let m = if d.shapes[k].params.rails.is_some() { k } else { d.manual_piece(k, c)? };
                    by_hand.push(d.shapes[m].uid);
                }
                let first = by_hand[0];
                for &u in &by_hand[1..] {
                    let (a, b) = (find(d, first)?, find(d, u)?);
                    d.fuse_satins(a, b)?;
                }
                made = Some(find(d, first)?);
                Ok(())
            })
        };
        match (fused, made) {
            (Ok(()), Some(n)) => {
                self.select_index(Some(n));
                self.status = tr("Fused: one satin now, sewn straight through. Z changes its angle lines.").into();
            }
            (Err(e), _) => {
                // (A failed edit adds no undo step: nothing to take back.)
                // Not touching: one object's pieces sewn on into each other.
                if one_object && let Ok(i) = find(&self.doc, picks[0].0) {
                    let mut steps = self.piece_steps(i);
                    let cols: Vec<usize> = picks.iter().map(|p| p.1).collect();
                    let mut merged: Vec<PieceStep> = Vec::new();
                    for c in &cols {
                        if let Some(at) = steps.iter().position(|s| s.column == *c) {
                            merged.push(steps.remove(at));
                        }
                    }
                    let n = merged.len();
                    for (k, st) in merged.iter_mut().enumerate() {
                        if k + 1 < n {
                            st.after = Some(Link::Run);
                        }
                    }
                    let at = steps.len().min(self.piece_steps(i).iter().position(|s| Some(s.column) == cols.first().copied()).unwrap_or(0));
                    for (k, st) in merged.into_iter().enumerate() {
                        steps.insert(at + k, st);
                    }
                    if self.set_pieces(i, steps) {
                        self.status = format!("{} ({e})", tr("Those don't touch end to end, so they're sewn one on to the next, uncut"));
                    }
                } else {
                    self.status = format!("{}: {e}", tr("Couldn't fuse them"));
                }
            }
            _ => {}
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
            // Touching end to end (a stroke and the corner it turns, say):
            // fused into one satin, sewn in one pass.
            let order: Vec<(usize, bool)> = merged.iter().map(|s| (s.column, s.turned)).collect();
            let mut made = None;
            let fused = self.structural(|d| {
                made = Some(d.fuse_columns(i, &order)?);
                Ok(())
            });
            if let (Ok(()), Some(n)) = (fused, made) {
                self.select_index(Some(n));
                self.status = tr("Fused: one satin through there, sewn in one pass. Z changes its angle lines.").into();
                return;
            }
            // (A failed edit adds no undo step: nothing to take back.)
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
        // Hand-built satins of their own (Y's halves, say) that touch: fused
        // into one, in the order picked.
        let shapes_in_order: Vec<usize> = {
            let mut v: Vec<usize> = Vec::new();
            for s in &picked {
                for &k in &s.shapes {
                    if !v.contains(&k) {
                        v.push(k);
                    }
                }
            }
            v
        };
        if shapes_in_order.len() >= 2
            && shapes_in_order.iter().all(|&k| self.doc.shapes.get(k).is_some_and(|s| s.params.rails.is_some()))
        {
            let uids: Vec<usize> = shapes_in_order.iter().map(|&k| self.doc.shapes[k].uid).collect();
            let fused = self.structural(|d| {
                let find = |d: &zigzag::document::Document, u: usize| d.shapes.iter().position(|s| s.uid == u);
                for &u in &uids[1..] {
                    let (Some(a), Some(b)) = (find(d, uids[0]), find(d, u)) else { anyhow::bail!("lost") };
                    d.fuse_satins(a, b)?;
                }
                Ok(())
            });
            if fused.is_ok() {
                if let Some(k) = self.doc.shapes.iter().position(|s| s.uid == uids[0]) {
                    self.select_index(Some(k));
                }
                self.status = tr("Fused: one satin, sewn in one pass, its angle lines kept.").into();
                return;
            }
            // (A failed edit adds no undo step: nothing to take back.)
        }
        // Pieces of different traced objects that touch end to end (a
        // stroke of the W in one, the next stroke in another): the two
        // pieces where they meet taken over by hand and fused into one.
        // (Any number picked: each fused on to the one before, in the order
        // picked, the app working out where and which way round.)
        if picked.len() > 2 && picked.iter().all(|s| !s.entries.is_empty()) {
            let d = &self.design;
            // Each section's pieces, by object (uid) and column.
            let parts: Vec<Vec<(usize, usize)>> = picked
                .iter()
                .map(|s| {
                    s.entries
                        .iter()
                        .map(|&e| {
                            let (k, c, _) = d.satin_columns[e];
                            (self.doc.shapes[k].uid, c)
                        })
                        .collect()
                })
                .collect();
            let mut made = None;
            let fused = self.structural(|doc| {
                let find = |doc: &zigzag::document::Document, u: usize| {
                    doc.shapes.iter().position(|s| s.uid == u).ok_or_else(|| anyhow::anyhow!("lost"))
                };
                // Every piece taken over by hand (one at a time: columns of
                // one object are counted as they were, the held ones kept).
                let mut by_hand: Vec<usize> = Vec::new();
                for part in &parts {
                    for &(u, c) in part {
                        let k = find(doc, u)?;
                        let m = if doc.shapes[k].params.rails.is_some() { k } else { doc.manual_piece(k, c)? };
                        by_hand.push(doc.shapes[m].uid);
                    }
                }
                // Fused one on to the next.
                let first = by_hand[0];
                for &u in &by_hand[1..] {
                    let (a, b) = (find(doc, first)?, find(doc, u)?);
                    doc.fuse_satins(a, b)?;
                }
                made = Some(find(doc, first)?);
                Ok(())
            });
            if let (Ok(()), Some(n)) = (fused, made) {
                self.select_index(Some(n));
                self.status = tr("Fused: all of those are one satin now, sewn straight through. Z changes its angle lines.").into();
                return;
            }
            // (A failed edit adds no undo step: nothing to take back.)
        }
        if picked.len() == 2
            && let (Some(&ea), Some(&eb)) = (picked[0].entries.last(), picked[1].entries.first())
        {
            let d = &self.design;
            let ((sa, ca, _), (sb, cb, _)) = (d.satin_columns[ea], d.satin_columns[eb]);
            if sa != sb {
                let (ua, ub) = (self.doc.shapes[sa].uid, self.doc.shapes[sb].uid);
                let mut made = None;
                let fused = self.structural(|doc| {
                    let find = |doc: &zigzag::document::Document, u: usize| {
                        doc.shapes.iter().position(|s| s.uid == u).ok_or_else(|| anyhow::anyhow!("lost"))
                    };
                    let by_hand = |doc: &mut zigzag::document::Document, u: usize, c: usize| -> anyhow::Result<usize> {
                        let k = find(doc, u)?;
                        if doc.shapes[k].params.rails.is_some() {
                            Ok(doc.shapes[k].uid)
                        } else {
                            let m = doc.manual_piece(k, c)?;
                            Ok(doc.shapes[m].uid)
                        }
                    };
                    let ma = by_hand(doc, ua, ca)?;
                    let mb = by_hand(doc, ub, cb)?;
                    let (a, b) = (find(doc, ma)?, find(doc, mb)?);
                    made = Some(doc.fuse_satins(a, b)?);
                    Ok(())
                });
                if let (Ok(()), Some(n)) = (fused, made) {
                    self.select_index(Some(n));
                    self.status = tr("Fused: those two pieces are one satin now, sewn straight through. Z changes its angle lines.").into();
                    return;
                }
                // (A failed edit adds no undo step: nothing to take back.)
            }
        }
        // Sections of one object (a fill's, sewn in stretches its rows
        // can't run between: her "1"): no cut inside it — each sewn on into
        // the next round the inside of its outline, or straight across if
        // it must. One undo step.
        let mut done = 0;
        let mut own: Vec<usize> = Vec::new();
        for w in picked.windows(2) {
            if let (Some(&a), Some(&b)) = (w[0].shapes.last(), w[1].shapes.first())
                && a == b
                && !own.contains(&a)
                && self.doc.shapes.get(a).is_some_and(|s| s.params.runon != Some(true))
            {
                own.push(a);
            }
        }
        if !own.is_empty() {
            let uids: Vec<usize> = own.iter().map(|&k| self.doc.shapes[k].uid).collect();
            let ok = self.structural(|d| {
                for u in &uids {
                    if let Some(k) = d.shapes.iter().position(|s| s.uid == *u) {
                        d.shapes[k].params.runon = Some(true);
                    }
                }
                Ok(())
            });
            if ok.is_ok() {
                self.status = tr("Cut removed: this object's sections sew one on into the next, with no thread cut inside it.").into();
                if picked.windows(2).all(|w| w[0].shapes.last() == w[1].shapes.first()) {
                    return;
                }
                done += 1;
            }
        }
        // Sections of different objects: each object sews straight on into
        // the next, uncut, and the next is put right after it.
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
        start_from_other_end(&mut part);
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
            // A satin sewn in one piece: a click on it takes it over by
            // hand, whole.
            if resp.clicked()
                && let Some(at) = resp.interact_pointer_pos().map(|q| self.view.to_design(rect, q))
                && let Some(k) = (0..self.doc.shapes.len()).rev().find(|&k| {
                    let s = &self.doc.shapes[k];
                    s.params.kind == Some(zigzag::params::Kind::Satin)
                        && s.params.rails.is_none()
                        && !s.params.hidden()
                        && zigzag::checks::satin_area(s).is_some_and(|(rings, rule)| zigzag::geom::point_inside(&rings, rule, at))
                })
            {
                let mut made = None;
                match self.structural(|d| {
                    made = Some(d.manual_piece(k, 0)?);
                    Ok(())
                }) {
                    Ok(()) => {
                        if let Some(j) = made {
                            self.select_index(Some(j));
                        }
                        self.status = tr("Taken over by hand: its rails and angle lines are yours to change (N, Z).").into();
                    }
                    Err(e) => self.status = format!("{}: {e:#}", tr("Couldn't take it over")),
                }
                return;
            }
            self.status = tr("Manual: click a satin to take it over by hand.").into();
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

#[cfg(test)]
pub(crate) mod tests {
    use crate::app::Studio;
    use zigzag::document::Document;
    use zigzag::geom::P;

    /// Two bars, one filled shape sewn in satin, far apart: two pieces,
    /// the thread cut between them (two sections).
    pub(crate) const TWO_BARS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="bars_satin" fill="#123456" d="M10 10 L14 10 L14 40 L10 40 Z M60 10 L64 10 L64 40 L60 40 Z"/>
    </svg>"##;

    /// An L: a stem and a foot, two pieces that touch at the corner.
    pub(crate) const L: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="L_satin" fill="#123456" d="M10 10 L14 10 L14 36 L40 36 L40 40 L10 40 Z"/>
    </svg>"##;

    #[test]
    fn a_piece_switched_off_by_its_eye_is_not_sewn_and_comes_back() {
        let mut s = studio_with(L);
        let all = s.design.per_shape[0];
        let columns = |s: &Studio| s.design.satin_columns.iter().filter(|c| c.0 == 0).count();
        let pieces = columns(&s);
        assert!(pieces >= 1, "the L is sewn as satin: {pieces}");
        let column = s.design.satin_columns.iter().find(|c| c.0 == 0).unwrap().1;
        s.set_piece_off(0, column, true);
        s.replan();
        assert!(s.design.per_shape[0] < all, "fewer stitches: {} of {all}", s.design.per_shape[0]);
        assert_eq!(columns(&s), pieces - 1);
        s.set_piece_off(0, column, false);
        s.replan();
        assert_eq!(s.design.per_shape[0], all, "all of it again");
    }

    #[test]
    fn starting_from_the_other_end_keeps_each_gap_s_cut_with_that_gap() {
        use zigzag::params::{Link, PieceStep};
        let st = |column, after| PieceStep { column, turned: false, after };
        // 0, cut, 1, sewn on, 2 (then a cut after the last).
        let mut part = vec![st(0, Some(Link::Trim)), st(1, Some(Link::Run)), st(2, Some(Link::Trim))];
        super::start_from_other_end(&mut part);
        let cols: Vec<usize> = part.iter().map(|p| p.column).collect();
        assert_eq!(cols, [2, 1, 0]);
        assert!(part.iter().all(|p| p.turned));
        // 2 → 1 was sewn on, 1 → 0 was the cut; the last keeps its cut after.
        assert_eq!(part[0].after, Some(Link::Run));
        assert_eq!(part[1].after, Some(Link::Trim));
        assert_eq!(part[2].after, Some(Link::Trim));
        // Twice: back as it was.
        super::start_from_other_end(&mut part);
        assert_eq!(part, vec![st(0, Some(Link::Trim)), st(1, Some(Link::Run)), st(2, Some(Link::Trim))]);
    }

    pub(crate) fn studio_with(svg: &str) -> Studio {
        let mut s = Studio::with_file(None, None);
        s.set_document(Document::from_svg(svg, "t", None).unwrap());
        s.replan();
        s
    }

    /// Two bars, separate objects, apart (by `gap` mm, the second lower):
    /// the thread may travel from one to the other (a yellow line).
    fn near_bars(gap: f64) -> String {
        let x = 14.0 + gap;
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="a_satin" fill="#123456" d="M10 10 L14 10 L14 40 L10 40 Z"/>
      <path id="b_satin" fill="#123456" d="M{x} 20 L{x2} 20 L{x2} 50 L{x} 50 Z"/>
    </svg>"##,
            x2 = x + 4.0
        )
    }

    #[test]
    fn deleting_a_travel_line_between_pieces_that_dont_touch_cuts_the_thread_there() {
        // (The first gap the thread travels across, not cut.)
        let mut found = None;
        for gap in [2.0, 4.0, 6.0, 9.0, 12.0] {
            let mut s = studio_with(&near_bars(gap));
            // (Sewn across gaps up to 20 mm, as in her designs, not cut.)
            s.doc.settings.connect_mm = 20.0;
            s.replan();
            let b = s.doc.shapes[1].uid;
            if s.connections().iter().any(|c| c.uid == b) {
                found = Some(s);
                break;
            }
        }
        let mut s = found.expect("a gap the thread travels across");
        let b = s.doc.shapes[1].uid;
        let trims = s.design.trim_count();
        s.fuse_at_route(b);
        s.replan();
        assert_eq!(s.design.trim_count(), trims + 1, "cut there now: {}", s.status);
        assert!(!s.connections().iter().any(|c| c.uid == b), "no travel line to it");
    }

    #[test]
    fn dragging_a_travel_lines_green_end_moves_where_the_next_piece_starts() {
        let mut found = None;
        for gap in [2.0, 4.0, 6.0, 9.0, 12.0] {
            let mut s = studio_with(&near_bars(gap));
            s.doc.settings.connect_mm = 20.0;
            s.replan();
            let b = s.doc.shapes[1].uid;
            if s.connections().iter().any(|c| c.uid == b) {
                found = Some(s);
                break;
            }
        }
        let mut s = found.expect("a gap the thread travels across");
        let b = s.doc.shapes[1].uid;
        let end = *s.connections().iter().find(|c| c.uid == b).unwrap().way.last().unwrap();
        let span = |s: &crate::app::Studio| {
            let e = (0..s.design.satin_columns.len()).find(|&e| s.design.satin_columns[e].0 == 1).unwrap();
            s.design.column_ends[e]
        };
        let (from, _) = span(&s);
        assert!(from.dist(end) < 5.0, "the line ends where it starts: {from:?} {end:?}");
        // The bar's other end.
        let (lo, hi) = bounds(&s, 1);
        let x = (lo.x + hi.x) / 2.0;
        let to = if (from.y - lo.y).abs() < (from.y - hi.y).abs() { P::new(x, hi.y) } else { P::new(x, lo.y) };
        s.move_route_end(end, to);
        s.replan();
        let (now, _) = span(&s);
        assert!(now.dist(to) < now.dist(from), "starts at the other end now: {now:?} (was {from:?}, dragged to {to:?}); {}", s.status);
    }

    #[test]
    fn j_merges_the_sections_picked_and_the_cut_between_them_goes() {
        let mut s = studio_with(TWO_BARS);
        let secs = s.sections();
        assert_eq!(secs.len(), 2, "two sections: {secs:?}");
        assert_eq!(s.design.trim_count(), 1);
        s.view_tools.join_pick = (s.replans, vec![(secs[0].b, secs[0].r), (secs[1].b, secs[1].r)]);
        s.merge_picked();
        s.replan();
        assert_eq!(s.design.trim_count(), 0, "{}", s.status);
        assert_eq!(s.sections().len(), 1, "one run now");
        // One undo step takes it back.
        assert!(s.apply_history(crate::app::History::Undo));
        s.replan();
        assert_eq!(s.design.trim_count(), 1);
    }

    #[test]
    fn a_red_line_taken_away_in_layers_merges_the_two_sections() {
        let mut s = studio_with(TWO_BARS);
        let visits = s.piece_visits(0);
        assert_eq!(visits.len(), 2);
        assert!(visits[1].cut_at.is_some(), "the cut before the second, on the canvas");
        s.remove_piece_cut(0, 1);
        s.replan();
        assert_eq!(s.design.trim_count(), 0, "{}", s.status);
    }

    #[test]
    fn touching_pieces_merged_are_fused_into_one_satin() {
        // A bar cut in two across its middle (Y on a traced shape): two
        // sections that touch; merged with J, one satin.
        let mut s = studio_with(BAR);
        let (lo, hi) = bounds(&s, 0);
        let mid = (lo.y + hi.y) / 2.0;
        s.structural(|d| d.add_split(0, zigzag::geom::P::new(lo.x, mid), zigzag::geom::P::new(hi.x, mid))).unwrap();
        s.replan();
        let secs = s.sections();
        let cols: Vec<(usize, bool)> =
            s.design.satin_columns.iter().filter(|c| c.0 == 0).map(|c| (c.1, c.2)).collect();
        assert_eq!(cols.len(), 2, "{cols:?}");
        let n = s.doc.shapes.len();
        if secs.len() >= 2 {
            s.view_tools.join_pick = (s.replans, secs.iter().map(|x| (x.b, x.r)).collect());
            s.merge_picked();
        } else {
            // (Sewn as one section already: fused all the same.)
            s.structural(|d| d.fuse_columns(0, &cols).map(|_| ())).unwrap();
        }
        s.replan();
        assert_eq!(s.doc.shapes.len(), n + 1, "{}", s.status);
        let k = s.doc.shapes.iter().position(|x| x.params.rails.is_some()).expect("fused");
        assert_eq!(s.design.satin_columns.iter().filter(|c| c.0 == k).count(), 1);
        assert_eq!(s.design.trim_count(), 0);
    }

    /// Two traced objects that touch end to end, like the left side of
    /// Jordi's W (one object) and its N part (another).
    pub(crate) const TWO_OBJECTS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="left_satin" fill="#123456" d="M10 10 L14 10 L14 40 L10 40 Z"/>
      <path id="right_satin" fill="#123456" d="M10 40 L14 40 L14 70 L10 70 Z"/>
    </svg>"##;

    #[test]
    fn j_fuses_touching_pieces_of_two_traced_objects_into_one_satin() {
        let mut s = studio_with(TWO_OBJECTS);
        let n = s.doc.shapes.len();
        // Click each object's piece (they may be one section: sewn on into
        // each other with a run between), then J.
        let (u0, u1) = (s.doc.shapes[0].uid, s.doc.shapes[1].uid);
        s.view_tools.join_pieces = vec![(u0, 0), (u1, 0)];
        s.fuse_picked_pieces();
        s.replan();
        // One satin (hand-built, fused) sews both, in one pass: no cut, no
        // travel. The two traced objects sew nothing more.
        let fused: Vec<usize> = (0..s.doc.shapes.len()).filter(|&k| s.doc.shapes[k].params.rails.is_some()).collect();
        assert_eq!(fused.len(), 1, "one fused satin: {} / {}", s.status, n);
        let k = fused[0];
        assert_eq!(s.design.satin_columns.iter().filter(|c| c.0 == k).count(), 1, "one column");
        assert_eq!(s.design.trim_count(), 0, "{}", s.status);
        assert!(s.design.travels.is_empty(), "no travel");
    }

    /// A bar, one satin.
    pub(crate) const BAR: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="bar_satin" fill="#123456" d="M10 10 L14 10 L14 50 L10 50 Z"/>
    </svg>"##;

    /// Object `i`'s outline's corners (lowest x and y, highest x and y).
    pub(crate) fn bounds(s: &Studio, i: usize) -> (zigzag::geom::P, zigzag::geom::P) {
        let pts: Vec<zigzag::geom::P> = match &s.doc.shapes[i].geometry {
            zigzag::svg::Geometry::Fill { rings, .. } => rings.iter().flatten().copied().collect(),
            zigzag::svg::Geometry::Stroke { lines, .. } => lines.iter().flat_map(|(l, _)| l.iter().copied()).collect(),
        };
        let f = |g: fn(&zigzag::geom::P) -> f64, m: fn(f64, f64) -> f64, z: f64| pts.iter().map(g).fold(z, m);
        (
            zigzag::geom::P::new(f(|q| q.x, f64::min, f64::INFINITY), f(|q| q.y, f64::min, f64::INFINITY)),
            zigzag::geom::P::new(f(|q| q.x, f64::max, f64::NEG_INFINITY), f(|q| q.y, f64::max, f64::NEG_INFINITY)),
        )
    }
}
