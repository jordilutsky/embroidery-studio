//! Every line tool, with real clicks, on every kind of shape: two clicks
//! and it lets go; Escape lets go, twice leaves; a line clicked then
//! Delete goes. (Jordi's rules for her tools: the same on every shape.)

#![cfg(test)]

use crate::app::{Studio, Tool};
use eframe::egui::{self, Key, Modifiers, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use zigzag::geom::P;

fn svg(id: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="{id}" fill="#123456" d="M20 20 L40 20 L40 70 L20 70 Z"/>
    </svg>"##
    )
}

/// Shapes every line tool must work on, each with a line across one part
/// of it (as fractions of its box, from and to) and where along that line
/// a click lands on the line inside the shape.
const SHAPES: [(&str, &str, (f64, f64), (f64, f64), f64); 5] = [
    ("bar", "M20 20 L40 20 L40 70 L20 70 Z", (0.0, 0.5), (1.0, 0.5), 0.4),
    ("L", "M20 20 L30 20 L30 60 L70 60 L70 70 L20 70 Z", (0.0, 0.3), (0.2, 0.3), 0.5),
    ("curved band", "M10 50 Q50 10 90 50 L90 60 Q50 20 10 60 Z", (0.5, 0.0), (0.5, 0.5), 0.3),
    ("ring", "M20 20 L80 20 L80 80 L20 80 Z M30 30 L70 30 L70 70 L30 70 Z", (0.0, 0.5), (1.0, 0.5), 0.08),
    ("thin neck", "M20 20 L60 20 L60 35 L45 35 L45 45 L60 45 L60 60 L20 60 Z", (0.5, 0.0), (0.5, 1.0), 0.15),
];

fn shape_svg(id: &str, d: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="{id}" fill="#123456" fill-rule="evenodd" d="{d}"/>
    </svg>"##
    )
}

/// A bar a satin can sew (6 mm wide): for satins taken over by hand and
/// their angle lines.
fn thin_svg(id: &str) -> String {
    shape_svg(id, "M30 20 L36 20 L36 60 L30 60 Z")
}

/// The three kinds every tool must work on: a fill, a satin, Don't Stitch.
const KINDS: [&str; 3] = ["bar_fill", "bar_satin", "bar_skip"];

fn harness(src: &str) -> Harness<'static, Studio> {
    let doc = zigzag::document::Document::from_svg(src, "t", None).unwrap();
    let mut h = Harness::builder()
        .with_size(Vec2::new(1200.0, 800.0))
        .build_ui_state(|ui, s: &mut Studio| s.frame(ui), Studio::with_file(None, None));
    h.state_mut().set_document(doc);
    h.run_steps(3);
    h
}

fn screen(h: &Harness<'_, Studio>, q: P) -> egui::Pos2 {
    h.state().view.to_screen(h.state().canvas_rect, q)
}

fn click_px(h: &mut Harness<'_, Studio>, at: egui::Pos2) {
    h.hover_at(at);
    h.run_steps(1);
    h.drag_at(at);
    h.run_steps(1);
    h.drop_at(at);
    h.run_steps(2);
    // (What the click did, shown when a test fails.)
    let layer = h.ctx.layer_id_at(at);
    println!("  under the pointer: {layer:?}");
    let s = h.state();
    let v = &s.view_tools;
    println!(
        "click at {at:?} (canvas {:?}): tool {:?} trim {} | from {:?} on {:?} close {:?} | walls {} shapes {} sel {:?} | {}",
        s.canvas_rect,
        s.tool,
        v.split_trim,
        v.split_from,
        v.split_on,
        v.close_from,
        s.doc.shapes.iter().map(|x| x.params.splits.as_ref().map_or(0, Vec::len)).sum::<usize>(),
        s.doc.shapes.len(),
        s.sel_indices(),
        s.status
    );
}

fn click(h: &mut Harness<'_, Studio>, q: P) {
    let at = screen(h, q);
    click_px(h, at);
}

fn bounds(h: &Harness<'_, Studio>, i: usize) -> (P, P) {
    crate::pieces::tests::bounds(h.state(), i)
}

fn alt_click(h: &mut Harness<'_, Studio>, q: P) {
    let at = screen(h, q);
    h.hover_at(at);
    h.run_steps(1);
    h.event(egui::Event::ModifiersChanged(Modifiers::ALT));
    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::ALT });
    h.run_steps(1);
    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::ALT });
    h.run_steps(1);
    h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(2);
}

/// Until the stitches shown are of the design as it is now.
fn wait_plan(h: &mut Harness<'_, Studio>) {
    for _ in 0..400 {
        if h.state().plan_is_current() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        h.run_steps(1);
    }
}

/// The same point with the same handles (to 0.001 mm: the design is
/// written out and read back), whichever way round the outline goes.
fn same_point(a: &zigzag::bezier::Anchor, b: &zigzag::bezier::Anchor) -> bool {
    let c = |x: P, y: P| x.dist(y) < 0.01;
    c(a.p, b.p) && ((c(a.h_in, b.h_in) && c(a.h_out, b.h_out)) || (c(a.h_in, b.h_out) && c(a.h_out, b.h_in)))
}

fn esc(h: &mut Harness<'_, Studio>) {
    h.key_press(Key::Escape);
    h.run_steps(2);
}

/// A box drawn the way she draws it: every side its own two-click line
/// (each lets go), corner to corner. With Y: four green walls. With
/// `shift_last`: three Y walls, then the last side with Shift+Y — closing
/// the box cuts it out.
fn draw_box(h: &mut Harness<'_, Studio>, c: &[P; 4], shift_last: bool) {
    // (Y pressed again while in Y puts it down: in pink Y, a tap of Shift
    // goes green — her way.)
    if h.state().tool != Tool::Split {
        h.key_press(Key::Y);
        h.run_steps(2);
    } else if h.state().view_tools.split_trim {
        tap_shift(h);
    }
    assert!(h.state().tool == Tool::Split && !h.state().view_tools.split_trim, "Y in hand");
    for k in 0..3 {
        click(h, c[k]);
        click(h, c[k + 1]);
        assert!(!line_half_drawn(h), "side {k}: two clicks, let go: {}", h.state().status);
    }
    if shift_last {
        tap_shift(h);
        assert!(h.state().view_tools.split_trim, "Shift tapped: pink");
    }
    click(h, c[3]);
    click(h, c[0]);
}

fn line_half_drawn(h: &Harness<'_, Studio>) -> bool {
    let v = &h.state().view_tools;
    v.split_from.is_some() || v.close_from.is_some() || !v.cut_pts.is_empty()
}

fn walls(h: &Harness<'_, Studio>) -> usize {
    h.state().doc.shapes.iter().map(|s| s.params.splits.as_ref().map_or(0, Vec::len)).sum()
}

/// Shift+Y: two clicks across → split in two, and the line lets go (a
/// third click starts a new line, not a chain). Escape lets go of it;
/// Escape again leaves the tool. Every shape, as a fill, a satin and Don't
/// Stitch — selected or not.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn shift_y_two_clicks_split_and_let_go_on_every_kind() {
    for (name, d, fa, fb, _) in SHAPES {
        for kind in ["x_fill", "x_satin", "x_skip"] {
            for selected in [false, true] {
                let what = format!("{name} as {kind}, selected {selected}");
                let mut h = harness(&shape_svg(kind, d));
                if selected {
                    h.state_mut().set_selection(&[0]);
                    h.run_steps(1);
                }
                h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
                h.run_steps(2);
                assert_eq!(h.state().tool, Tool::Split, "{what}");
                assert!(h.state().view_tools.split_trim, "{what}");
                let (lo, hi) = bounds(&h, 0);
                let at = |f: (f64, f64)| P::new(lo.x + (hi.x - lo.x) * f.0, lo.y + (hi.y - lo.y) * f.1);
                click(&mut h, at(fa));
                assert!(line_half_drawn(&h), "{what}: first point down: {}", h.state().status);
                click(&mut h, at(fb));
                assert_eq!(h.state().doc.shapes.len(), 2, "{what}: split in two: {}", h.state().status);
                assert!(!line_half_drawn(&h), "{what}: let go after two clicks");
                assert_eq!(walls(&h), 0, "{what}: no green line left over");
                // A third click (off the pink cut line: a click on that
                // picks it): a new line's first point, not the old line going on.
                let off = if (fa.0 - fb.0).abs() < 1e-9 { (fa.0 + 0.15, fa.1 + 0.05) } else { (fa.0, fa.1 + 0.05) };
                click(&mut h, at(off));
                assert!(line_half_drawn(&h), "{what}: a fresh line");
                esc(&mut h);
                assert!(!line_half_drawn(&h), "{what}: Escape lets go");
                assert_eq!(h.state().tool, Tool::Split, "{what}: still Shift+Y after one Escape");
                esc(&mut h);
                assert_ne!(h.state().tool, Tool::Split, "{what}: Escape twice leaves the tool");
            }
        }
    }
}

/// Shift+Y: a line that doesn't go across cuts nothing, leaves no green
/// line behind, and still lets go.
#[test]
fn shift_y_a_line_not_across_cuts_nothing_and_lets_go() {
    for kind in KINDS {
        let mut h = harness(&svg(kind));
        h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
        h.run_steps(2);
        let (lo, hi) = bounds(&h, 0);
        let c = P::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
        let d = (hi.x - lo.x) * 0.1;
        click(&mut h, P::new(c.x - d, c.y));
        click(&mut h, P::new(c.x + d, c.y));
        assert_eq!(h.state().doc.shapes.len(), 1, "{kind}");
        assert_eq!(walls(&h), 0, "{kind}: no stray green line");
        assert!(!line_half_drawn(&h), "{kind}: let go");
    }
}

/// Jordi's own test: a square drawn inside a shape comes out as its own
/// object. With Y walls (Option keeps the line going, a click on the first
/// point closes it), then made a cut (Shift+Y, click a wall); and drawn
/// straight away with Shift+Y. On a fill, a satin and Don't Stitch.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn a_square_drawn_inside_a_shape_is_cut_out_as_its_own_object() {
    for kind in KINDS {
        for way in ["Y walls then Shift+Y", "Shift+Y"] {
            let mut h = harness(&svg(kind));
            let (lo, hi) = bounds(&h, 0);
            let at = |fx: f64, fy: f64| P::new(lo.x + (hi.x - lo.x) * fx, lo.y + (hi.y - lo.y) * fy);
            let sq = [at(0.25, 0.3), at(0.75, 0.3), at(0.75, 0.6), at(0.25, 0.6)];
            if way == "Shift+Y" {
                h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
            } else {
                h.key_press(Key::Y);
            }
            h.run_steps(2);
            draw_box(&mut h, &sq, way == "Shift+Y");
            assert!(!line_half_drawn(&h), "{kind} / {way}: closed and let go: {}", h.state().status);
            if way != "Shift+Y" {
                assert_eq!(walls(&h), 4, "{kind} / {way}: four walls: {}", h.state().status);
                assert_eq!(h.state().doc.shapes.len(), 1, "{kind} / {way}: walls only, not cut yet");
                // Shift+Y, then click one of the walls: the whole square is a cut.
                h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
                h.run_steps(2);
                click(&mut h, sq[0].lerp(sq[1], 0.5));
            }
            let s = h.state();
            assert_eq!(s.doc.shapes.len(), 2, "{kind} / {way}: the square is its own object: {}", s.status);
            assert_eq!(walls(&h), 0, "{kind} / {way}: no green lines left");
            // One of the two is the square (its box is the square's).
            let boxes: Vec<(P, P)> = (0..2).map(|i| crate::pieces::tests::bounds(s, i)).collect();
            assert!(
                boxes.iter().any(|(a, b)| a.dist(sq[0]) < 2.0 && b.dist(sq[2]) < 2.0),
                "{kind} / {way}: a piece the square's size: {boxes:?} vs {:?}",
                (sq[0], sq[2])
            );
        }
    }
}

/// Y: a green wall picked, then Shift+Y: it's a cut there and then.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn a_picked_wall_becomes_a_cut_with_shift_y() {
    for kind in KINDS {
        let mut h = harness(&svg(kind));
        h.key_press(Key::Y);
        h.run_steps(2);
        let (lo, hi) = bounds(&h, 0);
        let y = (lo.y + hi.y) / 2.0;
        click(&mut h, P::new(lo.x, y));
        click(&mut h, P::new(hi.x, y));
        assert_eq!(walls(&h), 1, "{kind}: {}", h.state().status);
        click(&mut h, P::new(lo.x + (hi.x - lo.x) * 0.4, y));
        assert!(h.state().view_tools.split_pick.is_some(), "{kind}: picked: {}", h.state().status);
        h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
        h.run_steps(2);
        assert_eq!(h.state().doc.shapes.len(), 2, "{kind}: cut there: {}", h.state().status);
    }
}

/// A wall lights up under the pointer, from a few pixels away.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn a_wall_lights_up_under_the_pointer_a_few_pixels_off() {
    let mut h = harness(&svg("bar_satin"));
    h.key_press(Key::Y);
    h.run_steps(2);
    let (lo, hi) = bounds(&h, 0);
    let y = (lo.y + hi.y) / 2.0;
    click(&mut h, P::new(lo.x, y));
    click(&mut h, P::new(hi.x, y));
    let at = screen(&h, P::new((lo.x + hi.x) / 2.0, y)) + Vec2::new(0.0, 7.0);
    h.hover_at(at);
    h.run_steps(2);
    assert!(h.state().view_tools.split_hover.is_some(), "lit from 7 px away");
}

/// Y: two clicks → one wall (the stitches end on it), and it lets go (a
/// third click starts a new wall). A wall clicked, then Delete: gone.
/// Escape lets go; twice leaves. Every shape, as a fill, a satin and Don't
/// Stitch, selected or not.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn y_two_clicks_one_wall_let_go_and_delete_on_every_kind() {
    for (name, d, fa, fb, along) in SHAPES {
        for kind in ["x_fill", "x_satin", "x_skip"] {
            for selected in [false, true] {
                let what = format!("{name} as {kind}, selected {selected}");
                let mut h = harness(&shape_svg(kind, d));
                if selected {
                    h.state_mut().set_selection(&[0]);
                    h.run_steps(1);
                }
                h.key_press(Key::Y);
                h.run_steps(2);
                assert_eq!(h.state().tool, Tool::Split, "{what}");
                assert!(!h.state().view_tools.split_trim, "{what}");
                let (lo, hi) = bounds(&h, 0);
                let at = |f: (f64, f64)| P::new(lo.x + (hi.x - lo.x) * f.0, lo.y + (hi.y - lo.y) * f.1);
                let (a, b) = (at(fa), at(fb));
                wait_plan(&mut h);
                let cols_before = h.state().design.satin_columns.len();
                click(&mut h, a);
                click(&mut h, b);
                assert_eq!(walls(&h), 1, "{what}: one wall: {}", h.state().status);
                assert!(!line_half_drawn(&h), "{what}: let go after two clicks");
                if kind == "x_satin" && cols_before > 0 {
                    // Sewn as satin: in two there, more columns than before
                    // (once the stitches are redone).
                    wait_plan(&mut h);
                    assert!(h.state().design.satin_columns.len() > cols_before, "{what}: sewn in two at the wall");
                }
                // Click the wall (on the shape), then Delete.
                click(&mut h, a.lerp(b, along));
                assert!(h.state().view_tools.split_pick.is_some(), "{what}: wall picked: {}", h.state().status);
                h.hover_at(h.state().canvas_rect.left_top() + Vec2::new(5.0, 5.0));
                h.run_steps(1);
                h.key_press(Key::Delete);
                h.run_steps(2);
                assert_eq!(walls(&h), 0, "{what}: Delete takes the picked wall away: {}", h.state().status);
                assert_eq!(h.state().doc.shapes.len(), 1, "{what}: the shape stays");
                // One click, Escape: let go; Escape again: out of the tool.
                click(&mut h, a);
                esc(&mut h);
                assert!(!line_half_drawn(&h), "{what}: Escape lets go");
                assert_eq!(h.state().tool, Tool::Split, "{what}: still Y after one Escape");
                esc(&mut h);
                assert_ne!(h.state().tool, Tool::Split, "{what}: Escape twice leaves Y");
            }
        }
    }
}

/// No crossing suggestions (red dashes) any more: Jordi closes off
/// crossings herself. A click where one would be draws as usual.
#[test]
fn no_crossing_suggestions_are_shown() {
    const PLUS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="plus_skip" fill="#123456" d="M28 10 L32 10 L32 28 L50 28 L50 32 L32 32 L32 50 L28 50 L28 32 L10 32 L10 28 L28 28 Z"/>
    </svg>"##;
    for key in [Key::N, Key::Y] {
        let mut h = harness(PLUS);
        h.state_mut().set_selection(&[0]);
        h.run_steps(1);
        h.key_press(key);
        h.run_steps(3);
        let j = h.state().doc.junctions().into_iter().next().expect("the plus has a crossing");
        let (a, b) = j.ways[j.suggested][0];
        click(&mut h, a.lerp(b, 0.5));
        assert!(h.state().view_tools.crossing_pick.is_none(), "{key:?}: no suggestion to pick");
    }
}

/// Jordi's test for Pink select (Shift+S): a square cut out of a shape
/// (with Y walls made a cut, and with Shift+Y): pointed at, just the
/// square lights up pink; pointed at the ring round it, just the ring.
/// A click selects that one. Also a shape split in half, Y then Shift+Y:
/// each half lights up on its own.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn pink_select_lights_up_just_the_piece_under_the_pointer() {
    for kind in KINDS {
        for way in ["Y walls then Shift+Y", "Shift+Y"] {
            let mut h = harness(&svg(kind));
            let (lo, hi) = bounds(&h, 0);
            let at = |fx: f64, fy: f64| P::new(lo.x + (hi.x - lo.x) * fx, lo.y + (hi.y - lo.y) * fy);
            let sq = [at(0.25, 0.3), at(0.75, 0.3), at(0.75, 0.6), at(0.25, 0.6)];
            if way == "Shift+Y" {
                h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
            } else {
                h.key_press(Key::Y);
            }
            h.run_steps(2);
            draw_box(&mut h, &sq, way == "Shift+Y");
            if way != "Shift+Y" {
                h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
                h.run_steps(2);
                click(&mut h, sq[0].lerp(sq[1], 0.5));
            }
            assert_eq!(h.state().doc.shapes.len(), 2, "{kind} / {way}: cut out: {}", h.state().status);
            h.key_press_modifiers(Modifiers::SHIFT, Key::S);
            h.run_steps(2);
            assert_eq!(h.state().tool, Tool::PinkSelect, "{kind} / {way}");
            // The square's middle: just the square, lit.
            h.hover_at(screen(&h, at(0.5, 0.45)));
            h.run_steps(2);
            let (_, area) = h.state().view_tools.pink_hover.clone().expect("lit");
            let bx = |a: &Vec<Vec<P>>| a.iter().flatten().fold((P::new(f64::MAX, f64::MAX), P::new(f64::MIN, f64::MIN)), |(l, u), p| (P::new(l.x.min(p.x), l.y.min(p.y)), P::new(u.x.max(p.x), u.y.max(p.y))));
            let (l, u) = bx(&area);
            assert!(l.dist(sq[0]) < 2.0 && u.dist(sq[2]) < 2.0, "{kind} / {way}: just the square: {l:?} {u:?}");
            // Clicked: that one selected.
            click(&mut h, at(0.5, 0.45));
            let sel = h.state().sel_indices();
            assert_eq!(sel.len(), 1, "{kind} / {way}");
            let (sl, su) = crate::pieces::tests::bounds(h.state(), sel[0]);
            assert!(sl.dist(sq[0]) < 2.0 && su.dist(sq[2]) < 2.0, "{kind} / {way}: the square selected");
            // The ring round it: just the ring (its box the whole shape's,
            // with the square a hole in it).
            h.hover_at(screen(&h, at(0.1, 0.1)));
            h.run_steps(2);
            let (_, ring) = h.state().view_tools.pink_hover.clone().expect("lit");
            let (l, u) = bx(&ring);
            assert!(l.dist(lo) < 2.0 && u.dist(hi) < 2.0, "{kind} / {way}: the ring: {l:?} {u:?}");
            assert_eq!(ring.len(), 2, "{kind} / {way}: the ring has the square as a hole");
        }
        // Split in half: Y wall across, then Shift+Y on it — each half lit alone.
        let mut h = harness(&svg(kind));
        let (lo, hi) = bounds(&h, 0);
        let y = (lo.y + hi.y) / 2.0;
        h.key_press(Key::Y);
        h.run_steps(2);
        click(&mut h, P::new(lo.x, y));
        click(&mut h, P::new(hi.x, y));
        // Even before it's cut, the walled-off halves light up on their own.
        h.key_press_modifiers(Modifiers::SHIFT, Key::S);
        h.run_steps(2);
        h.hover_at(screen(&h, P::new((lo.x + hi.x) / 2.0, lo.y + (hi.y - lo.y) * 0.25)));
        h.run_steps(2);
        let (_, top) = h.state().view_tools.pink_hover.clone().expect("lit");
        let maxy = top.iter().flatten().map(|p| p.y).fold(f64::MIN, f64::max);
        assert!((maxy - y).abs() < 2.0, "{kind}: just the top half lit: down to {maxy} (wall at {y})");
    }
}

/// A satin built by hand (taken over, O / built with N): Shift+Y across it
/// splits it in two — selected or not, alone or lying on a Don't Stitch
/// shape being built on (N from scratch). Plain Y never separates it.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn y_and_shift_y_split_a_satin_built_by_hand_every_way() {
    const ON_BASE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <path id="base_skip" fill="#654321" d="M10 10 L50 10 L50 80 L10 80 Z"/>
      <path id="bar_satin" fill="#123456" d="M30 20 L36 20 L36 60 L30 60 Z"/>
    </svg>"##;
    for shift in [false, true] {
        for setup in ["alone", "alone, selected", "on a base being built on"] {
            let src = if setup.starts_with("alone") { thin_svg("bar_satin") } else { ON_BASE.to_string() };
            let mut h = harness(&src);
            let bar = h.state().doc.shapes.len() - 1;
            let mut j = 0;
            h.state_mut().structural(|d| {
                j = d.manual_piece(bar, 0)?;
                Ok(())
            }).unwrap();
            assert!(h.state().doc.shapes[j].params.rails.is_some(), "built by hand");
            let (lo, hi) = bounds(&h, j);
            match setup {
                "alone, selected" => h.state_mut().set_selection(&[j]),
                "on a base being built on" => h.state_mut().set_selection(&[0]),
                _ => h.state_mut().set_selection(&[]),
            }
            h.run_steps(1);
            if shift {
                h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
            } else {
                h.key_press(Key::Y);
            }
            h.run_steps(2);
            println!("{shift} / {setup}: tool after key {:?}, status {}", h.state().tool, h.state().status);
            let built = |h: &Harness<'_, Studio>| h.state().doc.shapes.iter().filter(|s| s.params.rails.is_some()).count();
            let before = built(&h);
            let y = (lo.y + hi.y) / 2.0;
            click(&mut h, P::new(lo.x - 3.0, y));
            println!("{shift} / {setup}: after click 1 tool {:?}, status {}, sel {:?}, split_on {:?}, from {:?}, shapes {}, j {}, rails on {:?}", h.state().tool, h.state().status, h.state().sel_indices(), h.state().view_tools.split_on, h.state().view_tools.split_from.is_some(), h.state().doc.shapes.len(), j, h.state().doc.shapes.iter().enumerate().filter(|(_, s)| s.params.rails.is_some()).map(|(k, s)| (k, s.uid)).collect::<Vec<_>>());
            click(&mut h, P::new(hi.x + 3.0, y));
            println!("{shift} / {setup}: after click 2 tool {:?}, status {}, sel {:?}, from {:?}, shapes {}", h.state().tool, h.state().status, h.state().sel_indices(), h.state().view_tools.split_from.is_some(), h.state().doc.shapes.len());
            if !shift {
                // Plain Y never separates anything (walls go in filled shapes).
                assert_eq!(built(&h), before, "Y / {setup}: not split: {}", h.state().status);
                assert!(!line_half_drawn(&h), "Y / {setup}: let go");
                continue;
            }
            assert_eq!(built(&h), before + 1, "shift {shift} / {setup}: split in two satins: {}", h.state().status);
            assert!(!line_half_drawn(&h) && h.state().view_tools.rail_from.is_none(), "shift {shift} / {setup}: let go");
            if shift {
                assert!(h.state().doc.shapes.iter().any(|s| s.params.trim_before == Some(true)), "shift {shift} / {setup}: trimmed at the line");
            }
        }
    }
}

/// The satin being built with N (not selected: the shape it's built on
/// is) lights up in Layers too.
#[test]
fn the_satin_being_built_lights_up_in_layers() {
    let mut h = harness(&thin_svg("bar_satin"));
    let mut j = 0;
    h.state_mut().structural(|d| {
        j = d.manual_piece(0, 0)?;
        Ok(())
    }).unwrap();
    h.state_mut().set_selection(&[]);
    let uid = h.state().doc.shapes[j].uid;
    h.state_mut().view_tools.scratch_made = Some(uid);
    assert!(h.state().layers_lit().contains(&j));
}

/// N: an angle line's end circle dragged moves it (the angle tilts) — on
/// an automatic satin (Edit the automatic satin) and on one built by hand.
#[test]
fn with_n_an_angle_lines_end_circle_drags() {
    for built in [false, true] {
        let mut h = harness(&thin_svg("bar_satin"));
        let mut i = 0;
        if built {
            h.state_mut().structural(|d| {
                i = d.manual_piece(0, 0)?;
                Ok(())
            }).unwrap();
        }
        h.state_mut().set_selection(&[i]);
        h.run_steps(1);
        h.key_press(Key::N);
        h.run_steps(2);
        let uid = h.state().doc.shapes[i].uid;
        if !built {
            h.state_mut().view_tools.edit_auto = Some(uid);
        }
        // (Planned first: the rails show once it is.)
        let mut ends = None;
        for _ in 0..200 {
            h.run_steps(1);
            ends = if built {
                let path = h.state().doc.edit_path(i).unwrap();
                let (ra, rb) = h.state().doc.shapes[i].params.rails.unwrap();
                (0..path.len())
                    .find(|&k| k != ra as usize - 1 && k != rb as usize - 1 && path[k].anchors.len() >= 2)
                    .map(|k| (path[k].anchors[0].p, path[k].anchors[path[k].anchors.len() - 1].p))
            } else {
                h.state().satin_info_shown(i).and_then(|info| info.rungs.get(info.rungs.len() / 2).copied())
            };
            if ends.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let (a, _) = ends.expect("angle lines shown");
        let before = h.state().undo.len();
        let from = screen(&h, a);
        h.hover_at(from);
        h.run_steps(1);
        println!("drag from {from:?}: under the pointer {:?}, tool {:?}, over an angle line {}, canvas {:?}", h.ctx.layer_id_at(from), h.state().tool, h.state().view_tools.over_rung, h.state().canvas_rect);
        h.drag_at(from);
        h.run_steps(1);
        for k in 1..=4 {
            h.hover_at(from + Vec2::new(0.0, 6.0 * k as f32));
            h.run_steps(1);
        }
        h.drop_at(from + Vec2::new(0.0, 24.0));
        h.run_steps(3);
        assert!(h.state().undo.len() > before, "built {built}: the angle line moved: {}", h.state().status);
    }
}

/// N from scratch, with real clicks, on a Don't Stitch shape selected:
/// two clicks across → an angle line, and it lets go; a second line → a
/// satin between them; a line clicked → picked, Delete takes it away; a
/// purple end dot dragged → it moves; Escape lets go, twice leaves N.
#[test]
fn n_from_scratch_two_clicks_a_line_let_go_satin_delete_drag_escape() {
    for (name, d, _, _, _) in [SHAPES[0], SHAPES[2]] {
        let what = name;
        let mut h = harness(&shape_svg("x_skip", d));
        h.state_mut().set_selection(&[0]);
        h.run_steps(1);
        h.key_press(Key::N);
        h.run_steps(3);
        assert_eq!(h.state().scratch_shapes(), vec![0], "{what}: N is building on it");
        let (lo, hi) = bounds(&h, 0);
        // Two lines across the shape near its ends: points on its outline.
        let edge = |h: &Harness<'_, Studio>, fx: f64, top: bool| -> P {
            // Walk in from above/below to the outline at x.
            let x = lo.x + (hi.x - lo.x) * fx;
            let rings = match &h.state().doc.shapes[0].geometry {
                zigzag::svg::Geometry::Fill { rings, .. } => rings.clone(),
                _ => unreachable!(),
            };
            let mut ys: Vec<f64> = Vec::new();
            for r in &rings {
                let n = r.len();
                for k in 0..n {
                    let (a, b) = (r[k], r[(k + 1) % n]);
                    if (a.x <= x) != (b.x <= x) {
                        ys.push(a.y + (x - a.x) / (b.x - a.x) * (b.y - a.y));
                    }
                }
            }
            ys.sort_by(f64::total_cmp);
            P::new(x, if top { ys[0] } else { ys[1] })
        };
        let (fx1, fx2) = if name == "bar" { (0.5, 0.5) } else { (0.3, 0.7) };
        let (a1, b1) = if name == "bar" {
            let y = lo.y + (hi.y - lo.y) * 0.2;
            (P::new(lo.x, y), P::new(hi.x, y))
        } else {
            (edge(&h, fx1, true), edge(&h, fx1, false))
        };
        let (a2, b2) = if name == "bar" {
            let y = lo.y + (hi.y - lo.y) * 0.8;
            (P::new(lo.x, y), P::new(hi.x, y))
        } else {
            (edge(&h, fx2, true), edge(&h, fx2, false))
        };
        click(&mut h, a1);
        assert!(h.state().view_tools.scratch_from.is_some(), "{what}: first point: {}", h.state().status);
        click(&mut h, b1);
        assert_eq!(h.state().view_tools.scratch_rungs.len(), 1, "{what}: an angle line: {}", h.state().status);
        assert!(h.state().view_tools.scratch_from.is_none(), "{what}: let go after two clicks");
        // Her way (the Avalanche logo): one angle line placed, then its end
        // dot dragged to angle it — before the next one's placed.
        let first = h.state().view_tools.scratch_rungs[0];
        let from = screen(&h, first.1);
        h.hover_at(from);
        h.run_steps(1);
        h.drag_at(from);
        h.run_steps(1);
        for k in 1..=3 {
            h.hover_at(from + Vec2::new(0.0, 4.0 * k as f32));
            h.run_steps(1);
        }
        h.drop_at(from + Vec2::new(0.0, 12.0));
        h.run_steps(2);
        let moved = h.state().view_tools.scratch_rungs[0];
        assert!(moved.1.dist(first.1) > 0.5, "{what}: one line placed, its end dragged: angled: {}", h.state().status);
        assert!(moved.0.dist(first.0) < 0.5, "{what}: its other end stays");
        let (a1, b1) = moved;
        click(&mut h, a2);
        click(&mut h, b2);
        assert_eq!(h.state().view_tools.scratch_rungs.len(), 2, "{what}: {}", h.state().status);
        assert!(h.state().view_tools.scratch_made.is_some(), "{what}: a satin between them: {}", h.state().status);
        // A purple end dot dragged: it moves (the satin's made again).
        let before = h.state().view_tools.scratch_rungs[1];
        let from = screen(&h, before.0);
        h.hover_at(from);
        h.run_steps(1);
        h.drag_at(from);
        h.run_steps(1);
        for k in 1..=3 {
            h.hover_at(from + Vec2::new(4.0 * k as f32, 0.0));
            h.run_steps(1);
        }
        h.drop_at(from + Vec2::new(12.0, 0.0));
        h.run_steps(2);
        assert!(h.state().view_tools.scratch_rungs[1].0.dist(before.0) > 0.5, "{what}: the dot moved: {}", h.state().status);
        // Click the first line's middle: picked; Delete: gone.
        click(&mut h, a1.lerp(b1, 0.5));
        assert!(h.state().view_tools.rung_pick.is_some(), "{what}: picked: {}", h.state().status);
        h.key_press(Key::Delete);
        h.run_steps(2);
        assert_eq!(h.state().view_tools.scratch_rungs.len(), 1, "{what}: Delete took it away: {}", h.state().status);
        // One click, Escape: let go; again: out of N.
        click(&mut h, a1);
        esc(&mut h);
        assert!(h.state().view_tools.scratch_from.is_none(), "{what}: Escape lets go");
        assert_eq!(h.state().tool, Tool::Rails, "{what}: still N after one Escape");
        esc(&mut h);
        assert_ne!(h.state().tool, Tool::Rails, "{what}: Escape twice leaves N");
    }
}

/// The button called `label` nearest `near` (there may be another of the
/// same name elsewhere on screen), clicked for real.
fn click_button_near(h: &mut Harness<'_, Studio>, label: &str, near: egui::Pos2) {
    let at = h
        .get_all_by_label(label)
        .map(|n| n.rect().center())
        .min_by(|a, b| a.distance(near).total_cmp(&b.distance(near)))
        .unwrap_or_else(|| panic!("a {label} button"));
    click_px(h, at);
}

/// A wall clicked shows Delete and Make it a cut beside it: Delete takes
/// the wall away; Make it a cut separates the shape there (and redraws
/// nothing: the shape's corners are all still there). On a fill, a satin
/// and Don't Stitch.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn a_clicked_wall_has_delete_and_make_it_a_cut_buttons() {
    for kind in KINDS {
        for button in ["Delete", "Make it a cut"] {
            let mut h = harness(&svg(kind));
            h.key_press(Key::Y);
            h.run_steps(2);
            let (lo, hi) = bounds(&h, 0);
            let y = (lo.y + hi.y) / 2.0;
            click(&mut h, P::new(lo.x, y));
            click(&mut h, P::new(hi.x, y));
            assert_eq!(walls(&h), 1, "{kind}: {}", h.state().status);
            let mid = P::new(lo.x + (hi.x - lo.x) * 0.4, y);
            click(&mut h, mid);
            assert!(h.state().view_tools.split_pick.is_some(), "{kind}: picked: {}", h.state().status);
            assert!(h.query_by_label("Make it a cut").is_some(), "{kind}: the buttons show");
            let near = screen(&h, P::new((lo.x + hi.x) / 2.0, y));
            click_button_near(&mut h, button, near);
            if button == "Delete" {
                assert_eq!(walls(&h), 0, "{kind}: Delete took the wall: {}", h.state().status);
                assert_eq!(h.state().doc.shapes.len(), 1, "{kind}: nothing cut");
            } else {
                assert_eq!(h.state().doc.shapes.len(), 2, "{kind}: cut there: {}", h.state().status);
                // Nothing redrawn: the bar's 4 corners plus the 2 points
                // where the wall met it, and no more.
                let n: usize = (0..2).map(|k| h.state().doc.edit_path(k).unwrap().iter().map(|sp| sp.anchors.len()).sum::<usize>()).sum();
                assert_eq!(n, 8, "{kind}: 4 corners + the wall's 2 ends, on each piece");
            }
            assert!(h.query_by_label("Make it a cut").is_none(), "{kind}: the buttons go");
        }
    }
}

/// Shift+Y straight across a shape: two objects, and nothing redrawn —
/// a corner stays a corner (no handles appear), each piece just the old
/// points and the wall's two ends.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn shift_y_across_a_shape_keeps_its_corners() {
    for kind in KINDS {
        let mut h = harness(&svg(kind));
        h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
        h.run_steps(2);
        let (lo, hi) = bounds(&h, 0);
        let y = (lo.y + hi.y) / 2.0;
        click(&mut h, P::new(lo.x - 1.0, y));
        click(&mut h, P::new(hi.x + 1.0, y));
        assert_eq!(h.state().doc.shapes.len(), 2, "{kind}: cut: {}", h.state().status);
        for k in 0..2 {
            let path = h.state().doc.edit_path(k).unwrap();
            assert!(path.iter().flat_map(|sp| sp.anchors.iter()).all(|a| !a.has_handles()), "{kind}: no corner went soft");
            assert_eq!(path.iter().map(|sp| sp.anchors.len()).sum::<usize>(), 4, "{kind}: each piece is 4 points");
        }
    }
}

/// Z: an angle line clicked is picked and lit, with Delete beside it;
/// Delete takes it away. On an automatic satin and one built by hand.
#[test]
fn z_a_clicked_angle_line_has_a_delete_button() {
    for built in [false, true] {
        let mut h = harness(&thin_svg("bar_satin"));
        let mut i = 0;
        if built {
            h.state_mut().structural(|d| {
                i = d.manual_piece(0, 0)?;
                Ok(())
            }).unwrap();
        }
        h.state_mut().set_selection(&[i]);
        h.run_steps(1);
        h.key_press(Key::Z);
        h.run_steps(2);
        let mut line = None;
        for _ in 0..200 {
            h.run_steps(1);
            line = if built {
                let path = h.state().doc.edit_path(i).unwrap();
                let (ra, rb) = h.state().doc.shapes[i].params.rails.unwrap();
                (0..path.len())
                    .find(|&k| k != ra as usize - 1 && k != rb as usize - 1 && path[k].anchors.len() >= 2)
                    .map(|k| (path[k].anchors[0].p, path[k].anchors[path[k].anchors.len() - 1].p))
            } else {
                h.state().satin_info_shown(i).and_then(|info| info.rungs.get(info.rungs.len() / 2).copied())
            };
            if line.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let (a, b) = line.expect("angle lines shown");
        let mid = (a + b) * 0.5;
        click(&mut h, mid);
        let v = &h.state().view_tools;
        assert!(v.auto_rung_pick.is_some() || v.rail_rung_pick.is_some(), "built {built}: picked: {}", h.state().status);
        let before = h.state().undo.len();
        let near = screen(&h, mid);
        click_button_near(&mut h, "Delete", near);
        assert!(h.state().undo.len() > before, "built {built}: Delete took it away: {}", h.state().status);
        let v = &h.state().view_tools;
        assert!(v.auto_rung_pick.is_none() && v.rail_rung_pick.is_none(), "built {built}: let go");
    }
}

/// Her test, as she does it: the shape selected, lying on
/// another layer; a square drawn inside (Option-clicks)
/// it, back to its first point (that closes it and lets go). With Y: four
/// green walls, then a wall clicked → Make it a cut. With Shift+Y: cut out
/// there and then. Either way: just the selected layer is cut (the one
/// under it untouched), the square is its own object with clean corners,
/// the rest keeps its outline with the square a hole, nothing is redrawn,
/// and both light up in Layers. On a fill, a satin and Don't Stitch.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn a_square_cut_out_of_the_selected_layer_with_the_buttons() {
    for kind in KINDS {
        for way in ["Y then Make it a cut", "Shift+Y"] {
            let what = format!("{kind} / {way}");
            let src = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
                  <path id="under_fill" fill="#888888" d="M5 5 L95 5 L95 95 L5 95 Z"/>
                  <path id="{kind}" fill="#123456" d="M20 20 L40 20 L40 70 L20 70 Z"/>
                </svg>"##
            );
            let mut h = harness(&src);
            let under_before = h.state().doc.edit_path(0).unwrap();
            h.state_mut().set_selection(&[1]);
            h.run_steps(1);
            if way == "Shift+Y" {
                h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
            } else {
                h.key_press(Key::Y);
            }
            h.run_steps(2);
            let (lo, hi) = bounds(&h, 1);
            let at = |fx: f64, fy: f64| P::new(lo.x + (hi.x - lo.x) * fx, lo.y + (hi.y - lo.y) * fy);
            let sq = [at(0.25, 0.3), at(0.75, 0.3), at(0.75, 0.6), at(0.25, 0.6)];
            draw_box(&mut h, &sq, way == "Shift+Y");
            assert!(!line_half_drawn(&h), "{what}: back to the first point closes it and lets go: {}", h.state().status);
            if way != "Shift+Y" {
                assert_eq!(walls(&h), 4, "{what}: four green walls: {}", h.state().status);
                assert_eq!(h.state().doc.shapes.len(), 2, "{what}: walls only, not cut yet");
                assert!(h.state().doc.shapes[0].params.splits.is_none(), "{what}: no walls on the layer under it");
                let mid = sq[0].lerp(sq[1], 0.5);
                click(&mut h, mid);
                assert!(h.state().view_tools.split_pick.is_some(), "{what}: the wall picked: {}", h.state().status);
                let near = screen(&h, mid);
                click_button_near(&mut h, "Make it a cut", near);
            }
            let s = h.state();
            assert_eq!(s.doc.shapes.len(), 3, "{what}: the selected layer in two, plus the one under: {}", s.status);
            assert_eq!(walls(&h), 0, "{what}: no green lines left");
            // The layer under it: untouched.
            let under = s.doc.shapes.iter().position(|x| x.id.starts_with("under")).unwrap();
            assert_eq!(s.doc.edit_path(under).unwrap(), under_before, "{what}: the layer under it untouched");
            // The square: its own object, 4 clean corners.
            let pieces: Vec<usize> = (0..3).filter(|&k| k != under).collect();
            let square = *pieces
                .iter()
                .find(|&&k| { let (a, b) = crate::pieces::tests::bounds(s, k); a.dist(sq[0]) < 2.0 && b.dist(sq[2]) < 2.0 })
                .unwrap_or_else(|| panic!("{what}: a piece the square's size"));
            let sp = s.doc.edit_path(square).unwrap();
            assert_eq!(sp.iter().map(|x| x.anchors.len()).sum::<usize>(), 4, "{what}: the square is 4 points");
            assert!(sp.iter().flat_map(|x| x.anchors.iter()).all(|a| !a.has_handles()), "{what}: square corners stay sharp");
            // The rest: the bar's own 4 corners, exactly, and the square a hole.
            let rest = *pieces.iter().find(|&&k| k != square).unwrap();
            let rp = s.doc.edit_path(rest).unwrap();
            assert_eq!(rp.len(), 2, "{what}: the outline and the square's hole");
            assert!(rp.iter().flat_map(|x| x.anchors.iter()).all(|a| !a.has_handles()), "{what}: nothing went soft");
            assert_eq!(rp.iter().map(|x| x.anchors.len()).sum::<usize>(), 8, "{what}: nothing redrawn (4 + 4)");
            // Both light up in Layers.
            let lit = s.layers_lit();
            assert!(lit.contains(&square) && lit.contains(&rest), "{what}: both pieces lit in Layers: {lit:?}");
            assert!(!lit.contains(&under), "{what}: the layer under it not lit");
        }
    }
}

/// Her box test, on a curved shape like hers (an automatic satin with
/// curved sides, a fill, Don't Stitch), selected on top of another layer,
/// with each new tool:
/// - Y walls drawn as a box (Option-clicks), then Make it a cut →
///   the box its own object; the rest keeps its curves exactly, the box a
///   hole in it; Cmd+Z → back as it was, one shape.
/// - Shift+Y straight round the box → cut out the same way.
/// - Shift+S over the box → just the box lights; around it → just the
///   ring; a click selects the one under the pointer.
/// - Y walls as a box, a wall clicked → Delete beside it → that wall
///   gone, nothing cut.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn her_box_test_on_a_curved_shape_with_every_new_tool() {
    const CURVED: &str = "M15 30 Q35 10 60 30 L60 75 Q35 90 15 75 Z";
    for kind in ["blob_satin", "blob_fill", "blob_skip"] {
        for way in ["Y + Make it a cut", "Shift+Y", "Y + Delete"] {
            let what = format!("{kind} / {way}");
            let src = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
                  <path id="under_fill" fill="#888888" d="M5 5 L95 5 L95 95 L5 95 Z"/>
                  <path id="{kind}" fill="#123456" d="{CURVED}"/>
                </svg>"##
            );
            let mut h = harness(&src);
            let before = h.state().doc.edit_path(1).unwrap();
            let under_before = h.state().doc.edit_path(0).unwrap();
            h.state_mut().set_selection(&[1]);
            h.run_steps(1);
            if way == "Shift+Y" {
                h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
            } else {
                h.key_press(Key::Y);
            }
            h.run_steps(2);
            let (lo, hi) = bounds(&h, 1);
            let at = |fx: f64, fy: f64| P::new(lo.x + (hi.x - lo.x) * fx, lo.y + (hi.y - lo.y) * fy);
            let bx = [at(0.35, 0.4), at(0.65, 0.4), at(0.65, 0.6), at(0.35, 0.6)];
            draw_box(&mut h, &bx, way == "Shift+Y");
            assert!(!line_half_drawn(&h), "{what}: the box closed and let go: {}", h.state().status);
            if way != "Shift+Y" {
                assert_eq!(walls(&h), 4, "{what}: four green walls: {}", h.state().status);
                let mid = bx[0].lerp(bx[1], 0.5);
                click(&mut h, mid);
                assert!(h.state().view_tools.split_pick.is_some(), "{what}: the wall picked: {}", h.state().status);
                let near = screen(&h, mid);
                if way == "Y + Delete" {
                    click_button_near(&mut h, "Delete", near);
                    assert_eq!(walls(&h), 3, "{what}: that wall gone: {}", h.state().status);
                    assert_eq!(h.state().doc.shapes.len(), 2, "{what}: nothing cut");
                    continue;
                }
                click_button_near(&mut h, "Make it a cut", near);
            }
            // Cut: the box its own object, the rest exactly as it was round
            // its outside (every point and handle), the box a hole.
            let s = h.state();
            assert_eq!(s.doc.shapes.len(), 3, "{what}: cut out: {}", s.status);
            assert_eq!(s.doc.edit_path(0).unwrap(), under_before, "{what}: the layer under it untouched");
            let pieces = [1usize, 2];
            let box_k = *pieces
                .iter()
                .find(|&&k| { let (a, b) = crate::pieces::tests::bounds(s, k); a.dist(bx[0]) < 2.0 && b.dist(bx[2]) < 2.0 })
                .unwrap_or_else(|| panic!("{what}: a piece the box's size"));
            let rest = if box_k == 1 { 2 } else { 1 };
            let bp = s.doc.edit_path(box_k).unwrap();
            assert_eq!(bp.iter().map(|x| x.anchors.len()).sum::<usize>(), 4, "{what}: the box is 4 corners");
            let rp = s.doc.edit_path(rest).unwrap();
            assert_eq!(rp.len(), 2, "{what}: its outline and the box's hole");
            for a in before.iter().flat_map(|sp| sp.anchors.iter()) {
                assert!(
                    rp.iter().flat_map(|sp| sp.anchors.iter()).any(|b| same_point(a, b)),
                    "{what}: the curve at {:?} kept exactly (nothing redrawn)",
                    a.p
                );
            }
            // Shift+S: just the box lights; around it, just the ring.
            h.key_press_modifiers(Modifiers::SHIFT, Key::S);
            h.run_steps(2);
            h.hover_at(screen(&h, at(0.5, 0.5)));
            h.run_steps(2);
            let (uid, _) = h.state().view_tools.pink_hover.clone().unwrap_or_else(|| panic!("{what}: the box lit"));
            assert_eq!(Some(uid), h.state().doc.shapes.get(box_k).map(|x| x.uid), "{what}: just the box lit");
            h.hover_at(screen(&h, at(0.5, 0.2)));
            h.run_steps(2);
            let (uid, _) = h.state().view_tools.pink_hover.clone().unwrap_or_else(|| panic!("{what}: the ring lit"));
            assert_eq!(Some(uid), h.state().doc.shapes.get(rest).map(|x| x.uid), "{what}: just the ring lit");
            click(&mut h, at(0.5, 0.5));
            assert_eq!(h.state().sel_indices(), vec![box_k], "{what}: a click selects the box");
            // Cmd+Z: back as it was, one shape.
            h.key_press(Key::Escape);
            h.run_steps(2);
            h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
            h.run_steps(3);
            if way != "Shift+Y" {
                // (Make it a cut is one step; the walls drawn before it, more.)
                assert_eq!(h.state().doc.shapes.len(), 2, "{what}: Cmd+Z puts it back in one piece");
            } else {
                assert_eq!(h.state().doc.shapes.len(), 2, "{what}: Cmd+Z puts it back in one piece");
                assert_eq!(h.state().doc.edit_path(1).unwrap(), before, "{what}: exactly as it was");
            }
        }
    }
}

/// Lines too (every tool works on everything): two clicks with Shift+Y
/// across a line → cut exactly there into separate objects, nothing
/// redrawn (its curve the same, its points kept), and it lets go; a closed
/// outline crossed → in two, the thread trimmed there. Plain Y only ever
/// draws walls: the line is left as it is.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn y_and_shift_y_cut_lines_and_outlines_too() {
    for (name, d, cross_x) in [
        ("an open line with a curve", "M20 50 L45 50 C55 50 60 40 80 40", 0.3),
        ("a closed outline", "M20 30 L80 30 L80 70 L20 70 Z", 0.5),
    ] {
        for trim in [false, true] {
            let what = format!("{name}, trim {trim}");
            let src = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
                  <path id="line_run" fill="none" stroke="#123456" stroke-width="0.5" d="{d}"/>
                </svg>"##
            );
            let mut h = harness(&src);
            assert!(matches!(h.state().doc.shapes[0].geometry, zigzag::svg::Geometry::Stroke { .. }), "{what}: a line");
            let before = h.state().doc.edit_path(0).unwrap();
            if trim {
                h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
            } else {
                h.key_press(Key::Y);
            }
            h.run_steps(2);
            let (lo, hi) = bounds(&h, 0);
            let x = lo.x + (hi.x - lo.x) * cross_x;
            click(&mut h, P::new(x, lo.y - 30.0));
            click(&mut h, P::new(x, hi.y + 30.0));
            let s = h.state();
            assert!(!line_half_drawn(&h), "{what}: let go: {}", s.status);
            if !trim {
                // Plain Y separates nothing: the line as it was.
                assert_eq!(s.doc.shapes.len(), 1, "{what}: still one line: {}", s.status);
                assert_eq!(s.doc.edit_path(0).unwrap().len(), before.len(), "{what}: untouched");
                continue;
            }
            assert!(s.doc.shapes.len() >= 2, "{what}: cut: {}", s.status);
            // Every point it had: still there, exactly.
            let after: Vec<zigzag::bezier::Anchor> = (0..s.doc.shapes.len())
                .flat_map(|k| s.doc.edit_path(k).unwrap().into_iter().flat_map(|sp| sp.anchors))
                .collect();
            for a in before.iter().flat_map(|sp| sp.anchors.iter()) {
                assert!(after.iter().any(|b| b.p.dist(a.p) < 0.01), "{what}: the point at {:?} kept", a.p);
            }
            if trim {
                assert!(s.doc.shapes.iter().any(|x| x.params.trim_before == Some(true)), "{what}: trimmed there");
            }
        }
    }
}

/// Y with Option held: the line goes on from each point (corners in one
/// wall); back on its first point it closes and lets go. Let go of Option
/// and the next line is two clicks again. With Shift+Y the closed shape is
/// cut out. On a fill, a satin and Don't Stitch.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn option_held_keeps_the_line_going_and_only_then() {
    for kind in KINDS {
        for trim in [false, true] {
            let what = format!("{kind}, trim {trim}");
            let mut h = harness(&svg(kind));
            let (lo, hi) = bounds(&h, 0);
            let at = |fx: f64, fy: f64| P::new(lo.x + (hi.x - lo.x) * fx, lo.y + (hi.y - lo.y) * fy);
            let sq = [at(0.25, 0.3), at(0.75, 0.3), at(0.75, 0.6), at(0.25, 0.6)];
            if trim {
                h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
            } else {
                h.key_press(Key::Y);
            }
            h.run_steps(2);
            click(&mut h, sq[0]);
            alt_click(&mut h, sq[1]);
            assert!(line_half_drawn(&h), "{what}: Option held: the line goes on: {}", h.state().status);
            alt_click(&mut h, sq[2]);
            alt_click(&mut h, sq[3]);
            assert!(line_half_drawn(&h), "{what}: still going: {}", h.state().status);
            click(&mut h, sq[0]);
            assert!(!line_half_drawn(&h), "{what}: closed on its first point, let go: {}", h.state().status);
            if trim {
                assert_eq!(h.state().doc.shapes.len(), 2, "{what}: cut out: {}", h.state().status);
            } else {
                assert_eq!(walls(&h), 4, "{what}: one wall of four stretches: {}", h.state().status);
                // Without Option: two clicks, let go.
                click(&mut h, at(0.1, 0.8));
                click(&mut h, at(0.9, 0.8));
                assert!(!line_half_drawn(&h), "{what}: no Option: let go after two clicks: {}", h.state().status);
            }
        }
    }
}

fn tap_shift(h: &mut Harness<'_, Studio>) {
    h.event(egui::Event::ModifiersChanged(Modifiers::SHIFT));
    h.run_steps(2);
    h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(2);
}

/// In Y, Shift tapped once (pressed and let go) switches to pink: the
/// lines drawn after cut (two clicks, let go). Tapped again: green walls.
/// Shift+Y from another tool starts pink and stays pink when Shift is let
/// go. On a fill, a satin and Don't Stitch.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn in_y_a_shift_tap_switches_green_and_pink() {
    for kind in KINDS {
        let mut h = harness(&svg(kind));
        h.key_press(Key::Y);
        h.run_steps(2);
        assert!(!h.state().view_tools.split_trim, "{kind}: Y starts green");
        tap_shift(&mut h);
        assert_eq!(h.state().tool, Tool::Split, "{kind}: still Y");
        assert!(h.state().view_tools.split_trim, "{kind}: Shift tapped: pink");
        let (lo, hi) = bounds(&h, 0);
        let y = lo.y + (hi.y - lo.y) * 0.3;
        click(&mut h, P::new(lo.x - 1.0, y));
        click(&mut h, P::new(hi.x + 1.0, y));
        assert_eq!(h.state().doc.shapes.len(), 2, "{kind}: pink cuts: {}", h.state().status);
        assert!(!line_half_drawn(&h), "{kind}: let go after two clicks");
        assert!(h.state().view_tools.split_trim, "{kind}: still pink after a cut");
        tap_shift(&mut h);
        assert!(!h.state().view_tools.split_trim, "{kind}: tapped again: green");
        let k = (0..2).max_by(|&a, &b| bounds(&h, a).1.y.total_cmp(&bounds(&h, b).1.y)).unwrap();
        let (lo, hi) = bounds(&h, k);
        let y = (lo.y + hi.y) / 2.0;
        click(&mut h, P::new(lo.x - 1.0, y));
        click(&mut h, P::new(hi.x + 1.0, y));
        assert_eq!(h.state().doc.shapes.len(), 2, "{kind}: green separates nothing: {}", h.state().status);
        assert_eq!(walls(&h), 1, "{kind}: a wall: {}", h.state().status);
        // Shift+Y from the arrow: pink, and letting go of Shift keeps it pink.
        esc(&mut h);
        esc(&mut h);
        h.event(egui::Event::ModifiersChanged(Modifiers::SHIFT));
        h.run_steps(1);
        h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
        h.run_steps(2);
        h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
        h.run_steps(2);
        assert!(h.state().tool == Tool::Split && h.state().view_tools.split_trim, "{kind}: Shift+Y stays pink");
    }
}

fn drag_px(h: &mut Harness<'_, Studio>, from: egui::Pos2, to: egui::Pos2, alt: bool) {
    let m = if alt { Modifiers::ALT } else { Modifiers::NONE };
    h.hover_at(from);
    h.run_steps(1);
    if alt {
        h.event(egui::Event::ModifiersChanged(Modifiers::ALT));
    }
    h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: m });
    h.run_steps(1);
    for k in 1..=6 {
        h.hover_at(from + (to - from) * (k as f32 / 6.0));
        h.run_steps(1);
    }
    h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: m });
    h.run_steps(1);
    if alt {
        h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    }
    h.run_steps(2);
}

/// Curving a wall the Illustrator way, with real drags, on a fill, a
/// satin and Don't Stitch: a wall dragged in the middle curves, with a
/// handle out of each end; a handle dragged reshapes it; both handles
/// back on their ends make it straight; Option on a wall's end pulls a
/// handle out; the curve is one wall (a click picks it, Delete takes it
/// all away); Cmd+Z undoes.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn a_wall_curves_like_illustrator_with_handles_on_every_kind() {
    for kind in ["x_fill", "x_satin", "x_skip"] {
        let what = kind.to_string();
        let mut h = harness(&shape_svg(kind, "M20 20 L60 20 L60 70 L20 70 Z"));
        h.state_mut().set_selection(&[0]);
        h.run_steps(1);
        h.key_press(Key::Y);
        h.run_steps(2);
        let (lo, hi) = bounds(&h, 0);
        let my = (lo.y + hi.y) / 2.0;
        let (a, b) = (P::new(lo.x, my), P::new(hi.x, my));
        click(&mut h, a);
        click(&mut h, b);
        assert_eq!(walls(&h), 1, "{what}: a wall: {}", h.state().status);
        let curves = |h: &Harness<'_, Studio>| h.state().doc.wall_curves(0);
        // Its middle dragged down: a curve with two handles.
        let mid = screen(&h, a.lerp(b, 0.5));
        drag_px(&mut h, mid, mid + Vec2::new(0.0, 40.0), false);
        let c = curves(&h);
        assert_eq!(c.len(), 1, "{what}: curved: {}", h.state().status);
        assert!(c[0][1].dist(c[0][0]) > 1.0 && c[0][2].dist(c[0][3]) > 1.0, "{what}: a handle out of each end");
        let low = screen(&h, zigzag::document::curve_at(&c[0], 0.5));
        assert!((low.y - (mid.y + 40.0)).abs() < 4.0, "{what}: through where it was dragged: {low:?} vs {mid:?}");
        // A handle dragged: the curve follows.
        let hp = screen(&h, c[0][1]);
        drag_px(&mut h, hp, hp + Vec2::new(0.0, -60.0), false);
        let c2 = curves(&h);
        assert_eq!(c2.len(), 1, "{what}: still one curve: {}", h.state().status);
        assert!((screen(&h, c2[0][1]).y - (hp.y - 60.0)).abs() < 3.0, "{what}: the handle where it was let go");
        assert!(c2[0][2].dist(c[0][2]) < 0.5, "{what}: the other handle stays");
        // Both handles back onto their ends: straight, one wall again.
        let e0 = screen(&h, c2[0][0]);
        let h1 = screen(&h, c2[0][1]);
        drag_px(&mut h, h1, e0 + Vec2::new(3.0, 0.0), false);
        let c3 = curves(&h);
        assert_eq!(c3.len(), 1, "{what}: one handle back: still curved");
        let e3 = screen(&h, c3[0][3]);
        let h2 = screen(&h, c3[0][2]);
        drag_px(&mut h, h2, e3 + Vec2::new(-3.0, 0.0), false);
        assert!(curves(&h).is_empty(), "{what}: both back: straight: {}", h.state().status);
        assert_eq!(walls(&h), 1, "{what}: one straight wall");
        // Option on its end, dragged: a handle comes out of it.
        let undo_before = h.state().undo.len();
        let ea = screen(&h, a);
        drag_px(&mut h, ea, ea + Vec2::new(30.0, -30.0), true);
        let c4 = curves(&h);
        assert_eq!(c4.len(), 1, "{what}: Option pulled a handle out: {}", h.state().status);
        assert!(c4[0][0].dist(a) < 1.5 || c4[0][3].dist(a) < 1.5, "{what}: the end didn't move");
        assert!(h.state().doc.shapes.len() == 1, "{what}: nothing separated");
        // Cmd+Z: straight again.
        h.hover_at(h.state().canvas_rect.left_top() + Vec2::new(5.0, 5.0));
        h.run_steps(1);
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run_steps(3);
        assert!(curves(&h).is_empty() && h.state().undo.len() == undo_before, "{what}: Cmd+Z undoes the curve");
        // Curved again, clicked on the curve: picked; Delete: all of it gone.
        drag_px(&mut h, mid, mid + Vec2::new(0.0, 40.0), false);
        let c5 = curves(&h);
        assert_eq!(c5.len(), 1, "{what}");
        click(&mut h, zigzag::document::curve_at(&c5[0], 0.3));
        assert!(h.state().view_tools.split_pick.is_some(), "{what}: the curved wall picked: {}", h.state().status);
        h.hover_at(h.state().canvas_rect.left_top() + Vec2::new(5.0, 5.0));
        h.run_steps(1);
        h.key_press(Key::Delete);
        h.run_steps(2);
        assert_eq!(walls(&h), 0, "{what}: Delete takes the whole curved wall: {}", h.state().status);
        assert!(!line_half_drawn(&h), "{what}: nothing half-drawn");
    }
}

/// After a cut, the cut stays as a pink line on both pieces. In Y (green
/// or pink) a click on it picks it, with Make it a wall beside it: the two
/// join back into one object exactly as it was (every point and handle),
/// with a green wall where the cut was. Straight across, and a square cut
/// out of the middle. On a fill, a satin and Don't Stitch.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn a_pink_cut_clicked_goes_back_to_a_green_wall() {
    for kind in KINDS {
        for way in ["across", "a square cut out"] {
            let what = format!("{kind} / {way}");
            let mut h = harness(&svg(kind));
            let before = h.state().doc.edit_path(0).unwrap();
            let (lo, hi) = bounds(&h, 0);
            let at = |fx: f64, fy: f64| P::new(lo.x + (hi.x - lo.x) * fx, lo.y + (hi.y - lo.y) * fy);
            let probe = if way == "across" {
                h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
                h.run_steps(2);
                click(&mut h, P::new(lo.x - 1.0, (lo.y + hi.y) / 2.0));
                click(&mut h, P::new(hi.x + 1.0, (lo.y + hi.y) / 2.0));
                P::new(lo.x + (hi.x - lo.x) * 0.4, (lo.y + hi.y) / 2.0)
            } else {
                let sq = [at(0.25, 0.3), at(0.75, 0.3), at(0.75, 0.6), at(0.25, 0.6)];
                draw_box(&mut h, &sq, true);
                sq[0].lerp(sq[1], 0.5)
            };
            assert_eq!(h.state().doc.shapes.len(), 2, "{what}: cut: {}", h.state().status);
            assert!(h.state().doc.shapes.iter().all(|s| s.params.cuts.as_ref().is_some_and(|c| !c.is_empty())), "{what}: both pieces keep the pink line");
            // Green Y: a click on the pink line picks it.
            if h.state().view_tools.split_trim {
                tap_shift(&mut h);
            }
            click(&mut h, probe);
            assert!(h.state().view_tools.cut_pick.is_some(), "{what}: the pink line picked: {}", h.state().status);
            let near = screen(&h, probe);
            click_button_near(&mut h, "Make it a wall", near);
            let s = h.state();
            assert_eq!(s.doc.shapes.len(), 1, "{what}: joined into one: {}", s.status);
            assert!(walls(&h) >= 1, "{what}: a green wall where the cut was: {}", s.status);
            let after = s.doc.edit_path(0).unwrap();
            for a in before.iter().flat_map(|sp| sp.anchors.iter()) {
                assert!(
                    after.iter().flat_map(|sp| sp.anchors.iter()).any(|b| same_point(a, b)),
                    "{what}: the point at {:?} back as it was",
                    a.p
                );
            }
            assert_eq!(after.len(), before.len(), "{what}: no hole left behind");
        }
    }
}

/// Y: every wall's two ends are dots she can drag — on every kind of
/// shape, the shape selected or not: the end moves where she lets go.
#[test]
#[ignore = "legacy cut tools off (Dec 13 untangle)"]
fn a_wall_end_drags_on_every_kind_selected_or_not() {
    for kind in KINDS {
        for selected in [true, false] {
            let mut h = harness(&svg(kind));
            h.key_press(Key::Y);
            h.run_steps(2);
            let (lo, hi) = bounds(&h, 0);
            let y = (lo.y + hi.y) / 2.0;
            let (a, b) = (P::new(lo.x, y), P::new(hi.x, y));
            click(&mut h, a);
            click(&mut h, b);
            assert_eq!(walls(&h), 1, "{kind}: a wall: {}", h.state().status);
            if !selected {
                h.state_mut().set_selection(&[]);
                h.run_steps(2);
            }
            let from = screen(&h, b);
            drag_px(&mut h, from, from + Vec2::new(0.0, 25.0), false);
            let l = h.state().doc.shapes[0].params.splits.clone().unwrap_or_default();
            assert_eq!(l.len(), 1, "{kind} selected {selected}: still one wall: {}", h.state().status);
            let ends = [P::new(l[0][0] * 10.0, l[0][1] * 10.0), P::new(l[0][2] * 10.0, l[0][3] * 10.0)];
            assert!(ends.iter().any(|e| e.dist(a) < 0.5), "{kind} selected {selected}: the other end stayed: {ends:?}");
            assert!(ends.iter().all(|e| e.dist(b) > 1.0), "{kind} selected {selected}: the dragged end moved: {ends:?} — {}", h.state().status);
        }
    }
}
