//! The satin and cut tools, with real clicks, as Jordi uses them: the key
//! picks the tool, the pointer hovers, presses, drags and lets go on the
//! canvas, on a satin, a fill and Don't Stitch. Z (Angle Lines), O
//! (Manual), J (Join Pieces), W (Walking), X / Shift+X (Needle-Point Fit),
//! K (Knife), and the Rails − / + buttons. (N, Y, Shift+Y and Shift+S are
//! in `tool_matrix.rs`.)

#![cfg(test)]

use crate::app::{Studio, Tool};
use eframe::egui::{self, Key, Modifiers, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use zigzag::geom::P;
use zigzag::params::Kind;

// ------------------------------------------------------------- helpers

/// A narrow bar (6 mm by 40 mm): sewn as one satin column when it's a satin.
const BAR: &str = "M30 20 L36 20 L36 60 L30 60 Z";

/// The three kinds every tool is tried on: a fill, a satin, Don't Stitch.
const KINDS: [&str; 3] = ["bar_fill", "bar_satin", "bar_skip"];

fn shape_svg(id: &str, d: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="{id}" fill="#123456" fill-rule="evenodd" d="{d}"/>
    </svg>"##
    )
}

fn bar(id: &str) -> String {
    shape_svg(id, BAR)
}

/// Two bars in one object, far apart: a satin sewn in two pieces.
const TWO_BARS_SATIN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="bars_satin" fill="#123456" d="M10 10 L14 10 L14 40 L10 40 Z M60 10 L64 10 L64 40 L60 40 Z"/>
    </svg>"##;

/// Two fills, separate objects, far apart (the thread is cut between them).
const TWO_FILLS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="a_fill" fill="#123456" d="M10 20 L20 20 L20 40 L10 40 Z"/>
      <path id="b_fill" fill="#123456" d="M70 20 L80 20 L80 40 L70 40 Z"/>
    </svg>"##;

/// Two shapes side by side: `back` first, then a fill in front. `gap` mm
/// between them (below 0: they overlap by that much).
fn pair_svg(back: &str, gap: f64) -> String {
    let x = 30.0 + gap;
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="{back}" fill="#c00000" d="M10 30 L30 30 L30 50 L10 50 Z"/>
      <path id="front_fill" fill="#0000c0" d="M{x} 30 L{x2} 30 L{x2} 50 L{x} 50 Z"/>
    </svg>"##,
        x2 = x + 20.0
    )
}

fn harness_sized(src: &str, size: Vec2) -> Harness<'static, Studio> {
    let doc = zigzag::document::Document::from_svg(src, "t", None).unwrap();
    let mut h = Harness::builder()
        .with_size(size)
        .build_ui_state(|ui, s: &mut Studio| s.frame(ui), Studio::with_file(None, None));
    h.state_mut().set_document(doc);
    h.run_steps(3);
    settle(&mut h);
    h
}

fn harness(src: &str) -> Harness<'static, Studio> {
    harness_sized(src, Vec2::new(1200.0, 800.0))
}

/// Wait for the plan (the rails and pieces show once it's done).
fn settle(h: &mut Harness<'_, Studio>) {
    for _ in 0..300 {
        h.run_steps(1);
        let s = h.state();
        if !s.dirty && !s.planner.pending {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.run_steps(2);
}

fn screen(h: &Harness<'_, Studio>, q: P) -> egui::Pos2 {
    h.state().view.to_screen(h.state().canvas_rect, q)
}

/// Screen points per design unit.
fn px(h: &Harness<'_, Studio>) -> f64 {
    h.state().view.scale as f64 / 10.0
}

fn click_px(h: &mut Harness<'_, Studio>, at: egui::Pos2) {
    h.hover_at(at);
    h.run_steps(1);
    h.drag_at(at);
    h.run_steps(1);
    h.drop_at(at);
    h.run_steps(2);
    // (What the click did, shown when a test fails.)
    let s = h.state();
    println!(
        "click at {at:?}: under the pointer {:?}, tool {:?}, sel {:?}, shapes {}, undo {} | {}",
        h.ctx.layer_id_at(at),
        s.tool,
        s.sel_indices(),
        s.doc.shapes.len(),
        s.undo.len(),
        s.status
    );
}

fn click(h: &mut Harness<'_, Studio>, q: P) {
    let at = screen(h, q);
    click_px(h, at);
}

/// Option-click: the modifier held (as the keyboard says it) and on the
/// press itself.
fn alt_click(h: &mut Harness<'_, Studio>, q: P) {
    let at = screen(h, q);
    h.hover_at(at);
    h.run_steps(1);
    h.event(egui::Event::ModifiersChanged(Modifiers::ALT));
    h.run_steps(1);
    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::ALT });
    h.run_steps(1);
    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::ALT });
    h.run_steps(1);
    h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(2);
}

/// Press at the first point, drag through the others (in small steps),
/// let go at the last.
fn drag_path(h: &mut Harness<'_, Studio>, path: &[P]) {
    let from = screen(h, path[0]);
    h.hover_at(from);
    h.run_steps(1);
    h.drag_at(from);
    h.run_steps(1);
    for w in path.windows(2) {
        for k in 1..=6 {
            let at = screen(h, w[0].lerp(w[1], k as f64 / 6.0));
            h.hover_at(at);
            h.run_steps(1);
        }
    }
    let to = screen(h, path[path.len() - 1]);
    h.drop_at(to);
    h.run_steps(3);
}

/// Press on a point on screen and drag it `by` (screen points), in steps.
fn drag_px(h: &mut Harness<'_, Studio>, from: egui::Pos2, by: Vec2) {
    h.hover_at(from);
    h.run_steps(1);
    println!("drag from {from:?}: under the pointer {:?}, tool {:?}, over an angle line {}", h.ctx.layer_id_at(from), h.state().tool, h.state().view_tools.over_rung);
    h.drag_at(from);
    h.run_steps(1);
    for k in 1..=4 {
        h.hover_at(from + by * (k as f32 / 4.0));
        h.run_steps(1);
    }
    h.drop_at(from + by);
    h.run_steps(3);
}

fn esc(h: &mut Harness<'_, Studio>) {
    h.key_press(Key::Escape);
    h.run_steps(2);
}

fn key(h: &mut Harness<'_, Studio>, k: Key) {
    h.key_press(k);
    h.run_steps(2);
}

fn shift_key(h: &mut Harness<'_, Studio>, k: Key) {
    h.key_press_modifiers(Modifiers::SHIFT, k);
    h.run_steps(2);
}

fn undo(h: &mut Harness<'_, Studio>) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
    settle(h);
}

fn bounds(h: &Harness<'_, Studio>, i: usize) -> (P, P) {
    crate::pieces::tests::bounds(h.state(), i)
}

fn mid(h: &Harness<'_, Studio>, i: usize) -> P {
    let (lo, hi) = bounds(h, i);
    (lo + hi) * 0.5
}

/// A point at fractions of object `i`'s box.
fn at_frac(h: &Harness<'_, Studio>, i: usize, fx: f64, fy: f64) -> P {
    let (lo, hi) = bounds(h, i);
    P::new(lo.x + (hi.x - lo.x) * fx, lo.y + (hi.y - lo.y) * fy)
}

fn kind_of(h: &Harness<'_, Studio>, i: usize) -> Option<Kind> {
    h.state().doc.shapes[i].params.kind
}

/// How many objects are satins built by hand (with rails).
fn by_hand(h: &Harness<'_, Studio>) -> usize {
    h.state().doc.shapes.iter().filter(|s| s.params.rails.is_some()).count()
}

fn columns_of(h: &Harness<'_, Studio>, i: usize) -> usize {
    h.state().design.satin_columns.iter().filter(|c| c.0 == i).count()
}

/// A hand-built satin's angle lines (each end).
fn hand_rungs(h: &Harness<'_, Studio>, j: usize) -> Vec<(P, P)> {
    let s = h.state();
    let path = s.doc.edit_path(j).unwrap();
    let (ra, rb) = s.doc.shapes[j].params.rails.unwrap();
    let (ra, rb) = (ra as usize - 1, rb as usize - 1);
    (0..path.len())
        .filter(|&k| k != ra && k != rb && path[k].anchors.len() >= 2)
        .map(|k| (path[k].anchors[0].p, path[k].anchors[path[k].anchors.len() - 1].p))
        .collect()
}

/// A point halfway along a hand-built satin's first rail (its middle
/// stretch).
fn hand_rail_mid(h: &Harness<'_, Studio>, j: usize) -> P {
    let s = h.state();
    let path = s.doc.edit_path(j).unwrap();
    let (ra, _) = s.doc.shapes[j].params.rails.unwrap();
    let a = &path[ra as usize - 1].anchors;
    assert!(a.len() >= 2, "a rail of two points or more");
    let k = (a.len() / 2).max(1);
    a[k - 1].p.lerp(a[k].p, 0.5)
}

/// Bar object 0 taken over by hand (as O does), selected or not: its index.
fn hand_built(h: &mut Harness<'_, Studio>, selected: bool) -> usize {
    let mut j = 0;
    h.state_mut()
        .structural(|d| {
            j = d.manual_piece(0, 0)?;
            Ok(())
        })
        .unwrap();
    if selected {
        h.state_mut().set_selection(&[j]);
    } else {
        h.state_mut().set_selection(&[]);
    }
    h.run_steps(2);
    settle(h);
    j
}

/// The x overlap of two objects' boxes (below 0: the gap between them).
fn x_overlap(h: &Harness<'_, Studio>, a: usize, b: usize) -> f64 {
    let (la, ha) = bounds(h, a);
    let (lb, hb) = bounds(h, b);
    ha.x.min(hb.x) - la.x.max(lb.x)
}

/// The pointer off to the canvas's corner (so a key isn't taken by what's
/// under it).
fn pointer_away(h: &mut Harness<'_, Studio>) {
    let at = h.state().canvas_rect.left_top() + Vec2::new(5.0, 5.0);
    h.hover_at(at);
    h.run_steps(1);
}

// ------------------------------------------------------- picking by key

/// Each tool's key picks it, from the arrow, on every kind of shape; a
/// satin tool's key pressed again puts it down; Escape with nothing half
/// done leaves it.
#[test]
fn each_tools_key_picks_it_and_escape_or_the_key_again_puts_it_down() {
    for kind in KINDS {
        for (k, tool) in [
            (Key::Z, Tool::AngleLines),
            (Key::O, Tool::Manual),
            (Key::J, Tool::JoinPieces),
            (Key::W, Tool::Walk),
            (Key::X, Tool::NeedleFit),
            (Key::K, Tool::Knife),
        ] {
            let what = format!("{k:?} on {kind}");
            let mut h = harness(&bar(kind));
            key(&mut h, k);
            assert_eq!(h.state().tool, tool, "{what}: picked");
            esc(&mut h);
            assert_eq!(h.state().tool, Tool::Select, "{what}: Escape with nothing half done leaves it");
            if matches!(tool, Tool::AngleLines | Tool::Manual | Tool::JoinPieces | Tool::NeedleFit) {
                key(&mut h, k);
                assert_eq!(h.state().tool, tool, "{what}");
                key(&mut h, k);
                assert_eq!(h.state().tool, Tool::Select, "{what}: the key again puts it down");
            }
        }
    }
}

/// X is overlaps (trim), Shift+X gaps (close).
#[test]
fn x_trims_and_shift_x_closes_gaps() {
    let mut h = harness(&bar("bar_fill"));
    key(&mut h, Key::X);
    assert_eq!(h.state().tool, Tool::NeedleFit);
    assert!(!h.state().view_tools.fit_gap_mode, "X: overlaps");
    esc(&mut h);
    shift_key(&mut h, Key::X);
    assert_eq!(h.state().tool, Tool::NeedleFit);
    assert!(h.state().view_tools.fit_gap_mode, "Shift+X: gaps");
    esc(&mut h);
    key(&mut h, Key::X);
    assert!(!h.state().view_tools.fit_gap_mode, "X after Shift+X: overlaps again");
}

// ------------------------------------------------------- Z: Angle Lines

/// Z on an automatic satin, selected: a click on its pink rail adds an
/// angle line (that column taken over by hand); Cmd+Z takes it back.
#[test]
fn z_click_on_a_selected_automatic_satins_rail_adds_an_angle_line() {
    let mut h = harness(&bar("bar_satin"));
    h.state_mut().set_selection(&[0]);
    h.run_steps(1);
    key(&mut h, Key::Z);
    settle(&mut h);
    let info = h.state().satin_info_shown(0).expect("planned: the rails show");
    let rail = info.rails[0].0.clone();
    assert!(rail.len() >= 2);
    let on_rail = rail[rail.len() / 2];
    let undos = h.state().undo.len();
    click(&mut h, on_rail);
    assert_eq!(h.state().undo.len(), undos + 1, "one step: {}", h.state().status);
    assert_eq!(by_hand(&h), 1, "that column is by hand now: {}", h.state().status);
    undo(&mut h);
    assert_eq!(by_hand(&h), 0, "Cmd+Z: automatic again");
    assert_eq!(h.state().doc.shapes.len(), 1);
}

/// Z on an automatic satin, not selected (no selecting first): a click
/// just inside its rail adds an angle line.
#[test]
fn z_click_just_inside_an_unselected_automatic_satins_rail_adds_an_angle_line() {
    let mut h = harness(&bar("bar_satin"));
    key(&mut h, Key::Z);
    settle(&mut h);
    let info = h.state().satin_info_shown(0).expect("planned");
    let rail = info.rails[0].0.clone();
    let q = rail[rail.len() / 2];
    let c = mid(&h, 0);
    let d = c - q;
    let inward = q + d * ((3.0 / px(&h)) / d.len());
    let undos = h.state().undo.len();
    click(&mut h, inward);
    assert_eq!(h.state().undo.len(), undos + 1, "{}", h.state().status);
    assert_eq!(by_hand(&h), 1, "{}", h.state().status);
}

/// Z on an unselected automatic satin: a click a couple of points outside
/// its pink rail (well within reach of it, as Y's lines allow) adds an
/// angle line too.
#[test]
fn z_click_just_outside_an_unselected_automatic_satins_rail_adds_an_angle_line() {
    let mut h = harness(&bar("bar_satin"));
    key(&mut h, Key::Z);
    settle(&mut h);
    let info = h.state().satin_info_shown(0).expect("planned");
    let rail = info.rails[0].0.clone();
    let q = rail[rail.len() / 2];
    let c = mid(&h, 0);
    let d = q - c;
    let outward = q + d * ((2.0 / px(&h)) / d.len());
    let undos = h.state().undo.len();
    click(&mut h, outward);
    assert_eq!(h.state().undo.len(), undos + 1, "{}", h.state().status);
    assert_eq!(by_hand(&h), 1, "{}", h.state().status);
}

/// Z on an automatic satin: an angle line's purple end dragged along its
/// rail tilts it (that column by hand, one step).
#[test]
fn z_drag_an_automatic_satins_angle_line_end_tilts_it() {
    let mut h = harness(&bar("bar_satin"));
    h.state_mut().set_selection(&[0]);
    h.run_steps(1);
    key(&mut h, Key::Z);
    settle(&mut h);
    let info = h.state().satin_info_shown(0).expect("planned");
    let (a, _) = *info.rungs.get(info.rungs.len() / 2).expect("angle lines shown");
    let undos = h.state().undo.len();
    let from = screen(&h, a);
    drag_px(&mut h, from, Vec2::new(0.0, 24.0));
    assert_eq!(h.state().undo.len(), undos + 1, "the angle line moved: {}", h.state().status);
    assert_eq!(by_hand(&h), 1);
}

/// Z on a satin built by hand, selected: a click on a rail adds an angle
/// line; Option-click an angle line takes it away; a dot dragged along
/// its rail moves it. Cmd+Z undoes each.
#[test]
fn z_on_a_hand_built_satin_click_adds_alt_click_removes_drag_moves() {
    let mut h = harness(&bar("bar_satin"));
    let j = hand_built(&mut h, true);
    key(&mut h, Key::Z);
    let n0 = hand_rungs(&h, j).len();
    // Click the rail.
    let q = hand_rail_mid(&h, j);
    click(&mut h, q);
    let j = (0..h.state().doc.shapes.len()).find(|&k| h.state().doc.shapes[k].params.rails.is_some()).unwrap();
    assert_eq!(hand_rungs(&h, j).len(), n0 + 1, "click a rail: a line added: {}", h.state().status);
    undo(&mut h);
    let j = (0..h.state().doc.shapes.len()).find(|&k| h.state().doc.shapes[k].params.rails.is_some()).unwrap();
    assert_eq!(hand_rungs(&h, j).len(), n0, "Cmd+Z takes it back");
    h.state_mut().set_selection(&[j]);
    h.run_steps(2);
    // Option-click an angle line's middle: gone.
    let rungs = hand_rungs(&h, j);
    assert!(!rungs.is_empty(), "a hand-built satin has angle lines");
    let (a, b) = rungs[rungs.len() / 2];
    alt_click(&mut h, a.lerp(b, 0.5));
    let j = h.state().sel_index().unwrap_or(j);
    assert_eq!(hand_rungs(&h, j).len(), rungs.len() - 1, "Option-click: taken away: {}", h.state().status);
    // Drag a dot along its rail.
    let rungs = hand_rungs(&h, j);
    let (a, _) = rungs[rungs.len() / 2];
    let undos = h.state().undo.len();
    let from = screen(&h, a);
    drag_px(&mut h, from, Vec2::new(0.0, 20.0));
    assert_eq!(h.state().undo.len(), undos + 1, "dragged: {}", h.state().status);
    let j = h.state().sel_index().unwrap_or(j);
    assert!(
        !hand_rungs(&h, j).iter().any(|&(p, q)| p.dist(a) < 0.5 || q.dist(a) < 0.5),
        "the dot isn't where it was"
    );
}

/// Z on a satin built by hand that isn't selected: a click on its rail
/// adds an angle line (no selecting first).
#[test]
fn z_on_an_unselected_hand_built_satin_click_on_rail_adds_a_line() {
    let mut h = harness(&bar("bar_satin"));
    let j = hand_built(&mut h, false);
    key(&mut h, Key::Z);
    let n0 = hand_rungs(&h, j).len();
    let q = hand_rail_mid(&h, j);
    click(&mut h, q);
    let j = (0..h.state().doc.shapes.len()).find(|&k| h.state().doc.shapes[k].params.rails.is_some()).unwrap();
    assert_eq!(hand_rungs(&h, j).len(), n0 + 1, "{}", h.state().status);
}

/// Z on a fill or Don't Stitch: nothing changes, nothing breaks.
#[test]
fn z_on_a_fill_or_dont_stitch_changes_nothing() {
    for kind in ["bar_fill", "bar_skip"] {
        let mut h = harness(&bar(kind));
        key(&mut h, Key::Z);
        let (lo, hi) = bounds(&h, 0);
        let undos = h.state().undo.len();
        click(&mut h, P::new(lo.x, (lo.y + hi.y) / 2.0));
        let q = mid(&h, 0);
        click(&mut h, q);
        assert_eq!(h.state().undo.len(), undos, "{kind}");
        assert_eq!(h.state().doc.shapes.len(), 1, "{kind}");
        let want = if kind == "bar_fill" { Kind::Fill } else { Kind::Skip };
        assert_eq!(kind_of(&h, 0), Some(want), "{kind}");
    }
}

// ----------------------------------------------------------- O: Manual

/// O: a satin sewn in two pieces — a click on a piece (its line, start to
/// end) makes it a satin of its own, by hand, selected; the rest stays
/// automatic. Cmd+Z takes it back.
#[test]
fn o_click_a_piece_takes_it_over_by_hand() {
    let mut h = harness(TWO_BARS_SATIN);
    assert!(columns_of(&h, 0) >= 2, "two pieces");
    key(&mut h, Key::O);
    settle(&mut h);
    let d = &h.state().design;
    let e = d.satin_columns.iter().position(|c| c.0 == 0).unwrap();
    let (a, b) = d.column_ends[e];
    let n = h.state().doc.shapes.len();
    click(&mut h, a.lerp(b, 0.5));
    assert_eq!(h.state().doc.shapes.len(), n + 1, "a satin of its own: {}", h.state().status);
    assert_eq!(by_hand(&h), 1);
    let sel = h.state().sel_index().expect("the new satin selected");
    assert!(h.state().doc.shapes[sel].params.rails.is_some(), "selected: the hand-built one");
    undo(&mut h);
    assert_eq!(h.state().doc.shapes.len(), n);
    assert_eq!(by_hand(&h), 0);
}

/// O on a plain one-piece satin (a bar): a click on it takes it over by
/// hand too ("Take one piece of an automatic satin over by hand").
#[test]
fn o_click_a_one_piece_satin_takes_it_over() {
    let mut h = harness(&bar("bar_satin"));
    key(&mut h, Key::O);
    settle(&mut h);
    let q = mid(&h, 0);
    click(&mut h, q);
    assert_eq!(by_hand(&h), 1, "taken over by hand: {}", h.state().status);
}

/// O on a fill or Don't Stitch: nothing changes; Escape leaves O.
#[test]
fn o_on_a_fill_or_dont_stitch_changes_nothing() {
    for kind in ["bar_fill", "bar_skip"] {
        let mut h = harness(&bar(kind));
        key(&mut h, Key::O);
        let q = mid(&h, 0);
        click(&mut h, q);
        assert_eq!(h.state().doc.shapes.len(), 1, "{kind}");
        assert_eq!(by_hand(&h), 0, "{kind}");
        esc(&mut h);
        assert_eq!(h.state().tool, Tool::Select, "{kind}");
    }
}

// ------------------------------------------------------ J: Join Pieces

/// A bar satin cut in two pieces by a Y wall across its middle (real clicks).
fn satin_in_two(h: &mut Harness<'_, Studio>) {
    key(h, Key::Y);
    let (lo, hi) = bounds(h, 0);
    let y = (lo.y + hi.y) / 2.0;
    click(h, P::new(lo.x, y));
    click(h, P::new(hi.x, y));
    settle(h);
    assert!(columns_of(h, 0) >= 2, "sewn in two at the wall: {}", h.state().status);
    esc(h);
    esc(h);
    h.state_mut().set_selection(&[]);
    h.run_steps(2);
    settle(h);
}

/// J: click two pieces, then Return — fused into one satin, one step;
/// Cmd+Z takes it back.
#[test]
fn j_click_two_pieces_then_return_fuses_them() {
    let mut h = harness(&bar("bar_satin"));
    satin_in_two(&mut h);
    let cols = columns_of(&h, 0);
    key(&mut h, Key::J);
    assert_eq!(h.state().tool, Tool::JoinPieces);
    settle(&mut h);
    let q = at_frac(&h, 0, 0.5, 0.25);
    click(&mut h, q);
    assert_eq!(h.state().view_tools.join_pieces.len(), 1, "first piece picked: {}", h.state().status);
    let q = at_frac(&h, 0, 0.5, 0.75);
    click(&mut h, q);
    assert_eq!(h.state().view_tools.join_pieces.len(), 2, "second piece picked: {}", h.state().status);
    let undos = h.state().undo.len();
    pointer_away(&mut h);
    key(&mut h, Key::Enter);
    settle(&mut h);
    assert!(h.state().view_tools.join_pieces.is_empty(), "let go once done");
    assert_eq!(h.state().undo.len(), undos + 1, "one step: {}", h.state().status);
    assert!(!h.state().status.starts_with("Couldn't"), "{}", h.state().status);
    undo(&mut h);
    assert_eq!(columns_of(&h, 0), cols, "Cmd+Z: two pieces again");
}

/// J: click two pieces, then J again (as the glossary and the status bar
/// say) — fused, and still in J.
#[test]
fn j_click_two_pieces_then_j_again_fuses_them() {
    let mut h = harness(&bar("bar_satin"));
    satin_in_two(&mut h);
    key(&mut h, Key::J);
    settle(&mut h);
    let q = at_frac(&h, 0, 0.5, 0.25);
    click(&mut h, q);
    let q = at_frac(&h, 0, 0.5, 0.75);
    click(&mut h, q);
    assert_eq!(h.state().view_tools.join_pieces.len(), 2, "{}", h.state().status);
    let undos = h.state().undo.len();
    pointer_away(&mut h);
    key(&mut h, Key::J);
    assert_eq!(h.state().undo.len(), undos + 1, "J again fuses: {}", h.state().status);
    assert_eq!(h.state().tool, Tool::JoinPieces, "still J after fusing");
}

/// J: a piece picked; Escape lets go of it (still J); Escape again leaves J.
#[test]
fn j_escape_lets_go_then_leaves() {
    let mut h = harness(&bar("bar_satin"));
    satin_in_two(&mut h);
    key(&mut h, Key::J);
    settle(&mut h);
    let q = at_frac(&h, 0, 0.5, 0.25);
    click(&mut h, q);
    assert_eq!(h.state().view_tools.join_pieces.len(), 1, "{}", h.state().status);
    esc(&mut h);
    assert!(h.state().view_tools.join_pieces.is_empty(), "Escape lets go");
    assert_eq!(h.state().tool, Tool::JoinPieces, "still J after one Escape");
    esc(&mut h);
    assert_eq!(h.state().tool, Tool::Select, "Escape twice leaves J");
}

/// J on two fills (cut between): click each, Return — the first sews
/// straight on into the second, no cut.
#[test]
fn j_click_two_fills_then_return_sews_one_into_the_next() {
    let mut h = harness(TWO_FILLS);
    key(&mut h, Key::J);
    settle(&mut h);
    let sections = h.state().sections().len();
    assert!(sections >= 2, "cut between them: {sections}");
    let q = mid(&h, 0);
    click(&mut h, q);
    assert_eq!(h.state().view_tools.join_pick.1.len(), 1, "first picked: {}", h.state().status);
    let q = mid(&h, 1);
    click(&mut h, q);
    assert_eq!(h.state().view_tools.join_pick.1.len(), 2, "second picked: {}", h.state().status);
    pointer_away(&mut h);
    key(&mut h, Key::Enter);
    settle(&mut h);
    assert!(
        h.state().doc.shapes.iter().any(|s| matches!(s.params.join, Some(zigzag::params::Join::Run))),
        "sewn on, uncut: {}",
        h.state().status
    );
    assert!(h.state().sections().len() < sections, "one section fewer");
}

// ---------------------------------------------------------- W: Walking

/// W: click out a path ending inside the shape, W again — a walking path
/// (running stitches, uncut into what follows), still in W. On a satin, a
/// fill and Don't Stitch. Cmd+Z takes it back.
#[test]
fn w_click_out_a_path_then_w_again_makes_a_walking_path() {
    for kind in KINDS {
        let mut h = harness(&bar(kind));
        key(&mut h, Key::W);
        assert_eq!(h.state().tool, Tool::Walk, "{kind}");
        let (lo, hi) = bounds(&h, 0);
        let pts = [
            P::new(lo.x - 80.0, hi.y - 20.0),
            P::new(lo.x - 40.0, (lo.y + hi.y) / 2.0),
            at_frac(&h, 0, 0.5, 0.4),
        ];
        for (k, &q) in pts.iter().enumerate() {
            click(&mut h, q);
            assert_eq!(h.state().view_tools.walk.len(), k + 1, "{kind}: point {k}: {}", h.state().status);
        }
        let n = h.state().doc.shapes.len();
        pointer_away(&mut h);
        key(&mut h, Key::W);
        assert_eq!(h.state().doc.shapes.len(), n + 1, "{kind}: made: {}", h.state().status);
        assert!(h.state().view_tools.walk.is_empty(), "{kind}: let go");
        assert_eq!(h.state().tool, Tool::Walk, "{kind}: still W");
        let w = h.state().sel_index().expect("the walking path selected");
        assert_eq!(h.state().doc.shapes[w].params.walk, Some(true), "{kind}");
        assert_eq!(kind_of(&h, w), Some(Kind::Run), "{kind}: running stitches");
        undo(&mut h);
        assert_eq!(h.state().doc.shapes.len(), n, "{kind}: Cmd+Z");
    }
}

/// W: two points, then Return — made too. Backspace takes the last point
/// back.
#[test]
fn w_return_finishes_and_backspace_takes_a_point_back() {
    let mut h = harness(&bar("bar_satin"));
    key(&mut h, Key::W);
    let (lo, hi) = bounds(&h, 0);
    click(&mut h, P::new(lo.x - 60.0, hi.y));
    click(&mut h, P::new(lo.x - 30.0, lo.y));
    let q = at_frac(&h, 0, 0.5, 0.5);
    click(&mut h, q);
    assert_eq!(h.state().view_tools.walk.len(), 3);
    key(&mut h, Key::Backspace);
    assert_eq!(h.state().view_tools.walk.len(), 2, "Backspace: the last point back");
    let q = at_frac(&h, 0, 0.5, 0.5);
    click(&mut h, q);
    let n = h.state().doc.shapes.len();
    pointer_away(&mut h);
    key(&mut h, Key::Enter);
    assert_eq!(h.state().doc.shapes.len(), n + 1, "Return finishes: {}", h.state().status);
}

/// W: one point down, Escape lets go of it (still W); Escape again leaves W.
#[test]
fn w_escape_lets_go_then_leaves() {
    for kind in KINDS {
        let mut h = harness(&bar(kind));
        key(&mut h, Key::W);
        let q = mid(&h, 0);
        click(&mut h, q);
        assert_eq!(h.state().view_tools.walk.len(), 1, "{kind}");
        esc(&mut h);
        assert!(h.state().view_tools.walk.is_empty(), "{kind}: Escape lets go");
        assert_eq!(h.state().tool, Tool::Walk, "{kind}: still W after one Escape");
        esc(&mut h);
        assert_eq!(h.state().tool, Tool::Select, "{kind}: Escape twice leaves W");
        assert_eq!(h.state().doc.shapes.len(), 1, "{kind}: nothing made");
    }
}

// ----------------------------------------------- X: Needle-Point Fit

/// The loop round where object `a` and `b` meet (their meeting edge, with
/// some room above and below).
fn lasso_between(h: &Harness<'_, Studio>, a: usize, b: usize) -> Vec<P> {
    let (la, ha) = bounds(h, a);
    let (lb, _) = bounds(h, b);
    let (x0, x1) = (ha.x.min(lb.x) - 40.0, ha.x.max(lb.x) + 40.0);
    let (y0, y1) = (la.y - 30.0, ha.y + 30.0);
    vec![P::new(x0, y0), P::new(x1, y0), P::new(x1, y1), P::new(x0, y1), P::new(x0, y0 + 5.0)]
}

/// X: lasso where two shapes overlap, Delete — the back one trimmed to
/// where the front's needle points land (0.3 mm overlap kept). The back a
/// fill or a satin. Cmd+Z takes it back.
#[test]
fn x_lasso_an_overlap_then_delete_trims_it() {
    for back in ["back_fill", "back_satin"] {
        let mut h = harness(&pair_svg(back, -4.0));
        let before = x_overlap(&h, 0, 1);
        assert!(before > 30.0, "{back}: they overlap: {before}");
        key(&mut h, Key::X);
        let ring = lasso_between(&h, 0, 1);
        drag_path(&mut h, &ring);
        assert!(!h.state().view_tools.fit_area.is_empty(), "{back}: lassoed: {}", h.state().status);
        let undos = h.state().undo.len();
        pointer_away(&mut h);
        key(&mut h, Key::Delete);
        assert_eq!(h.state().undo.len(), undos + 1, "{back}: one step: {}", h.state().status);
        let after = x_overlap(&h, 0, 1);
        assert!(after < 8.0, "{back}: trimmed to about 0.3 mm overlap: {after}: {}", h.state().status);
        assert!(h.state().view_tools.fit_area.is_empty(), "{back}: let go once done");
        assert_eq!(h.state().tool, Tool::NeedleFit, "{back}: still X");
        undo(&mut h);
        assert!((x_overlap(&h, 0, 1) - before).abs() < 1.0, "{back}: Cmd+Z");
    }
}

/// Shift+X: lasso a small gap between two shapes, Return — the back one
/// grows across it.
#[test]
fn shift_x_lasso_a_gap_then_return_closes_it() {
    for back in ["back_fill", "back_satin"] {
        let mut h = harness(&pair_svg(back, 2.0));
        assert!(x_overlap(&h, 0, 1) < -15.0, "{back}: a gap");
        shift_key(&mut h, Key::X);
        let ring = lasso_between(&h, 0, 1);
        drag_path(&mut h, &ring);
        assert!(!h.state().view_tools.fit_area.is_empty(), "{back}: lassoed");
        assert!(h.state().view_tools.fit_close, "{back}: Shift+X: a gap");
        pointer_away(&mut h);
        key(&mut h, Key::Enter);
        assert!(x_overlap(&h, 0, 1) > -1.0, "{back}: closed: {}: {}", x_overlap(&h, 0, 1), h.state().status);
    }
}

/// X: a lasso drawn, Escape lets go of it (still X); Escape again leaves X.
#[test]
fn x_escape_lets_go_of_the_lasso_then_leaves() {
    let mut h = harness(&pair_svg("back_fill", -4.0));
    key(&mut h, Key::X);
    let ring = lasso_between(&h, 0, 1);
    drag_path(&mut h, &ring);
    assert!(!h.state().view_tools.fit_area.is_empty());
    esc(&mut h);
    assert!(h.state().view_tools.fit_area.is_empty(), "Escape lets go");
    assert_eq!(h.state().tool, Tool::NeedleFit, "still X after one Escape");
    esc(&mut h);
    assert_eq!(h.state().tool, Tool::Select, "Escape twice leaves X");
    assert!(x_overlap(&h, 0, 1) > 30.0, "nothing trimmed");
}

// ------------------------------------------------------------ K: Knife

/// K: a drag right across the shape cuts it in two, each sewn as it was
/// (a satin stays a satin, Don't Stitch stays Don't Stitch); the pieces
/// selected. Cmd+Z: whole again.
#[test]
fn k_drag_across_cuts_in_two_and_each_piece_keeps_its_stitch() {
    for kind in KINDS {
        let mut h = harness(&bar(kind));
        let was = kind_of(&h, 0);
        key(&mut h, Key::K);
        assert_eq!(h.state().tool, Tool::Knife, "{kind}");
        let (lo, hi) = bounds(&h, 0);
        let y = (lo.y + hi.y) / 2.0;
        drag_path(&mut h, &[P::new(lo.x - 40.0, y), P::new(hi.x + 40.0, y)]);
        assert_eq!(h.state().doc.shapes.len(), 2, "{kind}: in two: {}", h.state().status);
        assert_eq!(h.state().sel_indices().len(), 2, "{kind}: both selected");
        for i in 0..2 {
            assert_eq!(kind_of(&h, i), was, "{kind}: piece {i} sewn as it was");
        }
        undo(&mut h);
        assert_eq!(h.state().doc.shapes.len(), 1, "{kind}: Cmd+Z");
        assert_eq!(kind_of(&h, 0), was, "{kind}");
    }
}

/// K: a drag that goes into the shape and stops cuts nothing, and makes
/// no step.
#[test]
fn k_drag_not_across_cuts_nothing() {
    for kind in KINDS {
        let mut h = harness(&bar(kind));
        key(&mut h, Key::K);
        let (lo, hi) = bounds(&h, 0);
        let y = (lo.y + hi.y) / 2.0;
        let undos = h.state().undo.len();
        drag_path(&mut h, &[P::new(lo.x - 40.0, y), P::new((lo.x + hi.x) / 2.0, y)]);
        assert_eq!(h.state().doc.shapes.len(), 1, "{kind}");
        assert_eq!(h.state().undo.len(), undos, "{kind}: no step");
    }
}

/// K: Escape part way through a drag calls the cut off (still K); Escape
/// with nothing under way leaves K.
#[test]
fn k_escape_calls_off_a_cut_then_leaves() {
    let mut h = harness(&bar("bar_satin"));
    key(&mut h, Key::K);
    let (lo, hi) = bounds(&h, 0);
    let y = (lo.y + hi.y) / 2.0;
    let (a, b) = (screen(&h, P::new(lo.x - 40.0, y)), screen(&h, P::new((lo.x + hi.x) / 2.0, y)));
    h.hover_at(a);
    h.run_steps(1);
    h.drag_at(a);
    h.run_steps(1);
    h.hover_at(b);
    h.run_steps(1);
    assert!(h.state().view_tools.build.dragging(), "a cut under way");
    h.key_press(Key::Escape);
    h.run_steps(1);
    assert!(!h.state().view_tools.build.dragging(), "Escape calls it off");
    assert_eq!(h.state().tool, Tool::Knife, "still K");
    h.drop_at(screen(&h, P::new(hi.x + 40.0, y)));
    h.run_steps(2);
    assert_eq!(h.state().doc.shapes.len(), 1, "nothing cut");
    esc(&mut h);
    assert_eq!(h.state().tool, Tool::Select, "Escape again leaves K");
}

// --------------------------------------------------- Rails − / + buttons

/// The "+" button on the row labelled `row` in the Stitch panel.
fn row_button(h: &Harness<'_, Studio>, row: &str, label: &str) -> egui::Pos2 {
    let rows: Vec<egui::Rect> = h.query_all_by_label(row).map(|n| n.rect()).collect();
    assert!(!rows.is_empty(), "a {row} row in the Stitch panel");
    h.query_all_by_label(label)
        .map(|n| n.rect())
        .filter(|r| rows.iter().any(|l| (r.center().y - l.center().y).abs() < 8.0 && r.left() > l.left()))
        .min_by(|a, b| a.left().total_cmp(&b.left()))
        .unwrap_or_else(|| panic!("a {label} button on the {row} row"))
        .center()
}

/// Rails + on an automatic satin (selected): 0.2 mm wider (0.1 each side);
/// Rails −: back. Each one step.
#[test]
fn rails_plus_and_minus_widen_an_automatic_satin() {
    let mut h = harness_sized(&bar("bar_satin"), Vec2::new(1400.0, 1500.0));
    h.state_mut().set_selection(&[0]);
    h.run_steps(4);
    let w = |h: &Harness<'_, Studio>| {
        let (lo, hi) = bounds(h, 0);
        hi.x - lo.x
    };
    let w0 = w(&h);
    let undos = h.state().undo.len();
    let plus = row_button(&h, "Rails", "+");
    click_px(&mut h, plus);
    h.run_steps(2);
    assert_eq!(h.state().undo.len(), undos + 1, "one step: {}", h.state().status);
    assert!((w(&h) - w0 - 2.0).abs() < 0.6, "0.2 mm wider: {} for {w0}", w(&h));
    let minus = row_button(&h, "Rails", "\u{2212}");
    click_px(&mut h, minus);
    h.run_steps(2);
    assert!((w(&h) - w0).abs() < 0.6, "back: {} for {w0}", w(&h));
}

/// Width on an automatic satin (her 5:35 pm ask): the box is the satin's
/// real width rail to rail (not a step amount); + moves the rails 0.2 mm.
#[test]
fn width_plus_on_an_automatic_satin_moves_its_rails() {
    let mut h = harness_sized(&bar("bar_satin"), Vec2::new(1400.0, 1500.0));
    h.state_mut().set_selection(&[0]);
    h.run_steps(4);
    let w = |h: &Harness<'_, Studio>| {
        let (lo, hi) = bounds(h, 0);
        hi.x - lo.x
    };
    let w0 = w(&h);
    let plus = row_button(&h, "Width", "+");
    click_px(&mut h, plus);
    h.run_steps(2);
    assert!((w(&h) - w0 - 2.0).abs() < 0.6, "0.2 mm wider: {} for {w0}: {}", w(&h), h.state().status);
    let minus = row_button(&h, "Width", "\u{2212}");
    click_px(&mut h, minus);
    h.run_steps(2);
    assert!((w(&h) - w0).abs() < 0.6, "back: {} for {w0}", w(&h));
}

/// Width + on a satin built by hand (selected): its rails 0.2 mm apart more.
#[test]
fn rails_plus_widens_a_hand_built_satin() {
    let mut h = harness_sized(&bar("bar_satin"), Vec2::new(1400.0, 1500.0));
    let j = hand_built(&mut h, true);
    h.run_steps(4);
    // Its width across (design units, 0.1 mm each).
    let rw = |h: &Harness<'_, Studio>, j: usize| {
        let (lo, hi) = bounds(h, j);
        hi.x - lo.x
    };
    let w0 = rw(&h, j);
    let plus = row_button(&h, "Width", "+");
    click_px(&mut h, plus);
    h.run_steps(2);
    let j = h.state().sel_index().unwrap_or(j);
    assert!((rw(&h, j) - w0 - 2.0).abs() < 0.6, "0.2 mm wider: {} for {w0}: {}", rw(&h, j), h.state().status);
}

/// Her O (octagon outside, octagon hole), Don't Stitch, ready for N.
const HER_O: &str = "M35 20 L65 20 L80 35 L80 65 L65 80 L35 80 L20 65 L20 35 Z M38 30 L62 30 L70 38 L70 62 L62 70 L38 70 L30 62 L30 38 Z";

/// Every stitch sewn is on the O (none off it, none across its hole).
fn stitches_on_the_o(h: &Harness<'_, Studio>) -> Result<usize, String> {
    let s = &h.state().doc.shapes[0];
    let zigzag::svg::Geometry::Fill { rings, rule } = &s.geometry else { return Err("no O".into()) };
    let near = |q: P| {
        rings.iter().any(|r| {
            (0..r.len()).any(|j| {
                let (u, v) = (r[j], r[(j + 1) % r.len()]);
                let e = v - u;
                let l2 = e.x * e.x + e.y * e.y;
                let t = if l2 > 0.0 { (((q - u).x * e.x + (q - u).y * e.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
                u.lerp(v, t).dist(q) < 6.0
            })
        })
    };
    let mut n = 0;
    for b in &h.state().design.blocks {
        for r in &b.runs {
            for w in r.pts.windows(2) {
                n += 1;
                for t in [0.0, 0.5, 1.0] {
                    let q = w[0].lerp(w[1], t);
                    if !zigzag::geom::point_inside(rings, *rule, q) && !near(q) {
                        return Err(format!("a stitch off the O: {:?} → {:?}", w[0], w[1]));
                    }
                }
            }
        }
    }
    Ok(n)
}

/// A point of her O, in the SVG's own numbers (the O spans 20 to 80).
fn o_at(h: &Harness<'_, Studio>, x: f64, y: f64) -> P {
    let (lo, hi) = bounds(h, 0);
    P::new(lo.x + (x - 20.0) / 60.0 * (hi.x - lo.x), lo.y + (y - 20.0) / 60.0 * (hi.y - lo.y))
}

fn o_rung(h: &mut Harness<'_, Studio>, a: (f64, f64), b: (f64, f64)) {
    let (p, q) = (o_at(h, a.0, a.1), o_at(h, b.0, b.1));
    click(h, p);
    {
        let v = &h.state().view_tools;
        println!("o_rung {a:?}: after 1st click rungs {} from {} closed-from {} | {}", v.scratch_rungs.len(), v.scratch_from.is_some(), v.close_from.is_some(), h.state().status);
        println!("   rungs {:?} hover {:?} pick {:?} over {} tool {:?} p {:?}", v.scratch_rungs, v.rung_hover, v.rung_pick, v.over_rung, h.state().tool, p);
    }
    click(h, q);
    {
        let v = &h.state().view_tools;
        println!("o_rung {a:?}: after 2nd click rungs {} from {} made {:?} | {}", v.scratch_rungs.len(), v.scratch_from.is_some(), v.scratch_made, h.state().status);
    }
}

/// N all the way round her O and back to the first angle line: closed,
/// no gap, every stitch on the O.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn n_all_the_way_round_an_o_closes_it_with_no_gap() {
    let mut h = harness(&shape_svg("o_skip", HER_O));
    h.state_mut().set_selection(&[0]);
    h.run_steps(2);
    key(&mut h, Key::N);
    settle(&mut h);
    o_rung(&mut h, (50.0, 20.0), (50.0, 30.0));
    o_rung(&mut h, (80.0, 50.0), (70.0, 50.0));
    o_rung(&mut h, (50.0, 80.0), (50.0, 70.0));
    o_rung(&mut h, (20.0, 50.0), (30.0, 50.0));
    o_rung(&mut h, (50.0, 20.0), (50.0, 30.0));
    settle(&mut h);
    let made = h.state().view_tools.scratch_made.and_then(|u| h.state().doc.shapes.iter().position(|s| s.uid == u));
    let m = made.unwrap_or_else(|| panic!("no satin: {}", h.state().status));
    let path = h.state().doc.edit_path(m).unwrap();
    assert!(path[0].closed && path[1].closed, "all the way round: a ring, no gap — {}", h.state().status);
    for _ in 0..3 {
        esc(&mut h);
    }
    settle(&mut h);
    let n = stitches_on_the_o(&h).unwrap_or_else(|e| panic!("{e}"));
    assert!(n > 50, "sewn: {n}");
    // Shift+Y across the ring (the satin selected): it opens there, one
    // satin; Shift+Y across it again: two.
    let uid = h.state().doc.shapes[m].uid;
    let count = |h: &Harness<'_, Studio>| h.state().doc.shapes.iter().filter(|s| s.params.rails.is_some()).count();
    for (k, (a, b)) in [((80.0, 45.0), (70.0, 45.0)), ((20.0, 55.0), (30.0, 55.0))].into_iter().enumerate() {
        let m = h.state().doc.shapes.iter().position(|s| s.uid == uid).unwrap_or(m);
        h.state_mut().set_tool(Tool::Select);
        h.run_steps(1);
        h.state_mut().set_selection(&[m]);
        h.run_steps(2);
        shift_key(&mut h, Key::Y);
        settle(&mut h);
        let (p, q) = (o_at(&h, a.0 + (a.0 - b.0) * 0.3, a.1), o_at(&h, b.0 - (a.0 - b.0) * 0.3, b.1));
        click(&mut h, p);
        click(&mut h, q);
        settle(&mut h);
        if k == 0 {
            let m = h.state().doc.shapes.iter().position(|s| s.uid == uid).expect("still there");
            let path = h.state().doc.edit_path(m).unwrap();
            assert!(!path[0].closed && !path[1].closed, "Shift+Y opened the ring: {}", h.state().status);
            assert_eq!(count(&h), 1, "one satin, opened: {}", h.state().status);
            assert!(h.state().status.starts_with("Ring opened"), "says it opened, not two: {}", h.state().status);
        } else {
            assert_eq!(count(&h), 2, "Shift+Y again: two satins: {}", h.state().status);
        }
        for _ in 0..3 {
            esc(&mut h);
        }
        settle(&mut h);
        stitches_on_the_o(&h).unwrap_or_else(|e| panic!("after Shift+Y {k}: {e}"));
    }
}

/// Her move: N most of the way round the O, Return, a second stroke over
/// the gap, then J: click each, Return — one satin, all the way round,
/// every stitch still between the rails (nothing across the hole).
#[test]
fn j_joining_two_n_strokes_round_an_o_stays_within_the_rails() {
    let mut h = harness(&shape_svg("o_skip", HER_O));
    h.state_mut().set_selection(&[0]);
    h.run_steps(2);
    key(&mut h, Key::N);
    settle(&mut h);
    o_rung(&mut h, (50.0, 20.0), (50.0, 30.0));
    o_rung(&mut h, (80.0, 50.0), (70.0, 50.0));
    o_rung(&mut h, (50.0, 80.0), (50.0, 70.0));
    o_rung(&mut h, (20.0, 50.0), (30.0, 50.0));
    pointer_away(&mut h);
    key(&mut h, Key::Enter);
    settle(&mut h);
    o_rung(&mut h, (20.0, 50.0), (30.0, 50.0));
    o_rung(&mut h, (50.0, 20.0), (50.0, 30.0));
    for _ in 0..3 {
        esc(&mut h);
    }
    settle(&mut h);
    let built: Vec<usize> = (0..h.state().doc.shapes.len()).filter(|&i| h.state().doc.shapes[i].params.rails.is_some()).collect();
    assert_eq!(built.len(), 2, "two strokes: {}", h.state().status);
    stitches_on_the_o(&h).unwrap_or_else(|e| panic!("before J: {e}"));
    key(&mut h, Key::J);
    settle(&mut h);
    let (p, q) = (o_at(&h, 75.0, 50.0), o_at(&h, 28.0, 33.0));
    click(&mut h, p);
    click(&mut h, q);
    assert_eq!(h.state().view_tools.join_pieces.len(), 2, "both picked: {}", h.state().status);
    pointer_away(&mut h);
    key(&mut h, Key::Enter);
    settle(&mut h);
    let built: Vec<usize> = (0..h.state().doc.shapes.len()).filter(|&i| h.state().doc.shapes[i].params.rails.is_some()).collect();
    assert_eq!(built.len(), 1, "one satin: {}", h.state().status);
    let path = h.state().doc.edit_path(built[0]).unwrap();
    assert!(path[0].closed && path[1].closed, "joined all the way round: a ring");
    let n = stitches_on_the_o(&h).unwrap_or_else(|e| panic!("after J: {e}"));
    assert!(n > 50, "sewn: {n}");
}

/// N round her O, then O (and the panel's Close the loop): a ring, every
/// stitch on the O. O outside N still picks Manual.
#[test]
fn n_round_an_o_then_the_o_key_closes_the_loop() {
    for by_button in [false, true] {
        let mut h = harness(&shape_svg("o_skip", HER_O));
        h.state_mut().set_selection(&[0]);
        h.run_steps(2);
        key(&mut h, Key::N);
        settle(&mut h);
        o_rung(&mut h, (50.0, 20.0), (50.0, 30.0));
        o_rung(&mut h, (80.0, 50.0), (70.0, 50.0));
        o_rung(&mut h, (50.0, 80.0), (50.0, 70.0));
        o_rung(&mut h, (20.0, 50.0), (30.0, 50.0));
        pointer_away(&mut h);
        if by_button {
            let at = h.query_by_label("Close the loop (O)").map(|n| n.rect().center()).expect("a Close the loop button in N");
            h.hover_at(at);
            h.run_steps(1);
            h.drag_at(at);
            h.run_steps(1);
            h.drop_at(at);
            h.run_steps(3);
        } else {
            key(&mut h, Key::O);
        }
        settle(&mut h);
        assert_eq!(h.state().tool, Tool::Rails, "still N");
        let m = h.state().view_tools.scratch_made.and_then(|u| h.state().doc.shapes.iter().position(|s| s.uid == u)).expect("a satin");
        let path = h.state().doc.edit_path(m).unwrap();
        assert!(path[0].closed && path[1].closed, "closed the loop (button {by_button}): {}", h.state().status);
        for _ in 0..3 {
            esc(&mut h);
        }
        settle(&mut h);
        stitches_on_the_o(&h).unwrap_or_else(|e| panic!("button {by_button}: {e}"));
    }
}

/// Her pump-jack head (Dec 5, by hand): an N satin built on a Don't
/// Stitch shape, selected; Shift+Y, one click on each rail — it's cut in
/// two there (never the shape beneath, never "click the tip").
#[test]
fn shift_y_rail_to_rail_on_a_selected_n_satin_cuts_it_in_two() {
    let mut h = harness(&shape_svg("o_skip", HER_O));
    h.state_mut().set_selection(&[0]);
    h.run_steps(2);
    key(&mut h, Key::N);
    settle(&mut h);
    o_rung(&mut h, (20.0, 40.0), (30.0, 40.0));
    o_rung(&mut h, (50.0, 20.0), (50.0, 30.0));
    o_rung(&mut h, (80.0, 40.0), (70.0, 40.0));
    pointer_away(&mut h);
    key(&mut h, Key::Enter);
    settle(&mut h);
    esc(&mut h);
    esc(&mut h);
    settle(&mut h);
    let built: Vec<usize> = (0..h.state().doc.shapes.len()).filter(|&i| h.state().doc.shapes[i].params.rails.is_some()).collect();
    assert_eq!(built.len(), 1, "one N satin: {}", h.state().status);
    let n0 = h.state().doc.shapes.len();
    h.state_mut().set_selection(&[built[0]]);
    h.run_steps(2);
    shift_key(&mut h, Key::Y);
    settle(&mut h);
    // Across the top-left chamfer, outer edge to inner edge.
    let (p, q) = (o_at(&h, 26.0, 29.0), o_at(&h, 33.0, 35.0));
    click(&mut h, p);
    click(&mut h, q);
    settle(&mut h);
    let now: Vec<usize> = (0..h.state().doc.shapes.len()).filter(|&i| h.state().doc.shapes[i].params.rails.is_some()).collect();
    assert_eq!(now.len(), 2, "cut in two: {} (objects {n0} → {})", h.state().status, h.state().doc.shapes.len());
}

/// Her pump jack's ground (5:45 pm hand test): Shift+Y point to point from
/// the outline to an inside corner (the tip of a hole), where the shape
/// goes on past it — the line is carried on to the edge and cuts it off.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn shift_y_to_an_inside_corner_carries_on_to_the_edge_and_cuts() {
    // A slab with a hole whose tip points down at y=40; solid to its right.
    let d = "M10 10 L90 10 L90 60 L10 60 Z M30 20 L70 20 L50 40 Z";
    let mut h = harness_sized(&shape_svg("ground", d), Vec2::new(1400.0, 1500.0));
    h.state_mut().set_selection(&[0]);
    h.run_steps(3);
    let (lo, hi) = bounds(&h, 0);
    let at = |x: f64, y: f64| P::new(lo.x + (x - 10.0) / 80.0 * (hi.x - lo.x), lo.y + (y - 10.0) / 50.0 * (hi.y - lo.y));
    shift_key(&mut h, Key::Y);
    h.run_steps(2);
    let before = h.state().doc.shapes.len();
    click(&mut h, at(10.0, 40.0));
    click(&mut h, at(50.0, 40.0));
    h.run_steps(2);
    assert!(h.state().doc.shapes.len() > before, "cut off: {}", h.state().status);
}

/// Her pump jack ground (6:20 pm): green walls at each junction (each leg's
/// two foot corners), each made a cut in turn: they wait pink until the
/// last one parts the shape, then it separates — legs and ground apart.
#[test]
fn junction_walls_made_cuts_one_by_one_separate_on_the_last() {
    // (An arch: two legs joined at the top, on a ground — no one foot
    // closes anything off, as on her jack.)
    let d = "M10 40 L20 40 L20 10 L80 10 L80 40 L90 40 L90 60 L10 60 Z M30 20 L30 40 L70 40 L70 20 Z";
    let mut h = harness_sized(&shape_svg("legs", d), Vec2::new(1400.0, 1500.0));
    h.run_steps(2);
    let (lo, hi) = bounds(&h, 0);
    let at = |x: f64, y: f64| P::new(lo.x + (x - 10.0) / 80.0 * (hi.x - lo.x), lo.y + (y - 10.0) / 50.0 * (hi.y - lo.y));
    let (w1, w2) = ((at(20.0, 40.0), at(30.0, 40.0)), (at(70.0, 40.0), at(80.0, 40.0)));
    h.state_mut().doc.add_split(0, w1.0, w1.1).unwrap();
    h.state_mut().doc.add_split(0, w2.0, w2.1).unwrap();
    let n0 = h.state().doc.shapes.len();
    let line1 = {
        let l = h.state().doc.shapes[0].params.splits.clone().unwrap()[0];
        (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0))
    };
    let first = h.state_mut().doc.wall_to_cut_or_wait(0, line1).unwrap();
    assert!(first.is_none(), "one junction alone doesn't part it: waits pink");
    assert_eq!(h.state().doc.shapes.len(), n0);
    assert_eq!(h.state().doc.waiting_pinks(0).len(), 1, "pink, waiting");
    let line2 = {
        let l = h.state().doc.shapes[0].params.splits.clone().unwrap()[0];
        (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0))
    };
    let made = h.state_mut().doc.wall_to_cut_or_wait(0, line2).unwrap().expect("the last one parts it");
    assert_eq!(made.len(), 2, "the arch and the ground");
}

/// Width typed in (her 6:29 pm hand test: 4.5 + Return did nothing): the
/// satin goes to that width.
#[test]
fn width_typed_into_the_box_sets_an_automatic_satin_width() {
    let mut h = harness_sized(&bar("bar_satin"), Vec2::new(1400.0, 1500.0));
    h.state_mut().set_selection(&[0]);
    h.run_steps(4);
    let w = |h: &Harness<'_, Studio>| {
        let (lo, hi) = bounds(h, 0);
        hi.x - lo.x
    };
    let w0 = w(&h);
    // The box: the Width row's value (between its − and +).
    let rows: Vec<egui::Rect> = h.query_all_by_label("Width").map(|n| n.rect()).collect();
    let row = *rows.first().expect("a Width row");
    let minus = row_button(&h, "Width", "\u{2212}");
    let plus = row_button(&h, "Width", "+");
    let box_at = egui::pos2((minus.x + plus.x) / 2.0, row.center().y);
    click_px(&mut h, box_at);
    h.run_steps(2);
    // (A click opens the box with its number picked: typing replaces it.)
    // (The box shows the satin's width rail to rail, not its box.)
    let shown = h.state().satin_info_shown(0).map(|i| i.mean_width).expect("its width");
    let target_mm = shown + 1.0;
    h.event(egui::Event::Text(format!("{target_mm:.1}")));
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert!((w(&h) - w0 - 10.0).abs() < 2.0, "1 mm wider when typed: {} for {w0}: {}", w(&h), h.state().status);
}

/// The same, the clicks a hair short of each corner point (as a hand
/// click lands, 6:43 pm on her pump jack): still separates on the last.
#[test]
fn junction_walls_a_hair_short_of_the_corners_still_separate() {
    let d = "M10 40 L20 40 L20 10 L80 10 L80 40 L90 40 L90 60 L10 60 Z M30 20 L30 40 L70 40 L70 20 Z";
    let mut h = harness_sized(&shape_svg("legs", d), Vec2::new(1400.0, 1500.0));
    h.run_steps(2);
    let (lo, hi) = bounds(&h, 0);
    let at = |x: f64, y: f64| P::new(lo.x + (x - 10.0) / 80.0 * (hi.x - lo.x), lo.y + (y - 10.0) / 50.0 * (hi.y - lo.y));
    h.state_mut().doc.add_split(0, at(20.6, 40.0), at(29.4, 40.0)).unwrap();
    h.state_mut().doc.add_split(0, at(70.6, 40.0), at(79.4, 40.0)).unwrap();
    let line = |h: &Harness<'_, Studio>| {
        let l = h.state().doc.shapes[0].params.splits.clone().unwrap()[0];
        (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0))
    };
    let l1 = line(&h);
    assert!(h.state_mut().doc.wall_to_cut_or_wait(0, l1).unwrap().is_none());
    let l2 = line(&h);
    let made = h.state_mut().doc.wall_to_cut_or_wait(0, l2).unwrap().expect("the last one parts it");
    assert_eq!(made.len(), 2, "the arch and the ground");
}

/// Build 81 by hand, 7:15 pm: selecting her pump jack made it grow every
/// frame (the Width box clamped its near-zero width up to 0.3 and that
/// counted as a typed change). Selecting any shape and leaving it selected
/// must never change its size.
#[test]
fn selecting_a_shape_never_changes_its_width() {
    for (name, d) in [
        ("thin", "M10 10 L90 10 L90 12 L10 12 Z"),
        ("legs", "M10 10 L30 10 L30 40 L50 40 L50 10 L70 10 L70 40 L90 40 L90 60 L10 60 Z"),
        ("slab", "M10 10 L90 10 L90 60 L10 60 Z"),
    ] {
        let mut h = harness_sized(&shape_svg(name, d), Vec2::new(1400.0, 1500.0));
        h.run_steps(2);
        let b0 = bounds(&h, 0);
        h.state_mut().set_selection(&[0]);
        h.run_steps(40);
        let b1 = bounds(&h, 0);
        assert!(
            (b1.0.x - b0.0.x).abs() < 0.01 && (b1.1.x - b0.1.x).abs() < 0.01
                && (b1.0.y - b0.0.y).abs() < 0.01 && (b1.1.y - b0.1.y).abs() < 0.01,
            "{name}: grew on its own while selected: {b0:?} -> {b1:?}: {}",
            h.state().status
        );
    }
}

/// Her pump jack, 7:36 pm: junction lines drawn corner to corner, where a
/// line only grazes its corner (the orange piece above, the ground going
/// on under it). The last pink must still part the ground off.
#[test]
fn junction_pinks_that_only_graze_their_corners_still_separate() {
    let d = "M10 10 L90 10 L90 60 L10 60 Z M15 15 L15 40 L30 40 L30 15 Z M45 42 L55 42 L50 25 Z M70 15 L70 40 L85 40 L85 15 Z";
    let mut h = harness_sized(&shape_svg("jack", d), Vec2::new(1400.0, 1500.0));
    h.run_steps(2);
    let (lo, hi) = bounds(&h, 0);
    let at = |x: f64, y: f64| P::new(lo.x + (x - 10.0) / 80.0 * (hi.x - lo.x), lo.y + (y - 10.0) / 50.0 * (hi.y - lo.y));
    let walls = [((10.0, 40.0), (15.0, 40.0)), ((30.0, 40.0), (45.0, 42.0)), ((55.0, 42.0), (70.0, 40.0)), ((85.0, 40.0), (90.0, 40.0))];
    for ((ax, ay), (bx, by)) in walls {
        h.state_mut().doc.add_split(0, at(ax, ay), at(bx, by)).unwrap();
    }
    let mut last = None;
    for n in 0..walls.len() {
        let l = h.state().doc.shapes[0].params.splits.clone().unwrap()[0];
        let line = (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0));
        let r = h.state_mut().doc.wall_to_cut_or_wait(0, line).unwrap();
        if n + 1 < walls.len() && let Some(made) = &r {
            let sizes: Vec<String> = made.iter().map(|&k| {
                let (a, b) = bounds(&h, k);
                format!("{:.0}x{:.0} at {:.0},{:.0}", (b.x - a.x) / (hi.x - lo.x) * 80.0, (b.y - a.y) / (hi.y - lo.y) * 50.0, 10.0 + (a.x - lo.x) / (hi.x - lo.x) * 80.0, 10.0 + (a.y - lo.y) / (hi.y - lo.y) * 50.0)
            }).collect();
            panic!("pink {n} should wait, but made {sizes:?}");
        }
        last = r;
    }
    assert_eq!(last.expect("the last pink parts it").len(), 2, "the ground and the rest");
}

/// Her white border on the last 0 (build 84 hand test): Shift+Y right
/// across one side of a ring said "Nothing cut". Now it waits, pink, and
/// the line across the other side parts the ring in two.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn shift_y_across_one_side_of_a_ring_waits_then_the_other_side_parts_it() {
    let d = "M10 10 L90 10 L90 60 L10 60 Z M20 20 L80 20 L80 50 L20 50 Z";
    let mut h = harness_sized(&shape_svg("border", d), Vec2::new(1400.0, 1500.0));
    h.state_mut().set_selection(&[0]);
    h.run_steps(3);
    let (lo, hi) = bounds(&h, 0);
    let at = |x: f64, y: f64| P::new(lo.x + (x - 10.0) / 80.0 * (hi.x - lo.x), lo.y + (y - 10.0) / 50.0 * (hi.y - lo.y));
    shift_key(&mut h, Key::Y);
    h.run_steps(2);
    let before = h.state().doc.shapes.len();
    // Left side: from off the ring into its hole.
    click(&mut h, at(5.0, 35.0));
    click(&mut h, at(25.0, 35.0));
    h.run_steps(2);
    assert_eq!(h.state().doc.shapes.len(), before, "one side alone: waits — {}", h.state().status);
    assert_eq!(h.state().doc.waiting_pinks(0).len(), 1, "pink, waiting: {}", h.state().status);
    // Right side.
    h.state_mut().set_selection(&[0]);
    h.run_steps(2);
    click(&mut h, at(95.0, 35.0));
    click(&mut h, at(75.0, 35.0));
    h.run_steps(2);
    assert_eq!(h.state().doc.shapes.len(), before + 1, "parted in two: {}", h.state().status);
}

/// Shift+Y in empty space beside a shape leaves no stray pink line.
#[test]
fn shift_y_off_the_shape_leaves_no_pink_line() {
    let d = "M10 10 L90 10 L90 60 L10 60 Z M20 20 L80 20 L80 50 L20 50 Z";
    let mut h = harness_sized(&shape_svg("border", d), Vec2::new(1400.0, 1500.0));
    h.state_mut().set_selection(&[0]);
    h.run_steps(3);
    let (lo, hi) = bounds(&h, 0);
    let at = |x: f64, y: f64| P::new(lo.x + (x - 10.0) / 80.0 * (hi.x - lo.x), lo.y + (y - 10.0) / 50.0 * (hi.y - lo.y));
    shift_key(&mut h, Key::Y);
    h.run_steps(2);
    // Inside the hole only.
    click(&mut h, at(30.0, 30.0));
    click(&mut h, at(60.0, 30.0));
    h.run_steps(2);
    assert_eq!(h.state().doc.waiting_pinks(0).len(), 0, "{}", h.state().status);
}

/// Her pump-jack head (Dec 6): a satin built with N, too wide; Shift+Y
/// down its length from past its end slices it in half lengthwise — two
/// narrower satins side by side. And a cut that does nothing changes
/// nothing.
#[test]
fn shift_y_end_to_end_on_an_n_satin_slices_it_in_half() {
    let mut h = harness(&shape_svg("head_skip", "M20 30 L80 30 L80 70 L20 70 Z"));
    let at = |h: &Harness<'_, Studio>, x: f64, y: f64| {
        let (lo, hi) = bounds(h, 0);
        P::new(lo.x + (x - 20.0) / 60.0 * (hi.x - lo.x), lo.y + (y - 30.0) / 40.0 * (hi.y - lo.y))
    };
    h.state_mut().set_selection(&[0]);
    h.run_steps(2);
    key(&mut h, Key::N);
    settle(&mut h);
    for (a, b) in [((25.0, 30.0), (25.0, 70.0)), ((75.0, 30.0), (75.0, 70.0))] {
        let (p, q) = (at(&h, a.0, a.1), at(&h, b.0, b.1));
        click(&mut h, p);
        click(&mut h, q);
    }
    settle(&mut h);
    let uid = h.state().view_tools.scratch_made.unwrap_or_else(|| panic!("no satin: {}", h.state().status));
    pointer_away(&mut h);
    for _ in 0..3 {
        esc(&mut h);
    }
    settle(&mut h);
    let built = |h: &Harness<'_, Studio>| h.state().doc.shapes.iter().filter(|s| s.params.rails.is_some()).count();
    assert_eq!(built(&h), 1);
    let m = h.state().doc.shapes.iter().position(|s| s.uid == uid).unwrap();
    h.state_mut().set_tool(Tool::Select);
    h.run_steps(1);
    h.state_mut().set_selection(&[m]);
    h.run_steps(2);
    let before = h.state().doc.to_svg().unwrap();
    shift_key(&mut h, Key::Y);
    settle(&mut h);
    // A short line inside it, touching nothing: nothing changes.
    let (p, q) = (at(&h, 40.0, 50.0), at(&h, 45.0, 50.0));
    click(&mut h, p);
    click(&mut h, q);
    settle(&mut h);
    assert_eq!(h.state().doc.to_svg().unwrap(), before, "nothing cut, nothing changed: {}", h.state().status);
    esc(&mut h);
    settle(&mut h);
    let m = h.state().doc.shapes.iter().position(|s| s.uid == uid).unwrap();
    h.state_mut().set_tool(Tool::Select);
    h.run_steps(1);
    h.state_mut().set_selection(&[m]);
    h.run_steps(2);
    shift_key(&mut h, Key::Y);
    settle(&mut h);
    // Point to point, as the pen tool: a click on its left end, a click
    // on its right end — down its middle.
    let (p, q) = (at(&h, 25.0, 50.0), at(&h, 75.0, 50.0));
    click(&mut h, p);
    click(&mut h, q);
    settle(&mut h);
    assert_eq!(built(&h), 2, "sliced in half lengthwise: {}", h.state().status);
    // Side by side, each half as long as the satin and half as wide.
    let halves: Vec<usize> = (0..h.state().doc.shapes.len()).filter(|&k| h.state().doc.shapes[k].params.rails.is_some()).collect();
    for &k in &halves {
        let (lo, hi) = bounds(&h, k);
        let (a, b) = (at(&h, 25.0, 30.0), at(&h, 75.0, 70.0));
        assert!(hi.x - lo.x > (b.x - a.x) * 0.8, "as long as the satin: {lo:?} {hi:?}");
        assert!(hi.y - lo.y < (b.y - a.y) * 0.75, "half as wide: {lo:?} {hi:?}");
    }
    for _ in 0..3 {
        esc(&mut h);
    }
    settle(&mut h);
    let sewn: usize = h.state().design.blocks.iter().flat_map(|b| &b.runs).map(|r| r.pts.len()).sum();
    assert!(sewn > 20, "both halves sewn: {sewn}");
}

/// Y: a green wall grabbed in its middle and dragged bends into a curve,
/// as a segment does in Illustrator — its shape selected or not (build 92:
/// only when the shape was selected).
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn y_wall_dragged_in_its_middle_curves_even_unselected() {
    let mut h = harness(&shape_svg("sq_fill", "M20 20 L80 20 L80 80 L20 80 Z"));
    key(&mut h, Key::Y);
    settle(&mut h);
    let (lo, hi) = bounds(&h, 0);
    let y = (lo.y + hi.y) / 2.0;
    click(&mut h, P::new(lo.x, y));
    click(&mut h, P::new(hi.x, y));
    settle(&mut h);
    let walls = |h: &Harness<'_, Studio>| h.state().doc.shapes[0].params.splits.clone().unwrap_or_default();
    assert_eq!(walls(&h).len(), 1, "a wall: {}", h.state().status);
    h.state_mut().set_selection(&[]);
    h.run_steps(2);
    settle(&mut h);
    let x = (lo.x + hi.x) / 2.0;
    let tall = hi.y - lo.y;
    drag_path(&mut h, &[P::new(x, y), P::new(x, y - tall * 0.15), P::new(x, y - tall * 0.25)]);
    settle(&mut h);
    // (Bent: the wall now passes well above where it was straight.)
    let w = walls(&h);
    let top = w.iter().flat_map(|l| [l[1] * 10.0, l[3] * 10.0]).fold(f64::INFINITY, f64::min);
    assert!(top < y - tall * 0.08, "the wall bent up from {y}: {w:?}");
}

/// Shift+Y point to point with nothing selected, from an edge two shapes
/// share (a border round the blue): the line belongs to the shape it runs
/// through — the blue — as if it had been selected. Across one side of the
/// blue's hole nothing parts yet: the line waits, pink (build 92 said
/// "Nothing cut", the border taken for the first click).
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn shift_y_from_a_shared_edge_cuts_the_shape_the_line_runs_through() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="blue_satin" fill="#1144aa" fill-rule="evenodd" d="M20 20 L80 20 L80 80 L20 80 Z M40 40 L60 40 L60 60 L40 60 Z"/>
      <path id="border_satin" fill="#ffffff" fill-rule="evenodd" d="M10 10 L90 10 L90 90 L10 90 Z M20 20 L80 20 L80 80 L20 80 Z"/>
    </svg>"##;
    let mut h = harness(svg);
    h.state_mut().set_selection(&[]);
    h.run_steps(2);
    shift_key(&mut h, Key::Y);
    settle(&mut h);
    let (a, b) = (at_frac(&h, 0, 0.0, 0.5), at_frac(&h, 0, 1.0 / 3.0, 0.5));
    click(&mut h, a);
    click(&mut h, b);
    let said = h.state().status.clone();
    settle(&mut h);
    let blue = h.state().doc.shapes.iter().position(|s| s.id.starts_with("blue")).expect("blue still there");
    // (A pink line waiting is kept with the shape: its cuts.)
    let ids: Vec<String> = h.state().doc.shapes.iter().map(|s| s.id.clone()).collect();
    assert!(h.state().doc.shapes[blue].id.contains("cuts="), "the line waits on the blue: {said} — {ids:?}");
    assert!(!said.starts_with("Nothing cut"), "{said}");
}

/// Her pump-jack arm's corner (Dec 6): a fan-shaped satin built by hand —
/// one rail all but a point (the inside corner), the other the outer L,
/// its angle lines spreading out from the corner — too wide. Shift+Y,
/// a click on each side of its inside, through the middle: two satins
/// side by side, each half as wide (Wilcom's split). Selected or not.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn shift_y_through_a_fan_satin_halves_it_into_two_columns() {
    const FAN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="corner satin rails=1+2" d="M 19.8 20.2 L 20.2 19.8 M 20 52 L 52 52 L 52 20 M 20 19.7 L 20 52.4 M 19.866 19.732 L 36.179 52.358 M 19.788 19.788 L 52.283 52.283 M 19.732 19.866 L 52.358 36.179 M 19.7 20 L 52.4 20" fill="none" stroke="#000" stroke-width="0.5"/>
    </svg>"##;
    for selected in [true, false] {
        let mut h = harness(FAN);
        assert_eq!(by_hand(&h), 1, "a satin built by hand");
        let i = h.state().doc.shapes.iter().position(|s| s.params.rails.is_some()).unwrap();
        assert!(h.state().doc.fan_width(i).is_some(), "a fan");
        let sel: Vec<usize> = if selected { vec![i] } else { Vec::new() };
        h.state_mut().set_selection(&sel);
        h.run_steps(2);
        shift_key(&mut h, Key::Y);
        settle(&mut h);
        // (Where a point of the drawing, in mm, is: the outer L's box is
        // 20..52 mm both ways.)
        let r = zigzag::design::satin_rails(&h.state().doc.shapes[i]).into_iter().find_map(|r| r.ok()).unwrap();
        let (lo, hi) = r.b.iter().fold((P::new(f64::MAX, f64::MAX), P::new(f64::MIN, f64::MIN)), |(lo, hi), z| {
            (P::new(lo.x.min(z.x), lo.y.min(z.y)), P::new(hi.x.max(z.x), hi.y.max(z.y)))
        });
        let at = |x: f64, y: f64| P::new(lo.x + (x - 20.0) / 32.0 * (hi.x - lo.x), lo.y + (y - 20.0) / 32.0 * (hi.y - lo.y));
        click(&mut h, at(24.0, 42.0));
        click(&mut h, at(42.0, 24.0));
        settle(&mut h);
        assert_eq!(by_hand(&h), 2, "selected {selected}: halved: {}", h.state().status);
        let pieces: Vec<usize> = (0..h.state().doc.shapes.len()).filter(|&k| h.state().doc.shapes[k].params.rails.is_some()).collect();
        let boxes: Vec<(P, P)> = pieces.iter().map(|&k| bounds(&h, k)).collect();
        // The inside half reaches half way out (36 mm), the outside one all
        // the way (52 mm).
        let (inner, outer) = (at(39.0, 39.0), at(50.0, 50.0));
        assert!(boxes.iter().any(|(_, b)| b.x < inner.x && b.y < inner.y), "selected {selected}: an inside half: {boxes:?}");
        assert!(boxes.iter().any(|(_, b)| b.x > outer.x && b.y > outer.y), "selected {selected}: an outside half: {boxes:?}");
        for _ in 0..3 {
            esc(&mut h);
        }
        settle(&mut h);
        for &k in &pieces {
            assert_eq!(columns_of(&h, k), 1, "selected {selected}: piece {k} sewn as one column");
        }
    }
}

/// Questions over the canvas: any text there that asks (ends in "?"), or
/// one of the old pop-up's questions anywhere.
fn questions_shown(h: &Harness<'_, Studio>) -> Vec<String> {
    let canvas = h.state().canvas_rect;
    let old = [
        "Start this shape from scratch, or edit the satin it has?",
        "A satin you built: carry on its stroke?",
        "Also sewn under this:",
        "Select a shape: then start it from scratch, or edit its satin.",
    ];
    let mut out: Vec<String> = h
        .query_all_by_label_contains("?")
        .filter(|n| canvas.intersects(n.rect()))
        .map(|n| format!("a text ending in '?' at {:?}", n.rect()))
        .collect();
    for q in old {
        if h.query_all_by_label_contains(q).filter(|n| canvas.intersects(n.rect())).count() > 0 {
            out.push(q.to_string());
        }
    }
    out
}

/// No pop-up questions (Dec 13, the old extras off): N on a fill, an
/// automatic satin and a Don't Stitch shape, then Y, then Shift+Y, then Z
/// and the arrow — no question shows over the canvas at any step. N on a
/// filled shape starts it from scratch by itself (pink outline, ready for
/// angle lines); put down with nothing built, it sews as before.
#[test]
fn n_then_y_then_shift_y_ask_no_questions_on_every_kind() {
    for id in KINDS {
        let mut h = harness(&bar(id));
        assert!(!h.state().prefs.legacy_cut_tools, "the old extras are off");
        h.state_mut().set_selection(&[0]);
        h.run_steps(2);
        let kind = h.state().doc.shapes[0].params.kind;
        key(&mut h, Key::N);
        settle(&mut h);
        h.run_steps(2);
        assert_eq!(h.state().tool, Tool::Rails, "{id}: N is out");
        let q = questions_shown(&h);
        assert!(q.is_empty(), "{id}: N asks {q:?}");
        if id == "bar_fill" {
            assert_eq!(h.state().scratch_shapes(), vec![0], "{id}: N started it from scratch by itself: {}", h.state().status);
        }
        if id == "bar_satin" {
            assert_eq!(h.state().view_tools.edit_auto, Some(h.state().doc.shapes[0].uid), "{id}: N took up its automatic satin");
        }
        if id == "bar_satin" {
            // The other way, one click away (no question): every line
            // drawn anew — her N on the last 0's white border.
            let at = h
                .get_all_by_label("Start from scratch")
                .map(|n| n.rect().center())
                .next()
                .expect("a Start from scratch button beside an automatic satin under N");
            click_px(&mut h, at);
            settle(&mut h);
            assert_eq!(h.state().scratch_shapes(), vec![0], "{id}: Start from scratch, clicked: {}", h.state().status);
            assert_eq!(h.state().view_tools.edit_auto, None, "{id}: no longer editing its automatic lines");
            let q = questions_shown(&h);
            assert!(q.is_empty(), "{id}: from scratch asks {q:?}");
        }
        key(&mut h, Key::Y);
        settle(&mut h);
        assert_eq!(h.state().tool, Tool::Wall, "{id}: Y is the wall");
        let q = questions_shown(&h);
        assert!(q.is_empty(), "{id}: Y asks {q:?}");
        // N put down with nothing built on it: sewn as before.
        assert_eq!(h.state().doc.shapes[0].params.kind, kind, "{id}: sews as it did before N");
        shift_key(&mut h, Key::Y);
        settle(&mut h);
        assert_eq!(h.state().tool, Tool::Cut, "{id}: Shift+Y is the cut");
        let q = questions_shown(&h);
        assert!(q.is_empty(), "{id}: Shift+Y asks {q:?}");
        for k in [Key::Z, Key::V] {
            key(&mut h, k);
            settle(&mut h);
            let q = questions_shown(&h);
            assert!(q.is_empty(), "{id}: {k:?} asks {q:?}");
        }
        assert_eq!(h.state().doc.shapes.len(), 1, "{id}: nothing made or cut by just picking tools");
    }
}

/// Layers, with real clicks (Dec 13, her "1"): one fill object in two
/// parts too far apart for anything to hide the thread between them, so
/// it's sewn in two sections with a thread cut between. Pointing at the
/// red cut line shows the scissors; a click on them takes the cut away —
/// one object, one stretch of stitching, a status that says so — and one
/// Cmd+Z puts it back. Dragging a section row does nothing (a fill's
/// sections are sewn in the best order by themselves) and says nothing.
#[test]
fn layers_scissors_between_sections_of_one_fill_remove_that_cut() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="two_fill" fill="#123456" d="M10 20 L20 20 L20 40 L10 40 Z M70 20 L80 20 L80 40 L70 40 Z"/>
    </svg>"##;
    let mut h = harness(svg);
    let cuts_in = |h: &Harness<'_, Studio>| h.state().design.blocks.iter().map(|b| b.runs.len().saturating_sub(1)).sum::<usize>();
    assert_eq!(cuts_in(&h), 1, "sewn in two sections, a cut between");
    let uid = h.state().doc.shapes[0].uid;
    h.state_mut().set_selection(&[0]);
    h.state_mut().dock_ui.open_texts.insert(uid);
    h.run_steps(6);
    assert_eq!(h.state().piece_visits(0).len(), 2, "two section rows in Layers");
    // Dragging the second section's row above the first: nothing happens,
    // no message.
    let row = |h: &Harness<'_, Studio>, n: usize| h.query_all_by_label(&format!("Piece {n}")).map(|n| n.rect()).max_by(|a, b| a.left().total_cmp(&b.left()));
    if let (Some(r1), Some(r2)) = (row(&h, 1), row(&h, 2)) {
        let before = h.state().undo.len();
        h.state_mut().status.clear();
        let (from, to) = (r2.center() + Vec2::new(30.0, 0.0), r1.center() - Vec2::new(-30.0, 6.0));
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
        assert_eq!(h.state().undo.len(), before, "a section row dragged changes nothing");
        assert!(!h.state().status.contains("Only a satin"), "no error message: {}", h.state().status);
    }
    // The cut line, pointed at: the scissors show; clicked.
    let line = h.query_all_by_label("Cut before this section").map(|n| n.rect()).next().expect("the red cut line in Layers");
    h.hover_at(line.center());
    h.run_steps(2);
    let sc = h.query_all_by_label("Remove this cut").map(|n| n.rect()).next().expect("the scissors on the cut line");
    let before = h.state().undo.len();
    h.hover_at(sc.center());
    h.run_steps(1);
    h.drag_at(sc.center());
    h.run_steps(1);
    h.drop_at(sc.center());
    h.run_steps(3);
    settle(&mut h);
    let said = h.state().status.clone();
    println!("scissors: {said}");
    assert!(!said.contains("Couldn't"), "{said}");
    assert_eq!(h.state().doc.shapes.len(), 1, "still one object");
    assert_eq!(cuts_in(&h), 0, "no cut inside it now: {said}");
    assert_eq!(h.state().undo.len(), before + 1, "one undo step");
    undo(&mut h);
    assert_eq!(cuts_in(&h), 1, "Cmd+Z puts the cut back");
}
