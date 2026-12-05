//! The drawing tools (Pen, Curvature, the anchor point tools, Brush, Blob
//! Brush, Smooth, Path Eraser, Join, Shapes, Shape Builder, Rotate, Type,
//! Eyedropper, Measure), driven the way Jordi drives them: the tool picked
//! with its key, then real presses, moves and releases on the canvas at
//! screen positions, on her own kinds of shape (a fill, a satin, Don't
//! Stitch). What each one should do is its glossary entry's promise.

#![cfg(test)]

use crate::app::{Studio, Tool, shape_bounds};
use crate::shapes::ShapeKind;
use eframe::egui::{self, Key, Modifiers, Pos2, Vec2};
use egui_kittest::Harness;
use zigzag::geom::{Bounds, P};
use zigzag::params::Kind;

/// A bar 20 mm wide and 50 mm tall.
const BAR: &str = "M20 20 L40 20 L40 70 L20 70 Z";

/// The three kinds every tool must work on: a fill, a satin, Don't Stitch.
const KINDS: [&str; 3] = ["x_fill", "x_satin", "x_skip"];

const RED: [u8; 3] = [200, 0, 0];
const BLUE: [u8; 3] = [0, 0, 200];

fn shape_svg(id: &str, d: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="{id}" fill="#123456" fill-rule="evenodd" d="{d}"/>
    </svg>"##
    )
}

/// Two shapes: the first red, the second blue.
fn two_svg(a_id: &str, a_d: &str, b_id: &str, b_d: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="{a_id}" fill="#c80000" d="{a_d}"/>
      <path id="{b_id}" fill="#0000c8" d="{b_d}"/>
    </svg>"##
    )
}

/// The bar with a wobbly top edge (±0.2 mm every millimetre), for Smooth.
fn wobbly_bar() -> String {
    let mut d = String::from("M20 20");
    for k in 1..20 {
        let y = if k % 2 == 1 { 20.2 } else { 19.8 };
        d.push_str(&format!(" L{} {y}", 20 + k));
    }
    d.push_str(" L40 20 L40 70 L20 70 Z");
    d
}

fn harness(src: &str) -> Harness<'static, Studio> {
    let doc = zigzag::document::Document::from_svg(src, "t", None).unwrap();
    let mut h = Harness::builder()
        .with_size(Vec2::new(1200.0, 800.0))
        .build_ui_state(|ui, s: &mut Studio| s.frame(ui), Studio::with_file(None, None));
    h.state_mut().set_document(doc);
    h.run_steps(4);
    // Zoomed out a step (as she does), for room round the shape to draw in.
    h.state_mut().fit_pending = false;
    h.state_mut().view.scale *= 0.5;
    h.run_steps(2);
    h
}

fn screen(h: &Harness<'_, Studio>, q: P) -> Pos2 {
    h.state().view.to_screen(h.state().canvas_rect, q)
}

/// Design units for `px` screen points.
fn units(h: &Harness<'_, Studio>, px: f64) -> f64 {
    px * 10.0 / h.state().view.scale as f64
}

fn on_canvas(h: &Harness<'_, Studio>, at: Pos2) {
    let r = h.state().canvas_rect;
    assert!(r.shrink(4.0).contains(at), "test set-up: {at:?} is off the canvas {r:?}");
}

fn click_px(h: &mut Harness<'_, Studio>, at: Pos2) {
    on_canvas(h, at);
    h.hover_at(at);
    h.run_steps(1);
    h.drag_at(at);
    h.run_steps(1);
    h.drop_at(at);
    h.run_steps(2);
}

fn click(h: &mut Harness<'_, Studio>, q: P) {
    let at = screen(h, q);
    click_px(h, at);
}

/// Press at the first point, move through the rest (a few steps between
/// each), let go at the last.
fn drag_px(h: &mut Harness<'_, Studio>, pts: &[Pos2]) {
    for p in pts {
        on_canvas(h, *p);
    }
    h.hover_at(pts[0]);
    h.run_steps(1);
    h.drag_at(pts[0]);
    h.run_steps(1);
    for w in pts.windows(2) {
        for k in 1..=4 {
            h.hover_at(w[0] + (w[1] - w[0]) * (k as f32 / 4.0));
            h.run_steps(1);
        }
    }
    h.drop_at(pts[pts.len() - 1]);
    h.run_steps(3);
}

fn drag(h: &mut Harness<'_, Studio>, from: P, to: P) {
    let pts = [screen(h, from), screen(h, to)];
    drag_px(h, &pts);
}

/// A freehand stroke through every point, one frame each.
fn stroke(h: &mut Harness<'_, Studio>, pts: &[Pos2]) {
    for p in pts {
        on_canvas(h, *p);
    }
    h.hover_at(pts[0]);
    h.run_steps(1);
    h.drag_at(pts[0]);
    h.run_steps(1);
    for p in &pts[1..] {
        h.hover_at(*p);
        h.run_steps(1);
    }
    h.drop_at(pts[pts.len() - 1]);
    h.run_steps(3);
}

fn key(h: &mut Harness<'_, Studio>, k: Key) {
    h.key_press(k);
    h.run_steps(2);
}

fn shift_key(h: &mut Harness<'_, Studio>, k: Key) {
    h.key_press_modifiers(Modifiers::SHIFT, k);
    h.run_steps(2);
}

fn esc(h: &mut Harness<'_, Studio>) {
    key(h, Key::Escape);
}

fn undo(h: &mut Harness<'_, Studio>) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
}

fn bx(h: &Harness<'_, Studio>, i: usize) -> Bounds {
    shape_bounds(&h.state().doc.shapes[i])
}

/// A point in a box, as fractions of it.
fn at(b: &Bounds, fx: f64, fy: f64) -> P {
    P::new(b.min.x + b.width() * fx, b.min.y + b.height() * fy)
}

/// Object `i`'s points, all its subpaths'.
fn anchors(h: &Harness<'_, Studio>, i: usize) -> usize {
    h.state()
        .doc
        .edit_path(i)
        .map(|p| p.iter().map(|sp| sp.anchors.len()).sum::<usize>())
        .unwrap_or(0)
}

fn index_of(h: &Harness<'_, Studio>, uid: usize) -> usize {
    h.state()
        .doc
        .shapes
        .iter()
        .position(|s| s.uid == uid)
        .unwrap_or_else(|| panic!("object {uid} is gone: {}", h.state().status))
}

fn by_color(h: &Harness<'_, Studio>, c: [u8; 3]) -> usize {
    h.state()
        .doc
        .shapes
        .iter()
        .position(|s| s.color == c)
        .unwrap_or_else(|| panic!("no object in {c:?}"))
}

/// Select with the Selection tool (V) and a click, as she does.
fn select_by_click(h: &mut Harness<'_, Studio>, q: P) {
    key(h, Key::V);
    click(h, q);
}

// ---------------------------------------------------------------- Pen

/// P: clicks over her shape (not selected: the Pen draws, it doesn't edit
/// it) put points down; a click on the first closes them into a fill,
/// selected, one undo step, and lets go. The next click starts a new path,
/// not the old one carried on. Escape lets go of it; Escape again leaves.
/// Undo takes the drawn shape away.
#[test]
fn pen_closes_a_shape_then_a_new_click_starts_a_new_path_and_escape_lets_go_then_leaves() {
    for kind in KINDS {
        let mut h = harness(&shape_svg(kind, BAR));
        key(&mut h, Key::P);
        assert_eq!(h.state().tool, Tool::Pen, "{kind}");
        let b = bx(&h, 0);
        let (n0, undo0) = (h.state().doc.shapes.len(), h.state().undo.len());
        let tri = [at(&b, 0.2, 0.2), at(&b, 0.8, 0.3), at(&b, 0.4, 0.6)];
        for q in tri {
            click(&mut h, q);
        }
        assert_eq!(
            h.state().view_tools.pen.len(),
            3,
            "{kind}: three points down over the shape: {}",
            h.state().status
        );
        assert_eq!(h.state().doc.shapes.len(), n0, "{kind}: nothing made yet");
        let first = h.state().view_tools.pen[0].p;
        click(&mut h, first);
        let s = h.state();
        assert!(s.view_tools.pen.is_empty(), "{kind}: closed, and let go: {}", s.status);
        assert_eq!(s.doc.shapes.len(), n0 + 1, "{kind}: a new shape: {}", s.status);
        assert_eq!(s.undo.len(), undo0 + 1, "{kind}: one undo step");
        let i = s.sel_index().expect("the drawn shape is selected");
        assert_eq!(s.doc.shapes[i].params.kind, Some(Kind::Fill), "{kind}: a closed shape is a fill");
        let path = s.doc.edit_path(i).unwrap();
        assert_eq!(path.len(), 1, "{kind}: {path:?}");
        assert!(path[0].closed, "{kind}: closed");
        assert_eq!(path[0].anchors.len(), 3, "{kind}: the three points: {path:?}");
        let tol = units(&h, 8.0);
        for q in tri {
            assert!(
                path[0].anchors.iter().any(|a| a.p.dist(q) < tol),
                "{kind}: a point where clicked, {q:?}: {path:?}"
            );
        }
        // A click away from it: a new path's first point.
        click(&mut h, at(&b, 0.5, 0.85));
        assert_eq!(
            h.state().view_tools.pen.len(),
            1,
            "{kind}: a new path begun, not the last carried on: {}",
            h.state().status
        );
        assert!(h.state().view_tools.pen_continue.is_none(), "{kind}: not continuing anything");
        assert_eq!(h.state().doc.shapes.len(), n0 + 1, "{kind}");
        esc(&mut h);
        assert!(h.state().view_tools.pen.is_empty(), "{kind}: Escape lets go");
        assert_eq!(h.state().tool, Tool::Pen, "{kind}: still the Pen after one Escape");
        assert_eq!(h.state().doc.shapes.len(), n0 + 1, "{kind}: a lone point is no shape");
        esc(&mut h);
        assert_ne!(h.state().tool, Tool::Pen, "{kind}: Escape twice leaves the Pen");
        undo(&mut h);
        assert_eq!(h.state().doc.shapes.len(), n0, "{kind}: undo takes the drawn shape away");
    }
}

/// P: an open line ends with Return, and with Escape (Illustrator's way:
/// kept, not thrown away); each is a run of the points clicked, and the
/// Pen stays in hand.
#[test]
fn pen_open_lines_end_with_return_or_escape_and_are_kept() {
    let mut h = harness(&shape_svg("x_fill", BAR));
    key(&mut h, Key::P);
    let b = bx(&h, 0);
    let n0 = h.state().doc.shapes.len();
    for q in [at(&b, 0.1, 0.1), at(&b, 0.9, 0.15), at(&b, 0.9, 0.35)] {
        click(&mut h, q);
    }
    key(&mut h, Key::Enter);
    let s = h.state();
    assert!(s.view_tools.pen.is_empty(), "Return lets go");
    assert_eq!(s.doc.shapes.len(), n0 + 1, "a line: {}", s.status);
    let first = s.sel_index().expect("the line is selected");
    assert_eq!(s.doc.shapes[first].params.kind, Some(Kind::Run), "an open line is a run");
    let path = s.doc.edit_path(first).unwrap();
    assert!(!path[0].closed, "open");
    assert_eq!(path[0].anchors.len(), 3, "{path:?}");
    let first_uid = s.doc.shapes[first].uid;
    // A second line: new, ended with Escape.
    for q in [at(&b, 0.1, 0.6), at(&b, 0.9, 0.8)] {
        click(&mut h, q);
    }
    assert_eq!(h.state().view_tools.pen.len(), 2, "a new line, not the first carried on: {}", h.state().status);
    esc(&mut h);
    let s = h.state();
    assert_eq!(s.doc.shapes.len(), n0 + 2, "Escape keeps the line: {}", s.status);
    assert_eq!(s.tool, Tool::Pen, "the Pen stays");
    let second = s.sel_index().expect("the second line is selected");
    assert_eq!(anchors(&h, second), 2);
    assert_eq!(anchors(&h, index_of(&h, first_uid)), 3, "the first line as it was");
}

// ---------------------------------------------------------------- Curvature

/// Shift+`: clicks put smooth points down; a click on the first closes a
/// fill and lets go; the next click starts anew; Escape lets go, twice
/// leaves. An open line ends with Return, a run; undo takes it back.
#[test]
fn curvature_closes_a_shape_a_new_click_starts_anew_and_return_ends_a_line() {
    for kind in KINDS {
        let mut h = harness(&shape_svg(kind, BAR));
        shift_key(&mut h, Key::Backtick);
        assert_eq!(h.state().tool, Tool::Curvature, "{kind}");
        let b = bx(&h, 0);
        let (n0, undo0) = (h.state().doc.shapes.len(), h.state().undo.len());
        for q in [at(&b, 0.2, 0.2), at(&b, 0.8, 0.25), at(&b, 0.7, 0.6), at(&b, 0.25, 0.55)] {
            click(&mut h, q);
        }
        assert_eq!(h.state().view_tools.curve.pts.len(), 4, "{kind}: four points: {}", h.state().status);
        let first = h.state().view_tools.curve.pts[0].0;
        click(&mut h, first);
        let s = h.state();
        assert!(s.view_tools.curve.pts.is_empty(), "{kind}: closed and let go");
        assert_eq!(s.doc.shapes.len(), n0 + 1, "{kind}: a shape: {}", s.status);
        assert_eq!(s.undo.len(), undo0 + 1, "{kind}: one undo step");
        let i = s.sel_index().expect("the drawn shape is selected");
        assert_eq!(s.doc.shapes[i].params.kind, Some(Kind::Fill), "{kind}");
        assert!(s.doc.edit_path(i).unwrap()[0].closed, "{kind}: closed");
        click(&mut h, at(&b, 0.5, 0.85));
        assert_eq!(h.state().view_tools.curve.pts.len(), 1, "{kind}: a new curve begun");
        assert_eq!(h.state().doc.shapes.len(), n0 + 1, "{kind}");
        esc(&mut h);
        assert!(h.state().view_tools.curve.pts.is_empty(), "{kind}: Escape lets go");
        assert_eq!(h.state().tool, Tool::Curvature, "{kind}: still Curvature after one Escape");
        assert_eq!(h.state().doc.shapes.len(), n0 + 1, "{kind}: a lone point is no shape");
        esc(&mut h);
        assert_ne!(h.state().tool, Tool::Curvature, "{kind}: Escape twice leaves");
        // An open line, ended with Return.
        shift_key(&mut h, Key::Backtick);
        for q in [at(&b, 0.1, 0.7), at(&b, 0.5, 0.8), at(&b, 0.9, 0.7)] {
            click(&mut h, q);
        }
        key(&mut h, Key::Enter);
        let s = h.state();
        assert_eq!(s.doc.shapes.len(), n0 + 2, "{kind}: a line: {}", s.status);
        let i = s.sel_index().expect("the line is selected");
        assert_eq!(s.doc.shapes[i].params.kind, Some(Kind::Run), "{kind}");
        assert!(!s.doc.edit_path(i).unwrap()[0].closed, "{kind}: open");
        undo(&mut h);
        assert_eq!(h.state().doc.shapes.len(), n0 + 1, "{kind}: undo takes the line back");
    }
}

// ---------------------------------------------------------------- Anchor point tools

/// Shift+C: a click on a shape picks it up; a drag on a straight side bends
/// it out under the pointer (one undo step, which straightens it again).
#[test]
fn anchor_point_click_picks_the_shape_up_and_a_drag_on_a_side_bends_it() {
    for kind in KINDS {
        let mut h = harness(&shape_svg(kind, BAR));
        shift_key(&mut h, Key::C);
        assert_eq!(h.state().tool, Tool::Anchor, "{kind}");
        let b = bx(&h, 0);
        click(&mut h, b.center());
        assert_eq!(h.state().sel_indices(), vec![0], "{kind}: the click picks the shape up: {}", h.state().status);
        let undo0 = h.state().undo.len();
        let from = screen(&h, P::new(b.max.x, b.center().y));
        let pull = 40.0f32;
        drag_px(&mut h, &[from, from + Vec2::new(pull, 0.0)]);
        let after = bx(&h, 0);
        let d = units(&h, pull as f64);
        assert!(
            after.max.x > b.max.x + 0.5 * d,
            "{kind}: the side bent out: right edge {} → {} (pulled {d}): {}",
            b.max.x,
            after.max.x,
            h.state().status
        );
        assert_eq!(h.state().undo.len(), undo0 + 1, "{kind}: one undo step");
        undo(&mut h);
        assert!((bx(&h, 0).max.x - b.max.x).abs() < 1.0, "{kind}: undo straightens it");
    }
}

/// + adds a point where its outline is clicked (picking the shape up);
/// - takes out the point clicked. Each one undo step.
#[test]
fn add_and_delete_anchor_point_with_clicks() {
    for kind in KINDS {
        let mut h = harness(&shape_svg(kind, BAR));
        key(&mut h, Key::Equals);
        assert_eq!(h.state().tool, Tool::AddAnchor, "{kind}");
        let b = bx(&h, 0);
        let n = anchors(&h, 0);
        let undo0 = h.state().undo.len();
        click(&mut h, P::new(b.max.x, b.center().y));
        assert_eq!(h.state().sel_indices(), vec![0], "{kind}: picked up: {}", h.state().status);
        assert_eq!(anchors(&h, 0), n + 1, "{kind}: a point added: {}", h.state().status);
        assert_eq!(h.state().undo.len(), undo0 + 1, "{kind}");
        key(&mut h, Key::Minus);
        assert_eq!(h.state().tool, Tool::DeleteAnchor, "{kind}");
        click(&mut h, b.min);
        assert_eq!(anchors(&h, 0), n, "{kind}: the corner taken out: {}", h.state().status);
        assert_eq!(h.state().undo.len(), undo0 + 2, "{kind}");
        undo(&mut h);
        assert_eq!(anchors(&h, 0), n + 1, "{kind}: undo puts the corner back");
    }
}

// ---------------------------------------------------------------- Brush group

/// B: a loop painted round her shape, ending where it began, is a closed
/// satin line, selected. A second stroke across the first (selected)
/// paints a new line; it doesn't move or change the first.
#[test]
fn brush_ending_where_it_began_closes_and_a_stroke_over_a_line_paints_another() {
    let mut h = harness(&shape_svg("x_fill", BAR));
    key(&mut h, Key::B);
    assert_eq!(h.state().tool, Tool::Brush);
    let n0 = h.state().doc.shapes.len();
    let c = screen(&h, bx(&h, 0).center());
    let ring: Vec<Pos2> = (0..=40)
        .map(|k| {
            let t = k as f32 / 40.0 * std::f32::consts::TAU;
            c + Vec2::new(70.0 * t.cos(), 70.0 * t.sin())
        })
        .collect();
    stroke(&mut h, &ring);
    let s = h.state();
    assert_eq!(s.doc.shapes.len(), n0 + 1, "painted: {}", s.status);
    let i = s.sel_index().expect("the painted line is selected");
    assert_eq!(s.doc.shapes[i].params.kind, Some(Kind::Satin));
    assert!(s.doc.edit_path(i).unwrap()[0].closed, "ended where it began: closed: {}", s.status);
    let uid = s.doc.shapes[i].uid;
    let before = bx(&h, i);
    let across: Vec<Pos2> = (0..=12).map(|k| c + Vec2::new(-110.0 + k as f32 * 220.0 / 12.0, 20.0)).collect();
    stroke(&mut h, &across);
    assert_eq!(h.state().doc.shapes.len(), n0 + 2, "a second line: {}", h.state().status);
    let after = bx(&h, index_of(&h, uid));
    assert!(before.min.dist(after.min) < 0.5 && before.max.dist(after.max) < 0.5, "the first line stays put");
}

/// Shift+B: with her fill selected, paint from inside it out: the fill
/// grows (nothing new). With nothing selected, paint clear of it: a new
/// fill.
#[test]
fn blob_brush_grows_the_selected_fill_and_paints_a_new_one_clear_of_it() {
    let mut h = harness(&shape_svg("x_fill", BAR));
    let b = bx(&h, 0);
    let uid = h.state().doc.shapes[0].uid;
    select_by_click(&mut h, b.center());
    assert_eq!(h.state().sel_indices(), vec![0], "{}", h.state().status);
    shift_key(&mut h, Key::B);
    assert_eq!(h.state().tool, Tool::Blob);
    let undo0 = h.state().undo.len();
    let w = b.width();
    drag(&mut h, at(&b, 0.5, 0.5), P::new(b.max.x + 0.6 * w, b.center().y));
    let s = h.state();
    assert_eq!(s.doc.shapes.len(), 1, "joined, nothing new: {}", s.status);
    assert_eq!(s.doc.shapes[0].uid, uid);
    assert!(bx(&h, 0).max.x > b.max.x + 0.4 * w, "the fill grew: {:?} → {:?}", b, bx(&h, 0));
    assert_eq!(s.undo.len(), undo0 + 1, "one undo step");
    h.state_mut().set_selection(&[]);
    h.run_steps(1);
    let b2 = bx(&h, 0);
    drag(&mut h, P::new(b2.max.x + w, b.center().y), P::new(b2.max.x + 1.5 * w, b.center().y));
    let s = h.state();
    assert_eq!(s.doc.shapes.len(), 2, "a fill of its own: {}", s.status);
    let i = s.sel_index().expect("the new fill is selected");
    assert_eq!(s.doc.shapes[i].params.kind, Some(Kind::Fill));
}

/// Smooth: her shape selected, a drag along its wobbly side takes points
/// out (one undo step, which puts them back).
#[test]
fn smooth_a_drag_along_a_wobbly_side_takes_points_out() {
    for kind in KINDS {
        let mut h = harness(&shape_svg(kind, &wobbly_bar()));
        let uid = h.state().doc.shapes[0].uid;
        let n = anchors(&h, 0);
        assert!(n >= 20, "{kind}: test set-up: {n} points");
        let b = bx(&h, 0);
        select_by_click(&mut h, b.center());
        assert_eq!(h.state().sel_indices(), vec![0], "{kind}: {}", h.state().status);
        h.state_mut().set_tool(Tool::Smooth);
        h.run_steps(1);
        let undo0 = h.state().undo.len();
        let pts: Vec<Pos2> = [0.05, 0.3, 0.55, 0.8, 0.95]
            .iter()
            .map(|&f| screen(&h, P::new(b.min.x + b.width() * f, b.min.y + 2.0)))
            .collect();
        drag_px(&mut h, &pts);
        let i = index_of(&h, uid);
        assert!(anchors(&h, i) < n, "{kind}: fewer points: {n} → {}: {}", anchors(&h, i), h.state().status);
        assert!(h.state().status.starts_with("Smoothed"), "{kind}: {}", h.state().status);
        assert_eq!(h.state().undo.len(), undo0 + 1, "{kind}: one undo step");
        undo(&mut h);
        assert_eq!(anchors(&h, index_of(&h, uid)), n, "{kind}: undo puts the points back");
    }
}

/// Path Eraser: her shape selected, a drag across one side rubs that bit
/// of the outline out (it's open there now); undo puts it back.
#[test]
fn path_eraser_a_drag_across_a_side_rubs_it_out() {
    for kind in KINDS {
        let mut h = harness(&shape_svg(kind, BAR));
        let uid = h.state().doc.shapes[0].uid;
        let b = bx(&h, 0);
        select_by_click(&mut h, b.center());
        assert_eq!(h.state().sel_indices(), vec![0], "{kind}: {}", h.state().status);
        h.state_mut().set_tool(Tool::PathEraser);
        h.run_steps(1);
        let undo0 = h.state().undo.len();
        let (y, w) = (b.center().y, b.width());
        drag(&mut h, P::new(b.max.x - 0.3 * w, y), P::new(b.max.x + 0.3 * w, y));
        assert!(h.state().status.starts_with("Erased part"), "{kind}: {}", h.state().status);
        let i = index_of(&h, uid);
        let path = h.state().doc.edit_path(i).unwrap();
        assert!(path.iter().any(|sp| !sp.closed), "{kind}: open where it was rubbed out: {path:?}");
        assert_eq!(h.state().undo.len(), undo0 + 1, "{kind}: one undo step");
        undo(&mut h);
        let path = h.state().doc.edit_path(index_of(&h, uid)).unwrap();
        assert!(path.iter().all(|sp| sp.closed), "{kind}: undo closes it again");
    }
}

/// Join: two lines drawn with the Pen, then a scrub from the end of one to
/// the start of the other: one line through both.
#[test]
fn join_scrubs_two_pen_lines_into_one() {
    let mut h = harness(&shape_svg("x_fill", BAR));
    key(&mut h, Key::P);
    let c = h.state().canvas_rect.center();
    let l1 = [c + Vec2::new(-160.0, 180.0), c + Vec2::new(-40.0, 180.0)];
    let l2 = [c + Vec2::new(0.0, 180.0), c + Vec2::new(120.0, 180.0)];
    for p in l1 {
        click_px(&mut h, p);
    }
    key(&mut h, Key::Enter);
    for p in l2 {
        click_px(&mut h, p);
    }
    key(&mut h, Key::Enter);
    let n = h.state().doc.shapes.len();
    assert_eq!(n, 3, "the shape and two lines: {}", h.state().status);
    // (Nothing selected: Join takes any open ends.)
    h.state_mut().set_selection(&[]);
    h.state_mut().set_tool(Tool::Join);
    h.run_steps(1);
    drag_px(&mut h, &[l1[1], l2[0], l1[1], l2[0]]);
    let s = h.state();
    assert_eq!(s.doc.shapes.len(), n - 1, "joined into one: {}", s.status);
    assert_eq!(s.status, "Joined.");
    let i = s.sel_index().expect("the joined line is selected");
    let path = s.doc.edit_path(i).unwrap();
    assert_eq!(path.len(), 1, "{path:?}");
    assert_eq!(path[0].anchors.len(), 4, "{path:?}");
}

// ---------------------------------------------------------------- Shapes

/// M, L, \ (and Polygon, Star from the tool's menu): a drag that starts
/// over her shape draws the shape, selected (closed ones fills, the line a
/// run). A drag that starts on the shape just drawn, selected, draws
/// another; it doesn't move the first.
#[test]
fn shapes_each_kind_drags_out_a_shape_even_starting_on_another() {
    let mut h = harness(&shape_svg("x_fill", BAR));
    let b = bx(&h, 0);
    let cases = [
        (ShapeKind::Rect, Some(Key::M), Kind::Fill),
        (ShapeKind::Ellipse, Some(Key::L), Kind::Fill),
        (ShapeKind::Polygon, None, Kind::Fill),
        (ShapeKind::Star, None, Kind::Fill),
        (ShapeKind::Line, Some(Key::Backslash), Kind::Run),
    ];
    for (sk, k, kind) in cases {
        match k {
            Some(k) => key(&mut h, k),
            None => {
                h.state_mut().set_tool(Tool::Shape);
                h.state_mut().shapes.kind = sk;
                h.run_steps(1);
            }
        }
        assert_eq!(h.state().tool, Tool::Shape, "{sk:?}");
        assert_eq!(h.state().shapes.kind, sk, "{sk:?}");
        let n = h.state().doc.shapes.len();
        let from = screen(&h, at(&b, 0.3, 0.3));
        drag_px(&mut h, &[from, from + Vec2::new(60.0, 45.0)]);
        let s = h.state();
        assert_eq!(s.doc.shapes.len(), n + 1, "{sk:?}: drawn, starting over her shape: {}", s.status);
        let i = s.sel_index().expect("the drawn shape is selected");
        assert_eq!(s.doc.shapes[i].params.kind, Some(kind), "{sk:?}");
    }
    key(&mut h, Key::M);
    let from = screen(&h, at(&b, 0.2, 0.7));
    drag_px(&mut h, &[from, from + Vec2::new(80.0, 60.0)]);
    let first = h.state().sel_index().expect("the rectangle is selected");
    let uid = h.state().doc.shapes[first].uid;
    let fb = bx(&h, first);
    let n = h.state().doc.shapes.len();
    let inside = from + Vec2::new(40.0, 30.0);
    drag_px(&mut h, &[inside, inside + Vec2::new(50.0, 40.0)]);
    assert_eq!(h.state().doc.shapes.len(), n + 1, "a drag on the selected rectangle draws another: {}", h.state().status);
    let fb2 = bx(&h, index_of(&h, uid));
    assert!(fb.min.dist(fb2.min) < 0.5 && fb.max.dist(fb2.max) < 0.5, "the first rectangle stays put");
}

/// Shift+M: both of her shapes selected, a drag from the first's own part
/// into the overlap makes one shape of them: the first keeps its square,
/// the second loses the overlap. One undo step.
#[test]
fn shape_builder_a_drag_across_joins_the_parts() {
    for kind in KINDS {
        let suffix = &kind[2..];
        let a_id = format!("a_{suffix}");
        let b_id = format!("b_{suffix}");
        let src = two_svg(
            &a_id,
            "M10 30 L50 30 L50 70 L10 70 Z",
            &b_id,
            "M30 30 L70 30 L70 70 L30 70 Z",
        );
        let mut h = harness(&src);
        let (a, bl) = (by_color(&h, RED), by_color(&h, BLUE));
        let (ba, bb) = (bx(&h, a), bx(&h, bl));
        h.state_mut().set_selection(&[0, 1]);
        h.run_steps(1);
        shift_key(&mut h, Key::M);
        assert_eq!(h.state().tool, Tool::ShapeBuilder, "{kind}");
        let undo0 = h.state().undo.len();
        drag(&mut h, at(&ba, 0.25, 0.5), at(&ba, 0.75, 0.5));
        let s = h.state();
        assert_eq!(s.status, "Made one shape of those parts.", "{kind}");
        assert_eq!(s.doc.shapes.len(), 2, "{kind}");
        assert_eq!(s.undo.len(), undo0 + 1, "{kind}: one undo step");
        let blue = bx(&h, by_color(&h, BLUE));
        assert!(blue.width() < bb.width() * 0.6, "{kind}: the second lost the overlap: {bb:?} → {blue:?}");
        let red = bx(&h, by_color(&h, RED));
        assert!((red.width() - ba.width()).abs() < 2.0, "{kind}: the first keeps its square: {ba:?} → {red:?}");
    }
}

// ---------------------------------------------------------------- Rotate

/// Shift+R: her shape selected, a drag a quarter of the way round its
/// centre turns it a quarter turn. One undo step, which turns it back.
#[test]
fn rotate_a_drag_turns_the_selection() {
    for kind in KINDS {
        let mut h = harness(&shape_svg(kind, BAR));
        let b = bx(&h, 0);
        select_by_click(&mut h, b.center());
        assert_eq!(h.state().sel_indices(), vec![0], "{kind}: {}", h.state().status);
        shift_key(&mut h, Key::R);
        assert_eq!(h.state().tool, Tool::Rotate, "{kind}");
        let undo0 = h.state().undo.len();
        let c = b.center();
        let r = 0.3 * b.width();
        drag(&mut h, c + P::new(r, 0.0), c + P::new(0.0, r));
        let a = bx(&h, 0);
        assert!(
            (a.width() - b.height()).abs() < 3.0 && (a.height() - b.width()).abs() < 3.0,
            "{kind}: a quarter turn: {b:?} → {a:?}: {}",
            h.state().status
        );
        assert_eq!(h.state().undo.len(), undo0 + 1, "{kind}: one undo step");
        undo(&mut h);
        assert!((bx(&h, 0).width() - b.width()).abs() < 1.0, "{kind}: undo turns it back");
    }
}

// ---------------------------------------------------------------- Type

/// T: a click on her shape (not selected) puts text there to type into;
/// Escape ends it, kept, one undo step, the tool still in hand. A click
/// clear of it starts new text (not the old edited); Escape with nothing
/// typed takes that away. Undo takes the text away.
#[test]
fn type_a_click_places_text_escape_keeps_it_and_another_click_starts_new_text() {
    let mut h = harness(&shape_svg("x_fill", BAR));
    key(&mut h, Key::T);
    assert_eq!(h.state().tool, Tool::Text);
    let b = bx(&h, 0);
    let (n0, undo0) = (h.state().doc.shapes.len(), h.state().undo.len());
    click(&mut h, b.center());
    let uid = h.state().lettering.typing.as_ref().map(|t| t.uid).expect("typing");
    assert_eq!(h.state().doc.shapes.len(), n0 + 1, "{}", h.state().status);
    for ch in ["A", "B"] {
        h.event(egui::Event::Text(ch.into()));
        h.run_steps(1);
    }
    h.run_steps(2);
    let i = index_of(&h, uid);
    assert_eq!(h.state().doc.lettering(i).expect("lettering").text, "AB");
    esc(&mut h);
    assert!(h.state().lettering.typing.is_none(), "Escape ends it");
    assert_eq!(h.state().tool, Tool::Text, "the tool stays");
    assert_eq!(h.state().undo.len(), undo0 + 1, "one undo step");
    assert_eq!(h.state().doc.shapes.len(), n0 + 1);
    click(&mut h, P::new(b.max.x + b.width(), b.center().y));
    let uid2 = h.state().lettering.typing.as_ref().map(|t| t.uid).expect("typing again");
    assert_ne!(uid2, uid, "new text, not the old edited");
    assert_eq!(h.state().doc.shapes.len(), n0 + 2);
    esc(&mut h);
    assert_eq!(h.state().doc.shapes.len(), n0 + 1, "nothing typed: taken away");
    undo(&mut h);
    assert_eq!(h.state().doc.shapes.len(), n0, "undo takes the text away");
}

// ---------------------------------------------------------------- Eyedropper, Measure

/// E: her shape selected, a click on another gives it that one's thread
/// (and settings). One undo step, which gives the old thread back.
#[test]
fn eyedropper_a_click_gives_the_selection_the_clicked_objects_thread() {
    for kind in KINDS {
        let src_id = if kind == "x_fill" { "b_satin" } else { "b_fill" };
        let a_id = format!("a_{}", &kind[2..]);
        let src = two_svg(&a_id, "M10 20 L30 20 L30 70 L10 70 Z", src_id, "M60 20 L80 20 L80 70 L60 70 Z");
        let mut h = harness(&src);
        let (a, from) = (by_color(&h, RED), by_color(&h, BLUE));
        let ca = bx(&h, a).center();
        select_by_click(&mut h, ca);
        assert_eq!(h.state().sel_indices(), vec![a], "{kind}: {}", h.state().status);
        key(&mut h, Key::E);
        assert_eq!(h.state().tool, Tool::Eyedropper, "{kind}");
        let undo0 = h.state().undo.len();
        let cf = bx(&h, from).center();
        click(&mut h, cf);
        let s = h.state();
        assert_eq!(s.doc.shapes[a].color, BLUE, "{kind}: given the thread: {}", s.status);
        assert_eq!(s.doc.shapes[from].color, BLUE, "{kind}: the one clicked as it was");
        assert_eq!(s.undo.len(), undo0 + 1, "{kind}: one undo step");
        assert_eq!(s.sel_indices(), vec![a], "{kind}: still selected");
        undo(&mut h);
        assert_eq!(h.state().doc.shapes[a].color, RED, "{kind}: undo gives the old thread back");
    }
}

/// I: a drag across her shape measures it, changing nothing; Escape
/// clears it and leaves.
#[test]
fn measure_a_drag_measures_and_changes_nothing() {
    for kind in KINDS {
        let mut h = harness(&shape_svg(kind, BAR));
        key(&mut h, Key::I);
        assert_eq!(h.state().tool, Tool::Measure, "{kind}");
        let b = bx(&h, 0);
        let (n0, undo0) = (h.state().doc.shapes.len(), h.state().undo.len());
        let (p, q) = (at(&b, 0.2, 0.2), at(&b, 0.8, 0.8));
        drag(&mut h, p, q);
        let (m0, m1) = h.state().view_tools.measure.expect("measured");
        let tol = units(&h, 10.0);
        assert!(m0.dist(p) < tol && m1.dist(q) < tol, "{kind}: {m0:?}–{m1:?} for {p:?}–{q:?}");
        assert_eq!(h.state().doc.shapes.len(), n0, "{kind}");
        assert_eq!(h.state().undo.len(), undo0, "{kind}: measuring never changes the design");
        assert!(bx(&h, 0).min.dist(b.min) < 1e-9 && bx(&h, 0).max.dist(b.max) < 1e-9, "{kind}: nothing moved");
        esc(&mut h);
        assert!(h.state().view_tools.measure.is_none(), "{kind}: Escape clears it");
        assert_eq!(h.state().tool, Tool::Select, "{kind}");
    }
}

// ---------------------------------------------------------------- Keys

/// Each drawing tool's key picks it, and Escape with nothing under way
/// puts it down (back to Select).
#[test]
fn each_drawing_tools_key_picks_it_and_escape_puts_it_down() {
    let mut h = harness(&shape_svg("x_fill", BAR));
    let cases = [
        (Modifiers::NONE, Key::P, Tool::Pen),
        (Modifiers::SHIFT, Key::Backtick, Tool::Curvature),
        (Modifiers::SHIFT, Key::C, Tool::Anchor),
        (Modifiers::NONE, Key::Equals, Tool::AddAnchor),
        (Modifiers::NONE, Key::Minus, Tool::DeleteAnchor),
        (Modifiers::NONE, Key::B, Tool::Brush),
        (Modifiers::SHIFT, Key::B, Tool::Blob),
        (Modifiers::NONE, Key::M, Tool::Shape),
        (Modifiers::SHIFT, Key::M, Tool::ShapeBuilder),
        (Modifiers::SHIFT, Key::R, Tool::Rotate),
        (Modifiers::NONE, Key::T, Tool::Text),
        (Modifiers::NONE, Key::E, Tool::Eyedropper),
        (Modifiers::NONE, Key::I, Tool::Measure),
    ];
    for (m, k, t) in cases {
        h.key_press_modifiers(m, k);
        h.run_steps(2);
        assert_eq!(h.state().tool, t, "{k:?} with {m:?}");
        esc(&mut h);
        assert_eq!(h.state().tool, Tool::Select, "{t:?}: Escape with nothing under way puts it down");
    }
}
