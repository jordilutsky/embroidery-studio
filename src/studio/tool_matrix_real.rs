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
        let filled = matches!(s.geometry, zigzag::svg::Geometry::Fill { .. });
        let (lo, hi) = crate::pieces::tests::bounds(h.state(), i);
        if hi.x - lo.x < 3.0 || hi.y - lo.y < 3.0 {
            continue;
        }
        let uid = s.uid;
        let y = (lo.y + hi.y) / 2.0;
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
            click(&mut h, P::new(lo.x - 1.0, y));
            click(&mut h, P::new(hi.x + 1.0, y));
            let st = h.state();
            let v = &st.view_tools;
            if v.split_from.is_some() || v.close_from.is_some() {
                problems.push(format!("{name} ({}): not let go after two clicks: {}", if pink { "Shift+Y" } else { "Y" }, st.status));
            }
            if pink {
                let after = outlines(&h);
                if after.len() <= n {
                    problems.push(format!("{name} (Shift+Y): not split: {}", st.status));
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
                    problems.push(format!("{name} (Y): separated (Y only draws a wall): {}", st.status));
                } else if walls <= walls_before {
                    problems.push(format!("{name} (Y): no wall: {}", st.status));
                }
            }
            undo(&mut h);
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
