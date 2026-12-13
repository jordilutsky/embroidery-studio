//! Canvas helpers: mm grid, needle points, measuring, the pen tool for drawing
//! shapes and manual stitches, sewing-order tools and the worksheet.

use crate::app::{SPM, Studio, Tool};
use crate::canvas::View;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use zigzag::design::Design;
use zigzag::geom::P;
use zigzag::i18n::tr;
use zigzag::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PenMode {
    /// Closed → filled shape, open → running line.
    #[default]
    Shape,
    /// Every click is a needle point.
    Manual,
}

/// An object's start or end point (see `Params::start`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    Start,
    End,
}

pub struct ViewTools {
    pub grid: bool,
    /// View › Density Map and View › Sewing Order.
    pub density: bool,
    pub order_labels: bool,
    /// The next click on the canvas places this marker on the selected
    /// object (the Stitch panel's Start and End buttons).
    pub marker_pick: Option<Marker>,
    /// A marker being dragged along the selected object's outline.
    pub marker_drag: Option<Marker>,
    /// Join Pieces: the piece whose end was clicked, to join another to
    /// (object uid, column).
    pub join_from: Option<(usize, usize)>,
    /// Join Pieces: the piece whose start is being dragged, to turn it.
    pub piece_turn: Option<(usize, usize)>,
    /// Join Pieces: the sections picked (color block, run), in the order
    /// picked, and the plan they're of.
    pub join_pick: (u64, Vec<(usize, usize)>),
    /// Join Pieces: the satin pieces picked (object uid, column), in the
    /// order picked.
    pub join_pieces: Vec<(usize, usize)>,
    /// Join Pieces: the section whose red end was clicked.
    pub join_end: Option<(usize, usize)>,
    /// Join Pieces: the section whose dot is being dragged (color block,
    /// run, and whether it's the green start dot).
    pub section_turn: Option<(usize, usize, bool)>,
    /// Join Pieces: the pen point clicked first (object uid, where).
    pub join_point: Option<(usize, zigzag::geom::P)>,
    /// The design's sections, and the plan they're of (see `Studio::sections`).
    pub sections_kept: std::cell::RefCell<Option<(u64, Vec<crate::pieces::Section>)>>,
    /// Rails (N): the point picked on the first rail, for the rung.
    pub rail_from: Option<crate::rails::RailPoint>,
    /// N from scratch: the first end of the angle line being drawn, the
    /// stroke's angle lines so far, the satin made of them (uid), and the
    /// first end of a closing line (Shift+N).
    pub scratch_from: Option<zigzag::geom::P>,
    pub scratch_rungs: Vec<(zigzag::geom::P, zigzag::geom::P)>,
    /// An angle line clicked (N from scratch): lit; Delete takes it away.
    pub rung_pick: Option<(zigzag::geom::P, zigzag::geom::P)>,
    pub scratch_made: Option<usize>,
    /// The stroke being built's label (in its satin's id), to find its
    /// satin again even after an undo.
    pub scratch_label: Option<String>,
    pub close_from: Option<zigzag::geom::P>,
    /// A rung made a cut: the new piece (uid), waiting to be told where it
    /// starts.
    pub pick_start: Option<usize>,
    /// The pointer's on an angle line (a right-click there cuts, not the
    /// menu).
    pub over_rung: bool,
    /// N from scratch: the angle line under the pointer (Delete takes it
    /// away), and one whose purple dot is being dragged (its place in
    /// `scratch_rungs`, which end).
    pub rung_hover: Option<(zigzag::geom::P, zigzag::geom::P)>,
    /// Needle-Point Fit (U): the loop being drawn, the spot lassoed, a gap
    /// (Shift) rather than an overlap, back and front swapped, the overlap
    /// (mm, kept from use to use), and what would change.
    pub fit_lasso: Vec<zigzag::geom::P>,
    pub fit_area: Vec<zigzag::geom::P>,
    pub fit_close: bool,
    /// Shift+X: every lasso is a gap to close (X alone: overlaps to trim).
    pub fit_gap_mode: bool,
    /// How traced images come in (the Trace window's Import as).
    pub import_as: crate::trace_ui::ImportAs,
    /// Trace: solid shapes with the smaller ones on top (base layers), not
    /// pieces cut out of each other.
    pub stack_base: bool,
    /// The Vector view: the shapes in solid color, no stitches.
    pub vector_view: bool,
    /// Outline view: every shape hollow, its outline in its thread color, no stitches.
    pub outline_view: bool,
    /// What the Eyedropper copies: 0 colour + stitch, 1 colour, 2 stitch.
    pub eyedrop_mode: u8,
    /// N's Magic Wand: an area clicked inside (flooded to the outline and
    /// walls), lit pale pink, waiting for its stitch: (the shape's uid, it).
    pub wand: Option<(usize, Vec<zigzag::geom::Polyline>)>,
    /// Return pressed with an area picked: made Satin (the default).
    pub wand_enter: bool,
    /// For a script's screenshot (`ZIGZAG_CAPTURE_HOVER`): where the pointer
    /// is taken to be when there's none.
    pub capture_hover: Option<zigzag::geom::P>,
    /// A wall's end being dragged (from scratch): where it was, where it is.
    pub wall_drag: Option<(zigzag::geom::P, zigzag::geom::P)>,
    /// Y: any wall's end being dragged, on any shape (its uid, where it
    /// was, where it is now).
    pub end_drag: Option<(usize, zigzag::geom::P, zigzag::geom::P)>,
    /// A wall grabbed in its middle (any object's): (object uid, the wall's
    /// ends, where it was grabbed, where the pointer is) — it bends.
    pub wall_mid_drag: Option<(usize, (zigzag::geom::P, zigzag::geom::P), zigzag::geom::P, zigzag::geom::P)>,
    /// The straight stretch of wall being bent (its two ends), when the
    /// drag began on the middle of it rather than on a point.
    pub wall_bend: Option<(zigzag::geom::P, zigzag::geom::P)>,
    /// Y: a curved wall's handle being dragged (Illustrator-style): the
    /// object, the curve as it was (end, handle, handle, end; a straight
    /// wall is its ends twice), which handle (1 or 2), and where it is now.
    pub handle_drag: Option<(usize, [zigzag::geom::P; 4], u8, zigzag::geom::P)>,
    /// Direct Selection's Linked points: moving or deleting a point moves
    /// or deletes the matching point of the shapes stacked with it.
    pub linked_points: bool,
    pub fit_swap: bool,
    pub fit_overlap_mm: f64,
    pub fit_preview: Option<crate::needle_fit::FitPreview>,
    /// X's yellow circles (spots that may sew lumpy or gappy): for which
    /// revision and overlap, and the spots; worked out on a thread of their
    /// own (the receiver while it's going).
    pub uneven: Option<(u64, f64, Vec<(zigzag::geom::P, f64, bool)>)>,
    pub uneven_job: Option<(u64, f64, std::sync::mpsc::Receiver<Vec<(zigzag::geom::P, f64, bool)>>)>,
    pub scratch_dot_drag: Option<(usize, bool)>,
    /// A travel line's green end being dragged: (its object's uid, where).
    pub route_end_drag: Option<(usize, zigzag::geom::P)>,
    /// A travel line's red start (where the thread leaves the piece before)
    /// being dragged: (its object's uid, where).
    pub route_start_drag: Option<(usize, zigzag::geom::P)>,
    /// D: a section's dot being dragged: (its block, run, the green one),
    /// and where it is.
    pub dot_drag: Option<((usize, usize, bool), zigzag::geom::P)>,
    /// N: the automatic satin picked to edit (uid); till then N works
    /// nothing out for it.
    pub edit_auto: Option<usize>,
    /// N, no questions (Dec 13): the shapes N has already decided for
    /// while it's out (uids), so a Cmd+Z isn't undone again the next frame;
    /// and those it started from scratch by itself, given back their own
    /// stitch if N is put down with nothing built on them.
    pub n_seen: Vec<usize>,
    pub n_scratched: Vec<usize>,
    /// Angle lines (Z): the rung whose dot is dragged (its subpath, and
    /// whether it's the dot on the first rail).
    pub rung_drag: Option<(usize, bool)>,
    /// Walking (W): the path's points so far (design units).
    pub walk: Vec<zigzag::geom::P>,
    /// Y / Shift+N on a traced satin: the point the line starts at.
    pub split_from: Option<zigzag::geom::P>,
    /// Shift+Y: the points of the cut line so far (pen point to pen point).
    pub cut_pts: Vec<zigzag::geom::P>,
    /// Y / Shift+N: the shape (uid) the line is being drawn on.
    pub split_on: Option<usize>,
    /// A split line or wall clicked (Y) or pointed at (Y, N): its shape's
    /// uid and its ends. Delete takes it away, as if never drawn.
    pub split_pick: Option<(usize, (zigzag::geom::P, zigzag::geom::P))>,
    /// A cut just made (Shift+Y, or a wall Shift-clicked): shown pink a moment.
    pub cut_flash: Option<((zigzag::geom::P, zigzag::geom::P), std::time::Instant)>,
    pub split_hover: Option<(usize, (zigzag::geom::P, zigzag::geom::P))>,
    /// N / Z on a traced satin: the angle line whose end is being dragged
    /// (its place among those shown, and whether it's the end on the first
    /// rail).
    pub auto_rung: Option<(usize, bool)>,
    /// D: each section's start (green) and end (red) dots shown, in every
    /// tool (Join Pieces shows them anyway).
    pub show_dots: bool,
    /// N with Option: the first rail edge picked, for the second.
    pub edge_first: Option<Vec<zigzag::geom::P>>,
    /// Walking: a walking path's end being dragged (object uid, its last
    /// point or its first).
    pub walk_drag: Option<(usize, bool)>,
    /// Split + Trim (Shift+Y): Split, and the thread trimmed at the line.
    pub split_trim: bool,
    /// Shift+N with no satin: the rail line's first point.
    pub rail_draw_from: Option<zigzag::geom::P>,
    /// Crossings: those found, and the plan they're of.
    pub crossings: Option<(u64, Option<Vec<usize>>, Vec<zigzag::document::Junction>)>,
    /// What's sewn under the shapes being built on, worked out once a plan.
    pub sewn_under_memo: Option<(u64, Vec<usize>, Vec<usize>)>,
    /// Pink select: the piece under the pointer (its object's uid, its
    /// area), lit pink.
    pub pink_hover: Option<(usize, Vec<Vec<zigzag::geom::P>>)>,
    /// Y / Shift+Y: "Keep the line going" switched on (as Option held).
    pub keep_going: bool,
    /// Y: Shift is down (last frame), and nothing else has happened since
    /// it went down — let go, that's a tap: green ↔ pink.
    pub shift_was: bool,
    /// Y: a pink line (a cut) pointed at, and the one picked (Make it a
    /// wall beside it). The object, the line.
    pub cut_hover: Option<(usize, (P, P))>,
    pub cut_pick: Option<(usize, (P, P))>,
    pub shift_clean: bool,
    /// Where the line being drawn started (a line kept going that comes
    /// back here is a closed shape: done).
    pub line_start: Option<P>,
    /// The last stretch of a line kept going (object uid, its ends): what
    /// "Finish line" makes a cut with Shift+Y.
    pub last_wall: Option<(usize, (zigzag::geom::P, zigzag::geom::P))>,
    /// Z on an automatic satin: the angle line picked (object uid, column,
    /// its ends), for its Delete button.
    pub auto_rung_pick: Option<(usize, usize, (zigzag::geom::P, zigzag::geom::P))>,
    /// Z on a satin built by hand: the angle line picked (object uid, its
    /// ends), for its Delete button.
    pub rail_rung_pick: Option<(usize, (zigzag::geom::P, zigzag::geom::P))>,
    /// Pink select: an object's pieces (cut by its walls), once a plan.
    pub pink_parts: Option<(u64, usize, Vec<Vec<Vec<zigzag::geom::P>>>)>,
    /// Crossing suggestions (red, N) deleted: their centres.
    pub crossing_gone: Vec<zigzag::geom::P>,
    /// The crossing suggestion clicked: its centre (Delete / Return).
    pub crossing_pick: Option<zigzag::geom::P>,
    pub points: bool,
    /// Settings › General › Draw stitches on the GPU (off: egui's painter
    /// draws them).
    pub gpu_stitches: bool,
    pub measure: Option<(P, P)>,
    /// A Measure drag is under way.
    pub measuring: bool,
    /// The path being drawn with the pen.
    pub pen: Vec<zigzag::bezier::Anchor>,
    /// What the pen's mouse press is doing.
    pub pen_press: Option<crate::pen::PenPress>,
    /// The path being drawn when the press began, and where (a segment
    /// being bent is reshaped from these).
    pub pen_base: Vec<zigzag::bezier::Anchor>,
    pub pen_press_at: P,
    /// The press has moved far enough to be a drag.
    pub pen_moved: bool,
    /// Pointer position last frame (for Space-moving a point).
    pub pen_pointer: Option<P>,
    /// Continuing a selected path: (object uid, subpath).
    pub pen_continue: Option<(usize, usize)>,
    pub pen_mode: PenMode,
    /// Which tool of the Pen's group the tool strip shows (Pen or Anchor Point).
    pub pen_slot: Tool,
    /// Which tool of the Brush's group the tool strip shows.
    pub brush_slot: Tool,
    /// And of the others: Direct Selection's (with the Lasso), the Shape
    /// Builder's (with the Knife), the Eyedropper's (with Measure).
    pub direct_slot: Tool,
    pub build_slot: Tool,
    pub sample_slot: Tool,
    /// The Knife, the Blob Brush and the Shape Builder.
    pub build: crate::build_tools::BuildTools,
    /// Cut (Shift+Y) and Wall (Y): the points clicked so far.
    pub cut_wall: crate::cut_wall::CutWall,
    /// The path the Curvature tool is drawing.
    pub curve: crate::curvature::CurveDraw,
    /// The Lasso's loop as drawn so far (design units).
    pub lasso: Vec<P>,
    /// The look the Eyedropper last read.
    pub sample: Option<crate::eyedropper::Look>,
    /// The Rotate tool: its reference point, and its window.
    pub rotate: crate::rotate::RotateState,
    pub stitch_view: crate::canvas::StitchView,
    /// Thread chart shown in the Threads panel.
    pub brand: crate::threads::Brand,
}

impl Default for ViewTools {
    fn default() -> Self {
        ViewTools {
            grid: false,
            density: false,
            order_labels: false,
            marker_pick: None,
            marker_drag: None,
            join_from: None,
            piece_turn: None,
            join_pick: (0, Vec::new()),
            join_pieces: Vec::new(),
            join_end: None,
            section_turn: None,
            join_point: None,
            sections_kept: std::cell::RefCell::new(None),
            rail_from: None,
            scratch_from: None,
            scratch_rungs: Vec::new(),
            rung_pick: None,
            scratch_made: None,
            scratch_label: None,
            close_from: None,
            pick_start: None,
            over_rung: false,
            rung_hover: None,
            fit_lasso: Vec::new(),
            fit_area: Vec::new(),
            fit_close: false,
            fit_gap_mode: false,
            import_as: Default::default(),
            stack_base: true,
            vector_view: false,
            outline_view: false,
            eyedrop_mode: 0,
            wand: None,
            wand_enter: false,
            capture_hover: None,
            wall_drag: None,
            end_drag: None,
            wall_mid_drag: None,
            wall_bend: None,
            handle_drag: None,
            linked_points: true,
            fit_swap: false,
            fit_overlap_mm: 0.3,
            fit_preview: None,
            uneven: None,
            uneven_job: None,
            scratch_dot_drag: None,
            route_end_drag: None,
            route_start_drag: None,
            dot_drag: None,
            edit_auto: None,
            n_seen: Vec::new(),
            n_scratched: Vec::new(),
            rung_drag: None,
            walk: Vec::new(),
            cut_pts: Vec::new(),
            split_from: None,
            split_on: None,
            split_pick: None,
            cut_flash: None,
            split_hover: None,
            auto_rung: None,
            show_dots: false,
            edge_first: None,
            walk_drag: None,
            split_trim: false,
            rail_draw_from: None,
            crossing_gone: Vec::new(),
            crossing_pick: None,
            sewn_under_memo: None,
            pink_hover: None,
            keep_going: false,
            shift_was: false,
            cut_hover: None,
            cut_pick: None,
            shift_clean: false,
            line_start: None,
            last_wall: None,
            auto_rung_pick: None,
            rail_rung_pick: None,
            pink_parts: None,
            crossings: None,
            points: false,
            gpu_stitches: true,
            measure: None,
            measuring: false,
            pen: Vec::new(),
            pen_press: None,
            pen_base: Vec::new(),
            pen_press_at: P::default(),
            pen_moved: false,
            pen_pointer: None,
            pen_continue: None,
            pen_mode: PenMode::default(),
            pen_slot: Tool::Pen,
            brush_slot: Tool::Brush,
            direct_slot: Tool::Direct,
            build_slot: Tool::ShapeBuilder,
            sample_slot: Tool::Eyedropper,
            build: Default::default(),
            cut_wall: Default::default(),
            curve: Default::default(),
            lasso: Vec::new(),
            sample: None,
            rotate: Default::default(),
            stitch_view: Default::default(),
            brand: Default::default(),
        }
    }
}

/// The grid at this zoom, in design units: its minor step and its
/// labelled major step, at nice steps of the current unit (see
/// [`crate::units::Unit::grid`]).
pub fn grid_steps(view: &View) -> (f64, f64) {
    let u = crate::units::current();
    let (minor, major) = u.grid(view.scale as f64);
    (u.to_units(minor), u.to_units(major))
}

/// Grid lines every minor step, stronger every major one (in the current
/// unit, from the hoop's center). Their labels go on top of the design
/// ([`draw_grid_labels`]).
pub fn draw_grid(painter: &egui::Painter, rect: Rect, view: &View) {
    let (step, major) = grid_steps(view);
    let minor_c = Color32::from_black_alpha(22);
    let major_c = Color32::from_black_alpha(50);
    for (v, s, horizontal) in grid_lines(rect, view, step) {
        let c = if on_step(v, major) { major_c } else { minor_c };
        let ends = if horizontal {
            [Pos2::new(rect.left(), s), Pos2::new(rect.right(), s)]
        } else {
            [Pos2::new(s, rect.top()), Pos2::new(s, rect.bottom())]
        };
        painter.line_segment(ends, Stroke::new(1.0, c));
    }
}

/// The major grid lines' values along the canvas's top and left edges,
/// and the unit in the corner where they meet.
pub fn draw_grid_labels(painter: &egui::Painter, rect: Rect, view: &View) {
    let u = crate::units::current();
    let major = grid_steps(view).1;
    let p = crate::theme::pal(painter.ctx());
    let font = egui::FontId::proportional(10.0);
    let tag = |at: Pos2, text: String| {
        let g = painter.layout_no_wrap(text, font.clone(), p.secondary);
        let r = Rect::from_min_size(at, g.size() + Vec2::new(6.0, 2.0));
        painter.rect_filled(r, 3.0, p.toolbar.gamma_multiply(0.85));
        painter.galley(r.min + Vec2::new(3.0, 1.0), g, p.secondary);
    };
    for (v, s, horizontal) in grid_lines(rect, view, major) {
        if horizontal && s > rect.top() + 18.0 {
            tag(Pos2::new(rect.left() + 2.0, s + 2.0), u.number(u.amount(v)));
        } else if !horizontal && s > rect.left() + 24.0 {
            tag(Pos2::new(s + 2.0, rect.top() + 2.0), u.number(u.amount(v)));
        }
    }
    tag(
        rect.left_top() + Vec2::new(2.0, 2.0),
        u.suffix().to_string(),
    );
}

/// Is `v` a whole number of `step`s?
fn on_step(v: f64, step: f64) -> bool {
    let k = v / step;
    (k - k.round()).abs() < 1e-6
}

/// The grid lines `step` apart across `rect`: (design value, screen
/// coordinate, horizontal). Counted from zero, so they fall on whole steps.
fn grid_lines(rect: Rect, view: &View, step: f64) -> Vec<(f64, f32, bool)> {
    let a = view.to_design(rect, rect.left_top());
    let b = view.to_design(rect, rect.right_bottom());
    let mut out = Vec::new();
    let mut k = (a.x / step).floor() as i64;
    while k as f64 * step <= b.x {
        let x = k as f64 * step;
        out.push((x, view.to_screen(rect, P::new(x, 0.0)).x, false));
        k += 1;
    }
    let mut k = (a.y / step).floor() as i64;
    while k as f64 * step <= b.y {
        let y = k as f64 * step;
        out.push((y, view.to_screen(rect, P::new(0.0, y)).y, true));
        k += 1;
    }
    out
}

/// Needle penetration points (only drawn when zoomed in enough to see them).
pub fn draw_points(painter: &egui::Painter, rect: Rect, view: &View, d: &Design, limit: usize) {
    let r = (view.scale * 0.12).clamp(1.0, 2.5);
    let cull = rect.expand(4.0);
    let mut left = limit;
    for blk in &d.blocks {
        let c = Color32::from_rgb(
            255 - blk.color[0] / 2,
            255 - blk.color[1] / 2,
            255 - blk.color[2] / 2,
        );
        for run in &blk.runs {
            for &p in run.pts.iter().take(left) {
                let s = view.to_screen(rect, p);
                if cull.contains(s) {
                    painter.circle_filled(s, r, c);
                }
            }
            left = left.saturating_sub(run.pts.len());
            if left == 0 {
                return;
            }
        }
    }
}

pub fn label(painter: &egui::Painter, at: Pos2, text: String) {
    let galley = painter.layout_no_wrap(text, egui::FontId::proportional(12.0), Color32::WHITE);
    let bg = Rect::from_min_size(at, galley.size() + Vec2::new(10.0, 6.0));
    painter.rect_filled(bg, 4.0, Color32::from_black_alpha(190));
    painter.galley(bg.min + Vec2::new(5.0, 3.0), galley, Color32::WHITE);
}

/// The start marker's green, the end marker's red.
fn marker_color(m: Marker, p: &crate::theme::Pal) -> Color32 {
    match m {
        Marker::Start => Color32::from_rgb(52, 199, 89),
        Marker::End => p.error,
    }
}

impl Studio {
    /// Where the selected object's markers are on screen.
    fn marker_positions(&self, rect: Rect) -> Vec<(Marker, Pos2)> {
        let Some(i) = self.sel_index() else {
            return Vec::new();
        };
        let s = &self.doc.shapes[i];
        [(Marker::Start, s.params.start), (Marker::End, s.params.end)]
            .into_iter()
            .filter_map(|(m, t)| {
                let p = zigzag::design::outline_at(&s.geometry, t?)?;
                Some((m, self.view.to_screen(rect, p)))
            })
            .collect()
    }

    /// The selected object's start and end markers: placed by a click after
    /// the Stitch panel's Start or End button, and dragged along the
    /// object's outline. True while the pointer is busy with one (the
    /// Select tool then leaves it alone).
    pub fn markers_canvas(
        &mut self,
        ctx: &egui::Context,
        resp: &egui::Response,
        rect: Rect,
    ) -> bool {
        let Some(i) = self.sel_index() else {
            self.view_tools.marker_pick = None;
            self.view_tools.marker_drag = None;
            return false;
        };
        let view = self.view;
        let at = |pos: Option<Pos2>, s: &zigzag::svg::Shape| {
            zigzag::design::outline_param(&s.geometry, view.to_design(rect, pos?))
        };
        if let Some(m) = self.view_tools.marker_pick {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.view_tools.marker_pick = None;
                self.status = tr("Cancelled.").into();
                return true;
            }
            self.want_cursor(crate::cursors::Glyph::Cross(None));
            if resp.clicked() || resp.drag_started_by(egui::PointerButton::Primary) {
                let pos = ctx
                    .input(|i| i.pointer.press_origin())
                    .or(resp.interact_pointer_pos());
                let t = at(pos, &self.doc.shapes[i]);
                let pr = &mut self.doc.shapes[i].params;
                match m {
                    Marker::Start => pr.start = t,
                    Marker::End => pr.end = t,
                }
                self.view_tools.marker_pick = None;
                self.status = match m {
                    Marker::Start => tr("Sewing starts there. Drag the marker to move it.").into(),
                    Marker::End => tr("Sewing ends there. Drag the marker to move it.").into(),
                };
            }
            return true;
        }
        if self.tool != Tool::Select {
            return false;
        }
        let positions = self.marker_positions(rect);
        let hit = |pos: Option<Pos2>| {
            let pos = pos?;
            positions
                .iter()
                .find(|(_, s)| s.distance(pos) <= 8.0)
                .map(|(m, _)| *m)
        };
        if resp.drag_started_by(egui::PointerButton::Primary)
            && let Some(m) = hit(ctx.input(|i| i.pointer.press_origin()))
        {
            self.view_tools.marker_drag = Some(m);
        }
        if let Some(m) = self.view_tools.marker_drag {
            if resp.dragged_by(egui::PointerButton::Primary) {
                let t = at(resp.interact_pointer_pos(), &self.doc.shapes[i]);
                let pr = &mut self.doc.shapes[i].params;
                match m {
                    Marker::Start => pr.start = t.or(pr.start),
                    Marker::End => pr.end = t.or(pr.end),
                }
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                ctx.request_repaint();
            }
            if resp.drag_stopped() {
                self.view_tools.marker_drag = None;
            }
            return true;
        }
        if hit(resp.hover_pos()).is_some() {
            ctx.set_cursor_icon(egui::CursorIcon::Grab);
            return true;
        }
        false
    }

    /// Draw the selected object's start and end markers (and, while one is
    /// being placed, where it would land).
    pub fn draw_markers(&self, painter: &egui::Painter, rect: Rect) {
        let p = crate::theme::pal(painter.ctx());
        let dot = |m: Marker, s: Pos2, ghost: bool| {
            let c = marker_color(m, &p);
            let c = if ghost { c.gamma_multiply(0.5) } else { c };
            painter.circle_filled(s, 5.5, Color32::WHITE);
            painter.circle_filled(s, 4.0, c);
            if m == Marker::End {
                // A square inside: "stop".
                painter.rect_filled(
                    Rect::from_center_size(s, Vec2::splat(3.0)),
                    0.0,
                    Color32::WHITE,
                );
            }
        };
        for (m, s) in self.marker_positions(rect) {
            dot(m, s, false);
        }
        if let Some(m) = self.view_tools.marker_pick
            && let Some(i) = self.sel_index()
            && let Some(pos) = painter.ctx().pointer_latest_pos()
            && rect.contains(pos)
        {
            let g = &self.doc.shapes[i].geometry;
            if let Some(t) = zigzag::design::outline_param(g, self.view.to_design(rect, pos))
                && let Some(q) = zigzag::design::outline_at(g, t)
            {
                dot(m, self.view.to_screen(rect, q), true);
            }
        }
    }
}

/// What a measurement reads: distance, angle (degrees, counter-clockwise
/// from the right, as on a protractor) and the horizontal and vertical
/// distances, all in the current unit.
pub fn measure_text(a: P, b: P) -> String {
    let d = b - a;
    let u = crate::units::current();
    let ang = (-d.y).atan2(d.x).to_degrees() + 0.0;
    // (D, W and H: distance, width and height, by their first letters.)
    tr!(
        "D  {distance}\nAngle  {angle}°\nW  {width}    H  {height}",
        distance = u.fmt(d.len()),
        angle = format!("{ang:.1}"),
        width = u.fmt(d.x.abs()),
        height = u.fmt(d.y.abs())
    )
}

impl Studio {
    /// The Measure tool (I), as VectorCraft's: drag between two points to
    /// read the distance, angle, width and height. The ends snap to points,
    /// edges and the hoop (smart guides), or to the grid when it's showing;
    /// Shift keeps the line to 45° steps. The reading stays until the next
    /// drag (Escape clears it); the document isn't changed.
    fn measure_canvas(
        &mut self,
        ui: &egui::Ui,
        resp: &egui::Response,
        painter: &egui::Painter,
        rect: Rect,
    ) {
        // Cyan, as VectorCraft's: apart from the fill angle's yellow arrow.
        let accent = Color32::from_rgb(40, 200, 255);
        self.want_cursor(crate::cursors::Glyph::Cross(Some(
            crate::icons::Icon::Measure,
        )));
        let dragging = resp.dragged_by(egui::PointerButton::Primary);
        self.snap_targets(None, dragging);
        let shift = ui.input(|i| i.modifiers.shift);
        if resp.drag_started_by(egui::PointerButton::Primary)
            && let Some(p) = ui.input(|i| i.pointer.press_origin())
        {
            let a = self.snap_point(self.view.to_design(rect, p), None, false, &[]);
            self.view_tools.measure = Some((a, a));
            self.view_tools.measuring = true;
        }
        if dragging
            && self.view_tools.measuring
            && let (Some(p), Some((a, _))) = (resp.interact_pointer_pos(), self.view_tools.measure)
        {
            let b = self.snap_point(self.view.to_design(rect, p), Some(a), shift, &[]);
            self.view_tools.measure = Some((a, b));
        } else if !dragging {
            self.view_tools.measuring = false;
            // Show where a measurement would start.
            if let Some(p) = resp.hover_pos() {
                self.snap_point(self.view.to_design(rect, p), None, false, &[]);
            }
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.view_tools.measure = None;
        }
        let Some((a, b)) = self.view_tools.measure else {
            return;
        };
        if (b - a).len() < 1e-9 {
            return;
        }
        let (sa, sb) = (self.view.to_screen(rect, a), self.view.to_screen(rect, b));
        let halo = Color32::from_black_alpha(90);
        painter.line_segment([sa, sb], Stroke::new(3.5, halo));
        painter.line_segment([sa, sb], Stroke::new(1.5, accent));
        for s in [sa, sb] {
            painter.circle_filled(s, 3.5, accent);
            painter.circle_stroke(s, 3.5, Stroke::new(1.0, halo));
        }
        // The reading beside the far end, kept on the canvas.
        let text = measure_text(a, b);
        let galley = painter.layout_no_wrap(text, egui::FontId::proportional(12.0), Color32::WHITE);
        let size = galley.size() + Vec2::new(12.0, 8.0);
        let mut at = sb + Vec2::new(12.0, 12.0);
        at.x = at.x.min(rect.right() - size.x - 4.0).max(rect.left() + 4.0);
        at.y = at.y.min(rect.bottom() - size.y - 4.0).max(rect.top() + 4.0);
        let bg = Rect::from_min_size(at, size);
        painter.rect_filled(bg, 5.0, Color32::from_black_alpha(200));
        painter.galley(bg.min + Vec2::new(6.0, 4.0), galley, Color32::WHITE);
    }

    /// Canvas input and drawing for the measure and pen tools.
    pub fn view_tools_canvas(
        &mut self,
        ui: &egui::Ui,
        resp: &egui::Response,
        painter: &egui::Painter,
        rect: Rect,
    ) {
        // Space and a drag pans the view, whatever the tool: the tools that
        // act on a press or a drag sit that out. (The Pen moves the point
        // it's placing by Space; the Curvature tool goes on showing its
        // path, and takes no presses.)
        let panning =
            !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_down(egui::Key::Space));
        if panning
            && matches!(
                self.tool,
                Tool::Brush
                    | Tool::Blob
                    | Tool::Knife
                    | Tool::Cut
                    | Tool::Wall
                    | Tool::ShapeBuilder
                    | Tool::Lasso
                    | Tool::Eyedropper
            )
        {
            self.view_tools.lasso.clear();
            self.view_tools.build.cancel();
            return;
        }
        // An empty canvas: a big "click to upload" in the middle.
        if self.doc.shapes.is_empty() && self.tool == Tool::Select && self.trace.is_none() {
            let c = rect.center();
            let p = crate::theme::pal(ui.ctx());
            let hot = resp.hovered();
            let card = Rect::from_center_size(c, Vec2::new(340.0, 120.0));
            painter.rect_stroke(card, 14.0, Stroke::new(if hot { 2.0 } else { 1.5 }, if hot { p.accent } else { p.separator }), egui::StrokeKind::Inside);
            painter.text(c - Vec2::new(0.0, 14.0), egui::Align2::CENTER_CENTER, tr("Click to upload"), egui::FontId::proportional(22.0), if hot { p.accent } else { p.text });
            painter.text(c + Vec2::new(0.0, 18.0), egui::Align2::CENTER_CENTER, tr("an image to trace, an SVG or a machine file — or drop it here"), egui::FontId::proportional(13.0), p.secondary);
            if hot {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                self.run_action(crate::commands::Action::Open);
                return;
            }
        }
        // Direct Selection: the Linked points switch, over the canvas.
        if self.tool == Tool::Direct {
            let mut on = self.view_tools.linked_points;
            egui::Area::new(ui.make_persistent_id("linked-points-bar"))
                .pivot(egui::Align2::CENTER_TOP)
                .fixed_pos(rect.center_top() + Vec2::new(0.0, crate::theme::space::M))
                .constrain_to(rect)
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.checkbox(&mut on, tr("Linked points"))
                            .on_hover_text(tr("Moving or deleting a point also moves or deletes the matching point of the shapes stacked with it"));
                    });
                });
            if on != self.view_tools.linked_points {
                self.view_tools.linked_points = on;
                self.prefs.linked_points = on;
                self.prefs.save();
            }
        }
        // A hole (an empty space inside a shape), pointed at with the arrow:
        // lit pale pink with its outline; a double-click fills it in as a
        // shape of its own.
        // (The double-click read from the pointer itself: the arrow's own
        // handling of the press — a box begun, a move begun — mustn't hide it.)
        let dbl = resp.hovered() && ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary));
        if self.tool == Tool::Select && (self.drag.is_none() || dbl) && !self.doc.shapes.is_empty() {
            if let Some(h) = resp.hover_pos().map(|s| self.view.to_design(rect, s)).or(self.view_tools.capture_hover) {
                let over_shape = crate::canvas::hit_test_where(&self.doc.shapes, h, 0.0, |i| !self.doc.shapes[i].params.hidden()).is_some();
                let hole = if over_shape {
                    None
                } else {
                    (0..self.doc.shapes.len()).rev().find_map(|i| {
                        let s = &self.doc.shapes[i];
                        if s.params.hidden() || !matches!(s.geometry, zigzag::svg::Geometry::Fill { .. }) {
                            return None;
                        }
                        let b = crate::app::shape_bounds(s);
                        if h.x < b.min.x || h.x > b.max.x || h.y < b.min.y || h.y > b.max.y {
                            return None;
                        }
                        self.doc.area_at(i, &[], h).map(|a| (i, a))
                    })
                };
                if let Some((i, area)) = hole {
                    crate::canvas::paint_solid(painter, rect, &self.view, &area, Color32::from_rgba_unmultiplied(255, 140, 190, 90));
                    for r in &area {
                        let pts: Vec<egui::Pos2> = r.iter().map(|&q| self.view.to_screen(rect, q)).collect();
                        if pts.len() >= 2 {
                            painter.add(egui::Shape::closed_line(pts, Stroke::new(2.0, Color32::from_rgb(236, 72, 153))));
                        }
                    }
                    if dbl || resp.double_clicked() {
                        // (A box or move the press began is let go of.)
                        self.marquee = None;
                        self.drag = None;
                        let mut made = None;
                        match self.structural(|d| {
                            made = Some(d.area_to_shape(i, &area, zigzag::params::Kind::Fill)?);
                            Ok(())
                        }) {
                            Ok(()) => {
                                if let Some(j) = made {
                                    self.select_index(Some(j));
                                }
                                self.status = tr("Hole filled: a shape of its own now. Pick its thread and stitch.").into();
                            }
                            Err(e) => self.status = format!("{e:#}"),
                        }
                    } else {
                        self.status = tr("A hole: double-click to fill it in as its own shape.").into();
                    }
                }
            }
        }
        // D: every section's start and end, in any tool (J draws its own).
        if self.tool != Tool::JoinPieces && self.tool != Tool::Walk {
            self.section_dots(ui, painter, rect);
        }
        match self.tool {
            Tool::Measure => self.measure_canvas(ui, resp, painter, rect),
            Tool::Eyedropper => self.eyedropper_canvas(ui, resp, painter, rect),
            Tool::Lasso => self.lasso_canvas(ui, resp, painter, rect),
            Tool::Curvature => self.curvature_canvas(ui, resp, painter, rect),
            Tool::Knife => self.knife_canvas(ui, resp, painter, rect),
            Tool::JoinPieces => self.join_pieces_canvas(ui, resp, painter, rect),
            Tool::Manual => self.manual_canvas(ui, resp, painter, rect),
            Tool::Rails | Tool::AngleLines | Tool::Split => self.rails_canvas(ui, resp, painter, rect),
            Tool::Cut | Tool::Wall => self.cut_wall_canvas(ui, resp, painter, rect),
            Tool::Walk => {
                self.walk_canvas(ui, resp, painter, rect);
                self.section_dots(ui, painter, rect);
            }
            Tool::Crossings => self.crossings_canvas(ui, painter, rect),
            Tool::PinkSelect => self.pink_select_canvas(ui, resp, painter, rect),
            Tool::NeedleFit => self.needle_fit_canvas(ui, resp, painter, rect),
            Tool::Blob => self.blob_canvas(ui, resp, painter, rect),
            Tool::ShapeBuilder => self.builder_canvas(ui, resp, painter, rect),
            Tool::Text => self.type_canvas(ui, resp, rect),
            Tool::Shape => self.shape_canvas(ui, resp, painter, rect),
            Tool::Rotate => self.draw_rotate(painter, rect, resp.interact_pointer_pos()),
            Tool::Brush => self.brush_canvas(ui, resp, painter, rect),
            Tool::Smooth | Tool::PathEraser | Tool::Join => {
                self.cleanup_canvas(ui, resp, painter, rect)
            }
            Tool::Pen => {
                self.pen_canvas(ui, resp, painter, rect);
                // Pen options float over the canvas, like a control bar.
                let mut mode = self.view_tools.pen_mode;
                egui::Area::new(ui.make_persistent_id("pen-options"))
                    .pivot(egui::Align2::CENTER_TOP)
                    .fixed_pos(rect.center_top() + Vec2::new(0.0, crate::theme::space::M))
                    .constrain_to(rect)
                    .show(ui.ctx(), |ui| {
                        ui.set_max_width(crate::theme::canvas_bar_width(rect));
                        egui::Frame::popup(ui.style())
                            .corner_radius(9)
                            .inner_margin(egui::Margin::same(crate::theme::space::XS as i8))
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = crate::theme::space::XS;
                                    for (m, icon, name) in [
                                        (
                                            PenMode::Shape,
                                            crate::icons::Icon::PenPath,
                                            tr("Shape or Line"),
                                        ),
                                        (
                                            PenMode::Manual,
                                            crate::icons::Icon::NeedlePoints,
                                            tr("Manual Stitches"),
                                        ),
                                    ] {
                                        if crate::theme::icon_button(
                                            ui,
                                            icon,
                                            name,
                                            mode == m,
                                            26.0,
                                        )
                                        .clicked()
                                        {
                                            mode = m;
                                        }
                                    }
                                });
                            });
                    });
                self.view_tools.pen_mode = mode;
            }
            _ => {}
        }
    }

    /// Reorder to sew each color in as few passes as layering allows.
    pub fn group_colors(&mut self) {
        let before = self.design.blocks.len();
        let order = zigzag::design::grouped_by_color(&self.doc.shapes);
        if order.iter().enumerate().any(|(k, &i)| k != i) {
            // An edit like any other: one undo step, and unsaved.
            let _ = self.structural(|d| {
                let shapes = std::mem::take(&mut d.shapes);
                let mut slots: Vec<Option<zigzag::svg::Shape>> =
                    shapes.into_iter().map(Some).collect();
                d.shapes = order
                    .iter()
                    .map(|&i| slots[i].take().expect("permutation"))
                    .collect();
                Ok(())
            });
        }
        self.replan();
        let after = self.design.blocks.len();
        self.status = if after < before {
            format!(
                "Color changes: {} → {}.",
                before.saturating_sub(1),
                after.saturating_sub(1)
            )
        } else {
            "Already in the fewest color changes the layering allows.".into()
        };
    }

    pub fn move_selected_to(&mut self, first: bool) {
        let mut idx = self.sel_indices();
        if idx.is_empty() {
            return;
        }
        idx.sort_unstable();
        let uids: Vec<usize> = idx.iter().map(|&i| self.doc.shapes[i].uid).collect();
        let _ = self.structural(|d| {
            let mut moving = Vec::new();
            for &i in idx.iter().rev() {
                moving.push(d.shapes.remove(i));
            }
            moving.reverse();
            if first {
                d.shapes.splice(0..0, moving);
            } else {
                d.shapes.extend(moving);
            }
            Ok(())
        });
        let new: Vec<usize> = uids
            .iter()
            .filter_map(|u| self.doc.shapes.iter().position(|s| s.uid == *u))
            .collect();
        self.set_selection(&new);
    }

    pub fn worksheet_html(&self) -> anyhow::Result<String> {
        let (hw, hh) = self.hoop_dims();
        let info = zigzag::formats::worksheet::WorksheetInfo {
            title: if self.doc.name.is_empty() {
                "Design".into()
            } else {
                self.doc.name.clone()
            },
            fabric: self.doc.settings.fabric().name.to_string(),
            hoop: Some((self.hoop_label(), hw, hh)),
            background: self.doc.settings.cloth,
            names: self.names.clone(),
            spm: SPM,
            chart: match self.view_tools.brand {
                crate::threads::Brand::Brother => zigzag::formats::worksheet::Chart::Brother,
                crate::threads::Brand::Janome => zigzag::formats::worksheet::Chart::Janome,
                crate::threads::Brand::Madeira => zigzag::formats::worksheet::Chart::Madeira,
            },
        };
        zigzag::formats::worksheet::html(&self.design, &info)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Key;
    use egui_kittest::Harness;
    use std::path::PathBuf;
    use zigzag::params::Kind;

    fn studio(file: Option<&str>) -> Harness<'static, Studio> {
        let path =
            file.map(|f| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/")).join(f));
        let mut h = Harness::builder()
            .with_size(Vec2::new(1400.0, 860.0))
            .build_ui_state(
                |ui, s: &mut Studio| s.frame(ui),
                Studio::with_file(path, None),
            );
        h.run_steps(4);
        h
    }

    fn click_at(h: &mut Harness<'_, Studio>, at: Pos2) {
        h.hover_at(at);
        h.run_steps(1);
        h.drag_at(at);
        h.run_steps(1);
        h.drop_at(at);
        h.run_steps(2);
    }

    fn drag(h: &mut Harness<'_, Studio>, from: Pos2, to: Pos2) {
        h.hover_at(from);
        h.run_steps(1);
        h.drag_at(from);
        h.run_steps(1);
        for k in 1..=4 {
            h.hover_at(from + (to - from) * (k as f32 / 4.0));
            h.run_steps(1);
        }
        h.drop_at(to);
        h.run_steps(2);
    }

    #[test]
    fn a_floating_agent_panel_steps_away_for_the_canvas_and_the_tools_if_asked() {
        use crate::dock::{PanelId, Place};
        let mut h = studio(Some("badge.svg"));
        let agent = PanelId::Agent;
        h.state_mut().dock.move_panel(agent, Place::Float, None);
        h.state_mut().dock.reveal(agent);
        h.run_steps(2);
        assert_eq!(h.state().dock.place_of(agent), Place::Float);
        // (Top right of the canvas: clear of the panel in the lower left.)
        let r = h.state().canvas_rect;
        let at = Pos2::new(r.right() - 60.0, r.top() + 60.0);

        // On as it comes; off, the panel stays.
        assert!(h.state().dock.agent_auto_hide);
        h.state_mut().dock.agent_auto_hide = false;
        click_at(&mut h, at);
        h.state_mut().set_tool(Tool::Pen);
        h.run_steps(2);
        assert!(h.state().dock.visible(agent));

        // On: a click on the canvas puts it away...
        h.state_mut().dock.agent_auto_hide = true;
        h.state_mut().set_tool(Tool::Select);
        h.state_mut().dock.reveal(agent);
        h.run_steps(2);
        click_at(&mut h, at);
        assert!(!h.state().dock.visible(agent));
        // ...and so does picking another tool, but not the one in hand.
        h.state_mut().dock.reveal(agent);
        h.run_steps(2);
        h.state_mut().set_tool(Tool::Select);
        assert!(h.state().dock.visible(agent));
        h.state_mut().set_tool(Tool::Hand);
        assert!(!h.state().dock.visible(agent));

        // Not while pinning notes for the agent: those clicks are for it.
        h.state_mut().set_tool(Tool::Select);
        h.state_mut().dock.reveal(agent);
        h.state_mut().review.annotating = true;
        h.run_steps(2);
        click_at(&mut h, at);
        assert!(h.state().dock.visible(agent));
    }

    #[test]
    fn measure_reads_distance_angle_and_size_in_the_unit() {
        let mut h = studio(None);
        h.state_mut().prefs.smart_guides = false;
        h.key_press(Key::I);
        h.run_steps(1);
        assert_eq!(h.state().tool, Tool::Measure);
        let c = h.state().canvas_rect.center();
        let s = h.state().view.scale; // points per mm
        drag(&mut h, c, c + Vec2::new(30.0 * s, -40.0 * s));
        let (a, b) = h.state().view_tools.measure.expect("measured");
        assert!(((b - a).len() - 500.0).abs() < 1.0, "{a:?} {b:?}");
        let text = measure_text(a, b);
        assert!(text.starts_with("D  50 mm"), "{text}");
        assert!(text.contains("Angle  53.1°"), "{text}");
        assert!(text.contains("W  30 mm    H  40 mm"), "{text}");
        // Shown in inches once they're chosen (and nothing in the document changed).
        h.state_mut()
            .run_action(crate::commands::Action::Units(crate::units::Unit::In));
        h.run_steps(1);
        assert!(measure_text(a, b).starts_with("D  1.969 in"));
        assert!(h.state().doc.shapes.is_empty());
        assert!(!h.state().modified);
        // It stays after the drag; Escape clears it.
        h.run_steps(2);
        assert!(h.state().view_tools.measure.is_some());
        h.key_press(Key::Escape);
        h.run_steps(1);
        assert!(h.state().view_tools.measure.is_none());
    }

    #[test]
    fn measure_snaps_to_the_grid_and_shift_keeps_it_level() {
        let mut h = studio(None);
        h.state_mut().prefs.smart_guides = false;
        h.state_mut().view_tools.grid = true;
        h.state_mut()
            .run_action(crate::commands::Action::Units(crate::units::Unit::In));
        h.state_mut().set_tool(Tool::Measure);
        h.run_steps(1);
        let c = h.state().canvas_rect.center();
        drag(&mut h, c + Vec2::new(3.0, 2.0), c + Vec2::new(97.0, 41.0));
        let (a, b) = h.state().view_tools.measure.unwrap();
        let step = grid_steps(&h.state().view).0;
        for v in [a.x, a.y, b.x, b.y] {
            let k = v / step;
            assert!((k - k.round()).abs() < 1e-6, "{v} on a {step} grid");
        }
        // Shift: level, however the pointer wanders.
        h.state_mut().view_tools.grid = false;
        h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
        drag(&mut h, c, c + Vec2::new(120.0, 9.0));
        h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
        let (a, b) = h.state().view_tools.measure.unwrap();
        assert!((a.y - b.y).abs() < 1e-6 && b.x > a.x, "{a:?} {b:?}");
    }

    #[test]
    fn grid_lines_fall_on_the_units_steps() {
        let view = crate::canvas::View {
            center: P::default(),
            scale: 8.0,
        };
        crate::units::set_current(crate::units::Unit::Mm);
        assert_eq!(grid_steps(&view), (10.0, 100.0)); // 1 mm, labels each cm
        crate::units::set_current(crate::units::Unit::In);
        let (minor, major) = grid_steps(&view);
        assert!((minor - 254.0 / 16.0).abs() < 1e-9 && (major - 127.0).abs() < 1e-9);
        crate::units::set_current(crate::units::Unit::Mm);
    }

    #[test]
    fn pen_tool_draws_a_filled_shape_and_a_line() {
        let mut h = studio(None);
        h.state_mut().tool = Tool::Pen;
        h.run_steps(1);
        let rect = h.state().canvas_rect;
        let c = rect.center();
        for p in [c, c + Vec2::new(80.0, 0.0), c + Vec2::new(40.0, 70.0), c] {
            h.hover_at(p);
            h.run_steps(1);
            h.drag_at(p);
            h.run_steps(1);
            h.drop_at(p);
            h.run_steps(2);
        }
        assert_eq!(
            h.state().doc.shapes.len(),
            1,
            "clicking the first point closes the shape"
        );
        assert_eq!(h.state().doc.shapes[0].params.kind, Some(Kind::Fill));
        assert!(h.state().design.stitch_count() > 50);

        for p in [c + Vec2::new(0.0, -100.0), c + Vec2::new(120.0, -100.0)] {
            h.hover_at(p);
            h.run_steps(1);
            h.drag_at(p);
            h.run_steps(1);
            h.drop_at(p);
            h.run_steps(2);
        }
        h.key_press(Key::Enter);
        h.run_steps(3);
        assert_eq!(h.state().doc.shapes.len(), 2);
        assert_eq!(h.state().doc.shapes[1].params.kind, Some(Kind::Run));
        assert_eq!(h.state().undo.len(), 2);
    }

    /// A studio window with `svg` in it, fitted to the canvas.
    fn studio_svg(svg: &str) -> Harness<'static, Studio> {
        let s = crate::pieces::tests::studio_with(svg);
        let mut h = Harness::builder()
            .with_size(Vec2::new(1400.0, 1000.0))
            // (Frames 1/60 s apart, so two quick clicks make a double-click.)
            .with_step_dt(1.0 / 60.0)
            .build_ui_state(|ui, s: &mut Studio| s.frame(ui), s);
        h.run_steps(2);
        h.state_mut().fit_view();
        h.run_steps(4);
        h
    }

    fn screen(h: &Harness<'_, Studio>, q: zigzag::geom::P) -> Pos2 {
        let st = h.state();
        st.view.to_screen(st.canvas_rect, q)
    }

    /// A square with a square hole in it (an "eye"), 40 mm, the hole 16 mm.
    const RING: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="face fill" fill="#123456" fill-rule="evenodd" d="M10 10 L50 10 L50 50 L10 50 Z M22 22 L38 22 L38 38 L22 38 Z"/>
    </svg>"##;

    #[test]
    fn hovering_a_hole_with_the_arrow_lights_it_and_a_double_click_fills_it() {
        let mut h = studio_svg(RING);
        h.state_mut().tool = Tool::Select;
        h.run_steps(1);
        let shapes = h.state().doc.shapes.len();
        // The hole's middle (design units: 0.1 mm, from the artwork's
        // own coordinates).
        let b = crate::app::shape_bounds(&h.state().doc.shapes[0]);
        let c = screen(&h, b.center());
        assert!(h.state().canvas_rect.contains(c));
        h.hover_at(c);
        h.run_steps(3);
        assert!(h.state().status.contains("A hole"), "pointing at it says so: {}", h.state().status);
        // Double-click (egui counts clicks by its clock: after a pause).
        h.run_steps(30);
        for _ in 0..2 {
            h.drag_at(c);
            h.run_steps(1);
            h.drop_at(c);
            h.run_steps(1);
        }
        h.run_steps(3);
        let st = h.state();
        assert_eq!(st.doc.shapes.len(), shapes + 1, "{} (drag {}, marquee {:?}, selected {:?})", st.status, st.drag.is_some(), st.marquee, st.sel_indices());
        let j = st.sel_index().expect("the new shape is selected");
        assert_eq!(st.doc.shapes[j].params.kind, Some(Kind::Fill));
        // It is the hole: 16 mm across.
        let nb = crate::app::shape_bounds(&st.doc.shapes[j]);
        assert!((nb.width() - 160.0).abs() < 5.0 && (nb.height() - 160.0).abs() < 5.0, "{nb:?}");
        assert!(st.design.per_shape[j] > 0 || st.planner.pending, "it sews");
    }

    #[test]
    fn n_clicked_inside_an_area_lights_it_pink_and_return_makes_it_satin() {
        let mut h = studio_svg(crate::pieces::tests::BAR);
        // Started from scratch (outline only), selected, N.
        h.state_mut()
            .structural(|d| {
                d.shapes[0].params.kind = Some(Kind::Skip);
                Ok(())
            })
            .unwrap();
        h.state_mut().select_index(Some(0));
        h.state_mut().tool = Tool::Rails;
        h.run_steps(3);
        let b = crate::app::shape_bounds(&h.state().doc.shapes[0]);
        let c = screen(&h, b.center());
        click_at(&mut h, c);
        assert!(h.state().view_tools.wand.is_some(), "the area is picked: {}", h.state().status);
        // Return: Satin, the default.
        h.key_press(Key::Enter);
        h.run_steps(4);
        let st = h.state();
        assert!(st.view_tools.wand.is_none(), "{}", st.status);
        let j = st.sel_index().expect("what it made is selected");
        assert_eq!(st.doc.shapes[j].params.kind, Some(Kind::Satin), "{}", st.status);
        assert_ne!(j, 0);

        // No stitch asked for on the canvas: the pop-up has no stitch buttons.
        let canvas = h.state().canvas_rect;
        {
            use egui_kittest::kittest::Queryable;
            assert!(
                h.query_all_by_label("Fill").all(|n| !canvas.contains(n.rect().center())),
                "no Fill button on the canvas"
            );
        }
    }

    #[test]
    fn command_y_switches_to_stitch_lines() {
        let mut h = studio(Some("badge.svg"));
        assert_eq!(
            h.state().view_tools.stitch_view,
            crate::canvas::StitchView::Thread
        );
        h.key_press_modifiers(egui::Modifiers::COMMAND, Key::Y);
        h.run_steps(2);
        assert_eq!(
            h.state().view_tools.stitch_view,
            crate::canvas::StitchView::Lines
        );
    }

    #[test]
    fn hand_tool_pans_without_selecting() {
        let mut h = studio(Some("badge.svg"));
        h.state_mut().tool = Tool::Hand;
        h.run_steps(1);
        let before = h.state().view.center;
        let c = h.state().canvas_rect.center();
        h.hover_at(c);
        h.run_steps(1);
        h.drag_at(c);
        h.run_steps(1);
        for k in 1..=3 {
            h.hover_at(c + Vec2::new(30.0 * k as f32, 0.0));
            h.run_steps(1);
        }
        h.drop_at(c + Vec2::new(90.0, 0.0));
        h.run_steps(2);
        assert!(h.state().view.center.x < before.x - 1.0, "view moved");
        assert!(h.state().undo.is_empty(), "nothing was edited");
    }

    #[test]
    fn start_and_end_markers_are_placed_and_dragged() {
        use egui_kittest::kittest::Queryable;
        // (Tall enough for every row of the Stitch panel.)
        let path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/badge.svg"));
        let mut h = Harness::builder()
            .with_size(Vec2::new(1400.0, 1200.0))
            .build_ui_state(|ui, s: &mut Studio| s.frame(ui), Studio::with_file(Some(path), None));
        h.run_steps(4);
        h.state_mut().prefs.advanced = true;
        let sun = h.state().names.iter().position(|n| n == "sun").unwrap();
        h.state_mut().set_selection(&[sun]);
        h.run_steps(2);
        // The Stitch panel's Start button, then a click on the sun's left edge.
        h.get_by_label("Start").click();
        h.run_steps(1);
        assert_eq!(h.state().view_tools.marker_pick, Some(Marker::Start));
        let rect = h.state().canvas_rect;
        let b = crate::app::shape_bounds(&h.state().doc.shapes[sun]);
        let left = h
            .state()
            .view
            .to_screen(rect, P::new(b.min.x, b.center().y));
        click_at(&mut h, left);
        h.run_steps(2);
        let t = h.state().doc.shapes[sun].params.start.expect("placed");
        let at = zigzag::design::outline_at(&h.state().doc.shapes[sun].geometry, t).unwrap();
        assert!(at.dist(P::new(b.min.x, b.center().y)) < 5.0, "{at:?}");
        assert_eq!(h.state().view_tools.marker_pick, None);
        // Drag the marker round to the right edge.
        let right = h
            .state()
            .view
            .to_screen(rect, P::new(b.max.x, b.center().y));
        drag(&mut h, left, right);
        let t2 = h.state().doc.shapes[sun].params.start.unwrap();
        let at2 = zigzag::design::outline_at(&h.state().doc.shapes[sun].geometry, t2).unwrap();
        assert!(at2.dist(P::new(b.max.x, b.center().y)) < 5.0, "{at2:?}");
        assert!(h.state().modified);
        // Clear takes both away; the token round-trips through the SVG.
        h.get_by_label("End").click();
        h.run_steps(1);
        click_at(&mut h, left);
        h.run_steps(2);
        assert!(h.state().doc.shapes[sun].params.end.is_some());
        let svg = h.state().doc.to_svg().unwrap();
        assert!(svg.contains("st=") && svg.contains("en="), "{svg}");
        h.get_by_label("Clear").click();
        h.run_steps(1);
        let p = &h.state().doc.shapes[sun].params;
        assert!(p.start.is_none() && p.end.is_none());
    }

    #[test]
    fn trim_stop_and_connect_are_in_the_panels() {
        use egui_kittest::kittest::Queryable;
        // (Tall enough for every row of the Stitch panel, the size line
        // and Force trim among them.)
        let path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/badge.svg"));
        let mut h = Harness::builder()
            .with_size(Vec2::new(1400.0, 1200.0))
            .build_ui_state(|ui, s: &mut Studio| s.frame(ui), Studio::with_file(Some(path), None));
        h.run_steps(4);
        h.state_mut().prefs.advanced = true;
        let sun = h.state().names.iter().position(|n| n == "sun").unwrap();
        h.state_mut().set_selection(&[sun]);
        h.run_steps(2);
        let undos = h.state().undo.len();
        h.get_by_label("Before").click();
        h.run_steps(2);
        assert_eq!(h.state().doc.shapes[sun].params.trim_before, Some(true));
        assert!(h.state().undo.len() > undos);
        h.get_by_label("Before").click();
        h.run_steps(2);
        assert_eq!(h.state().doc.shapes[sun].params.trim_before, None);
        h.get_by_label("Before").click();
        h.get_by_label("After").click();
        h.get_by_label("Stop").click();
        h.run_steps(2);
        let p = &h.state().doc.shapes[sun].params;
        assert_eq!(p.trim_before, Some(true));
        assert_eq!((p.trim, p.stop), (Some(true), Some(true)));
        let blocks = h.state().design.blocks.len();
        h.get_by_label("Stop").click();
        h.run_steps(2);
        assert_eq!(h.state().doc.shapes[sun].params.stop, None);
        assert!(h.state().design.blocks.len() <= blocks);
        // Connect gaps: kept in the document, and used by the plan.
        h.state_mut().doc.settings.connect_mm = 20.0;
        h.state_mut().replan();
        let svg = h.state().doc.to_svg().unwrap();
        assert!(svg.contains("connect=20"), "{svg}");
        assert_eq!(
            zigzag::document::Document::from_svg(&svg, "x", None)
                .unwrap()
                .settings
                .connect_mm,
            20.0
        );
    }

    #[test]
    fn the_hoop_menu_has_the_standard_hoops_and_custom_takes_any_size() {
        use egui_kittest::kittest::Queryable;
        let mut h = studio(None);
        // A 150 mm square: too big for the 4×4 hoop a new design starts in.
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="150mm" height="150mm" viewBox="0 0 150 150"><rect id="sq" width="150" height="150" fill="#203040"/></svg>"##;
        let mut doc = zigzag::document::Document::from_svg(svg, "sq", None).unwrap();
        doc.settings.hoop = (200.0, 200.0);
        h.state_mut().set_document(doc);
        h.run_steps(3);
        assert_eq!(h.state().hoop_label(), "8×8 in (200 × 200 mm)");
        assert!(!h.state().design_over_hoop());
        assert!(h.query_by_label("Hoop height").is_none(), "no size fields");
        // Choose the 4×4 from the menu: the design no longer fits.
        h.get_by_label("Hoop").click();
        h.run_steps(3);
        h.get_by_label("4×4 in (100 × 100 mm) · Skitch / PE")
            .click();
        h.run_steps(4);
        assert_eq!(h.state().hoop_dims(), (100.0, 100.0));
        assert!(h.state().design_over_hoop());
        // Custom shows the width and height; the size stays until typed.
        h.get_by_label("Hoop").click();
        h.run_steps(3);
        h.get_by_label("Custom").click();
        h.run_steps(3);
        assert!(h.state().hoop_custom);
        assert_eq!(h.state().hoop_dims(), (100.0, 100.0));
        assert!(h.query_by_label("Hoop height").is_some());
        // A frame no list has: named by its size, saved, and read back.
        h.state_mut().doc.settings.hoop = (160.0, 155.5);
        h.state_mut().replan();
        h.run_steps(3);
        assert_eq!(h.state().hoop_label(), "Custom · 160 × 155.5 mm");
        // Turn: portrait <-> landscape in one click, the hoop keeps its name.
        h.state_mut().hoop_custom = false;
        h.state_mut().doc.settings.hoop = (130.0, 180.0);
        h.state_mut().replan();
        h.run_steps(3);
        let before = h.state().hoop_label();
        h.get_by_label("Turn the hoop to landscape (wide)").click();
        h.run_steps(3);
        assert_eq!(h.state().hoop_dims(), (180.0, 130.0));
        assert_eq!(h.state().hoop_label(), format!("{before} · turned"));
        h.get_by_label("Turn the hoop to portrait (tall)").click();
        h.run_steps(3);
        assert_eq!(h.state().hoop_dims(), (130.0, 180.0));
        assert_eq!(h.state().hoop_label(), before);
        h.state_mut().doc.settings.hoop = (160.0, 155.5);
        h.state_mut().replan();
        h.run_steps(3);
        assert!(!h.state().design_over_hoop());
        let out = h.state().doc.to_svg().unwrap();
        assert!(out.contains("hoop=160x155.5"), "{out}");
        let back = zigzag::document::Document::from_svg(&out, "sq", None).unwrap();
        h.state_mut().set_document(back);
        h.run_steps(3);
        assert!(!h.state().hoop_custom);
        assert!(
            h.query_by_label("Hoop height").is_some(),
            "a hoop that isn't a standard one shows its size"
        );
    }

    #[test]
    fn density_map_and_sewing_order_toggle_from_the_view_menu() {
        let mut h = studio(Some("badge.svg"));
        assert!(!h.state().view_tools.density && !h.state().view_tools.order_labels);
        h.state_mut()
            .run_action(crate::commands::Action::ToggleDensity);
        h.state_mut()
            .run_action(crate::commands::Action::ToggleOrder);
        h.run_steps(2);
        assert!(h.state().view_tools.density && h.state().view_tools.order_labels);
        assert!(h.state().status.contains("per mm²"), "{}", h.state().status);
        // The map is worked out once per plan.
        let a = std::rc::Rc::as_ptr(&h.state().density_map());
        h.run_steps(2);
        assert_eq!(a, std::rc::Rc::as_ptr(&h.state().density_map()));
        h.state_mut().replan();
        assert_ne!(a, std::rc::Rc::as_ptr(&h.state().density_map()));
        assert_eq!(
            h.state()
                .action_checked(crate::commands::Action::ToggleDensity),
            Some(true)
        );
    }

    #[test]
    fn decorative_fills_and_satin_styles_from_the_panel() {
        use egui_kittest::kittest::Queryable;
        let mut h = studio(Some("badge.svg"));
        let disc = h.state().names.iter().position(|n| n == "disc").unwrap();
        let swoosh = h.state().names.iter().position(|n| n == "swoosh").unwrap();
        h.state_mut().set_selection(&[disc]);
        h.run_steps(2);
        h.state_mut().plan_now();
        let tatami = h.state().design.per_shape[disc];
        for (label, kind) in [
            ("Meander", Kind::Meander),
            ("Ripple", Kind::Ripple),
            ("Cross-stitch", Kind::Cross),
            ("Tartan", Kind::Tartan),
        ] {
            h.get_by_label(label).click();
            h.run_steps(3);
            // Slow plans may still be on the worker after these UI frames.
            h.state_mut().plan_now();
            assert_eq!(h.state().doc.shapes[disc].params.kind, Some(kind));
            let n = h.state().design.per_shape[disc];
            assert!(n > 0 && n != tatami, "{label}: {n}");
        }
        // Tartan: two threads from one object, shown in the Threads panel.
        let blocks = h.state().design.blocks.len();
        assert!(
            h.state()
                .design
                .block_shapes
                .iter()
                .filter(|b| b.contains(&disc))
                .count()
                >= 2,
            "{blocks}"
        );
        h.get_by_label("+ Stripe").click();
        h.run_steps(3);
        assert_eq!(
            h.state().doc.shapes[disc]
                .params
                .sett
                .as_ref()
                .map(|s| s.len()),
            Some(3)
        );
        // The satin's stitch styles and a second thread.
        h.state_mut().set_selection(&[swoosh]);
        h.run_steps(2);
        h.state_mut().replan();
        let plain = h.state().design.per_shape[swoosh];
        h.get_by_label("Zig-zag").click();
        h.run_steps(2);
        h.state_mut().replan();
        assert!(h.state().design.per_shape[swoosh] < plain);
        h.get_by_label("S-stitch").click();
        h.run_steps(2);
        h.state_mut().replan();
        assert!(h.state().design.per_shape[swoosh] > plain);
        let before = h.state().design.blocks.len();
        h.state_mut().doc.shapes[swoosh].params.colors = Some(vec![[200, 0, 0], [0, 0, 200]]);
        h.state_mut().replan();
        assert_eq!(h.state().design.blocks.len(), before + 1, "a second thread");
        // Everything round-trips through the SVG.
        let svg = h.state().doc.to_svg().unwrap();
        let back = zigzag::document::Document::from_svg(&svg, "x", None).unwrap();
        assert_eq!(back.shapes[disc].params.kind, Some(Kind::Tartan));
        assert_eq!(
            back.shapes[disc].params.sett.as_ref().map(|s| s.len()),
            Some(3)
        );
        assert_eq!(
            back.shapes[swoosh].params.colors.as_ref().map(|c| c.len()),
            Some(2)
        );
        assert_eq!(
            back.shapes[swoosh].params.style,
            Some(zigzag::stitch::satin::SatinStyle::SStitch)
        );
    }

    #[test]
    fn grouping_colors_and_worksheet() {
        let mut h = studio(Some("badge.svg"));
        h.state_mut().group_colors();
        h.run_steps(3);
        assert!(h.state().design.blocks.len() <= 4);
        let html = h.state().worksheet_html().unwrap();
        assert!(html.contains("<table>") && html.contains("disc"));
        h.state_mut().set_selection(&[0]);
        h.state_mut().move_selected_to(false);
        h.run_steps(3);
        assert_eq!(h.state().sel_index(), Some(h.state().doc.shapes.len() - 1));
    }
}
