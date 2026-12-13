#![cfg(test)]

//! Cut (Shift+Y) and Wall (Y), the Dec 13 tools, with real clicks as
//! Jordi does it: the key, then clicks on the canvas, pen-style. Each with
//! the shape selected and with nothing selected; a Don't Stitch shape on
//! top and a hidden one never taken instead.

use crate::app::{Studio, Tool};
use eframe::egui::{Key, Modifiers, Pos2, Vec2};
use egui_kittest::Harness;
use zigzag::geom::P;
use zigzag::params::Kind;

fn harness(src: &str) -> Harness<'static, Studio> {
    let mut doc = zigzag::document::Document::from_svg(src, "t", None).unwrap();
    // (The ghost is hidden.)
    for s in doc.shapes.iter_mut().filter(|s| s.id.starts_with("ghost")) {
        s.params.hide = Some(true);
    }
    let mut h = Harness::builder()
        .with_size(Vec2::new(1400.0, 1000.0))
        .build_ui_state(|ui, s: &mut Studio| s.frame(ui), Studio::with_file(None, None));
    h.state_mut().dock.task_bar = false;
    h.state_mut().set_document(doc);
    h.run_steps(3);
    h
}

fn svg(body: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">{body}</svg>"##
    )
}

/// A red box (`kind`), a Don't Stitch shape over its right end, and a
/// hidden shape over its left end.
fn boxed(kind: &str) -> String {
    svg(&format!(
        r##"<rect id="box_{kind}" x="20" y="30" width="60" height="30" fill="#c00000"/>
      <rect id="lid_skip" x="65" y="25" width="25" height="40" fill="#00a000"/>
      <rect id="ghost_fill" x="10" y="25" width="15" height="40" fill="#0000c0"/>"##
    ))
}

/// Two bars, one above the other.
fn two_bars() -> String {
    svg(
        r##"<rect id="upper_fill" x="20" y="20" width="60" height="10" fill="#c00000"/>
      <rect id="lower_fill" x="20" y="40" width="60" height="10" fill="#0000c0"/>"##,
    )
}

fn index(h: &Harness<'_, Studio>, id: &str) -> usize {
    h.state()
        .doc
        .shapes
        .iter()
        .position(|s| s.id.starts_with(id))
        .unwrap_or_else(|| panic!("no {id}"))
}

/// A point in the box of the object whose id starts with `id`, as
/// fractions of it.
fn at(h: &Harness<'_, Studio>, id: &str, fx: f64, fy: f64) -> P {
    let b = crate::app::shape_bounds(&h.state().doc.shapes[index(h, id)]);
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

fn key(h: &mut Harness<'_, Studio>, k: Key) {
    h.key_press(k);
    h.run_steps(2);
}

fn shift_y(h: &mut Harness<'_, Studio>) {
    h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
    h.run_steps(2);
    assert_eq!(h.state().tool, Tool::Cut, "Shift+Y is the Cut tool");
}

fn y(h: &mut Harness<'_, Studio>) {
    key(h, Key::Y);
    assert_eq!(h.state().tool, Tool::Wall, "Y is the Wall tool");
}

fn undo(h: &mut Harness<'_, Studio>) {
    let c = h.state().canvas_rect.center();
    h.hover_at(c);
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
}

/// Pick `id` with V and a click on it (or, `false`, nothing selected).
fn pick(h: &mut Harness<'_, Studio>, id: Option<&str>) {
    key(h, Key::V);
    match id {
        Some(id) => {
            let q = at(h, id, 0.3, 0.5);
            click(h, q);
            assert_eq!(h.state().sel_indices(), vec![index(h, id)], "{id} picked");
        }
        None => {
            h.state_mut().set_selection(&[]);
            h.run_steps(1);
        }
    }
}

/// Filled objects that are sewn.
fn sewn(h: &Harness<'_, Studio>) -> Vec<usize> {
    let d = &h.state().doc;
    (0..d.shapes.len())
        .filter(|&i| d.builds(i) && d.shapes[i].params.kind != Some(Kind::Skip) && !d.shapes[i].params.hidden())
        .collect()
}

fn rings(h: &Harness<'_, Studio>, i: usize) -> usize {
    match &h.state().doc.shapes[i].geometry {
        zigzag::svg::Geometry::Fill { rings, rule } => zigzag::boolean::normalize(rings, *rule).len(),
        _ => 0,
    }
}

fn red(h: &Harness<'_, Studio>) -> Vec<usize> {
    sewn(h).into_iter().filter(|&i| h.state().doc.shapes[i].color == [0xc0, 0, 0]).collect()
}

fn wait_plan(h: &mut Harness<'_, Studio>) {
    for _ in 0..400 {
        if h.state().plan_is_current() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        h.run_steps(1);
    }
}

fn stitches(h: &mut Harness<'_, Studio>) -> Vec<P> {
    wait_plan(h);
    h.state().design.blocks.iter().flat_map(|b| &b.runs).flat_map(|r| r.pts.iter().copied()).collect()
}

#[test]
fn cutwall_shift_y_edge_across_far_edge_cuts_into_two_objects_at_once() {
    for selected in [None, Some("box"), Some("lid")] {
        let what = format!("selected {selected:?}");
        let mut h = harness(&boxed("fill"));
        let n = h.state().doc.shapes.len();
        pick(&mut h, selected);
        shift_y(&mut h);
        let undo_before = h.state().undo.len();
        // On the top edge, a point inside, then the bottom edge.
        let q = at(&h, "box", 0.4, 0.0);
        click(&mut h, q);
        assert_eq!(h.state().view_tools.cut_wall.pts.len(), 1, "{what}: the first point");
        let q = at(&h, "box", 0.5, 0.5);
        click(&mut h, q);
        assert_eq!(h.state().doc.shapes.len(), n, "{what}: nothing cut yet");
        let q = at(&h, "box", 0.4, 1.0);
        click(&mut h, q);
        let reds = red(&h);
        assert_eq!(reds.len(), 2, "{what}: two objects at once: {}", h.state().status);
        assert!(h.state().status.contains("Cut into 2 objects"), "{what}: {}", h.state().status);
        assert!(h.state().view_tools.cut_wall.pts.is_empty(), "{what}: the path is done");
        assert_eq!(h.state().undo.len(), undo_before + 1, "{what}: one undo step");
        let sel = h.state().sel_indices();
        assert_eq!(sel.len(), 1, "{what}: the new piece selected");
        assert!(reds.contains(&sel[0]), "{what}: a piece of the box selected");
        for &i in &reds {
            let p = &h.state().doc.shapes[i].params;
            assert!(p.splits.is_none() && p.cuts.is_none(), "{what}: clean pieces");
            assert_eq!(rings(&h, i), 1, "{what}: each one piece");
        }
        // The Don't Stitch lid and the hidden ghost are untouched.
        assert_eq!(h.state().doc.shapes.iter().filter(|s| s.id.starts_with("lid")).count(), 1, "{what}");
        assert_eq!(h.state().doc.shapes.iter().filter(|s| s.id.starts_with("ghost")).count(), 1, "{what}");
        assert_eq!(h.state().tool, Tool::Cut, "{what}: still Cut");
        undo(&mut h);
        assert_eq!(h.state().doc.shapes.len(), n, "{what}: Cmd+Z puts it back");
        assert_eq!(red(&h).len(), 1);
    }
}

#[test]
fn cutwall_shift_y_two_clicks_edge_to_edge_on_satin_and_fill() {
    for kind in ["fill", "satin"] {
        let mut h = harness(&boxed(kind));
        pick(&mut h, None);
        shift_y(&mut h);
        let q = at(&h, "box", 0.3, 0.0);
        click(&mut h, q);
        let q = at(&h, "box", 0.3, 1.0);
        click(&mut h, q);
        let reds = red(&h);
        assert_eq!(reds.len(), 2, "{kind}: {}", h.state().status);
        for &i in &reds {
            assert_eq!(h.state().doc.shapes[i].params.kind.unwrap_or(Kind::Fill), if kind == "satin" { Kind::Satin } else { Kind::Fill }, "{kind}: the stitch kept");
        }
    }
}

#[test]
fn cutwall_shift_y_loop_inside_cuts_out_a_piece_and_leaves_a_hole() {
    for selected in [None, Some("box")] {
        let what = format!("selected {selected:?}");
        let mut h = harness(&boxed("fill"));
        pick(&mut h, selected);
        shift_y(&mut h);
        let undo_before = h.state().undo.len();
        let corners = [(0.2, 0.3), (0.45, 0.3), (0.45, 0.7), (0.2, 0.7)];
        for (fx, fy) in corners {
            let q = at(&h, "box", fx, fy);
            click(&mut h, q);
        }
        assert_eq!(h.state().view_tools.cut_wall.pts.len(), 4, "{what}: four points, nothing cut yet");
        assert_eq!(red(&h).len(), 1);
        // Back on the first point: the loop closes.
        let first = h.state().view_tools.cut_wall.pts[0];
        click(&mut h, first);
        let reds = red(&h);
        assert_eq!(reds.len(), 2, "{what}: the piece and the rest: {}", h.state().status);
        assert!(h.state().status.contains("Cut into 2 objects"), "{what}: {}", h.state().status);
        let sel = h.state().sel_indices();
        assert_eq!(sel.len(), 1, "{what}: the piece cut out selected");
        assert_eq!(rings(&h, sel[0]), 1, "{what}: the piece");
        let outer = reds.into_iter().find(|&i| i != sel[0]).unwrap();
        assert_eq!(rings(&h, outer), 2, "{what}: the outside has a hole");
        assert_eq!(h.state().undo.len(), undo_before + 1, "{what}: one undo step");
        undo(&mut h);
        assert_eq!(red(&h).len(), 1, "{what}: Cmd+Z");
    }
}

#[test]
fn cutwall_shift_y_with_several_selected_cuts_each_one_crossed() {
    for both in [false, true] {
        let mut h = harness(&two_bars());
        key(&mut h, Key::V);
        if both {
            let (a, b) = (index(&h, "upper"), index(&h, "lower"));
            h.state_mut().set_selection(&[a, b]);
            h.run_steps(1);
        }
        shift_y(&mut h);
        let q = at(&h, "upper", 0.5, 0.0);
        click(&mut h, q);
        let q = at(&h, "lower", 0.5, 1.0);
        click(&mut h, q);
        key(&mut h, Key::Enter);
        let n = sewn(&h).len();
        assert_eq!(n, if both { 4 } else { 3 }, "both selected {both}: {}", h.state().status);
    }
}

#[test]
fn cutwall_backspace_escape_and_return() {
    let mut h = harness(&boxed("fill"));
    pick(&mut h, None);
    shift_y(&mut h);
    let n = h.state().doc.shapes.len();
    let q = at(&h, "box", 0.4, 0.0);
    click(&mut h, q);
    let q = at(&h, "box", 0.5, 0.5);
    click(&mut h, q);
    assert_eq!(h.state().view_tools.cut_wall.pts.len(), 2);
    key(&mut h, Key::Backspace);
    assert_eq!(h.state().view_tools.cut_wall.pts.len(), 1, "Backspace takes back the last point");
    assert_eq!(h.state().doc.shapes.len(), n, "and deletes nothing");
    let q = at(&h, "box", 0.5, 0.5);
    click(&mut h, q);
    // Return with the path ending inside: one message, the points kept.
    key(&mut h, Key::Enter);
    assert!(h.state().status.contains("edge to edge"), "{}", h.state().status);
    assert_eq!(h.state().view_tools.cut_wall.pts.len(), 2, "the points kept to add to");
    assert_eq!(h.state().doc.shapes.len(), n);
    // Then on to the far edge: cut.
    let q = at(&h, "box", 0.5, 1.0);
    click(&mut h, q);
    assert_eq!(red(&h).len(), 2, "{}", h.state().status);
    // Escape lets a path go; Escape again leaves the tool.
    let q = at(&h, "box", 0.1, 0.0);
    click(&mut h, q);
    assert_eq!(h.state().view_tools.cut_wall.pts.len(), 1);
    key(&mut h, Key::Escape);
    assert!(h.state().view_tools.cut_wall.pts.is_empty(), "Escape lets the path go");
    assert_eq!(h.state().tool, Tool::Cut, "still Cut");
    key(&mut h, Key::Escape);
    assert_eq!(h.state().tool, Tool::Select, "Escape again: back to Select");
    // Y and Wall: the same keys.
    y(&mut h);
    let q = at(&h, "box", 0.05, 0.0);
    click(&mut h, q);
    assert_eq!(h.state().view_tools.cut_wall.pts.len(), 1);
    key(&mut h, Key::Escape);
    assert!(h.state().view_tools.cut_wall.pts.is_empty());
    assert_eq!(h.state().tool, Tool::Wall);
}

#[test]
fn cutwall_y_wall_changes_the_stitches_of_a_fill_and_a_motif() {
    for kind in ["fill", "motif"] {
        for selected in [None, Some("box")] {
            let what = format!("{kind}, selected {selected:?}");
            let mut h = harness(&boxed(kind));
            let before = stitches(&mut h);
            assert!(!before.is_empty(), "{what}: sews");
            pick(&mut h, selected);
            y(&mut h);
            let undo_before = h.state().undo.len();
            let n = h.state().doc.shapes.len();
            let q = at(&h, "box", 0.35, 0.0);
            click(&mut h, q);
            let q = at(&h, "box", 0.35, 1.0);
            click(&mut h, q);
            assert!(h.state().status.contains("Wall added"), "{what}: {}", h.state().status);
            assert_eq!(h.state().doc.shapes.len(), n, "{what}: a wall parts nothing");
            let b = index(&h, "box");
            assert_eq!(h.state().doc.shapes[b].params.splits.as_ref().map_or(0, Vec::len), 1, "{what}: one wall");
            assert_eq!(h.state().undo.len(), undo_before + 1, "{what}: one undo step");
            let after = stitches(&mut h);
            assert!(!after.is_empty(), "{what}: still sews");
            assert_ne!(before, after, "{what}: the wall changes the stitches");
            // The Don't Stitch lid got no wall.
            let lid = index(&h, "lid");
            assert!(h.state().doc.shapes[lid].params.splits.is_none(), "{what}");
        }
    }
}

#[test]
fn cutwall_y_loop_is_a_wall_all_the_way_round() {
    let mut h = harness(&boxed("fill"));
    pick(&mut h, None);
    y(&mut h);
    for (fx, fy) in [(0.2, 0.3), (0.45, 0.3), (0.45, 0.7), (0.2, 0.7)] {
        let q = at(&h, "box", fx, fy);
        click(&mut h, q);
    }
    let first = h.state().view_tools.cut_wall.pts[0];
    click(&mut h, first);
    let b = index(&h, "box");
    assert_eq!(h.state().doc.shapes[b].params.splits.as_ref().map_or(0, Vec::len), 4, "{}", h.state().status);
    assert!(h.state().status.contains("all the way round"), "{}", h.state().status);
    assert_eq!(red(&h).len(), 1, "still one object");
    let (rings, rule) = match &h.state().doc.shapes[b].geometry {
        zigzag::svg::Geometry::Fill { rings, rule } => (rings.clone(), *rule),
        _ => unreachable!(),
    };
    let sections = zigzag::design::walled_sections(&h.state().doc.shapes[b].params, &rings, rule).unwrap();
    assert_eq!(sections.len(), 2, "the inside fills on its own");
}

#[test]
fn cutwall_y_and_shift_y_go_back_to_split_with_the_old_switch_on() {
    let mut h = harness(&boxed("fill"));
    h.state_mut().prefs.legacy_cut_tools = true;
    key(&mut h, Key::Y);
    assert_eq!(h.state().tool, Tool::Split);
    key(&mut h, Key::Escape);
    h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
    h.run_steps(2);
    assert_eq!(h.state().tool, Tool::Split);
    assert!(h.state().view_tools.split_trim);
}

/// From an edge two shapes share, the line cuts the one it runs into
/// (whichever is on top there).
#[test]
fn cutwall_from_a_shared_edge_cuts_the_shape_the_line_runs_into() {
    let src = svg(
        r##"<rect id="left_fill" x="20" y="30" width="30" height="30" fill="#c00000"/>
      <rect id="right_fill" x="50" y="30" width="30" height="30" fill="#0000c0"/>"##,
    );
    for (into, other) in [("right", "left"), ("left", "right")] {
        let mut h = harness(&src);
        pick(&mut h, None);
        shift_y(&mut h);
        // On the shared edge, half-way down; then across to the far edge.
        let edge = if into == "right" { at(&h, "right", 0.0, 0.5) } else { at(&h, "left", 1.0, 0.5) };
        click(&mut h, edge);
        let far = if into == "right" { at(&h, "right", 1.0, 0.5) } else { at(&h, "left", 0.0, 0.5) };
        click(&mut h, far);
        assert!(h.state().status.contains("Cut into 2 objects"), "into {into}: {}", h.state().status);
        let ids: Vec<&str> = h.state().doc.shapes.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids.iter().filter(|i| i.starts_with(into)).count(), 2, "into {into}: {ids:?}");
        assert_eq!(ids.iter().filter(|i| i.starts_with(other)).count(), 1, "into {into}: the other untouched");
    }
}
