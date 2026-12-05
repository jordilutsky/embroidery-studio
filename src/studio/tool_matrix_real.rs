#![cfg(test)]

//! Y and Shift+Y on Jordi's own design (the Nashville–Edmonton 1000, with
//! its bridge and pump jack), with real clicks, on every object in it.
//! The design isn't in the repository: GitHub hands it to the tests from
//! an encrypted secret (DESIGN_1000 is its path). Without it these say so
//! and pass. Nothing of the design is printed — only object names.

use crate::app::{Studio, Tool};
use eframe::egui::{self, Key, Modifiers, Vec2};
use egui_kittest::Harness;
use zigzag::geom::P;

fn design() -> Option<String> {
    let path = std::env::var("DESIGN_1000").ok()?;
    std::fs::read_to_string(path).ok()
}

fn harness(src: &str) -> Harness<'static, Studio> {
    let doc = zigzag::document::Document::from_svg(src, "t", None).unwrap();
    let mut h = Harness::builder()
        .with_size(Vec2::new(1400.0, 1000.0))
        .build_ui_state(|ui, s: &mut Studio| s.frame(ui), Studio::with_file(None, None));
    h.state_mut().dock.task_bar = false;
    // (Stitches planned in the background, as in the app: a click takes
    // as long as it would for her, not as long as replanning everything.)
    h.state_mut().planner.timed = true;
    h.state_mut().set_document(doc);
    h.run_steps(3);
    h
}

fn click(h: &mut Harness<'_, Studio>, q: P) {
    let at = h.state().view.to_screen(h.state().canvas_rect, q);
    h.hover_at(at);
    h.run_steps(1);
    h.drag_at(at);
    h.run_steps(1);
    h.drop_at(at);
    h.run_steps(2);
}

fn undo(h: &mut Harness<'_, Studio>) {
    let c = h.state().canvas_rect.center();
    h.hover_at(c);
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
}

/// Each object's outline, by uid (to see nothing else changed).
fn outlines(h: &Harness<'_, Studio>) -> Vec<(usize, String)> {
    h.state().doc.shapes.iter().map(|s| (s.uid, format!("{:?}", s.geometry))).collect()
}

/// Every object in her design, selected, then a line drawn across its
/// middle: with Shift+Y (pink) it's split in two or more — every other
/// object exactly as it was — and Cmd+Z puts it back; with Y (green) it
/// gets a wall and nothing is separated. Each line two clicks, let go.
#[test]
fn y_and_shift_y_on_every_object_in_her_1000_design() {
    let Some(src) = design() else {
        println!("her design isn't here (DESIGN_1000 not set): skipped");
        return;
    };
    let mut h = harness(&src);
    let n = h.state().doc.shapes.len();
    assert!(n > 20, "her design loaded: {n} objects");
    let mut problems: Vec<String> = Vec::new();
    for i in 0..n {
        let s = &h.state().doc.shapes[i];
        if s.params.hidden() {
            continue;
        }
        let name = h.state().names.get(i).cloned().unwrap_or_default();
        // (DESIGN_ONLY: only the objects whose names have that in them.)
        if let Ok(only) = std::env::var("DESIGN_ONLY")
            && !only.is_empty()
            && !only.split(',').any(|o| name.contains(o.trim()))
        {
            continue;
        }
        let filled = matches!(s.geometry, zigzag::svg::Geometry::Fill { .. });
        let (lo, hi) = crate::pieces::tests::bounds(h.state(), i);
        if hi.x - lo.x < 3.0 || hi.y - lo.y < 3.0 {
            continue;
        }
        let uid = s.uid;
        let y = (lo.y + hi.y) / 2.0;
        // (Zoomed in on it, as she would be, so both clicks are on the
        // canvas, not under a panel.)
        {
            let r = h.state().canvas_rect;
            let c = P::new((lo.x + hi.x) / 2.0, y);
            h.state_mut().view.fit(r, c, (hi.x - lo.x) / 10.0 + 1.0, (hi.y - lo.y) / 10.0 + 1.0);
            h.run_steps(1);
        }
        let t0 = std::time::Instant::now();
        println!("[{i}/{n}] {name} ({})", if filled { "filled" } else { "line" });
        let before = outlines(&h);
        for pink in [true, false] {
            if !filled && !pink {
                continue;
            }
            h.state_mut().set_tool(Tool::Select);
            h.run_steps(1);
            let k = h.state().doc.shapes.iter().position(|x| x.uid == uid).unwrap();
            h.state_mut().set_selection(&[k]);
            h.run_steps(1);
            if pink {
                h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
            } else {
                h.key_press(Key::Y);
            }
            h.run_steps(2);
            let walls_before: usize = h.state().doc.shapes.iter().map(|s| s.params.splits.as_ref().map_or(0, Vec::len)).sum();
            // (Where the pointer is, said when something goes wrong.)
            let mut said = Vec::new();
            for q in [P::new(lo.x - 1.0, y), P::new(hi.x + 1.0, y)] {
                let at = h.state().view.to_screen(h.state().canvas_rect, q);
                let on = h.state().canvas_rect.contains(at);
                let t = std::time::Instant::now();
                click(&mut h, q);
                println!("      {} click: {:.1} s", if pink { "Shift+Y" } else { "Y" }, t.elapsed().as_secs_f32());
                let v = &h.state().view_tools;
                said.push(format!(
                    "click on canvas {on}, layer {:?}: from {:?} close {:?} pick {:?} wand {} | {}",
                    h.ctx.layer_id_at(at).map(|l| l.order),
                    v.split_from.is_some(),
                    v.close_from.is_some(),
                    v.split_pick.is_some(),
                    v.wand.is_some(),
                    h.state().status
                ));
            }
            let st = h.state();
            let v = &st.view_tools;
            let kind = format!("{:?}", st.doc.shapes.iter().find(|x| x.uid == uid).map(|x| x.params.kind));
            let why = format!("\n      {kind}\n      {}", said.join("\n      "));
            if v.split_from.is_some() || v.close_from.is_some() {
                problems.push(format!("{name} ({}): not let go after two clicks{why}", if pink { "Shift+Y" } else { "Y" }));
            }
            if pink {
                let after = outlines(&h);
                if after.len() <= n {
                    problems.push(format!("{name} (Shift+Y): not split{why}"));
                } else {
                    // Every other object exactly as it was.
                    for (u, g) in &before {
                        if *u != uid && !after.iter().any(|(u2, g2)| u2 == u && g2 == g) {
                            problems.push(format!("{name} (Shift+Y): another object changed"));
                            break;
                        }
                    }
                }
            } else {
                let walls: usize = st.doc.shapes.iter().map(|s| s.params.splits.as_ref().map_or(0, Vec::len)).sum();
                if st.doc.shapes.len() != n {
                    problems.push(format!("{name} (Y): separated (Y only draws a wall){why}"));
                } else if walls <= walls_before {
                    problems.push(format!("{name} (Y): no wall{why}"));
                }
            }
            let t = std::time::Instant::now();
            undo(&mut h);
            println!("      Cmd+Z: {:.1} s", t.elapsed().as_secs_f32());
            if outlines(&h) != before {
                problems.push(format!("{name} ({}): Cmd+Z didn't put it back", if pink { "Shift+Y" } else { "Y" }));
                // Start again from her design, so one problem isn't many.
                h = harness(&src);
            }
            h.key_press(Key::Escape);
            h.run_steps(1);
            h.key_press(Key::Escape);
            h.run_steps(1);
        }
        let took = t0.elapsed().as_secs_f32();
        println!("    done in {took:.1} s");
        if took > 20.0 {
            problems.push(format!("{name}: slow — {took:.0} s for its cut and wall"));
        }
    }
    let _ = egui::Pos2::ZERO;
    assert!(problems.is_empty(), "{} problems on her design:\n{}", problems.len(), problems.join("\n"));
}
