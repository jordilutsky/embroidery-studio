#![cfg(test)]

//! Selecting, with real clicks, as Jordi does it: Select (V), Direct
//! Selection (A), Lasso (Q), Hand (H) and Space; the Layers and Sequence
//! lists lighting up what's selected (in a group, scrolled far off, a tool
//! like N or Y in hand); a Layers row clicked, its eye; the Stitch panel's
//! stitch types; and Cmd+Z. Every press, drag and release is a pointer
//! event at a place on the screen, every panel button clicked where it's
//! drawn: what passes here works when it's clicked.

use crate::app::{Studio, Tool, shape_bounds};
use eframe::egui::{self, Key, Modifiers, Pos2, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use zigzag::geom::P;
use zigzag::params::Kind;

const W: f32 = 1400.0;
const H: f32 = 1000.0;

fn harness(src: &str) -> Harness<'static, Studio> {
    let doc = zigzag::document::Document::from_svg(src, "t", None).unwrap();
    let mut h = Harness::builder()
        .with_size(Vec2::new(W, H))
        .build_ui_state(|ui, s: &mut Studio| s.frame(ui), Studio::with_file(None, None));
    // (The bar under a selection sits over the canvas, where the next
    // click may be meant for another object: out of the way here.)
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

/// 60 small squares in a grid (8 to a row), all one thread unless `two`
/// (then the first 30 one color, the rest another); with `groups`, the
/// first four in two groups of two ("grpA", "grpB"), sewn first, so in
/// Layers (what's on top listed first) they're at the very bottom.
fn grid_svg(groups: bool, two: bool) -> String {
    let cell = |k: usize| -> (usize, usize) { (4 + (k % 8) * 12, 4 + (k / 8) * 12) };
    let color = |k: usize| if two && k >= 30 { "#0040c0" } else { "#c00000" };
    let mut body = String::new();
    let mut k = 0;
    if groups {
        for g in ["grpA", "grpB"] {
            body += &format!(r#"<g id="{g}">"#);
            for m in 0..2 {
                let (x, y) = cell(k);
                let c = color(k);
                body += &format!(
                    r#"<rect id="{g}m{m}_fill" x="{x}" y="{y}" width="8" height="8" fill="{c}"/>"#
                );
                k += 1;
            }
            body += "</g>";
        }
    }
    while k < 60 {
        let (x, y) = cell(k);
        let c = color(k);
        body += &format!(r#"<rect id="r{k}_fill" x="{x}" y="{y}" width="8" height="8" fill="{c}"/>"#);
        k += 1;
    }
    svg(&body)
}

fn screen(h: &Harness<'_, Studio>, q: P) -> Pos2 {
    h.state().view.to_screen(h.state().canvas_rect, q)
}

fn click_px(h: &mut Harness<'_, Studio>, at: Pos2) {
    h.hover_at(at);
    h.run_steps(1);
    h.drag_at(at);
    h.run_steps(1);
    h.drop_at(at);
    h.run_steps(3);
}

/// A click on the canvas at a design point (which has to be on the canvas).
fn click(h: &mut Harness<'_, Studio>, q: P) {
    let at = screen(h, q);
    assert!(h.state().canvas_rect.contains(at), "{q:?} is on the canvas ({at:?})");
    click_px(h, at);
}

fn drag_px(h: &mut Harness<'_, Studio>, from: Pos2, to: Pos2) {
    h.hover_at(from);
    h.run_steps(1);
    h.drag_at(from);
    h.run_steps(1);
    for k in 1..=4 {
        h.hover_at(from + (to - from) * (k as f32 / 4.0));
        h.run_steps(1);
    }
    h.drop_at(to);
    h.run_steps(3);
}

fn with_mods(h: &mut Harness<'_, Studio>, m: Modifiers, f: impl FnOnce(&mut Harness<'_, Studio>)) {
    h.event(egui::Event::ModifiersChanged(m));
    h.run_steps(1);
    f(h);
    h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(1);
}

fn key(h: &mut Harness<'_, Studio>, k: Key) {
    h.key_press(k);
    h.run_steps(2);
}

fn undo(h: &mut Harness<'_, Studio>) {
    // (The pointer over the canvas, not a panel.)
    let c = h.state().canvas_rect.center();
    h.hover_at(c);
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
}

fn bounds(h: &Harness<'_, Studio>, i: usize) -> (P, P) {
    let b = shape_bounds(&h.state().doc.shapes[i]);
    (b.min, b.max)
}

/// A point in object `i`'s box, as fractions of it.
fn inside(h: &Harness<'_, Studio>, i: usize, fx: f64, fy: f64) -> P {
    let (lo, hi) = bounds(h, i);
    P::new(lo.x + (hi.x - lo.x) * fx, lo.y + (hi.y - lo.y) * fy)
}

fn mid(h: &Harness<'_, Studio>, i: usize) -> P {
    inside(h, i, 0.5, 0.5)
}

fn sel(h: &Harness<'_, Studio>) -> Vec<usize> {
    let mut s = h.state().sel_indices();
    s.sort_unstable();
    s
}

fn name(h: &Harness<'_, Studio>, i: usize) -> String {
    h.state().names[i].clone()
}

fn layers_in_front(h: &mut Harness<'_, Studio>) {
    let k = crate::dock::PanelId::Objects.index();
    h.state_mut().dock.active[k] = Some(crate::dock::PanelId::Objects);
    h.run_steps(3);
}

fn sequence_in_front(h: &mut Harness<'_, Studio>) {
    let k = crate::dock::PanelId::Objects.index();
    h.state_mut().dock.active[k] = Some(crate::dock::PanelId::Sequence);
    h.run_steps(3);
}

/// The rows (list items) shown with this name: where each is drawn, and
/// whether it's lit (selected). None shown: it's not laid out, scrolled
/// out of view or inside a closed group.
fn rows(h: &Harness<'_, Studio>, label: &str) -> Vec<(egui::Rect, bool)> {
    h.query_all_by_label(label)
        .filter(|n| n.accesskit_node().role() == egui::accesskit::Role::ListItem)
        .map(|n| {
            let a = n.accesskit_node();
            let on = a.is_selected() == Some(true)
                || a.toggled() == Some(egui::accesskit::Toggled::True);
            (n.rect(), on)
        })
        .collect()
}

fn on_screen(at: Pos2) -> bool {
    at.x >= 0.0 && at.y >= 0.0 && at.x < W && at.y < H
}

/// Object/group row `label` is shown, on the screen, and lit.
fn assert_row_lit(h: &Harness<'_, Studio>, label: &str, what: &str) {
    let r = rows(h, label);
    assert!(!r.is_empty(), "{what}: the row \"{label}\" isn't shown (scrolled away, or its group closed)");
    assert!(
        r.iter().any(|(rect, on)| *on && on_screen(rect.center())),
        "{what}: the row \"{label}\" is shown but not lit: {r:?}"
    );
}

/// The row drawn, the first of that name.
fn row_rect(h: &Harness<'_, Studio>, label: &str) -> egui::Rect {
    let r = rows(h, label);
    let rect = r.first().unwrap_or_else(|| panic!("no row \"{label}\" shown")).0;
    assert!(on_screen(rect.center()), "row \"{label}\" on the screen: {rect:?}");
    rect
}

/// A row's body (its name), clicked.
fn click_row(h: &mut Harness<'_, Studio>, label: &str) {
    let r = row_rect(h, label);
    click_px(h, Pos2::new(r.left() + 110.0, r.center().y));
}

/// Wait (the plan runs in the background) until some object's row shows.
fn wait_for_rows(h: &mut Harness<'_, Studio>) {
    for _ in 0..200 {
        let names = h.state().names.clone();
        if names.iter().any(|n| !rows(h, n).is_empty()) {
            return;
        }
        h.run_steps(1);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("no object rows shown in the list");
}

/// The Stitch panel's tile for a stitch type (a 52-point-tall button),
/// where it's drawn.
fn tile(h: &Harness<'_, Studio>, label: &str) -> Pos2 {
    let r = h
        .query_all_by_label(label)
        .filter(|n| n.accesskit_node().role() == egui::accesskit::Role::Button)
        .filter(|n| !n.accesskit_node().is_disabled())
        .map(|n| n.rect())
        .find(|r| (r.height() - 52.0).abs() < 6.0)
        .unwrap_or_else(|| panic!("the Stitch panel's \"{label}\" tile"));
    assert!(on_screen(r.center()), "the \"{label}\" tile is on the screen: {r:?}");
    r.center()
}

fn kind(h: &Harness<'_, Studio>, i: usize) -> Kind {
    h.state().doc.shapes[i].params.kind.unwrap_or(Kind::Fill)
}

/// Two overlapping squares, "over" on top, and one off by itself.
fn three() -> String {
    svg(r##"<rect id="under_fill" x="20" y="20" width="40" height="30" fill="#c00000"/>
      <rect id="over_fill" x="40" y="30" width="40" height="30" fill="#00a000"/>
      <rect id="apart_fill" x="20" y="72" width="15" height="15" fill="#0000c0"/>"##)
}

/// A spot on the canvas with nothing on it (below the three).
fn empty_spot(h: &Harness<'_, Studio>) -> P {
    let (lo, hi) = bounds(h, 1);
    P::new(hi.x + (hi.x - lo.x) * 0.3, hi.y + (hi.y - lo.y) * 0.6)
}

// ---------------------------------------------------------------------------
// Select (V)

/// V: a click selects the object on top where it's clicked; Shift-click
/// adds another, and Shift-click on a selected one takes it out; a click
/// on nothing lets go of everything. None of it is an edit.
#[test]
fn v_click_selects_the_topmost_shift_click_adds_and_removes_empty_click_clears() {
    let mut h = harness(&three());
    key(&mut h, Key::V);
    assert_eq!(h.state().tool, Tool::Select);
    // Where the two overlap: the one on top.
    let (ulo, uhi) = bounds(&h, 0);
    let (olo, _) = bounds(&h, 1);
    let overlap = P::new((olo.x + uhi.x) / 2.0, (olo.y + uhi.y) / 2.0);
    click(&mut h, overlap);
    assert_eq!(sel(&h), vec![1], "the one on top");
    // Where only the one underneath is.
    click(&mut h, P::new(ulo.x + (olo.x - ulo.x) / 2.0, ulo.y + (olo.y - ulo.y) / 2.0));
    assert_eq!(sel(&h), vec![0], "the one underneath, where it's alone");
    // Shift-click: added.
    let apart = mid(&h, 2);
    with_mods(&mut h, Modifiers::SHIFT, |h| click(h, apart));
    assert_eq!(sel(&h), vec![0, 2], "Shift-click adds");
    // Shift-click on one selected: taken out.
    with_mods(&mut h, Modifiers::SHIFT, |h| click(h, apart));
    assert_eq!(sel(&h), vec![0], "Shift-click again takes it out");
    // A click on nothing: nothing selected.
    let empty = empty_spot(&h);
    click(&mut h, empty);
    assert!(sel(&h).is_empty(), "a click on nothing lets go: {:?}", sel(&h));
    assert!(h.state().undo.is_empty(), "selecting isn't an edit");
}

/// V: an object dragged moves with the pointer (selected as it goes), the
/// others stay; one undo step, and Cmd+Z puts it back.
#[test]
fn v_drag_moves_the_object_and_cmd_z_puts_it_back() {
    let mut h = harness(&three());
    key(&mut h, Key::V);
    let before: Vec<(P, P)> = (0..3).map(|i| bounds(&h, i)).collect();
    let undo_before = h.state().undo.len();
    let from = screen(&h, mid(&h, 2));
    let by = Vec2::new(60.0, -20.0);
    drag_px(&mut h, from, from + by);
    assert_eq!(sel(&h), vec![2], "the dragged one is selected");
    let (lo, _) = bounds(&h, 2);
    let moved = P::new(lo.x - before[2].0.x, lo.y - before[2].0.y);
    let want = 10.0 / h.state().view.scale as f64; // design units per point
    assert!(moved.x > 0.6 * 60.0 * want, "moved right with the pointer: {moved:?} (want ~{})", 60.0 * want);
    assert!(moved.y < -0.6 * 20.0 * want, "and up: {moved:?}");
    assert_eq!(bounds(&h, 0), before[0], "the others stay");
    assert_eq!(bounds(&h, 1), before[1], "the others stay");
    assert_eq!(h.state().undo.len(), undo_before + 1, "one undo step");
    undo(&mut h);
    let (lo, hi) = bounds(&h, 2);
    assert!(lo.dist(before[2].0) < 0.01 && hi.dist(before[2].1) < 0.01, "Cmd+Z puts it back: {lo:?} vs {:?}", before[2].0);
}

/// Space held, a drag that starts on an object pans the view and doesn't
/// move the object (any tool: here Select). Let go of Space: no stitch-out.
#[test]
fn space_drag_over_an_object_pans_and_does_not_move_it() {
    let mut h = harness(&three());
    key(&mut h, Key::V);
    let before = bounds(&h, 2);
    let c0 = h.state().view.center;
    let from = screen(&h, mid(&h, 2));
    h.hover_at(from);
    h.run_steps(1);
    h.key_down(Key::Space);
    h.run_steps(1);
    drag_px(&mut h, from, from + Vec2::new(80.0, 30.0));
    h.key_up(Key::Space);
    h.run_steps(2);
    assert!((h.state().view.center - c0).len() > 1.0, "the view panned");
    assert_eq!(bounds(&h, 2), before, "the object didn't move");
    assert!(h.state().undo.is_empty(), "nothing edited");
    assert!(!h.state().playing, "a pan doesn't play the stitch-out");
}

/// H: a drag pans, even one that starts on an object; nothing moves or
/// gets selected.
#[test]
fn h_drag_pans_and_moves_nothing() {
    let mut h = harness(&three());
    key(&mut h, Key::H);
    assert_eq!(h.state().tool, Tool::Hand);
    let before: Vec<(P, P)> = (0..3).map(|i| bounds(&h, i)).collect();
    let c0 = h.state().view.center;
    let from = screen(&h, mid(&h, 2));
    drag_px(&mut h, from, from + Vec2::new(-90.0, 40.0));
    assert!((h.state().view.center - c0).len() > 1.0, "the view panned");
    let after: Vec<(P, P)> = (0..3).map(|i| bounds(&h, i)).collect();
    assert_eq!(after, before, "nothing moved");
    assert!(sel(&h).is_empty(), "nothing selected");
    assert!(h.state().undo.is_empty());
    assert_eq!(h.state().tool, Tool::Hand, "still the Hand");
}

// ---------------------------------------------------------------------------
// Direct selection (A)

/// A: a click selects the object alone; a click on one of its points
/// picks that point; dragged, the point moves (and only that side of the
/// shape); one undo step, Cmd+Z puts it back; a click on nothing lets go.
#[test]
fn a_click_selects_one_object_picks_and_drags_its_point_and_cmd_z_undoes() {
    let mut h = harness(&svg(
        r##"<circle id="dot_fill" cx="45" cy="45" r="15" fill="#c00000"/>
        <rect id="side_fill" x="75" y="70" width="12" height="12" fill="#0000c0"/>"##,
    ));
    key(&mut h, Key::A);
    assert_eq!(h.state().tool, Tool::Direct);
    let c = mid(&h, 0);
    click(&mut h, c);
    assert_eq!(sel(&h), vec![0], "the circle, alone");
    let path = h.state_mut().editable_path().expect("a circle has points");
    let (k, right) = path[0]
        .anchors
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.p.x.total_cmp(&b.1.p.x))
        .map(|(k, a)| (k, a.p))
        .unwrap();
    click(&mut h, right);
    assert_eq!(h.state().path_edit.selected, vec![(0, k)], "the point clicked is picked");
    assert_eq!(sel(&h), vec![0], "still the circle");
    let before = bounds(&h, 0);
    let undo_before = h.state().undo.len();
    let from = screen(&h, right);
    drag_px(&mut h, from, from + Vec2::new(40.0, 0.0));
    let after = bounds(&h, 0);
    let want = 40.0 * 10.0 / h.state().view.scale as f64;
    assert!(after.1.x > before.1.x + 0.6 * want, "the point moved right: {} -> {}", before.1.x, after.1.x);
    assert!((after.0.x - before.0.x).abs() < 0.5, "the other side stays");
    assert_eq!(h.state().undo.len(), undo_before + 1, "one undo step");
    undo(&mut h);
    let back = bounds(&h, 0);
    assert!(back.0.dist(before.0) < 0.01 && back.1.dist(before.1) < 0.01, "Cmd+Z puts the point back");
    // Nothing under the click: let go.
    // (Level with the square's bottom, at the circle's left: empty.)
    let (clo, _) = bounds(&h, 0);
    let (_, hi) = bounds(&h, 1);
    click(&mut h, P::new(clo.x, hi.y));
    assert!(sel(&h).is_empty(), "a click on nothing lets go: {:?}", sel(&h));
}

// ---------------------------------------------------------------------------
// Lasso (Q)

fn lasso(h: &mut Harness<'_, Studio>, lo: P, hi: P) {
    let corners = [lo, P::new(hi.x, lo.y), hi, P::new(lo.x, hi.y), P::new(lo.x, lo.y + (hi.y - lo.y) * 0.1)];
    let start = screen(h, corners[0]);
    h.hover_at(start);
    h.run_steps(1);
    h.drag_at(start);
    h.run_steps(1);
    for w in corners.windows(2) {
        for k in 1..=4 {
            let at = screen(h, w[0].lerp(w[1], k as f64 / 4.0));
            h.hover_at(at);
            h.run_steps(1);
        }
    }
    let end = screen(h, corners[4]);
    h.drop_at(end);
    h.run_steps(3);
}

fn around(h: &Harness<'_, Studio>, i: usize) -> (P, P) {
    let (lo, hi) = bounds(h, i);
    let by = (hi.x - lo.x).max(hi.y - lo.y) * 0.25;
    (P::new(lo.x - by, lo.y - by), P::new(hi.x + by, hi.y + by))
}

/// Q: a loop round an object selects it; Shift and a loop round another
/// adds it; a click on nothing lets go.
#[test]
fn q_lasso_selects_what_it_goes_round_shift_adds_click_clears() {
    let mut h = harness(&svg(
        r##"<rect id="left_fill" x="10" y="10" width="20" height="20" fill="#c00000"/>
        <rect id="right_fill" x="60" y="10" width="20" height="20" fill="#0000c0"/>"##,
    ));
    key(&mut h, Key::Q);
    assert_eq!(h.state().tool, Tool::Lasso);
    let (lo, hi) = around(&h, 0);
    lasso(&mut h, lo, hi);
    assert_eq!(sel(&h), vec![0], "round the left one: it");
    let (lo, hi) = around(&h, 1);
    with_mods(&mut h, Modifiers::SHIFT, |h| lasso(h, lo, hi));
    assert_eq!(sel(&h), vec![0, 1], "Shift adds the right one");
    // (Nothing there: the gap between the two.)
    let (lo, hi) = bounds(&h, 0);
    let (lo1, _) = bounds(&h, 1);
    click(&mut h, P::new((hi.x + lo1.x) / 2.0, (lo.y + hi.y) / 2.0));
    assert!(sel(&h).is_empty(), "a click on nothing lets go");
    assert_eq!(h.state().tool, Tool::Lasso, "the tool stays");
}

// ---------------------------------------------------------------------------
// The Layers list

/// A Layers row clicked selects its object (on the canvas too); Cmd-click
/// another adds it; a group's row clicked selects the group.
#[test]
fn a_layers_row_clicked_selects_it_cmd_click_adds_and_a_group_row_selects_the_group() {
    let mut h = harness(&svg(
        r##"<g id="pair"><rect id="lefty_fill" x="10" y="10" width="15" height="15" fill="#c00000"/>
        <rect id="righty_fill" x="30" y="10" width="15" height="15" fill="#00a000"/></g>
        <rect id="solo_fill" x="10" y="50" width="15" height="15" fill="#0000c0"/>
        <rect id="other_fill" x="50" y="50" width="15" height="15" fill="#c0a000"/>"##,
    ));
    layers_in_front(&mut h);
    wait_for_rows(&mut h);
    let solo = name(&h, 2);
    click_row(&mut h, &solo);
    assert_eq!(sel(&h), vec![2], "the row's object is selected");
    assert_row_lit(&h, &solo, "row clicked");
    let other = name(&h, 3);
    with_mods(&mut h, Modifiers::COMMAND, |h| click_row(h, &other));
    assert_eq!(sel(&h), vec![2, 3], "Cmd-click adds");
    // The group's row (by its name): the group.
    let g = h.state().shown_group(0).expect("in a group");
    let label = h.state().group_label(&g);
    click_row(&mut h, &label);
    assert_eq!(sel(&h), vec![0, 1], "the group's row selects the group");
    assert_row_lit(&h, &label, "group row clicked");
    assert!(h.state().undo.is_empty(), "selecting isn't an edit");
}

/// A row's eye: clicked, the object is hidden (and a click on the canvas
/// where it is doesn't select it); clicked again, it's back.
#[test]
fn the_eye_hides_and_shows_and_a_hidden_object_cant_be_clicked() {
    let mut h = harness(&three());
    layers_in_front(&mut h);
    wait_for_rows(&mut h);
    key(&mut h, Key::V);
    let label = name(&h, 2);
    let at = mid(&h, 2);
    let r = row_rect(&h, &label);
    click_px(&mut h, Pos2::new(r.left() + 9.0, r.center().y));
    assert!(h.state().doc.shapes[2].params.hidden(), "the eye hid it");
    click(&mut h, at);
    assert!(!sel(&h).contains(&2), "hidden: a click where it is doesn't select it");
    let r = row_rect(&h, &label);
    click_px(&mut h, Pos2::new(r.left() + 9.0, r.center().y));
    assert!(!h.state().doc.shapes[2].params.hidden(), "the eye showed it again");
    click(&mut h, at);
    assert_eq!(sel(&h), vec![2], "shown: a click selects it");
}

/// Many objects: one clicked on the canvas whose row is scrolled far out
/// of view in Layers — the list scrolls to it and it's lit.
#[test]
fn a_canvas_click_lights_up_a_row_scrolled_far_off_in_layers() {
    let mut h = harness(&grid_svg(true, false));
    layers_in_front(&mut h);
    wait_for_rows(&mut h);
    key(&mut h, Key::V);
    let n = h.state().doc.shapes.len();
    let target = (4..n).find(|&i| rows(&h, &name(&h, i)).is_empty()).expect("a row out of view (the list scrolls)");
    let label = name(&h, target);
    { let q = mid(&h, target); click(&mut h, q); }
    assert_eq!(sel(&h), vec![target]);
    h.run_steps(2);
    assert_row_lit(&h, &label, "clicked on the canvas");
    // And one at the top again, then back down: it follows each time.
    let top = n - 1;
    { let q = mid(&h, top); click(&mut h, q); }
    h.run_steps(2);
    assert_eq!(sel(&h), vec![top], "the top one clicked on the canvas: selected: {}", h.state().status);
    assert_row_lit(&h, &name(&h, top), "the top one");
    { let q = mid(&h, target); click(&mut h, q); }
    h.run_steps(2);
    assert_row_lit(&h, &label, "back down");
}

/// Close a group's row in Layers (as Jordi leaves it).
fn close_group(h: &mut Harness<'_, Studio>, g: &str, i: usize) {
    if h.state().run_open(g, i) {
        h.state_mut().toggle_run(g, i);
        h.run_steps(2);
    }
    assert!(!h.state().run_open(g, i));
}

/// Many objects, a group closed at the bottom of the list, far out of
/// view: one of its objects clicked on the canvas. With V (the group's
/// selected) the group's row is scrolled to and lit; with A (the object
/// alone) the group opens and the object's own row is scrolled to and lit.
#[test]
fn an_object_in_a_closed_group_far_down_clicked_on_the_canvas_lights_up_in_layers() {
    let mut h = harness(&grid_svg(true, false));
    layers_in_front(&mut h);
    wait_for_rows(&mut h);
    let g = h.state().shown_group(0).expect("grpA");
    let glabel = h.state().group_label(&g);
    close_group(&mut h, &g, 0);
    h.run_steps(2);
    assert!(rows(&h, &glabel).is_empty(), "the group's row starts out of view, far down");
    // V: the whole group, its row lit.
    key(&mut h, Key::V);
    { let q = mid(&h, 0); click(&mut h, q); }
    assert_eq!(sel(&h), vec![0, 1], "V selects the group");
    h.run_steps(2);
    assert_row_lit(&h, &glabel, "V on a grouped object");
    // Back to the top of the list (the top object), then A on the object.
    let top = h.state().doc.shapes.len() - 1;
    { let q = mid(&h, top); click(&mut h, q); }
    h.run_steps(2);
    assert_row_lit(&h, &name(&h, top), "the top one");
    close_group(&mut h, &g, 0);
    key(&mut h, Key::A);
    assert_eq!(h.state().tool, Tool::Direct);
    { let q = mid(&h, 0); click(&mut h, q); }
    assert_eq!(sel(&h), vec![0], "A selects the object alone");
    h.run_steps(2);
    assert!(h.state().run_open(&g, 0), "its group opened");
    assert!(h.state().layers_lit().contains(&0));
    assert_row_lit(&h, &name(&h, 0), "A on a grouped object");
    // Cmd-click with V: the object alone too.
    key(&mut h, Key::V);
    { let q = mid(&h, top); click(&mut h, q); }
    close_group(&mut h, &g, 1);
    let m1 = mid(&h, 1);
    with_mods(&mut h, Modifiers::COMMAND, |h| click(h, m1));
    assert_eq!(sel(&h), vec![1], "Cmd-click selects the object alone");
    h.run_steps(2);
    assert_row_lit(&h, &name(&h, 1), "Cmd-click on a grouped object");
}

/// The object selected, its group's row closed by its arrow, the object
/// clicked on the canvas again: its row shows again, lit.
#[test]
fn clicking_the_selected_object_again_reopens_its_closed_group() {
    let mut h = harness(&grid_svg(true, false));
    layers_in_front(&mut h);
    wait_for_rows(&mut h);
    let g = h.state().shown_group(0).expect("grpA");
    let glabel = h.state().group_label(&g);
    key(&mut h, Key::A);
    { let q = mid(&h, 0); click(&mut h, q); }
    h.run_steps(2);
    assert_row_lit(&h, &name(&h, 0), "first click");
    // The group's arrow, clicked (its row is just above, in view).
    let r = row_rect(&h, &glabel);
    click_px(&mut h, Pos2::new(r.left() + 48.0, r.center().y));
    assert!(!h.state().run_open(&g, 0), "the arrow closed the group");
    assert!(rows(&h, &name(&h, 0)).is_empty(), "its row is gone");
    // Clicked again on the canvas.
    { let q = mid(&h, 0); click(&mut h, q); }
    h.run_steps(2);
    assert_eq!(sel(&h), vec![0]);
    assert_row_lit(&h, &name(&h, 0), "clicked again after its group was closed");
}

/// With N (Rails) or Y (Split) in hand, a Layers row clicked: its object
/// selected and lit, the tool still in hand.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn with_n_or_y_in_hand_a_layers_row_clicked_is_selected_and_lit() {
    let mut h = harness(&three());
    layers_in_front(&mut h);
    wait_for_rows(&mut h);
    key(&mut h, Key::V);
    { let q = mid(&h, 2); click(&mut h, q); }
    for (k, tool) in [(Key::N, Tool::Rails), (Key::Y, Tool::Split)] {
        key(&mut h, k);
        assert_eq!(h.state().tool, tool);
        for i in [0, 2] {
            let label = name(&h, i);
            click_row(&mut h, &label);
            assert_eq!(sel(&h), vec![i], "{tool:?}: the row's object selected");
            assert_row_lit(&h, &label, &format!("{tool:?} in hand"));
            assert_eq!(h.state().tool, tool, "the tool stays in hand");
        }
        key(&mut h, Key::Escape);
        key(&mut h, Key::Escape);
    }
}

/// Y: a wall picked (nothing selected) lights its object up in Layers.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn a_wall_picked_with_y_lights_up_its_object_in_layers() {
    let mut h = harness(&svg(r##"<path id="bar_satin" fill="#123456" d="M20 20 L40 20 L40 70 L20 70 Z"/>"##));
    layers_in_front(&mut h);
    wait_for_rows(&mut h);
    key(&mut h, Key::Y);
    assert_eq!(h.state().tool, Tool::Split);
    let (lo, hi) = bounds(&h, 0);
    let y = (lo.y + hi.y) / 2.0;
    click(&mut h, P::new(lo.x, y));
    click(&mut h, P::new(hi.x, y));
    click(&mut h, P::new(lo.x + (hi.x - lo.x) * 0.4, y));
    assert!(h.state().view_tools.split_pick.is_some(), "the wall picked: {}", h.state().status);
    h.run_steps(2);
    assert!(h.state().layers_lit().contains(&0));
    assert_row_lit(&h, &name(&h, 0), "wall picked with Y");
}

// ---------------------------------------------------------------------------
// The Sequence list (in front of Layers to begin with)

/// The Sequence list, many objects: one clicked on the canvas whose row is
/// scrolled out of view — scrolled to, lit.
#[test]
fn a_canvas_click_lights_up_a_row_scrolled_far_off_in_sequence() {
    let mut h = harness(&grid_svg(false, false));
    sequence_in_front(&mut h);
    wait_for_rows(&mut h);
    key(&mut h, Key::V);
    let n = h.state().doc.shapes.len();
    let target = (0..n).rev().find(|&i| rows(&h, &name(&h, i)).is_empty()).expect("a row out of view");
    { let q = mid(&h, target); click(&mut h, q); }
    assert_eq!(sel(&h), vec![target]);
    h.run_steps(2);
    assert_row_lit(&h, &name(&h, target), "Sequence, clicked on the canvas");
}

/// The Sequence list: a color block closed by its arrow, one of its
/// objects clicked on the canvas — the block opens and the row's lit.
#[test]
fn an_object_in_a_closed_color_block_clicked_on_the_canvas_lights_up_in_sequence() {
    let mut h = harness(&grid_svg(false, true));
    sequence_in_front(&mut h);
    wait_for_rows(&mut h);
    key(&mut h, Key::V);
    let n = h.state().doc.shapes.len();
    let names: Vec<String> = (0..n).map(|i| name(&h, i)).collect();
    // The top object row shown, and the block row above it.
    let (target, trect) = (0..n)
        .filter_map(|i| rows(&h, &names[i]).first().map(|r| (i, r.0)))
        .min_by(|a, b| a.1.top().total_cmp(&b.1.top()))
        .expect("object rows");
    let block = h
        .query_all_by_role(egui::accesskit::Role::ListItem)
        .map(|n| n.rect())
        .filter(|r| r.top() < trect.top() - 1.0 && (r.left() - trect.left()).abs() < 4.0)
        .max_by(|a, b| a.top().total_cmp(&b.top()))
        .expect("the block's row above it");
    click_px(&mut h, Pos2::new(block.left() + 47.0, block.center().y));
    assert!(rows(&h, &names[target]).is_empty(), "the block's arrow closed it");
    { let q = mid(&h, target); click(&mut h, q); }
    assert_eq!(sel(&h), vec![target]);
    h.run_steps(2);
    assert_row_lit(&h, &names[target], "an object in a closed color block");
}

// ---------------------------------------------------------------------------
// The Stitch panel

/// With an object selected (clicked on the canvas), its stitch type
/// changed by clicking Satin, then Run, in the Stitch panel; Cmd+Z steps
/// back one at a time. Two selected: a tile changes both.
#[test]
fn stitch_panel_tiles_change_what_is_selected_and_cmd_z_undoes() {
    let mut h = harness(&svg(
        r##"<rect id="bar_fill" x="20" y="20" width="20" height="50" fill="#c00000"/>
        <rect id="pad_fill" x="55" y="20" width="30" height="30" fill="#0000c0"/>"##,
    ));
    key(&mut h, Key::V);
    { let q = mid(&h, 0); click(&mut h, q); }
    assert_eq!(sel(&h), vec![0]);
    assert_eq!(kind(&h, 0), Kind::Fill);
    let at = tile(&h, "Satin");
    click_px(&mut h, at);
    assert_eq!(kind(&h, 0), Kind::Satin, "Satin clicked");
    let at = tile(&h, "Run");
    click_px(&mut h, at);
    assert_eq!(kind(&h, 0), Kind::Run, "Run clicked");
    assert_eq!(kind(&h, 1), Kind::Fill, "the other one isn't touched");
    undo(&mut h);
    assert_eq!(kind(&h, 0), Kind::Satin, "Cmd+Z: back to Satin");
    undo(&mut h);
    assert_eq!(kind(&h, 0), Kind::Fill, "Cmd+Z again: back to Fill");
    // Both selected (Shift-click on the canvas): Satin makes both satin.
    { let q = mid(&h, 0); click(&mut h, q); }
    let pad = mid(&h, 1);
    with_mods(&mut h, Modifiers::SHIFT, |h| click(h, pad));
    assert_eq!(sel(&h), vec![0, 1]);
    let at = tile(&h, "Satin");
    click_px(&mut h, at);
    assert_eq!((kind(&h, 0), kind(&h, 1)), (Kind::Satin, Kind::Satin), "a tile changes every one selected");
    let at = tile(&h, "Fill");
    click_px(&mut h, at);
    assert_eq!((kind(&h, 0), kind(&h, 1)), (Kind::Fill, Kind::Fill), "Fill clicked");
}

/// Her main way of working: split a shape with Shift+Y (or Y, then the
/// wall's Make it a cut), click one piece with the select tool (V, or
/// Shift+S), pick its stitch in the Stitch panel — just that piece
/// changes, the other keeps its stitch. On a fill, a satin and Don't
/// Stitch.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn split_then_click_a_piece_and_pick_its_stitch() {
    for kind_id in ["bar_fill", "bar_satin", "bar_skip"] {
        for way in ["Shift+Y", "Y + Make it a cut"] {
            for pick in ["V", "Shift+S"] {
                let what = format!("{kind_id} / {way} / {pick}");
                let mut h = harness(&svg(&format!(r##"<path id="{kind_id}" fill="#c00000" d="M30 20 L36 20 L36 70 L30 70 Z"/>"##)));
                let was = kind(&h, 0);
                let (lo, hi) = bounds(&h, 0);
                let y = (lo.y + hi.y) / 2.0;
                if way == "Shift+Y" {
                    h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
                } else {
                    h.key_press(Key::Y);
                }
                h.run_steps(2);
                click(&mut h, P::new(lo.x - 1.0, y));
                click(&mut h, P::new(hi.x + 1.0, y));
                if way != "Shift+Y" {
                    assert_eq!(h.state().doc.shapes.len(), 1, "{what}: a wall, not cut yet: {}", h.state().status);
                    click(&mut h, P::new((lo.x + hi.x) / 2.0, y));
                    h.get_by_label("Make it a cut").click();
                    h.run_steps(3);
                }
                assert_eq!(h.state().doc.shapes.len(), 2, "{what}: two pieces: {}", h.state().status);
                // The lower piece clicked with the select tool.
                if pick == "V" {
                    key(&mut h, Key::V);
                } else {
                    h.key_press_modifiers(Modifiers::SHIFT, Key::S);
                    h.run_steps(2);
                }
                let low = (0..2).max_by(|&a, &b| bounds(&h, a).1.y.total_cmp(&bounds(&h, b).1.y)).unwrap();
                let other = 1 - low;
                { let q = mid(&h, low); click(&mut h, q); }
                assert_eq!(sel(&h), vec![low], "{what}: just that piece selected: {}", h.state().status);
                let to = if was == Kind::Fill { "Satin" } else { "Fill" };
                let at = tile(&h, to);
                click_px(&mut h, at);
                let want = if to == "Satin" { Kind::Satin } else { Kind::Fill };
                assert_eq!(kind(&h, low), want, "{what}: that piece is {to} now");
                assert_eq!(kind(&h, other), was, "{what}: the other piece keeps its stitch");
            }
        }
    }
}

/// A machine-like outline (a beam across an A-frame, one object — the
/// kind of shape she splits): Shift+Y across one leg, then across the
/// beam; each piece then clicked with Shift+S and given its own stitch.
/// Three pieces, each its own stitch; nothing else changed.
#[test]
fn a_beam_on_an_a_frame_split_up_and_each_piece_given_its_own_stitch() {
    let d = "M10 30 L90 30 L90 36 L56 36 L64 80 L56 80 L50 46 L44 80 L36 80 L44 36 L10 36 Z";
    let mut h = harness(&svg(&format!(r##"<path id="frame_fill" fill="#c00000" d="{d}"/>"##)));
    let (lo, hi) = bounds(&h, 0);
    let at = |x: f64, y: f64| P::new(lo.x + (hi.x - lo.x) * (x - 10.0) / 80.0, lo.y + (hi.y - lo.y) * (y - 30.0) / 50.0);
    h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
    h.run_steps(2);
    // Across the left leg, low down (it's cut off).
    click(&mut h, at(37.2, 70.0));
    click(&mut h, at(46.4, 70.0));
    assert_eq!(h.state().doc.shapes.len(), 2, "the leg cut: {}", h.state().status);
    // Across the beam near its left end.
    let beam = (0..2).min_by(|&a, &b| bounds(&h, a).0.y.total_cmp(&bounds(&h, b).0.y)).unwrap();
    let _ = beam;
    click(&mut h, at(20.0, 29.6));
    click(&mut h, at(20.0, 36.4));
    assert_eq!(h.state().doc.shapes.len(), 3, "the beam cut: {}", h.state().status);
    // Each piece: Shift+S, click it, a stitch.
    h.key_press_modifiers(Modifiers::SHIFT, Key::S);
    h.run_steps(2);
    let foot = (0..3).max_by(|&a, &b| bounds(&h, a).1.y.total_cmp(&bounds(&h, b).1.y)).unwrap();
    let end = (0..3).min_by(|&a, &b| bounds(&h, a).1.x.total_cmp(&bounds(&h, b).1.x)).unwrap();
    assert_ne!(foot, end);
    let rest = 3 - foot - end;
    { let q = mid(&h, foot); click(&mut h, q); }
    assert_eq!(sel(&h), vec![foot], "the foot picked: {}", h.state().status);
    let t = tile(&h, "Satin");
    click_px(&mut h, t);
    { let q = mid(&h, end); click(&mut h, q); }
    assert_eq!(sel(&h), vec![end], "the beam's end picked: {}", h.state().status);
    let t = tile(&h, "Run");
    click_px(&mut h, t);
    assert_eq!(kind(&h, foot), Kind::Satin, "the foot is satin");
    assert_eq!(kind(&h, end), Kind::Run, "the beam's end is run");
    assert_eq!(kind(&h, rest), Kind::Fill, "the rest is still fill");
}
