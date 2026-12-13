#![cfg(test)]

//! The simple shape tools, with real clicks, as Jordi does it: V, a click
//! on one shape and a Shift-click on another (or a click on one shape in
//! pieces), then the big word button on the bar over the canvas — Join,
//! Trim, Slice, Intersect, Exclude, Break Apart — pressed where it's drawn.
//! Each on a fill, an automatic satin and a Don't Stitch shape underneath;
//! one Cmd+Z puts each back.

use crate::app::{Studio, Tool};
use eframe::egui::{self, Key, Modifiers, Pos2, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use zigzag::geom::P;
use zigzag::params::Kind;

const RED: [u8; 3] = [0xc0, 0, 0];
const GREEN: [u8; 3] = [0, 0xa0, 0];
const BLUE: [u8; 3] = [0, 0, 0xc0];

fn harness(src: &str) -> Harness<'static, Studio> {
    let doc = zigzag::document::Document::from_svg(src, "t", None).unwrap();
    let mut h = Harness::builder()
        .with_size(Vec2::new(1400.0, 1000.0))
        .build_ui_state(|ui, s: &mut Studio| s.frame(ui), Studio::with_file(None, None));
    // (The bar is what's tested: on.)
    h.state_mut().dock.task_bar = true;
    h.state_mut().set_document(doc);
    h.run_steps(3);
    h
}

fn svg(body: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">{body}</svg>"##
    )
}

/// Red `under` (its stitch type `kind`) and green `over` overlapping, sewn
/// in that order; a blue shape in two pieces apart below them.
fn overlapping(kind: &str) -> String {
    svg(&format!(
        r##"<rect id="under_{kind}" x="20" y="20" width="40" height="30" fill="#c00000"/>
      <rect id="over_fill" x="40" y="30" width="40" height="30" fill="#00a000"/>
      <path id="apart_fill" d="M 20 72 h 10 v 10 h -10 Z M 40 72 h 10 v 10 h -10 Z" fill="#0000c0"/>"##
    ))
}

/// A wide red bar (`kind`) with a green bar across its middle, sewn after.
fn crossed(kind: &str) -> String {
    svg(&format!(
        r##"<rect id="bar_{kind}" x="20" y="40" width="60" height="10" fill="#c00000"/>
      <rect id="cutter_fill" x="45" y="20" width="10" height="50" fill="#00a000"/>"##
    ))
}

/// A point in the box of the object whose id starts with `id`, as
/// fractions of it (the design's units are offset from the SVG's).
fn at(h: &Harness<'_, Studio>, id: &str, fx: f64, fy: f64) -> P {
    let i = h
        .state()
        .doc
        .shapes
        .iter()
        .position(|s| s.id.starts_with(id))
        .unwrap_or_else(|| panic!("no {id}"));
    let b = crate::app::shape_bounds(&h.state().doc.shapes[i]);
    P::new(b.min.x + (b.max.x - b.min.x) * fx, b.min.y + (b.max.y - b.min.y) * fy)
}

fn click_px(h: &mut Harness<'_, Studio>, at: Pos2) {
    h.hover_at(at);
    h.run_steps(1);
    h.drag_at(at);
    h.run_steps(1);
    h.drop_at(at);
    h.run_steps(3);
}

fn click(h: &mut Harness<'_, Studio>, q: P) {
    let at = h.state().view.to_screen(h.state().canvas_rect, q);
    assert!(h.state().canvas_rect.contains(at), "{q:?} is on the canvas");
    click_px(h, at);
}

fn shift_click(h: &mut Harness<'_, Studio>, q: P) {
    h.event(egui::Event::ModifiersChanged(Modifiers::SHIFT));
    h.run_steps(1);
    click(h, q);
    h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(1);
}

fn undo(h: &mut Harness<'_, Studio>) {
    let c = h.state().canvas_rect.center();
    h.hover_at(c);
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
}

/// The bar's button called `label`, if it shows (on the canvas: the bar
/// floats over it; a panel's button of the same name isn't it).
fn bar_button(h: &Harness<'_, Studio>, label: &str) -> Option<egui::Rect> {
    let canvas = h.state().canvas_rect;
    h.query_all_by_label(label)
        .map(|n| n.rect())
        .filter(|r| canvas.contains(r.center()))
        .min_by(|a, b| a.top().total_cmp(&b.top()))
}

/// The bar's button `label` pressed where it's drawn.
fn press(h: &mut Harness<'_, Studio>, label: &str) {
    let r = bar_button(h, label).unwrap_or_else(|| panic!("the bar shows {label}"));
    click_px(h, r.center());
    h.run_steps(3);
}

/// V, a click on one design point, a Shift-click on another: both picked.
fn pick_two(h: &mut Harness<'_, Studio>, a: P, b: P) {
    h.key_press(Key::V);
    h.run_steps(2);
    assert_eq!(h.state().tool, Tool::Select);
    click(h, a);
    assert_eq!(h.state().sel_indices().len(), 1, "the click picks one");
    shift_click(h, b);
    assert_eq!(h.state().sel_indices().len(), 2, "the Shift-click adds the other");
}

fn kind_of(token: &str) -> Kind {
    match token {
        "satin" => Kind::Satin,
        "skip" => Kind::Skip,
        _ => Kind::Fill,
    }
}

/// Filled objects (what's sewn as shapes), with their thread.
fn filled(h: &Harness<'_, Studio>) -> Vec<usize> {
    (0..h.state().doc.shapes.len())
        .filter(|&i| h.state().doc.builds(i))
        .collect()
}

/// Object `i`'s area (it's a filled shape) and its fill rule.
fn area_of(h: &Harness<'_, Studio>, i: usize) -> (Vec<zigzag::geom::Polyline>, zigzag::geom::FillRule) {
    match &h.state().doc.shapes[i].geometry {
        zigzag::svg::Geometry::Fill { rings, rule } => (rings.clone(), *rule),
        _ => panic!("object {i} is a filled shape"),
    }
}

fn pieces(h: &Harness<'_, Studio>, i: usize) -> usize {
    let (rings, rule) = area_of(h, i);
    zigzag::boolean::parts(&rings, rule).len()
}

#[test]
fn simple_tools_join_by_its_button_makes_one_shape_and_cmd_z_puts_them_back() {
    for kind in ["fill", "satin", "skip"] {
        let mut h = harness(&overlapping(kind));
        assert!(bar_button(&h, "Join").is_none(), "{kind}: nothing selected, no bar");
        let ids: Vec<String> = h.state().doc.shapes.iter().map(|s| s.id.clone()).collect();
        let (a, b) = (at(&h, "under", 0.125, 0.167), at(&h, "over", 0.875, 0.167));
        pick_two(&mut h, a, b);
        let undo_before = h.state().undo.len();
        press(&mut h, "Join");
        assert_eq!(filled(&h).len(), 2, "{kind}: the joined shape and the one apart");
        let sel = h.state().sel_indices();
        assert_eq!(sel.len(), 1, "{kind}: the joined shape is selected");
        let s = &h.state().doc.shapes[sel[0]];
        assert_eq!(pieces(&h, sel[0]), 1, "{kind}: one outline");
        if kind == "skip" {
            // (The bottom one isn't sewn: the one that is gives its look.)
            assert_eq!(s.params.kind, Some(Kind::Fill), "{kind}: sewn");
            assert_eq!(s.color, GREEN);
        } else {
            assert_eq!(s.params.kind.unwrap_or(Kind::Fill), kind_of(kind), "{kind}: the bottom's stitch");
            assert_eq!(s.color, RED, "{kind}: the bottom's thread");
        }
        assert!(h.state().status.contains("Joined 2 shapes into one"), "{}", h.state().status);
        assert_eq!(h.state().undo.len(), undo_before + 1, "{kind}: one undo step");
        undo(&mut h);
        let back: Vec<String> = h.state().doc.shapes.iter().map(|s| s.id.clone()).collect();
        assert_eq!(back, ids, "{kind}: Cmd+Z puts them back");
    }
}

#[test]
fn simple_tools_trim_by_its_button_leaves_separate_pieces_in_the_bottom_ones_look() {
    for kind in ["fill", "satin", "skip"] {
        let mut h = harness(&crossed(kind));
        let n = h.state().doc.shapes.len();
        let (a, b) = (at(&h, "bar", 0.083, 0.5), at(&h, "cutter", 0.5, 0.1));
        pick_two(&mut h, a, b);
        press(&mut h, "Trim");
        assert_eq!(filled(&h).len(), 3, "{kind}: two pieces of the bar and the cutter");
        let sel = h.state().sel_indices();
        assert_eq!(sel.len(), 2, "{kind}: the pieces are selected");
        for &i in &sel {
            let s = &h.state().doc.shapes[i];
            assert_eq!(s.color, RED, "{kind}");
            assert_eq!(s.params.kind.unwrap_or(Kind::Fill), kind_of(kind), "{kind}: the same stitch");
            assert_eq!(pieces(&h, i), 1, "{kind}: each piece its own object");
        }
        let cutter = (0..h.state().doc.shapes.len())
            .find(|&i| h.state().doc.shapes[i].color == GREEN)
            .expect("the top shape is kept");
        assert!(sel.iter().all(|&i| i < cutter), "{kind}: the pieces sewn where the bar was");
        assert!(h.state().status.contains("Trimmed: 2 pieces"), "{}", h.state().status);
        undo(&mut h);
        assert_eq!(h.state().doc.shapes.len(), n, "{kind}: Cmd+Z puts it back");
        assert_eq!(filled(&h).len(), 2);
    }
}

#[test]
fn simple_tools_slice_intersect_and_exclude_by_their_buttons() {
    for kind in ["fill", "satin", "skip"] {
        // Slice: the bottom's own part, the overlap (the top's thread) and
        // the top's own part.
        let mut h = harness(&overlapping(kind));
        let n = h.state().doc.shapes.len();
        let (a, b) = (at(&h, "under", 0.125, 0.167), at(&h, "over", 0.875, 0.167));
        pick_two(&mut h, a, b);
        press(&mut h, "Slice");
        let sel = h.state().sel_indices();
        assert_eq!(sel.len(), 3, "{kind}: three pieces");
        let mut threads: Vec<[u8; 3]> = sel.iter().map(|&i| h.state().doc.shapes[i].color).collect();
        threads.sort();
        assert_eq!(threads, vec![GREEN, GREEN, RED], "{kind}: the overlap takes the top's thread");
        let red = sel.iter().copied().find(|&i| h.state().doc.shapes[i].color == RED).unwrap();
        assert_eq!(h.state().doc.shapes[red].params.kind.unwrap_or(Kind::Fill), kind_of(kind));
        assert_eq!(filled(&h).len(), 4);
        undo(&mut h);
        assert_eq!(h.state().doc.shapes.len(), n, "{kind}: Cmd+Z after Slice");

        for (button, mm2) in [("Intersect", 400.0), ("Exclude", 1600.0)] {
            let mut h = harness(&overlapping(kind));
            let (a, b) = (at(&h, "under", 0.125, 0.167), at(&h, "over", 0.875, 0.167));
        pick_two(&mut h, a, b);
            press(&mut h, button);
            let sel = h.state().sel_indices();
            assert_eq!(sel.len(), 1, "{kind} {button}: one object");
            assert_eq!(filled(&h).len(), 2, "{kind} {button}");
            let (rings, rule) = area_of(&h, sel[0]);
            let area: f64 = zigzag::boolean::parts(&rings, rule)
                .iter()
                .flatten()
                .map(|r| zigzag::boolean::ring_area(r).abs())
                .sum::<f64>()
                / 100.0;
            assert!((area - mm2).abs() < 3.0, "{kind} {button}: {area} mm²");
            if kind != "skip" {
                assert_eq!(h.state().doc.shapes[sel[0]].color, RED, "{kind} {button}: the bottom's thread");
            }
            assert_ne!(h.state().doc.shapes[sel[0]].params.kind, Some(Kind::Skip), "{kind} {button}: sewn");
            undo(&mut h);
            assert_eq!(h.state().doc.shapes.len(), n, "{kind} {button}: Cmd+Z");
        }
    }
}

#[test]
fn simple_tools_break_apart_shows_for_a_shape_in_pieces_and_separates_them() {
    let mut h = harness(&overlapping("fill"));
    h.key_press(Key::V);
    h.run_steps(2);
    // One plain shape: no Break Apart, and no Join with one selected.
    let q = at(&h, "under", 0.125, 0.167);
    click(&mut h, q);
    assert_eq!(h.state().sel_indices().len(), 1);
    assert!(bar_button(&h, "Break Apart").is_none(), "a shape in one piece");
    assert!(bar_button(&h, "Join").is_none(), "one shape: nothing to join");
    // The shape in two pieces.
    let q = at(&h, "apart", 0.167, 0.5);
    click(&mut h, q);
    let n = h.state().doc.shapes.len();
    assert!(bar_button(&h, "Break Apart").is_some(), "a shape in pieces apart");
    press(&mut h, "Break Apart");
    let sel = h.state().sel_indices();
    assert_eq!(sel.len(), 2, "each piece its own object, selected");
    for &i in &sel {
        assert_eq!(h.state().doc.shapes[i].color, BLUE);
        assert_eq!(pieces(&h, i), 1);
    }
    assert_eq!(h.state().doc.shapes.len(), n + 1);
    undo(&mut h);
    assert_eq!(h.state().doc.shapes.len(), n, "Cmd+Z puts it back");
}
