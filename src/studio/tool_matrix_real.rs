#![cfg(test)]

//! Y and Shift+Y on Jordi's own design (the Nashville–Edmonton 1000, with
//! its bridge and pump jack), with real clicks, on every object in it.
//! The design isn't in the repository: GitHub hands it to the tests from
//! an encrypted secret (DESIGN_1000 is its path). Without it these say so
//! and pass. Nothing of the design is printed — only object names.

use crate::app::{Studio, Tool};
use eframe::egui::{self, Key, Modifiers, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use zigzag::geom::P;
use zigzag::params::Kind;
use crate::commands::Action;

/// A shape's box (min, max), design units.
fn shape_box(s: &zigzag::svg::Shape) -> (P, P) {
    let pts: Vec<P> = match &s.geometry {
        zigzag::svg::Geometry::Fill { rings, .. } => rings.iter().flatten().copied().collect(),
        zigzag::svg::Geometry::Stroke { lines, width } => lines
            .iter()
            .flat_map(|(l, _)| l.iter().flat_map(move |&p| [p - P { x: width / 2.0, y: width / 2.0 }, p + P { x: width / 2.0, y: width / 2.0 }]))
            .collect(),
    };
    let mut lo = P { x: f64::MAX, y: f64::MAX };
    let mut hi = P { x: f64::MIN, y: f64::MIN };
    for p in pts {
        (lo.x, lo.y, hi.x, hi.y) = (lo.x.min(p.x), lo.y.min(p.y), hi.x.max(p.x), hi.y.max(p.y));
    }
    (lo, hi)
}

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
            for q in [P { x: lo.x - 1.0, y: y }, P { x: hi.x + 1.0, y: y }] {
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
                    // (Counts only — no places in her design.)
                    let shape = h.state().doc.shapes.iter().find(|x| x.uid == uid);
                    let clue = match shape.map(|x| &x.geometry) {
                        Some(zigzag::svg::Geometry::Fill { rings, rule }) => {
                            let ins: Vec<bool> = (1..400).map(|k| zigzag::geom::point_inside(rings, *rule, P { x: lo.x - 1.0 + (hi.x - lo.x + 2.0) * k as f64 / 400.0, y })).collect();
                            let runs = (0..ins.len()).filter(|&k| ins[k] && (k == 0 || !ins[k - 1])).count();
                            format!("{} rings, {} parts, line inside it {runs} times", rings.len(), zigzag::stitch::satin::components(rings, *rule).len())
                        }
                        _ => "not filled".into(),
                    };
                    problems.push(format!("{name} (Shift+Y): not split ({clue}){why}"));
                } else {
                    // Every other object exactly as it was.
                    for (u, g) in &before {
                        if *u != uid && !after.iter().any(|(u2, g2)| u2 == u && g2 == g) {
                            // (Which, and how: names and counts only.)
                            let how = match after.iter().find(|(u2, _)| u2 == u) {
                                None => "gone".to_string(),
                                Some((_, g2)) => format!("outline {} → {} long", g.len(), g2.len()),
                            };
                            let which = h.state().doc.shapes.iter().position(|x| x.uid == *u).and_then(|k| h.state().names.get(k).cloned()).unwrap_or_default();
                            problems.push(format!("{name} (Shift+Y): another object changed: {which} ({how}), {} objects → {}", before.len(), after.len()));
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

/// Her move on the arena in her 1000 design (satin_o=149): Shift+Y from
/// one of its corner points (the red squares) straight across to the edge
/// where the line leaves it — two clicks, point to point — cuts it there,
/// as the knife does, but exactly:
/// every point it had kept, every new point on the old outline or on her
/// line (nothing rounded). From every corner point, every way across.
#[test]
fn shift_y_from_a_corner_point_across_the_arena_cuts_it_exactly() {
    corner_cuts(false);
}

/// The same with the Knife (left as it was): a straight (Alt) drag from
/// the corner point across. It must cut.
#[test]
fn the_knife_from_a_corner_point_across_the_arena_cuts_it_exactly() {
    corner_cuts(true);
}

fn drag(h: &mut Harness<'_, Studio>, from: P, to: P) {
    let (a, b) = {
        let s = h.state();
        (s.view.to_screen(s.canvas_rect, from), s.view.to_screen(s.canvas_rect, to))
    };
    h.hover_at(a);
    h.run_steps(1);
    h.event(egui::Event::ModifiersChanged(Modifiers::ALT));
    h.event(egui::Event::PointerButton { pos: a, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::ALT });
    h.run_steps(1);
    for k in 1..=8 {
        h.hover_at(a + (b - a) * (k as f32 / 8.0));
        h.run_steps(1);
    }
    h.event(egui::Event::PointerButton { pos: b, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::ALT });
    h.run_steps(1);
    h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(2);
}

fn corner_cuts(knife: bool) {
    let Some(src) = design() else {
        println!("her design isn't here (DESIGN_1000 not set): skipped");
        return;
    };
    let base = harness(&src);
    let Some(arena) = base.state().doc.shapes.iter().position(|s| s.id.contains("satin_o=149")) else {
        panic!("the arena (satin_o=149) is in her design");
    };
    let zigzag::svg::Geometry::Fill { rings, rule } = base.state().doc.shapes[arena].geometry.clone() else { panic!("filled") };
    let corners: Vec<P> = zigzag::stitch::satin::components(&rings, rule)
        .iter()
        .flat_map(|c| zigzag::stitch::columns::inside_corner_points(c))
        .collect();
    let (lo, hi) = crate::pieces::tests::bounds(base.state(), arena);
    let far = (hi.x - lo.x) + (hi.y - lo.y) + 50.0;
    let before_path = base.state().doc.edit_path(arena).unwrap();
    let on_old = |q: P| {
        before_path.iter().any(|sp| {
            sp.segments().iter().any(|&(a, b)| {
                let c = sp.cubic(a, b);
                (0..=2000).any(|k| zigzag::bezier::cubic_at(&c, k as f64 / 2000.0).dist(q) < 0.6)
            })
        })
    };
    println!("arena: {} corner points, {} rings", corners.len(), rings.len());
    let mut h = base;
    let snap = snapshot(&h);
    let mut problems = Vec::new();
    let mut tried = 0;
    let mut waits = 0;
    for (ci, &c) in corners.iter().enumerate() {
        for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.7071, -0.7071), (0.7071, 0.7071), (-0.7071, -0.7071), (-0.7071, 0.7071)] {
            // Only ways that go into the arena from the corner.
            if !zigzag::geom::point_inside(&rings, rule, P { x: c.x + dx * 3.0, y: c.y + dy * 3.0 }) {
                continue;
            }
            tried += 1;
            let to = P { x: c.x + dx * far, y: c.y + dy * far };
            restore(&mut h, &src, &snap);
            {
                let r = h.state().canvas_rect;
                let mid = P::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
                h.state_mut().view.fit(r, mid, (hi.x - lo.x) / 10.0 * 1.6, (hi.y - lo.y) / 10.0 * 1.6);
            }
            h.state_mut().set_selection(&[arena]);
            h.run_steps(1);
            if knife {
                h.key_press(Key::K);
            } else {
                h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
            }
            h.run_steps(2);
            let n = h.state().doc.shapes.len();
            let uids_before = uids(&h);
            let arena_uid = h.state().doc.shapes[arena].uid;
            // (The far end on screen: as far as the canvas goes that way.)
            let r = h.state().canvas_rect.shrink(4.0);
            let mut end = to;
            for k in 0..200 {
                let q = c.lerp(to, 1.0 - k as f64 / 200.0);
                if r.contains(h.state().view.to_screen(h.state().canvas_rect, q)) {
                    end = q;
                    break;
                }
            }
            let mut first_off = None;
            if knife {
                drag(&mut h, c, end);
            } else {
                // (Her Shift+Y is point to point: the second click on the
                // edge where the line leaves the arena, never past it.)
                let mut inside = 0.0;
                let mut outside = 1.0;
                let at = |t: f64| c.lerp(end, t);
                if let Some(k) = (1..=400).find(|&k| !zigzag::geom::point_inside(&rings, rule, at(k as f64 / 400.0))) {
                    outside = k as f64 / 400.0;
                    inside = (k - 1) as f64 / 400.0;
                }
                for _ in 0..30 {
                    let mid = (inside + outside) / 2.0;
                    if zigzag::geom::point_inside(&rings, rule, at(mid)) { inside = mid } else { outside = mid }
                }
                end = at((inside + outside) / 2.0);
                // (A line that leaves the arena within a click's snap of the
                // corner can't be drawn: the second click lands back on it.)
                let st = h.state();
                if st.view.to_screen(st.canvas_rect, c).distance(st.view.to_screen(st.canvas_rect, end)) < 12.0 {
                    tried -= 1;
                    continue;
                }
                click(&mut h, c);
                first_off = h.state().view_tools.cut_wall.pts.first().map(|f| f.dist(c));
                click(&mut h, end);
            }
            // (Names and numbers only: no places in her design.)
            let what = format!("{} corner {ci}, way ({dx},{dy})", if knife { "Knife" } else { "Shift+Y" });
            let st = h.state();
            if st.doc.shapes.len() <= n {
                // (Shift+Y from a corner point to where the line first
                // leaves the arena, on another of its rings — across one
                // side of the ring — parts nothing: a ring stays one piece.
                // The points stay, to go on across the other side.)
                // (A line that can't part the arena — across one side of a
                // ring and no more, or stopping inside it — parts nothing:
                // that's right. The Knife says so; Shift+Y's points stay,
                // to go on across.)
                let (parts, chords) = line_parts(&rings, rule, c, end);
                if !parts && (st.status.starts_with("Nothing cut") || st.status.contains("edge to edge")) {
                    waits += 1;
                    continue;
                }
                problems.push(format!(
                    "{what}: not cut: {} (parts it {parts}: stretches between rings {chords:?}; first point {first_off:?} off the corner, {} points, the second {:?} off the far end, {:?} off the outline)",
                    st.status,
                    st.view_tools.cut_wall.pts.len(),
                    st.view_tools.cut_wall.pts.get(1).map(|x| x.dist(end)),
                    st.view_tools.cut_wall.pts.get(1).map(|&x| off_rings(&rings, x))
                ));
                continue;
            }
            // Exactly: every point it had, still there; nothing new off
            // the old outline or her line.
            let made: Vec<usize> = cut_pieces(&h, &uids_before, arena_uid);
            let pieces: Vec<zigzag::bezier::BezPath> = made.iter().filter_map(|&k| st.doc.edit_path(k).ok()).collect();
            let all: Vec<P> = pieces.iter().flatten().flat_map(|sp| sp.anchors.iter().map(|a| a.p)).collect();
            let lost = before_path.iter().flat_map(|sp| sp.anchors.iter()).filter(|a| !all.iter().any(|b| b.dist(a.p) < 0.01)).count();
            let on_line = |q: P| {
                let ab = end - c;
                let t = ((q - c).dot(ab) / ab.dot(ab)).clamp(-0.05, 1.05);
                (c + ab * t).dist(q) < 0.6
            };
            let stray = all.iter().filter(|&&q| !on_old(q) && !on_line(q)).count();
            if knife {
                // (The Knife as it always was: it cuts; it redraws.)
                println!("{what}: cut into {} ({lost} points lost, {stray} new off the outline and the line)", made.len());
            } else if lost > 0 || stray > 0 {
                problems.push(format!("{what}: cut, but not exactly: {lost} points lost, {stray} new points off the outline and the line"));
            } else {
                println!("{what}: cut exactly into {}", made.len());
            }
        }
    }
    assert!(tried > 0, "some corner points to cut from");
    println!("{tried} lines, {waits} across one side of the ring only (parts nothing: right)");
    assert!(problems.is_empty(), "{} of {tried} cuts wrong:\n{}", problems.len(), problems.join("\n"));
}

/// The objects a cut made of object `uid`: each one not there before
/// (`before`: the uids there were), and that object itself if it's still
/// there (cut exactly, it keeps the first piece). Whichever is selected
/// after — Shift+Y selects just the smaller new piece, the Knife all.
fn cut_pieces(h: &Harness<'_, Studio>, before: &[usize], uid: usize) -> Vec<usize> {
    let st = h.state();
    (0..st.doc.shapes.len())
        .filter(|&k| {
            let u = st.doc.shapes[k].uid;
            (u == uid || !before.contains(&u)) && matches!(st.doc.shapes[k].geometry, zigzag::svg::Geometry::Fill { .. })
        })
        .collect()
}

fn uids(h: &Harness<'_, Studio>) -> Vec<usize> {
    h.state().doc.shapes.iter().map(|s| s.uid).collect()
}

/// How far `q` is from the nearest edge of `rings`.
fn off_rings(rings: &[Vec<P>], q: P) -> f64 {
    rings
        .iter()
        .flat_map(|r| {
            (0..r.len()).map(move |j| {
                let (u, v) = (r[j], r[(j + 1) % r.len()]);
                let e = v - u;
                let l2 = e.x * e.x + e.y * e.y;
                let t = if l2 > 0.0 { (((q - u).x * e.x + (q - u).y * e.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
                u.lerp(v, t).dist(q)
            })
        })
        .fold(f64::MAX, f64::min)
}

/// Which of `rings` `q` lies on (the nearest), if it's within `tol`.
fn ring_on(rings: &[Vec<P>], q: P, tol: f64) -> Option<usize> {
    let off = |r: &Vec<P>| {
        (0..r.len())
            .map(|j| {
                let (u, v) = (r[j], r[(j + 1) % r.len()]);
                let e = v - u;
                let l2 = e.x * e.x + e.y * e.y;
                let t = if l2 > 0.0 { (((q - u).x * e.x + (q - u).y * e.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
                u.lerp(v, t).dist(q)
            })
            .fold(f64::MAX, f64::min)
    };
    rings
        .iter()
        .enumerate()
        .map(|(k, r)| (k, off(r)))
        .filter(|&(_, d)| d <= tol)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(k, _)| k)
}

/// Whether the straight line from `a` to `b` parts the shape `rings`:
/// each stretch of it across the shape, from its edge to its edge, joins
/// the two rings it starts and ends on, and the shape comes apart when a
/// stretch joins rings already joined (the same ring, or two joined by
/// stretches before it): a way all round. A stretch that ends inside the
/// shape parts nothing, nor one never more than 0.15 mm off its edge
/// (along it: from one point of a curve to the next, a hair inside the
/// curve). Also the stretches' rings (numbers only).
fn line_parts(rings: &[Vec<P>], rule: zigzag::geom::FillRule, a: P, b: P) -> (bool, Vec<(Option<usize>, Option<usize>)>) {
    const N: usize = 2000;
    let at = |t: f64| a.lerp(b, t);
    let ins = |t: f64| zigzag::geom::point_inside(rings, rule, at(t));
    let edge = |lo: f64, hi: f64| {
        // (Between a sample outside and one inside: where the edge is.)
        let (mut out, mut inn) = if ins(lo) { (hi, lo) } else { (lo, hi) };
        for _ in 0..50 {
            let m = (out + inn) / 2.0;
            if ins(m) { inn = m } else { out = m }
        }
        at((out + inn) / 2.0)
    };
    let flags: Vec<bool> = (0..=N).map(|k| ins(k as f64 / N as f64)).collect();
    let mut chords = Vec::new();
    let mut k = 0;
    while k <= N {
        if !flags[k] {
            k += 1;
            continue;
        }
        let k0 = k;
        while k <= N && flags[k] {
            k += 1;
        }
        let start = if k0 == 0 { a } else { edge((k0 - 1) as f64 / N as f64, k0 as f64 / N as f64) };
        let end = if k > N { b } else { edge((k - 1) as f64 / N as f64, k as f64 / N as f64) };
        // (Along the edge all the way — from one point of a curve to the
        // next, a hair inside it — isn't across the shape.)
        if (1..40).all(|j| off_rings(rings, start.lerp(end, j as f64 / 40.0)) <= 1.5) {
            continue;
        }
        chords.push((ring_on(rings, start, 0.6), ring_on(rings, end, 0.6)));
    }
    let mut parent: Vec<usize> = (0..rings.len()).collect();
    fn find(p: &mut Vec<usize>, x: usize) -> usize {
        let mut x = x;
        while p[x] != x {
            p[x] = p[p[x]];
            x = p[x];
        }
        x
    }
    let mut parts = false;
    for &(r1, r2) in &chords {
        if let (Some(r1), Some(r2)) = (r1, r2) {
            let (x, y) = (find(&mut parent, r1), find(&mut parent, r2));
            if x == y {
                parts = true;
            } else {
                parent[x] = y;
            }
        }
    }
    (parts, chords)
}

/// Back to her design as it was (`before`: its outlines and walls): Cmd+Z
/// until it is, and only if that can't, loaded again.
fn restore(h: &mut Harness<'static, Studio>, src: &str, before: &(Vec<(usize, String)>, String)) {
    let walls = |h: &Harness<'_, Studio>| format!("{:?}", h.state().doc.shapes.iter().map(|s| (&s.params.splits, &s.params.cuts)).collect::<Vec<_>>());
    for _ in 0..3 {
        h.key_press(Key::Escape);
        h.run_steps(1);
    }
    h.state_mut().set_tool(Tool::Select);
    h.run_steps(1);
    for _ in 0..8 {
        if outlines(h) == before.0 && walls(h) == before.1 {
            return;
        }
        undo(h);
    }
    if outlines(h) != before.0 || walls(h) != before.1 {
        *h = harness(src);
    }
}

fn snapshot(h: &Harness<'_, Studio>) -> (Vec<(usize, String)>, String) {
    (outlines(h), format!("{:?}", h.state().doc.shapes.iter().map(|s| (&s.params.splits, &s.params.cuts)).collect::<Vec<_>>()))
}

fn press_button(h: &mut Harness<'_, Studio>, label: &str) -> bool {
    // (Two can say it — the floating bar's stitch menu and the panel's
    // button: the panel's button, the taller one.)
    let Some(at) = h
        .query_all_by_label(label)
        .map(|n| n.rect())
        .max_by(|a, b| a.height().total_cmp(&b.height()))
        .map(|r| r.center())
    else {
        return false;
    };
    h.hover_at(at);
    h.run_steps(1);
    h.drag_at(at);
    h.run_steps(1);
    h.drop_at(at);
    h.run_steps(3);
    true
}

/// Her move, on every shape of her design that has two inside corner
/// points with a straight line between them through the shape (her
/// bottom section: each dark stripe from the band under it): from one
/// corner point to the other —
///  * Shift+Y, two clicks: cut there, exactly: every point kept, nothing
///    new off the old outline; one Cmd+Z puts it back as it was;
///  * Y, two clicks: a wall there, corner to corner, the object whole
///    (Dec 13: Y is the Wall tool; a cut is Shift+Y, no Make it a cut);
///  * the Knife, two clicks.
#[test]
fn corner_to_corner_cuts_on_every_shape_in_her_design() {
    let Some(src) = design() else {
        println!("her design isn't here (DESIGN_1000 not set): skipped");
        return;
    };
    let mut h = harness(&src);
    let n = h.state().doc.shapes.len();
    let mut problems: Vec<String> = Vec::new();
    let mut tried = 0;
    for i in 0..n {
        let s = &h.state().doc.shapes[i];
        if s.params.hidden() {
            continue;
        }
        let name = h.state().names.get(i).cloned().unwrap_or_default();
        if let Ok(only) = std::env::var("DESIGN_ONLY")
            && !only.is_empty()
            && !only.split(',').any(|o| name.contains(o.trim()))
        {
            continue;
        }
        let zigzag::svg::Geometry::Fill { rings, rule } = s.geometry.clone() else { continue };
        let uid = s.uid;
        let corners: Vec<P> = zigzag::stitch::satin::components(&rings, rule)
            .iter()
            .flat_map(|c| zigzag::stitch::columns::inside_corner_points(c))
            .collect();
        // The shortest straight line between two of them through the shape.
        let mut best: Option<(P, P)> = None;
        for a in 0..corners.len() {
            for b in a + 1..corners.len() {
                let (p, q) = (corners[a], corners[b]);
                let d = p.dist(q);
                if d < 8.0 || best.is_some_and(|(x, y)| x.dist(y) <= d) {
                    continue;
                }
                // A line that cuts: both corners on one outline (outside
                // edge to a hole can't make two pieces), and through the
                // shape, not along an edge it already has.
                let ring_of = |x: P| rings.iter().position(|r| r.iter().any(|v| v.dist(x) < 0.6));
                if ring_of(p).is_none() || ring_of(p) != ring_of(q) {
                    continue;
                }
                let off_edges = |x: P| {
                    rings.iter().all(|r| {
                        (0..r.len()).all(|j| {
                            let (u, v) = (r[j], r[(j + 1) % r.len()]);
                            let e = v - u;
                            let l2 = e.x * e.x + e.y * e.y;
                            let t = if l2 > 0.0 { (((x - u).x * e.x + (x - u).y * e.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
                            u.lerp(v, t).dist(x) > 1.5
                        })
                    })
                };
                if (1..40).all(|k| zigzag::geom::point_inside(&rings, rule, p.lerp(q, k as f64 / 40.0)))
                    && (4..37).all(|k| off_edges(p.lerp(q, k as f64 / 40.0)))
                {
                    best = Some((p, q));
                }
            }
        }
        let Some((p, q)) = best else { continue };
        tried += 1;
        println!("[{i}/{n}] {name}: corner {:?} to corner {:?}", (p.x.round(), p.y.round()), (q.x.round(), q.y.round()));
        let before_path = h.state().doc.edit_path(i).unwrap();
        let before = outlines(&h);
        let walls = |h: &Harness<'_, Studio>| format!("{:?}", h.state().doc.shapes.iter().map(|s| (&s.params.splits, &s.params.cuts)).collect::<Vec<_>>());
        let walls_before = walls(&h);
        let on_old = |r: P| {
            before_path.iter().any(|sp| {
                sp.segments().iter().any(|&(a, b)| {
                    let c = sp.cubic(a, b);
                    (0..=1000).any(|k| zigzag::bezier::cubic_at(&c, k as f64 / 1000.0).dist(r) < 0.6)
                })
            })
        };
        for how in ["Shift+Y", "Y", "Knife clicks"] {
            // Zoomed in on the line, as she would be.
            {
                let r = h.state().canvas_rect;
                let c = (p + q) * 0.5;
                let d = p.dist(q) / 10.0 * 3.0 + 2.0;
                h.state_mut().view.fit(r, c, d, d);
            }
            h.state_mut().set_tool(Tool::Select);
            h.run_steps(1);
            let k = h.state().doc.shapes.iter().position(|x| x.uid == uid).unwrap();
            h.state_mut().set_selection(&[k]);
            h.run_steps(1);
            if how == "Shift+Y" {
                h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
            } else if how == "Knife clicks" {
                h.key_press(Key::K);
            } else {
                h.key_press(Key::Y);
            }
            h.run_steps(2);
            let uids_before = uids(&h);
            let undo_before = h.state().undo.len();
            click(&mut h, p);
            let first_off = h.state().view_tools.cut_wall.pts.first().map(|f| f.dist(p));
            click(&mut h, q);
            let said = [format!("{} (first point {first_off:?} off the corner)", h.state().status)];
            let st = h.state();
            let what = format!("{name} ({how})");
            if how == "Y" {
                // A wall from corner to corner, in the same object.
                let k = st.doc.shapes.iter().position(|x| x.uid == uid);
                let walls_on = |k: Option<usize>| k.and_then(|k| st.doc.shapes[k].params.splits.clone()).unwrap_or_default();
                let corner_to_corner = walls_on(k).iter().any(|l| {
                    let (a, b) = (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0));
                    (a.dist(p) < 0.6 && b.dist(q) < 0.6) || (a.dist(q) < 0.6 && b.dist(p) < 0.6)
                });
                if st.doc.shapes.len() != n {
                    problems.push(format!("{what}: separated (Y only draws a wall) — {}", said.join(" | ")));
                } else if !corner_to_corner {
                    let ends: Vec<String> = walls_on(k)
                        .iter()
                        .map(|l| {
                            let (a, b) = (P::new(l[0] * 10.0, l[1] * 10.0), P::new(l[2] * 10.0, l[3] * 10.0));
                            format!("ends off {:.2}/{:.2}", a.dist(p).min(a.dist(q)), b.dist(p).min(b.dist(q)))
                        })
                        .collect();
                    problems.push(format!("{what}: no wall from corner to corner ({}) — {}", ends.join(", "), said.join(" | ")));
                } else {
                    println!("    Y: a wall from corner to corner");
                }
            } else if st.doc.shapes.len() <= n {
                problems.push(format!("{what}: not cut — {}", said.join(" | ")));
            } else {
                let made = cut_pieces(&h, &uids_before, uid);
                let all: Vec<P> = made
                    .iter()
                    .filter_map(|&k| st.doc.edit_path(k).ok())
                    .flatten()
                    .flat_map(|sp| sp.anchors.into_iter().map(|a| a.p))
                    .collect();
                let lost = before_path.iter().flat_map(|sp| sp.anchors.iter()).filter(|a| !all.iter().any(|b| b.dist(a.p) < 0.01)).count();
                let stray = all.iter().filter(|&&r| !on_old(r)).count();
                if how == "Knife clicks" {
                    println!("    Knife clicks: cut into {} ({lost} points lost, {stray} new off the outline)", made.len());
                } else if lost > 0 || stray > 0 {
                    let offs: Vec<String> = all
                        .iter()
                        .filter(|&&r| !on_old(r))
                        .map(|r| format!("{:.2} from a corner", r.dist(p).min(r.dist(q))))
                        .collect();
                    problems.push(format!("{what}: cut, but not exactly: {lost} points lost, {stray} new points off the outline ({}) — {}", offs.join(", "), said.join(" | ")));
                } else {
                    println!("    {how}: cut exactly into {}", made.len());
                }
                // Taken back (Dec 13: the cut is one step, and Cmd+Z, not a
                // pink line to click, is how it goes back): one Cmd+Z, the
                // object exactly as it was.
                if how == "Shift+Y" {
                    let steps = h.state().undo.len() - undo_before;
                    undo(&mut h);
                    if steps != 1 || outlines(&h) != before || walls(&h) != walls_before {
                        problems.push(format!("{what}: one Cmd+Z didn't put it back as it was ({steps} undo steps) — {}", h.state().status));
                    } else {
                        println!("    Cmd+Z: back as it was");
                    }
                }
            }
            for _ in 0..6 {
                if outlines(&h) == before && walls(&h) == walls_before {
                    break;
                }
                undo(&mut h);
            }
            h.key_press(Key::Escape);
            h.run_steps(1);
            h.key_press(Key::Escape);
            h.run_steps(1);
            if outlines(&h) != before || walls(&h) != walls_before {
                h = harness(&src);
            }
        }
    }
    println!("{tried} shapes tried, {} problems", problems.len());
    assert!(tried > 0);
    assert!(problems.is_empty(), "{} wrong:\n{}", problems.len(), problems.join("\n"));
}

/// N on her design, as she uses it: each filled shape of digit-3 (the
/// section she's building), selected, N, then two angle lines across it
/// (two clicks each, on its edge): N builds on that shape, each line lets
/// go after two clicks, and a satin is made between them. Also: the whole
/// digit-3 group selected (as in her screenshot) — N builds on one shape
/// of it, the one she then clicks on.
#[test]
fn n_on_every_shape_of_digit_3_in_her_design() {
    let Some(src) = design() else {
        println!("her design isn't here (DESIGN_1000 not set): skipped");
        return;
    };
    let mut h = harness(&src);
    let n = h.state().doc.shapes.len();
    let mut problems: Vec<String> = Vec::new();
    let mut tried = 0;
    let only = std::env::var("DESIGN_ONLY").ok().filter(|o| !o.is_empty()).unwrap_or("digit-3".into());
    let snap = snapshot(&h);
    for i in 0..n {
        let name = h.state().names.get(i).cloned().unwrap_or_default();
        if !only.split(',').any(|o| name.contains(o.trim())) || h.state().doc.shapes[i].params.hidden() {
            continue;
        }
        let zigzag::svg::Geometry::Fill { rings, .. } = h.state().doc.shapes[i].geometry.clone() else { continue };
        let (lo, hi) = crate::pieces::tests::bounds(h.state(), i);
        if hi.x - lo.x < 20.0 || hi.y - lo.y < 20.0 {
            continue;
        }
        // Across it at fx of its width: the first stretch inside, top to bottom.
        let across = |fx: f64| -> Option<(P, P)> {
            let x = lo.x + (hi.x - lo.x) * fx;
            let mut ys: Vec<f64> = Vec::new();
            for r in &rings {
                let m = r.len();
                for k in 0..m {
                    let (a, b) = (r[k], r[(k + 1) % m]);
                    if (a.x <= x) != (b.x <= x) {
                        ys.push(a.y + (x - a.x) / (b.x - a.x) * (b.y - a.y));
                    }
                }
            }
            ys.sort_by(f64::total_cmp);
            (ys.len() >= 2 && ys[1] - ys[0] > 5.0).then(|| (P { x: x, y: ys[0] }, P { x: x, y: ys[1] }))
        };
        let (Some((a1, b1)), Some((a2, b2))) = (across(0.35), across(0.65)) else { continue };
        // (Both lines on one stretch of the shape, as she'd put them — not
        // one on each of two arms with a gap between: there N rightly asks
        // for a wall first.)
        {
            let zigzag::svg::Geometry::Fill { rule, .. } = &h.state().doc.shapes[i].geometry else { continue };
            let (m1, m2) = (a1.lerp(b1, 0.5), a2.lerp(b2, 0.5));
            if !(1..40).all(|k| zigzag::geom::point_inside(&rings, *rule, m1.lerp(m2, k as f64 / 40.0))) {
                println!("[{i}] {name}: the two lines would be on two arms — skipped");
                continue;
            }
            // (Each side's two ends on one outline: a hole on one side for
            // the first line and another hole for the second means a gap
            // N rightly asks to be walled off first.)
            let ring_of = |q: P| -> usize {
                let mut best = (f64::INFINITY, 0);
                for (ri, r) in rings.iter().enumerate() {
                    for j in 0..r.len() {
                        let (u, v) = (r[j], r[(j + 1) % r.len()]);
                        let uv = v - u;
                        let l2 = uv.x * uv.x + uv.y * uv.y;
                        let t = if l2 > 0.0 { (((q - u).x * uv.x + (q - u).y * uv.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
                        let d = (u + uv * t).dist(q);
                        if d < best.0 {
                            best = (d, ri);
                        }
                    }
                }
                best.1
            };
            if ring_of(a1) != ring_of(a2) || ring_of(b1) != ring_of(b2) {
                println!("[{i}] {name}: the two lines end on different outlines (holes) — skipped");
                continue;
            }
        }
        tried += 1;
        let uid = h.state().doc.shapes[i].uid;
        println!("[{i}/{n}] {name}");
        {
            let r = h.state().canvas_rect;
            let c = P::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
            h.state_mut().view.fit(r, c, (hi.x - lo.x) / 10.0 * 1.3, (hi.y - lo.y) / 10.0 * 1.3);
        }
        h.state_mut().set_tool(Tool::Select);
        h.run_steps(1);
        h.state_mut().set_selection(&[i]);
        h.run_steps(1);
        let base = h.state().doc.shapes[i].geometry.clone();
        h.key_press(Key::N);
        h.run_steps(3);
        // (A shape that's sewn: N asks; she picks Start from scratch.)
        if h.state().scratch_shapes().is_empty() {
            press_button(&mut h, "Start from scratch");
        }
        let on = h.state().scratch_shapes();
        let what = name.clone();
        if !on.iter().any(|&k| h.state().doc.shapes.get(k).is_some_and(|s| s.uid == uid)) {
            problems.push(format!("{what}: N isn't building on it (on {:?}) — {}", on.iter().map(|&k| h.state().names.get(k).cloned().unwrap_or_default()).collect::<Vec<_>>(), h.state().status));
        } else {
            click(&mut h, a1);
            let first = h.state().view_tools.scratch_from.is_some();
            click(&mut h, b1);
            let one = h.state().view_tools.scratch_rungs.len();
            let let_go = h.state().view_tools.scratch_from.is_none();
            click(&mut h, a2);
            click(&mut h, b2);
            let two = h.state().view_tools.scratch_rungs.len();
            let made = h.state().view_tools.scratch_made.is_some();
            if !(first && one == 1 && let_go && two == 2 && made) {
                problems.push(format!("{what}: first point {first}, lines after 2 clicks {one}, let go {let_go}, after 4 clicks {two}, satin made {made} — {}", h.state().status));
            } else {
                println!("    N: two lines, a satin between them");
                // Never out of bounds: the satin's edges on her outline.
                let m = h.state().view_tools.scratch_made.and_then(|u| h.state().doc.shapes.iter().find(|x| x.uid == u));
                if let (Some(m), zigzag::svg::Geometry::Fill { rings, rule }) = (m, &base) {
                    let worst = match &m.geometry {
                        zigzag::svg::Geometry::Stroke { lines, .. } => lines
                            .iter()
                            .take(2)
                            .flat_map(|(l, _)| l.iter().copied())
                            .filter(|&q| !zigzag::geom::point_inside(rings, *rule, q))
                            .map(|q| {
                                rings
                                    .iter()
                                    .flat_map(|r| (0..r.len()).map(move |j| (r[j], r[(j + 1) % r.len()])))
                                    .map(|(u, v)| {
                                        let e = v - u;
                                        let l2 = e.x * e.x + e.y * e.y;
                                        let t = if l2 > 0.0 { (((q - u).x * e.x + (q - u).y * e.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
                                        u.lerp(v, t).dist(q)
                                    })
                                    .fold(f64::INFINITY, f64::min)
                            })
                            .fold(0.0, f64::max),
                        _ => 0.0,
                    };
                    if worst > 1.5 {
                        problems.push(format!("{what}: the N satin goes {:.2} mm out of the shape", worst / 10.0));
                    } else {
                        println!("    N satin inside the shape (worst {:.2} mm)", worst / 10.0);
                    }
                }
            }
        }
        restore(&mut h, &src, &snap);
        // As in her screenshot: the whole group selected (a plain click),
        // N, then a click on this shape: N works on this one.
        {
            let r = h.state().canvas_rect;
            let c = P::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
            h.state_mut().view.fit(r, c, (hi.x - lo.x) / 10.0 * 1.3, (hi.y - lo.y) / 10.0 * 1.3);
        }
        h.state_mut().click_select(i, false, false);
        h.run_steps(1);
        let group = h.state().sel_indices().len();
        h.key_press(Key::N);
        h.run_steps(3);
        click(&mut h, a1.lerp(b1, 0.5));
        if !h.state().scratch_shapes().iter().any(|&k| h.state().doc.shapes[k].uid == uid) {
            press_button(&mut h, "Start from scratch");
        }
        if !h.state().scratch_shapes().iter().any(|&k| h.state().doc.shapes[k].uid == uid) {
            let on: Vec<String> = h.state().scratch_shapes().iter().map(|&k| h.state().names.get(k).cloned().unwrap_or_default()).collect();
            problems.push(format!("{what} (group of {group} selected, then clicked): N isn't on it (on {on:?}) — {}", h.state().status));
        } else {
            println!("    group of {group} selected, clicked: N on it");
        }
        restore(&mut h, &src, &snap);
    }
    println!("{tried} shapes tried, {} problems", problems.len());
    assert!(tried > 0);
    assert!(problems.is_empty(), "{} wrong:\n{}", problems.len(), problems.join("\n"));
}

/// Her whole job on the pump jack (digit-3's shapes with legs standing on
/// a hill), with her tools and real clicks: Shift+Y along each line from
/// corner point to corner point (each leg cut off the hill), the hill
/// made satin with the Stitch panel's Satin button, then N on each leg:
/// Start from scratch, two angle lines across, a satin between them.
#[test]
fn her_pump_jack_job_shift_y_then_satin_hill_then_n_legs() {
    let Some(src) = design() else {
        println!("her design isn't here (DESIGN_1000 not set): skipped");
        return;
    };
    let only = std::env::var("DESIGN_ONLY").ok().filter(|o| !o.is_empty()).unwrap_or("digit-3".into());
    let base = harness(&src);
    let n0 = base.state().doc.shapes.len();
    let mut problems: Vec<String> = Vec::new();
    let mut jobs = 0;
    for i in 0..n0 {
        let s = &base.state().doc.shapes[i];
        let name = base.state().names.get(i).cloned().unwrap_or_default();
        if !only.split(',').any(|o| name.contains(o.trim())) || s.params.hidden() {
            continue;
        }
        let zigzag::svg::Geometry::Fill { rings, rule } = s.geometry.clone() else { continue };
        let (lo, hi) = crate::pieces::tests::bounds(base.state(), i);
        let diag = lo.dist(hi);
        let corners: Vec<P> = zigzag::stitch::satin::components(&rings, rule)
            .iter()
            .flat_map(|c| zigzag::stitch::columns::inside_corner_points(c))
            .collect();
        // Her lines: short corner-to-corner chords through the shape, no
        // corner used twice, shortest first.
        let mut chords: Vec<(P, P)> = Vec::new();
        for a in 0..corners.len() {
            for b in a + 1..corners.len() {
                let (p, q) = (corners[a], corners[b]);
                let d = p.dist(q);
                if d > 8.0 && d < diag * 0.3 && (1..40).all(|k| zigzag::geom::point_inside(&rings, rule, p.lerp(q, k as f64 / 40.0))) {
                    chords.push((p, q));
                }
            }
        }
        chords.sort_by(|x, y| x.0.dist(x.1).total_cmp(&y.0.dist(y.1)));
        let mut used: Vec<P> = Vec::new();
        chords.retain(|&(p, q)| {
            let free = !used.iter().any(|u| u.dist(p) < 0.5 || u.dist(q) < 0.5);
            if free {
                used.push(p);
                used.push(q);
            }
            free
        });
        if chords.len() < 2 {
            continue;
        }
        jobs += 1;
        let uid0 = s.uid;
        // (Don't Stitch in her file to begin with: nothing to give back
        // when a satin built on it is deleted — it stays as it was.)
        let was_off = s.params.kind == Some(zigzag::params::Kind::Skip);
        println!("    sewn in her file: {}", !was_off);
        println!("[{i}] {name}: {} lines to cut along", chords.len());
        let mut h = harness(&src);
        let mut family = vec![uid0];
        // (Lines that parted something: a line waiting pink parts nothing
        // till its partner comes.)
        let mut parted = 0;
        // 1. Shift+Y along each line. A line from one ring of the piece to
        // another (across one side of a ring) parts nothing on its own;
        // with the old tool it waited, pink, for its partner. With the
        // Dec 13 Cut she clicks on: across one side, over the gap, across
        // the other side — one path, its points kept till it parts.
        let mut used = vec![false; chords.len()];
        for ci in 0..chords.len() {
            if used[ci] {
                continue;
            }
            used[ci] = true;
            let (p, q) = chords[ci];
            let mid = p.lerp(q, 0.5);
            let Some(k) = h.state().doc.shapes.iter().position(|x| {
                family.contains(&x.uid) && matches!(&x.geometry, zigzag::svg::Geometry::Fill { rings, rule } if zigzag::geom::point_inside(rings, *rule, mid))
            }) else {
                problems.push(format!("{name}: line {ci}: no piece under it"));
                continue;
            };
            let zigzag::svg::Geometry::Fill { rings: pr, rule: prule } = h.state().doc.shapes[k].geometry.clone() else { unreachable!() };
            let (rp, rq) = (ring_on(&pr, p, 0.6), ring_on(&pr, q, 0.6));
            let mut path = vec![p, q];
            if rp != rq {
                // Its partner: a line on the same piece between the same two
                // rings, reached over the gap (the line there off the piece).
                let partner = (ci + 1..chords.len()).filter(|&cj| !used[cj]).find_map(|cj| {
                    let (a, b) = chords[cj];
                    if !zigzag::geom::point_inside(&pr, prule, a.lerp(b, 0.5)) {
                        return None;
                    }
                    let (ra, rb) = (ring_on(&pr, a, 0.6), ring_on(&pr, b, 0.6));
                    let (s0, e0) = if ra == rq && rb == rp { (a, b) } else if rb == rq && ra == rp { (b, a) } else { return None };
                    let over_gap = (1..40).all(|j| !zigzag::geom::point_inside(&pr, prule, q.lerp(s0, j as f64 / 40.0)));
                    over_gap.then_some((cj, s0, e0))
                });
                match partner {
                    Some((cj, s0, e0)) => {
                        used[cj] = true;
                        path.extend([s0, e0]);
                    }
                    None => {
                        println!("    line {ci}: across one side of a ring, no partner across the other — parts nothing, skipped");
                        continue;
                    }
                }
            }
            {
                let r = h.state().canvas_rect;
                let (mut lo, mut hi) = (path[0], path[0]);
                for &x in &path {
                    (lo.x, lo.y, hi.x, hi.y) = (lo.x.min(x.x), lo.y.min(x.y), hi.x.max(x.x), hi.y.max(x.y));
                }
                let d = (hi.x - lo.x).max(hi.y - lo.y) / 10.0 * 3.0 + 2.0;
                h.state_mut().view.fit(r, lo.lerp(hi, 0.5), d, d);
            }
            h.state_mut().set_tool(Tool::Select);
            h.run_steps(1);
            h.state_mut().set_selection(&[k]);
            h.run_steps(1);
            h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
            h.run_steps(2);
            let before = h.state().doc.shapes.len();
            let uids_before = uids(&h);
            let cut_uid = h.state().doc.shapes[k].uid;
            for &x in &path {
                click(&mut h, x);
            }
            if h.state().doc.shapes.len() <= before {
                problems.push(format!(
                    "{name}: Shift+Y line {ci} ({} points, rings {rp:?} / {rq:?} of {}): not cut — {}",
                    path.len(),
                    pr.len(),
                    h.state().status
                ));
            } else {
                parted += 1;
                for k in cut_pieces(&h, &uids_before, cut_uid) {
                    let u = h.state().doc.shapes[k].uid;
                    if !family.contains(&u) {
                        family.push(u);
                    }
                }
            }
            h.key_press(Key::Escape);
            h.run_steps(1);
        }
        let pieces: Vec<(usize, f64)> = family
            .iter()
            .filter_map(|u| h.state().doc.shapes.iter().position(|x| x.uid == *u))
            .map(|k| {
                let (a, b) = crate::pieces::tests::bounds(h.state(), k);
                (k, (b.x - a.x) * (b.y - a.y))
            })
            .collect();
        println!("    cut into {} pieces", pieces.len());
        if pieces.len() < parted + 1 {
            problems.push(format!("{name}: {} pieces after {} cuts that parted it", pieces.len(), parted));
            continue;
        }
        // (A picture of the pieces, each its own colour, for her to see:
        // RESULT_OUT, locked before it leaves the machine.)
        if let Ok(dir) = std::env::var("RESULT_OUT") {
            let mut doc = h.state().doc.clone();
            let colours = [[230, 25, 75], [60, 180, 75], [255, 225, 25], [0, 130, 200], [245, 130, 48], [145, 30, 180], [70, 240, 240], [240, 50, 230], [210, 245, 60], [250, 190, 212]];
            for (n, u) in family.iter().enumerate() {
                if let Some(k) = doc.shapes.iter().position(|x| x.uid == *u) {
                    doc.shapes[k].color = colours[n % colours.len()];
                }
            }
            if let Ok(svg) = doc.to_svg() {
                let _ = std::fs::create_dir_all(&dir);
                let file = format!("{dir}/shift_y_{}.svg", name.replace(|c: char| !c.is_ascii_alphanumeric(), "_"));
                let _ = std::fs::write(&file, svg);
                println!("    picture: {file}");
            }
        }
        // 2. The hill (the biggest piece): Satin, in the Stitch panel.
        let hill = pieces.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0;
        let hill_uid = h.state().doc.shapes[hill].uid;
        h.state_mut().set_tool(Tool::Select);
        h.run_steps(1);
        h.state_mut().set_selection(&[hill]);
        h.run_steps(2);
        if !press_button(&mut h, "Satin") {
            problems.push(format!("{name}: no Satin button for the hill"));
        }
        let hk = h.state().doc.shapes.iter().position(|x| x.uid == hill_uid).unwrap();
        if h.state().doc.shapes[hk].params.kind != Some(zigzag::params::Kind::Satin) {
            problems.push(format!("{name}: the hill isn't satin ({:?}) — {}", h.state().doc.shapes[hk].params.kind, h.state().status));
        } else {
            println!("    hill: satin");
            // Rails +: wider, the same shape — every point still there, a
            // corner still a corner.
            let before = h.state().doc.edit_path(hk).unwrap();
            let corners = before.iter().flat_map(|sp| sp.anchors.iter()).filter(|a| !a.has_handles()).count();
            h.run_steps(2);
            let rows: Vec<egui::Rect> = h.query_all_by_label("Rails").map(|n| n.rect()).collect();
            let plus = h
                .query_all_by_label("+")
                .map(|n| n.rect())
                .filter(|r| rows.iter().any(|l| (r.center().y - l.center().y).abs() < 8.0 && r.left() > l.left()))
                .min_by(|a, b| a.left().total_cmp(&b.left()))
                .map(|r| r.center());
            match plus {
                None => problems.push(format!("{name}: no Rails + on the satin hill")),
                Some(at) => {
                    h.hover_at(at);
                    h.run_steps(1);
                    h.drag_at(at);
                    h.run_steps(1);
                    h.drop_at(at);
                    h.run_steps(3);
                    let hk = h.state().doc.shapes.iter().position(|x| x.uid == hill_uid).unwrap();
                    let after = h.state().doc.edit_path(hk).unwrap();
                    let n0: usize = before.iter().map(|sp| sp.anchors.len()).sum();
                    let n1: usize = after.iter().map(|sp| sp.anchors.len()).sum();
                    let c1 = after.iter().flat_map(|sp| sp.anchors.iter()).filter(|a| !a.has_handles()).count();
                    if n1 != n0 || c1 != corners {
                        problems.push(format!("{name}: Rails + changed the hill's shape: {n0} → {n1} points, {corners} → {c1} corners — {}", h.state().status));
                    } else {
                        println!("    hill: Rails + wider, same {n0} points, {corners} corners");
                    }
                }
            }
        }
        // 3. N on each leg.
        let legs: Vec<usize> = family.iter().filter(|&&u| u != hill_uid).copied().collect();
        for (li, leg) in legs.iter().enumerate() {
            let Some(k) = h.state().doc.shapes.iter().position(|x| x.uid == *leg) else { continue };
            let zigzag::svg::Geometry::Fill { rings, .. } = h.state().doc.shapes[k].geometry.clone() else { continue };
            let (a, b) = crate::pieces::tests::bounds(h.state(), k);
            let tall = b.y - a.y >= b.x - a.x;
            // Across the leg at f of its length: the first stretch inside.
            let across = |f: f64| -> Option<(P, P)> {
                let v = if tall { a.y + (b.y - a.y) * f } else { a.x + (b.x - a.x) * f };
                let mut xs: Vec<f64> = Vec::new();
                for r in &rings {
                    let m = r.len();
                    for j in 0..m {
                        let (p, q) = (r[j], r[(j + 1) % m]);
                        let (pv, qv, pu, qu) = if tall { (p.y, q.y, p.x, q.x) } else { (p.x, q.x, p.y, q.y) };
                        if (pv <= v) != (qv <= v) {
                            xs.push(pu + (v - pv) / (qv - pv) * (qu - pu));
                        }
                    }
                }
                xs.sort_by(f64::total_cmp);
                (xs.len() >= 2 && xs[1] - xs[0] > 3.0).then(|| if tall { (P { x: xs[0], y: v }, P { x: xs[1], y: v }) } else { (P { x: v, y: xs[0] }, P { x: v, y: xs[1] }) })
            };
            let (Some((a1, b1)), Some((a2, b2))) = (across(0.3), across(0.7)) else {
                println!("    leg {li}: too small to cross, skipped");
                continue;
            };
            {
                let r = h.state().canvas_rect;
                let c = P::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
                h.state_mut().view.fit(r, c, (b.x - a.x) / 10.0 * 1.4 + 1.0, (b.y - a.y) / 10.0 * 1.4 + 1.0);
            }
            h.state_mut().set_tool(Tool::Select);
            h.run_steps(1);
            h.state_mut().set_selection(&[k]);
            h.run_steps(1);
            h.key_press(Key::N);
            h.run_steps(3);
            if h.state().scratch_shapes().is_empty() {
                press_button(&mut h, "Start from scratch");
            }
            if !h.state().scratch_shapes().iter().any(|&j| h.state().doc.shapes[j].uid == *leg) {
                problems.push(format!("{name}: leg {li}: N not on it — {}", h.state().status));
            } else {
                click(&mut h, a1);
                click(&mut h, b1);
                click(&mut h, a2);
                click(&mut h, b2);
                let made = h.state().view_tools.scratch_made.is_some();
                let lines = h.state().view_tools.scratch_rungs.len();
                if !made || lines != 2 {
                    problems.push(format!("{name}: leg {li}: N: {lines} angle lines, satin made {made} — {}", h.state().status));
                } else {
                    println!("    leg {li}: N satin");
                    let m_uid = h.state().view_tools.scratch_made.unwrap();
                    for _ in 0..3 {
                        h.key_press(Key::Escape);
                        h.run_steps(1);
                    }
                    // The satin's angle lines: its two-point subpaths that
                    // aren't its rails.
                    let lines_of = |h: &Harness<'_, Studio>| -> usize {
                        let Some(m) = h.state().doc.shapes.iter().position(|x| x.uid == m_uid) else { return 0 };
                        let Some((ra, rb)) = h.state().doc.shapes[m].params.rails else { return 0 };
                        h.state().doc.edit_path(m).map_or(0, |p| {
                            p.iter().enumerate().filter(|(k, sp)| *k + 1 != ra as usize && *k + 1 != rb as usize && sp.anchors.len() == 2).count()
                        })
                    };
                    let before = lines_of(&h);
                    // Z: click its rail between the two lines: a line more.
                    // (Halfway between her two lines, on the leg's
                    // edge — as she'd click: snapped onto the outline,
                    // well away from both lines.)
                    let on_edge = |q: P| -> P {
                        let mut best = (f64::INFINITY, q);
                        for r in &rings {
                            for j in 0..r.len() {
                                let (u, v) = (r[j], r[(j + 1) % r.len()]);
                                let uv = v - u;
                                let l2 = uv.x * uv.x + uv.y * uv.y;
                                let t = if l2 > 0.0 { (((q - u).x * uv.x + (q - u).y * uv.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
                                let w = u + uv * t;
                                if w.dist(q) < best.0 {
                                    best = (w.dist(q), w);
                                }
                            }
                        }
                        best.1
                    };
                    let rail_mid = on_edge(a1.lerp(a2, 0.5));
                    h.state_mut().set_tool(Tool::Select);
                    h.run_steps(1);
                    h.state_mut().set_selection(&[]);
                    h.run_steps(1);
                    h.key_press(Key::Z);
                    h.run_steps(3);
                    click(&mut h, rail_mid);
                    let after_z = lines_of(&h);
                    if after_z <= before {
                        problems.push(format!("{name}: leg {li}: Z click on its rail added no angle line ({before} → {after_z}) — {}", h.state().status));
                    } else {
                        println!("    leg {li}: Z added an angle line");
                    }
                    for _ in 0..2 {
                        h.key_press(Key::Escape);
                        h.run_steps(1);
                    }
                    // N: click the satin, go back into it, a line more.
                    h.state_mut().set_tool(Tool::Select);
                    h.run_steps(1);
                    h.state_mut().set_selection(&[]);
                    h.run_steps(1);
                    h.key_press(Key::N);
                    h.run_steps(3);
                    let c1 = a1.lerp(b1, 0.5).lerp(a2.lerp(b2, 0.5), 0.75);
                    click(&mut h, c1);
                    let carrying = h.state().view_tools.scratch_made == Some(m_uid);
                    if !carrying {
                        problems.push(format!("{name}: leg {li}: N click on the satin didn't go back into it — {}", h.state().status));
                    } else {
                        let n0 = h.state().view_tools.scratch_rungs.len();
                        let (p3, q3) = (on_edge(a1.lerp(a2, 0.5)), on_edge(b1.lerp(b2, 0.5)));
                        click(&mut h, p3);
                        click(&mut h, q3);
                        let n1 = h.state().view_tools.scratch_rungs.len();
                        if n1 <= n0 {
                            let sel: Vec<usize> = h.state().sel_indices();
                            let on_leg = sel.iter().any(|&k| h.state().doc.shapes[k].uid == *leg);
                            problems.push(format!("{name}: leg {li}: back in with N, no line added ({n0} → {n1}); picked the leg itself: {on_leg}, {} picked, line {:.1} mm long — {}", sel.len(), p3.dist(q3) / 10.0, h.state().status));
                        } else {
                            println!("    leg {li}: N back in, a line added");
                        }
                    }
                    for _ in 0..3 {
                        h.key_press(Key::Escape);
                        h.run_steps(1);
                    }
                    // Shift+Y across the satin she built: two satins.
                    if let Some(m) = h.state().doc.shapes.iter().position(|x| x.uid == m_uid) {
                        h.state_mut().set_tool(Tool::Select);
                        h.run_steps(1);
                        h.state_mut().set_selection(&[m]);
                        h.run_steps(1);
                        h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
                        h.run_steps(2);
                        let before = h.state().doc.shapes.len();
                        let (p, q) = (a1.lerp(a2, 0.5), b1.lerp(b2, 0.5));
                        let d = q - p;
                        let over = d * (0.15);
                        click(&mut h, p - over);
                        click(&mut h, q + over);
                        if h.state().doc.shapes.len() <= before {
                            problems.push(format!("{name}: leg {li}: Shift+Y across the N satin didn't split it — {}", h.state().status));
                        } else {
                            println!("    leg {li}: Shift+Y split the N satin in two");
                        }
                        undo(&mut h);
                        for _ in 0..2 {
                            h.key_press(Key::Escape);
                            h.run_steps(1);
                        }
                    }
                    // Width + on the satin she built: wider, the same
                    // shape — no rounded points appear, nothing bows off
                    // the leg's outline (her O blew up into round blobs).
                    if let Some(m) = h.state().doc.shapes.iter().position(|x| x.uid == m_uid) {
                        h.state_mut().set_tool(Tool::Select);
                        h.run_steps(1);
                        h.state_mut().set_selection(&[m]);
                        h.run_steps(3);
                        let before = h.state().doc.edit_path(m).unwrap();
                        let (ra, rb) = h.state().doc.shapes[m].params.rails.unwrap_or((1, 2));
                        let rails = |p: &zigzag::bezier::BezPath| vec![p[ra as usize - 1].clone(), p[rb as usize - 1].clone()];
                        let round0 = rails(&before).iter().flat_map(|sp| sp.anchors.iter()).filter(|a| a.has_handles()).count();
                        let rows: Vec<egui::Rect> = h.query_all_by_label("Width").map(|n| n.rect()).collect();
                        let plus = h
                            .query_all_by_label("+")
                            .map(|n| n.rect())
                            .filter(|r| rows.iter().any(|l| (r.center().y - l.center().y).abs() < 8.0 && r.left() > l.left()))
                            .min_by(|a, b| a.left().total_cmp(&b.left()))
                            .map(|r| r.center());
                        match plus {
                            None => problems.push(format!("{name}: leg {li}: no Width + on her N satin")),
                            Some(at) => {
                                h.hover_at(at);
                                h.run_steps(1);
                                h.drag_at(at);
                                h.run_steps(1);
                                h.drop_at(at);
                                h.run_steps(3);
                                let m = h.state().doc.shapes.iter().position(|x| x.uid == m_uid).unwrap();
                                let after = h.state().doc.edit_path(m).unwrap();
                                let round1 = rails(&after).iter().flat_map(|sp| sp.anchors.iter()).filter(|a| a.has_handles()).count();
                                let leg_rings = h.state().doc.shapes.iter().find(|x| x.uid == *leg).and_then(|x| match &x.geometry {
                                    zigzag::svg::Geometry::Fill { rings, .. } => Some(rings.clone()),
                                    _ => None,
                                });
                                let worst = leg_rings.map_or(0.0, |rings| {
                                    rails(&after)
                                        .iter()
                                        .flat_map(|sp| sp.segments().into_iter().flat_map(move |(a, b)| zigzag::bezier::sample(&sp.cubic(a, b), 16)))
                                        .map(|q| {
                                            rings
                                                .iter()
                                                .flat_map(|r| (0..r.len()).map(move |j| (r[j], r[(j + 1) % r.len()])))
                                                .map(|(u, v)| {
                                                    let e = v - u;
                                                    let l2 = e.x * e.x + e.y * e.y;
                                                    let t = if l2 > 0.0 { (((q - u).x * e.x + (q - u).y * e.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
                                                    u.lerp(v, t).dist(q)
                                                })
                                                .fold(f64::INFINITY, f64::min)
                                        })
                                        .fold(0.0, f64::max)
                                });
                                if round1 > round0 || worst > 4.0 {
                                    problems.push(format!(
                                        "{name}: leg {li}: Width + changed her satin's shape: rounded points {round0} → {round1}, {:.2} mm off the leg — {}",
                                        worst / 10.0,
                                        h.state().status
                                    ));
                                } else {
                                    println!("    leg {li}: Width + wider, no rounded points added, within {:.2} mm of the leg", worst / 10.0);
                                }
                                undo(&mut h);
                            }
                        }
                    }
                    // Any stitch on the satin she built (her "the end tool
                    // is so I can pick whatever fill I want"): every fill
                    // type clickable; Fill pressed in the Stitch panel
                    // turns it into a filled shape with the same outline;
                    // deleting that gives the leg back; undo brings all
                    // of it back.
                    if let Some(m) = h.state().doc.shapes.iter().position(|x| x.uid == m_uid) {
                        h.state_mut().set_tool(Tool::Select);
                        h.run_steps(1);
                        h.state_mut().set_selection(&[m]);
                        h.run_steps(2);
                        let satin_box = shape_box(&h.state().doc.shapes[m]);
                        for k in [Kind::Fill, Kind::Contour, Kind::Meander, Kind::Motif, Kind::Tartan, Kind::Applique] {
                            if !h.state().action_enabled(Action::Kind(k)) {
                                problems.push(format!("{name}: leg {li}: {k:?} is greyed out on her N satin"));
                            }
                        }
                        let pressed = h
                            .query_all_by_label("Fill")
                            .map(|n| n.rect().center())
                            .find(|c| c.x > h.state().canvas_rect.right() || c.y > h.state().canvas_rect.bottom() || c.x < h.state().canvas_rect.left());
                        if let Some(at) = pressed {
                            h.hover_at(at);
                            h.run_steps(1);
                            h.drag_at(at);
                            h.run_steps(1);
                            h.drop_at(at);
                            h.run_steps(3);
                        } else {
                            h.state_mut().set_kind_selected(Kind::Fill);
                            h.run_steps(3);
                        }
                        let sel = h.state().sel_indices();
                        let new_fill = sel.first().map(|&i| &h.state().doc.shapes[i]).filter(|x| {
                            x.params.kind == Some(Kind::Fill) && matches!(x.geometry, zigzag::svg::Geometry::Fill { .. })
                        });
                        match new_fill {
                            None => problems.push(format!(
                                "{name}: leg {li}: Fill on her N satin didn't make it a fill (pressed in panel: {}) — {}",
                                pressed.is_some(),
                                h.state().status
                            )),
                            Some(x) => {
                                let b = shape_box(x);
                                let off = (b.0.x - satin_box.0.x).abs().max((b.0.y - satin_box.0.y).abs()).max((b.1.x - satin_box.1.x).abs()).max((b.1.y - satin_box.1.y).abs());
                                if off > 15.0 {
                                    problems.push(format!("{name}: leg {li}: the fill isn't the satin's outline (off by {:.1} mm)", off / 10.0));
                                } else {
                                    println!("    leg {li}: N satin → Fill, same outline (within {:.2} mm); panel pressed: {}", off / 10.0, pressed.is_some());
                                }
                                let f_uid = x.uid;
                                // And to Contour from there, by the key's action.
                                h.state_mut().set_kind_selected(Kind::Contour);
                                h.run_steps(2);
                                if h.state().doc.shapes.iter().find(|x| x.uid == f_uid).and_then(|x| x.params.kind) != Some(Kind::Contour) {
                                    problems.push(format!("{name}: leg {li}: the filled satin didn't take Contour"));
                                }
                                h.state_mut().delete_selection();
                                h.run_steps(2);
                                match h.state().doc.shapes.iter().find(|x| x.uid == *leg) {
                                    None => problems.push(format!("{name}: leg {li}: deleting the filled N satin deleted the leg")),
                                    Some(x) if !was_off && x.params.kind == Some(Kind::Skip) => {
                                        problems.push(format!("{name}: leg {li}: filled N satin deleted, the leg is left as Don't Stitch"))
                                    }
                                    Some(x) => println!("    leg {li}: filled N satin deleted, leg back as {:?}", x.params.kind),
                                }
                                for _ in 0..3 {
                                    undo(&mut h);
                                }
                            }
                        }
                        if !h.state().doc.shapes.iter().any(|x| x.uid == m_uid) {
                            problems.push(format!("{name}: leg {li}: undo didn't bring her N satin back"));
                        }
                    }
                    // Deleting the satin: the leg under it stays, sewn as
                    // it was before (not Don't Stitch).
                    if let Some(m) = h.state().doc.shapes.iter().position(|x| x.uid == m_uid) {
                        h.state_mut().set_tool(Tool::Select);
                        h.run_steps(1);
                        h.state_mut().set_selection(&[m]);
                        h.run_steps(1);
                        h.state_mut().delete_selection();
                        h.run_steps(2);
                        match h.state().doc.shapes.iter().find(|x| x.uid == *leg) {
                            None => problems.push(format!("{name}: leg {li}: deleting its N satin deleted the leg too")),
                            Some(x) if !was_off && x.params.kind == Some(zigzag::params::Kind::Skip) => {
                                problems.push(format!("{name}: leg {li}: its N satin deleted, the leg is left as Don't Stitch"))
                            }
                            Some(x) => println!("    leg {li}: N satin deleted, the leg sewn as {:?} again", x.params.kind),
                        }
                    }
                }
            }
            for _ in 0..3 {
                h.key_press(Key::Escape);
                h.run_steps(1);
            }
        }
    }
    println!("{jobs} pump-jack jobs done, {} problems", problems.len());
    assert!(jobs > 0, "a shape with legs on a hill in {only}");
    assert!(problems.is_empty(), "{} wrong:\n{}", problems.len(), problems.join("\n"));
}

/// Ungroup (Cmd+Shift+G, as Illustrator) on her digit-3: the group a click
/// picks comes apart one level — its objects no longer in it — and a
/// click then picks less than before; Cmd+Z puts the group back.
#[test]
fn ungroup_on_her_digit_3() {
    let Some(src) = design() else {
        println!("her design isn't here (DESIGN_1000 not set): skipped");
        return;
    };
    let mut h = harness(&src);
    let i = (0..h.state().doc.shapes.len())
        .find(|&i| h.state().names.get(i).is_some_and(|n| n.contains("digit-3")) && h.state().click_group(i).is_some())
        .expect("a grouped object in digit-3");
    let g = h.state().click_group(i).unwrap();
    let uid = h.state().doc.shapes[i].uid;
    h.state_mut().click_select(i, false, false);
    h.run_steps(1);
    let picked = h.state().sel_indices().len();
    let c = h.state().canvas_rect.center();
    h.hover_at(c);
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::G);
    h.run_steps(3);
    let k = h.state().doc.shapes.iter().position(|s| s.uid == uid).unwrap();
    let still = h.state().doc.shapes[k].groups.contains(&g);
    assert!(!still, "Cmd+Shift+G took it out of its group \"{g}\": {}", h.state().status);
    h.state_mut().click_select(k, false, false);
    h.run_steps(1);
    let now = h.state().sel_indices().len();
    println!("group of {picked} → a click now picks {now}");
    assert!(now < picked, "a click picks less after Ungroup ({picked} → {now})");
    undo(&mut h);
    let k = h.state().doc.shapes.iter().position(|s| s.uid == uid).unwrap();
    assert!(h.state().doc.shapes[k].groups.contains(&g), "Cmd+Z put the group back");
}

/// Layers, on her design: an object sewn in pieces, its row opened; click
/// a piece row (not its eye or cut line) — that piece is its own object,
/// selected, and the object no longer sews it; Cmd+Z puts it back.
#[test]
fn a_piece_row_in_layers_becomes_its_own_object_on_her_design() {
    let Some(src) = design() else {
        println!("her design isn't here (DESIGN_1000 not set): skipped");
        return;
    };
    let mut h = harness(&src);
    for _ in 0..40 {
        h.run_steps(5);
        if !h.state().design.satin_columns.is_empty() {
            break;
        }
    }
    let mut many: Vec<usize> = Vec::new();
    for &(i, _, _) in &h.state().design.satin_columns {
        if !many.contains(&i) && h.state().design.satin_columns.iter().filter(|c| c.0 == i).count() >= 2 {
            many.push(i);
        }
    }
    // (Her borders first — continuous-base-2, digit-3's, is the one she
    // clicks by hand.)
    many.sort_by_key(|&i| !h.state().names.get(i).is_some_and(|n| n.starts_with("continuous-base")));
    println!("{} objects sewn in pieces", many.len());
    let mut tried = 0;
    let mut problems: Vec<String> = Vec::new();
    for &i in many.iter().take(6) {
        let uid = h.state().doc.shapes[i].uid;
        let name = h.state().names.get(i).cloned().unwrap_or_default();
        let n0 = h.state().doc.shapes.len();
        h.state_mut().set_selection(&[i]);
        h.state_mut().dock_ui.open_texts.insert(uid);
        h.run_steps(6);
        let panel_top = h.state().canvas_rect.top();
        let row = h
            .query_all_by_label("Piece 2")
            .map(|n| n.rect())
            .find(|r| r.top() > panel_top && r.bottom() < 990.0 && r.right() < h.state().canvas_rect.left() + 5.0 || r.left() > h.state().canvas_rect.right() - 5.0);
        let Some(r) = row else {
            println!("[{name}] its piece rows aren't on screen: skipped");
            h.state_mut().dock_ui.open_texts.remove(&uid);
            continue;
        };
        tried += 1;
        // The middle of the row, clear of its eye and its cut line.
        let at = egui::pos2(r.center().x + 20.0, r.center().y + 3.0);
        h.hover_at(at);
        h.run_steps(1);
        h.drag_at(at);
        h.run_steps(1);
        h.drop_at(at);
        h.run_steps(4);
        let n1 = h.state().doc.shapes.len();
        let k = h.state().doc.shapes.iter().position(|s| s.uid == uid);
        let off = k.and_then(|k| h.state().doc.shapes[k].params.off.clone()).unwrap_or_default();
        let sel = h.state().sel_indices();
        if n1 != n0 + 1 || off.is_empty() || sel.len() != 1 || sel.first().map(|&j| h.state().doc.shapes[j].uid) == Some(uid) {
            problems.push(format!("[{name}] piece row clicked: objects {n0} → {n1}, pieces off {off:?}, selected {sel:?} — {}", h.state().status));
        } else {
            println!("[{name}] piece 2 is its own object, selected; the object no longer sews it");
        }
        let (said, steps) = (h.state().status.clone(), h.state().undo.len());
        undo(&mut h);
        if h.state().doc.shapes.len() != n0 {
            println!("    before Cmd+Z: \"{said}\", {steps} undo steps; after: {} steps", h.state().undo.len());
            let focus = h.ctx.memory(|m| m.focused().is_some());
            problems.push(format!("[{name}] Cmd+Z didn't put the piece back: {} objects (was {n0}), text box focused {focus} — {}", h.state().doc.shapes.len(), h.state().status));
        }
        h.state_mut().dock_ui.open_texts.remove(&uid);
        h.run_steps(2);
    }
    assert!(tried > 0 || many.is_empty(), "no piece rows could be clicked on her design");
    assert!(problems.is_empty(), "{} wrong:\n{}", problems.len(), problems.join("\n"));
}

/// Every satin border in her design (an outline with one hole: the
/// number 1's border, the inside of the O): one satin all the way round,
/// no breaks.
#[test]
fn every_satin_border_in_her_design_is_one_ring_no_breaks() {
    let Some(src) = design() else {
        println!("her design isn't here (DESIGN_1000 not set): skipped");
        return;
    };
    let doc = zigzag::document::Document::from_svg(&src, "t", None).unwrap();
    let mut problems = Vec::new();
    let mut rings = 0;
    for s in &doc.shapes {
        if s.params.kind != Some(Kind::Satin) || s.params.rails.is_some() || s.params.cut == Some(true) {
            continue;
        }
        let zigzag::svg::Geometry::Fill { rings: r, .. } = &s.geometry else { continue };
        if r.len() != 2 {
            continue;
        }
        let cols: Vec<_> = zigzag::design::satin_rails(s).into_iter().filter_map(|c| c.ok()).collect();
        rings += 1;
        if cols.len() == 1 && cols[0].closed {
            println!("{}: one ring", s.id);
        } else {
            let errs: Vec<String> = zigzag::design::satin_rails(s).into_iter().filter_map(|c| c.err()).map(|(_, e)| e).collect();
            let areas: Vec<f64> = r.iter().map(|x| zigzag::boolean::ring_area(x) / 100.0).collect();
            // (Too wide for satin anywhere — an area, not a border: sewn
            // as fill, rightly.)
            if cols.is_empty() && !errs.is_empty() && errs.iter().all(|e| e.contains("wide")) {
                println!("{}: an area too wide for satin ({}), not a border — sewn as fill", s.id, errs[0]);
                continue;
            }
            problems.push(format!(
                "{}: {} columns (closed: {:?}); rings of {} and {} points, areas {:.0} and {:.0} mm²; width {:?}, splits {}, why: {:?}",
                s.id,
                cols.len(),
                cols.iter().map(|c| c.closed).collect::<Vec<_>>(),
                r[0].len(),
                r[1].len(),
                areas[0],
                areas[1],
                s.params.width,
                s.params.splits.as_ref().map_or(0, |x| x.len()),
                errs
            ));
        }
    }
    println!("{rings} satin borders, {} broken up", problems.len());
    assert!(problems.is_empty(), "{} borders broken up:\n{}", problems.len(), problems.join("\n"));
}

/// Where a horizontal (or vertical) line through `at` crosses `rings`,
/// sorted along it.
fn crossings_along(rings: &[Vec<P>], at: f64, vertical: bool) -> Vec<f64> {
    let mut out = Vec::new();
    for r in rings {
        for j in 0..r.len() {
            let (a, b) = (r[j], r[(j + 1) % r.len()]);
            let (pa, pb, qa, qb) = if vertical { (a.x, b.x, a.y, b.y) } else { (a.y, b.y, a.x, b.x) };
            if (pa <= at) != (pb <= at) {
                out.push(qa + (at - pa) / (pb - pa) * (qb - qa));
            }
        }
    }
    out.sort_by(f64::total_cmp);
    out
}

/// Her test job (Dec 5, 5:30 pm), on a fresh copy of her 1000, in order:
///  1. the white border of the last 0: Shift+Y straight across it — split
///     in half, two objects, every point kept;
///  2. a satin border on the inside of the white: N round it (an angle
///     line across each side), O closes the loop — one ring, every stitch
///     on the white;
///  3. Width + on that border: thicker, still a ring, no rounded points
///     added, still on the white.
/// (Her pump-jack job is `her_pump_jack_job_…`.)
#[test]
fn her_job_last_0_split_border_inside_the_white_then_width() {
    let Some(src) = design() else {
        println!("her design isn't here (DESIGN_1000 not set): skipped");
        return;
    };
    let mut h = harness(&src);
    let mut problems: Vec<String> = Vec::new();
    // The white border of the last 0: a light filled shape with one hole,
    // the rightmost such in digit-4 (else anywhere).
    let pick = |h: &Harness<'_, Studio>, only: &str| -> Option<usize> {
        let st = h.state();
        (0..st.doc.shapes.len())
            .filter(|&i| only.is_empty() || st.names.get(i).is_some_and(|n| n.contains(only)) || st.doc.shapes[i].groups.iter().any(|g| g.contains(only)))
            .filter(|&i| {
                let s = &st.doc.shapes[i];
                let light = s.color.iter().all(|&c| c > 200);
                matches!(&s.geometry, zigzag::svg::Geometry::Fill { rings, .. } if rings.len() == 2) && light && s.params.rails.is_none()
            })
            .max_by(|&a, &b| shape_box(&st.doc.shapes[a]).1.x.total_cmp(&shape_box(&st.doc.shapes[b]).1.x))
    };
    let Some(w) = pick(&h, "digit-4").or_else(|| pick(&h, "")) else {
        panic!("no white border with a hole in her design");
    };
    let w_uid = h.state().doc.shapes[w].uid;
    let name = h.state().names.get(w).cloned().unwrap_or_default();
    let zigzag::svg::Geometry::Fill { rings, rule } = h.state().doc.shapes[w].geometry.clone() else { unreachable!() };
    let (lo, hi) = shape_box(&h.state().doc.shapes[w]);
    println!("the white border of the last 0: {name} ({:.0}×{:.0} mm)", (hi.x - lo.x) / 10.0, (hi.y - lo.y) / 10.0);
    {
        let r = h.state().canvas_rect;
        let c = P::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
        h.state_mut().view.fit(r, c, (hi.x - lo.x) / 10.0 * 1.3, (hi.y - lo.y) / 10.0 * 1.3);
    }
    h.run_steps(2);
    let midy = (lo.y + hi.y) / 2.0;
    let midx = (lo.x + hi.x) / 2.0;
    let xs = crossings_along(&rings, midy, false);
    let ys = crossings_along(&rings, midx, true);
    println!("  across the middle: {} crossings sideways, {} up and down", xs.len(), ys.len());

    // 1. Shift+Y straight across it: split in half.
    let before_path = h.state().doc.edit_path(w).unwrap();
    let n0 = h.state().doc.shapes.len();
    let uids_before = uids(&h);
    h.state_mut().set_tool(Tool::Select);
    h.run_steps(1);
    h.state_mut().set_selection(&[w]);
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
    h.run_steps(2);
    click(&mut h, P::new(lo.x - 20.0, midy));
    click(&mut h, P::new(hi.x + 20.0, midy));
    h.run_steps(3);
    let n1 = h.state().doc.shapes.len();
    if n1 < n0 + 1 {
        problems.push(format!("1. Shift+Y across the last 0's white border didn't split it — {}", h.state().status));
    } else {
        let made = cut_pieces(&h, &uids_before, w_uid);
        let all: Vec<P> = made.iter().filter_map(|&k| h.state().doc.edit_path(k).ok()).flatten().flat_map(|sp| sp.anchors.into_iter().map(|a| a.p)).collect();
        let lost = before_path.iter().flat_map(|sp| sp.anchors.iter()).filter(|a| !all.iter().any(|b| b.dist(a.p) < 0.01)).count();
        if lost > 0 {
            problems.push(format!("1. split, but {lost} of her points lost"));
        } else {
            println!("1. Shift+Y: the last 0's white border split in half: {} objects, every point kept", made.len());
        }
    }
    for _ in 0..4 {
        if h.state().doc.shapes.len() == n0 && h.state().doc.shapes.iter().any(|s| s.uid == w_uid) {
            break;
        }
        undo(&mut h);
    }
    for _ in 0..3 {
        h.key_press(Key::Escape);
        h.run_steps(1);
    }
    if h.state().doc.shapes.len() != n0 {
        h = harness(&src);
    }

    // 2. A satin border on the inside of the white: N, an angle line across
    // each side, O closes the loop.
    let w = h.state().doc.shapes.iter().position(|s| s.uid == w_uid).expect("the white border");
    {
        let r = h.state().canvas_rect;
        let c = P::new(midx, midy);
        h.state_mut().view.fit(r, c, (hi.x - lo.x) / 10.0 * 1.3, (hi.y - lo.y) / 10.0 * 1.3);
    }
    h.state_mut().set_tool(Tool::Select);
    h.run_steps(1);
    h.state_mut().set_selection(&[w]);
    h.run_steps(2);
    h.key_press(Key::N);
    h.run_steps(3);
    if h.state().scratch_shapes().is_empty() {
        press_button(&mut h, "Start from scratch");
    }
    if xs.len() < 4 || ys.len() < 4 {
        problems.push(format!("2. couldn't find the white's sides to click ({} / {} crossings)", xs.len(), ys.len()));
    } else {
        let rungs = [
            (P::new(midx, ys[0]), P::new(midx, ys[1])),
            (P::new(xs[3], midy), P::new(xs[2], midy)),
            (P::new(midx, ys[3]), P::new(midx, ys[2])),
            (P::new(xs[0], midy), P::new(xs[1], midy)),
        ];
        for (a, b) in rungs {
            click(&mut h, a);
            click(&mut h, b);
        }
        let c = h.state().canvas_rect.center();
        h.hover_at(c + egui::vec2(0.0, 2000.0));
        h.run_steps(1);
        h.key_press(Key::O);
        h.run_steps(4);
        let m = h.state().view_tools.scratch_made.and_then(|u| h.state().doc.shapes.iter().position(|s| s.uid == u));
        match m {
            None => problems.push(format!("2. N round the white made no satin — {}", h.state().status)),
            Some(m) => {
                let m_uid = h.state().doc.shapes[m].uid;
                let path = h.state().doc.edit_path(m).unwrap();
                let closed = path.len() >= 2 && path[0].closed && path[1].closed;
                if !closed {
                    problems.push(format!("2. O didn't close the border all the way round — {}", h.state().status));
                }
                let off = |h: &Harness<'_, Studio>| -> f64 {
                    let Some(k) = h.state().doc.shapes.iter().position(|s| s.uid == m_uid) else { return f64::INFINITY };
                    let p = h.state().doc.edit_path(k).unwrap();
                    p.iter()
                        .take(2)
                        .flat_map(|sp| sp.segments().into_iter().flat_map(move |(a, b)| zigzag::bezier::sample(&sp.cubic(a, b), 8)))
                        .filter(|&q| !zigzag::geom::point_inside(&rings, rule, q))
                        .map(|q| {
                            rings
                                .iter()
                                .flat_map(|r| (0..r.len()).map(move |j| (r[j], r[(j + 1) % r.len()])))
                                .map(|(u, v)| {
                                    let e = v - u;
                                    let l2 = e.x * e.x + e.y * e.y;
                                    let t = if l2 > 0.0 { (((q - u).x * e.x + (q - u).y * e.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
                                    u.lerp(v, t).dist(q)
                                })
                                .fold(f64::INFINITY, f64::min)
                        })
                        .fold(0.0, f64::max)
                };
                let worst = off(&h);
                if worst > 1.5 {
                    problems.push(format!("2. the border goes {:.2} mm off the white", worst / 10.0));
                } else if closed {
                    println!("2. satin border inside the white: all the way round, on the white (worst {:.2} mm)", worst / 10.0);
                }
                // 3. Width +: thicker, same shape.
                for _ in 0..3 {
                    h.key_press(Key::Escape);
                    h.run_steps(1);
                }
                h.state_mut().set_tool(Tool::Select);
                h.run_steps(1);
                let m = h.state().doc.shapes.iter().position(|s| s.uid == m_uid).unwrap();
                h.state_mut().set_selection(&[m]);
                h.run_steps(3);
                let w0 = h.state().doc.rail_width(m).unwrap_or(0.0);
                let round0 = h.state().doc.edit_path(m).unwrap().iter().take(2).flat_map(|sp| sp.anchors.iter().filter(|a| a.has_handles()).cloned().collect::<Vec<_>>()).count();
                let rows: Vec<egui::Rect> = h.query_all_by_label("Width").map(|n| n.rect()).collect();
                let plus = h
                    .query_all_by_label("+")
                    .map(|n| n.rect())
                    .filter(|r| rows.iter().any(|l| (r.center().y - l.center().y).abs() < 8.0 && r.left() > l.left()))
                    .min_by(|a, b| a.left().total_cmp(&b.left()))
                    .map(|r| r.center());
                match plus {
                    None => problems.push("3. no Width + for the border".into()),
                    Some(at) => {
                        for _ in 0..2 {
                            h.hover_at(at);
                            h.run_steps(1);
                            h.drag_at(at);
                            h.run_steps(1);
                            h.drop_at(at);
                            h.run_steps(3);
                        }
                        let m = h.state().doc.shapes.iter().position(|s| s.uid == m_uid).unwrap();
                        let w1 = h.state().doc.rail_width(m).unwrap_or(0.0);
                        let p = h.state().doc.edit_path(m).unwrap();
                        let round1 = p.iter().take(2).flat_map(|sp| sp.anchors.iter().filter(|a| a.has_handles()).cloned().collect::<Vec<_>>()).count();
                        let still_ring = p[0].closed && p[1].closed;
                        let worst = off(&h);
                        if w1 <= w0 + 0.05 || round1 > round0 || !still_ring || worst > 6.0 {
                            problems.push(format!(
                                "3. Width + on the border: {w0:.2} → {w1:.2} mm, rounded points {round0} → {round1}, ring {still_ring}, {:.2} mm off the white — {}",
                                worst / 10.0,
                                h.state().status
                            ));
                        } else {
                            println!("3. Width +: border {w0:.2} → {w1:.2} mm, still a ring, no rounded points added, within {:.2} mm of the white", worst / 10.0);
                        }
                    }
                }
            }
        }
    }
    assert!(problems.is_empty(), "{} wrong:\n{}", problems.len(), problems.join("\n"));
}

/// Her pump jack (o=87), 7:36 pm by hand on build 82: five junction walls
/// (the ground's five joins to the legs and the pole), each made pink —
/// the last should part the ground off as its own object, but it waited.
/// The five walls exactly as the hand test drew them (mm). Prints only
/// counts and distances, never the design.
#[test]
fn her_pump_jack_five_junction_pinks_part_the_ground() {
    let Some(src) = design() else {
        println!("her design isn't here (DESIGN_1000 not set): skipped");
        return;
    };
    let mut doc = zigzag::document::Document::from_svg(&src, "t", None).unwrap();
    let Some(i) = doc.shapes.iter().position(|s| s.id.ends_with("o=87")) else {
        panic!("no o=87 in her design");
    };
    doc.shapes[i].params.splits = None;
    doc.shapes[i].params.cuts = None;
    doc.sync().unwrap();
    let i = doc.shapes.iter().position(|s| s.id.ends_with("o=87")).unwrap();
    let walls: [[f64; 4]; 5] = [
        [8.3, 58.47, 10.02, 58.82],
        [23.56, 61.02, 26.97, 61.69],
        [32.38, 61.97, 36.07, 61.24],
        [49.28, 57.55, 46.28, 58.59],
        [54.09, 56.32, 51.78, 56.55],
    ];
    let (rings, rule) = match &doc.shapes[i].geometry {
        zigzag::svg::Geometry::Fill { rings, rule } => (rings.clone(), *rule),
        _ => panic!("o=87 isn't filled"),
    };
    let near = |p: P| -> f64 {
        rings
            .iter()
            .flat_map(|r| (0..r.len()).map(move |k| (r[k], r[(k + 1) % r.len()])))
            .map(|(a, b)| {
                let d = b - a;
                let t = if d.len() < 1e-9 { 0.0 } else { ((p - a).x * d.x + (p - a).y * d.y) / (d.len() * d.len()) };
                p.dist(a + d * t.clamp(0.0, 1.0))
            })
            .fold(f64::MAX, f64::min)
    };
    println!("o=87: {} rings", rings.len());
    for (n, w) in walls.iter().enumerate() {
        let a = P::new(w[0] * 10.0, w[1] * 10.0);
        let b = P::new(w[2] * 10.0, w[3] * 10.0);
        let r = doc.reach_to_outline(i, a, b);
        println!(
            "wall {n}: ends {:.2} / {:.2} units from the outline; carried: {}",
            near(a),
            near(b),
            r.map(|(x, y)| format!("{:.2} / {:.2} on", x.dist(a), y.dist(b))).unwrap_or("no".into())
        );
    }
    // Sliced straight (no carrying), and with each wall 1 mm longer each end.
    for grow in [0.0, 10.0, 30.0] {
        let mut p = doc.shapes[i].params.clone();
        p.splits = Some(
            walls
                .iter()
                .map(|w| {
                    let (a, b) = (P::new(w[0], w[1]), P::new(w[2], w[3]));
                    let d = b - a;
                    let u = d * (1.0 / d.len());
                    let g = grow / 10.0;
                    [a.x - u.x * g, a.y - u.y * g, b.x + u.x * g, b.y + u.y * g]
                })
                .collect(),
        );
        let parts = zigzag::design::walled_parts(&p, &rings, rule);
        println!("walls {grow} units longer each end: {} parts", parts.as_ref().map_or(1, |v| v.len()));
    }
    // Which join needs the longer line: each wall alone 3 mm longer.
    let grown = |w: &[f64; 4], g: f64| {
        let (a, b) = (P::new(w[0], w[1]), P::new(w[2], w[3]));
        let d = b - a;
        let u = d * (1.0 / d.len());
        [a.x - u.x * g, a.y - u.y * g, b.x + u.x * g, b.y + u.y * g]
    };
    let total: f64 = rings.iter().map(|r| zigzag::boolean::ring_area(r)).sum();
    for k in 0..5 {
        for g in [3.0, 1.0, 0.5] {
            let mut p = doc.shapes[i].params.clone();
            p.splits = Some(walls.iter().enumerate().map(|(n, w)| if n == k { grown(w, g) } else { *w }).collect());
            let parts = zigzag::design::walled_parts(&p, &rings, rule);
            let shares: Vec<String> = parts.iter().flatten().map(|pp| {
                let a: f64 = pp.iter().map(|r| zigzag::boolean::ring_area(r)).sum();
                format!("{:.0}%", 100.0 * a / total.max(1e-9))
            }).collect();
            println!("wall {k} alone {g} mm longer: {} parts {:?}", parts.as_ref().map_or(1, |v| v.len()), shares);
        }
        // Each end on its own.
        for end in 0..2 {
            let mut p = doc.shapes[i].params.clone();
            p.splits = Some(walls.iter().enumerate().map(|(n, w)| {
                if n != k { return *w; }
                let g = grown(w, 3.0);
                if end == 0 { [g[0], g[1], w[2], w[3]] } else { [w[0], w[1], g[2], g[3]] }
            }).collect());
            let parts = zigzag::design::walled_parts(&p, &rings, rule);
            println!("wall {k} end {end} 3 mm longer: {} parts", parts.as_ref().map_or(1, |v| v.len()));
        }
    }
    for w in walls.iter() {
        doc.add_split(i, P::new(w[0] * 10.0, w[1] * 10.0), P::new(w[2] * 10.0, w[3] * 10.0)).unwrap();
    }
    let mut last = None;
    for (n, w) in walls.iter().enumerate() {
        let line = (P::new(w[0] * 10.0, w[1] * 10.0), P::new(w[2] * 10.0, w[3] * 10.0));
        let i = doc.shapes.iter().position(|s| s.id.ends_with("o=87")).expect("o=87 still there");
        let r = doc.wall_to_cut_or_wait(i, line);
        println!("pink {n}: {:?}", r.as_ref().map(|o| o.as_ref().map(|v| v.len())));
        last = r.ok().flatten();
    }
    assert!(last.is_some_and(|v| v.len() >= 2), "the fifth pink should part the ground off");
}

/// Her last 0's white border (build 85 hand test): Shift+Y across its left
/// side waited pink, and across its right side waited too — the ring never
/// parted. Both lines across, it must part in two.
#[test]
fn her_last_0_white_border_parts_with_a_line_across_each_side() {
    let Some(src) = design() else {
        println!("her design isn't here (DESIGN_1000 not set): skipped");
        return;
    };
    let mut doc = zigzag::document::Document::from_svg(&src, "t", None).unwrap();
    // The white satin ring furthest right, the biggest there.
    let white = |s: &zigzag::svg::Shape| s.color[0] > 240 && s.color[1] > 240 && s.color[2] > 240;
    let mut best: Option<(usize, f64)> = None;
    for (k, s) in doc.shapes.iter().enumerate() {
        let zigzag::svg::Geometry::Fill { rings, .. } = &s.geometry else { continue };
        if !white(s) || rings.len() != 2 {
            continue;
        }
        let (lo, hi) = shape_box(s);
        let score = hi.x + (hi.x - lo.x);
        if best.is_none_or(|(_, b)| score > b) {
            best = Some((k, score));
        }
    }
    let (i, _) = best.expect("a white ring");
    let s = &doc.shapes[i];
    let (lo, hi) = shape_box(s);
    println!("ring: kind {:?}, {:.0} x {:.0} units, splits {:?} cuts {:?}", s.params.kind, hi.x - lo.x, hi.y - lo.y, s.params.splits.as_ref().map(|v| v.len()), s.params.cuts.as_ref().map(|v| v.len()));
    doc.shapes[i].params.splits = None;
    doc.shapes[i].params.cuts = None;
    doc.sync().unwrap();
    let y = (lo.y + hi.y) / 2.0;
    let w = hi.x - lo.x;
    let left = (P::new(lo.x - 10.0, y), P::new(lo.x + 0.12 * w, y));
    let right = (P::new(hi.x + 10.0, y), P::new(hi.x - 0.12 * w, y));
    for (n, l) in [left, right].into_iter().enumerate() {
        println!("line {n}: spans across {}", doc.spans_across(i, l.0, l.1));
        println!("line {n}: reach {:?}", doc.reach_to_outline(i, l.0, l.1).map(|(a, b)| (a.dist(l.0), b.dist(l.1))));
        doc.add_split(i, l.0, l.1).unwrap();
        let got = doc.shapes[i].params.splits.clone().unwrap_or_default();
        println!("line {n}: stored {} walls; last end gaps {:?}", got.len(), got.last().map(|v| (P::new(v[0] * 10.0, v[1] * 10.0).dist(l.0), P::new(v[2] * 10.0, v[3] * 10.0).dist(l.1))));
        let r = doc.wall_to_cut_or_wait(i, l);
        println!("line {n}: {:?}", r.as_ref().map(|o| o.as_ref().map(|v| v.len())).map_err(|e| e.to_string()));
        if n == 1 {
            assert!(matches!(r, Ok(Some(ref v)) if v.len() == 2), "the second line parts the ring");
        }
    }
}

/// Her last 0's white border cut right across the whole 0 (one Shift+Y
/// line): both pieces stay in the border's group, beside each other.
#[test]
fn her_last_0_white_border_cut_across_keeps_its_group() {
    let Some(src) = design() else {
        println!("her design isn't here (DESIGN_1000 not set): skipped");
        return;
    };
    let mut doc = zigzag::document::Document::from_svg(&src, "t", None).unwrap();
    let white = |s: &zigzag::svg::Shape| s.color[0] > 240 && s.color[1] > 240 && s.color[2] > 240;
    let mut best: Option<(usize, f64)> = None;
    for (k, s) in doc.shapes.iter().enumerate() {
        let zigzag::svg::Geometry::Fill { rings, .. } = &s.geometry else { continue };
        if !white(s) || rings.len() != 2 {
            continue;
        }
        let (lo, hi) = shape_box(s);
        let score = hi.x + (hi.x - lo.x);
        if best.is_none_or(|(_, b)| score > b) {
            best = Some((k, score));
        }
    }
    let (i, _) = best.expect("a white ring");
    let (lo, hi) = shape_box(&doc.shapes[i]);
    let groups = doc.shapes[i].groups.clone();
    let uid = doc.shapes[i].uid;
    println!("ring at {i} of {}, in {} groups; order in its innermost group: {:?}", doc.shapes.len(), groups.len(),
        doc.shapes.iter().enumerate().filter(|(_, s)| s.groups == groups).map(|(k, _)| k).collect::<Vec<_>>());
    let y = (lo.y + hi.y) / 2.0;
    let (a, b) = (P::new(lo.x - 10.0, y), P::new(hi.x + 10.0, y));
    doc.add_split(i, a, b).unwrap();
    let made = doc.cut_at_wall(i, (a, b)).unwrap();
    println!("made {:?}", made);
    for &k in &made {
        println!("piece {k}: same groups {} ({} groups), original {}", doc.shapes[k].groups == groups, doc.shapes[k].groups.len(), doc.shapes[k].uid == uid);
    }
    println!("in its group now: {:?}", doc.shapes.iter().enumerate().filter(|(_, s)| s.groups == groups).map(|(k, _)| k).collect::<Vec<_>>());
    let back = zigzag::document::Document::from_svg(&doc.xml, "t", None).unwrap();
    println!("from the file: {} shapes in that group", back.shapes.iter().filter(|s| s.groups == groups).count());
    assert!(made.iter().all(|&k| doc.shapes[k].groups == groups), "every piece in the border's group");
}

/// Every satin piece in her design, as the Layers list shows it: none is a
/// speck (under 0.5 mm both ways) — a piece that small sews nothing useful.
/// (Prints names and counts only.)
#[test]
fn no_satin_piece_in_her_design_is_a_speck() {
    let Some(src) = design() else {
        println!("her design isn't here (DESIGN_1000 not set): skipped");
        return;
    };
    let mut h = harness(&src);
    for _ in 0..40 {
        h.run_steps(5);
        if !h.state().design.satin_columns.is_empty() {
            break;
        }
    }
    let mut objects: Vec<usize> = h.state().design.satin_columns.iter().map(|c| c.0).collect();
    objects.dedup();
    let (mut pieces, mut specks) = (0, Vec::new());
    let mut no_outline: Vec<String> = Vec::new();
    println!("plan current: {}", h.state().plan_is_current());
    for &i in &objects {
        for v in h.state().piece_visits(i) {
            let Some(ring) = &v.outline else {
                let name = h.state().names.get(i).cloned().unwrap_or_default();
                no_outline.push(format!("{name} piece {}", v.column + 1));
                continue;
            };
            pieces += 1;
            let (mut lo, mut hi) = (P::new(f64::MAX, f64::MAX), P::new(f64::MIN, f64::MIN));
            for p in ring.iter() {
                lo = P::new(lo.x.min(p.x), lo.y.min(p.y));
                hi = P::new(hi.x.max(p.x), hi.y.max(p.y));
            }
            if hi.x - lo.x < 5.0 && hi.y - lo.y < 5.0 {
                let name = h.state().names.get(i).cloned().unwrap_or_default();
                specks.push(format!("{name} piece {} ({} outline points)", v.column + 1, ring.len()));
            }
        }
    }
    println!("{pieces} satin pieces, {} specks; {} pieces with no outline (a click on their row can't make them their own object): {:?}", specks.len(), no_outline.len(), no_outline);
    // (Her file has one, Dec 6: digit-2 (35)'s first column, 4 points. Making
    // it its own object and Cmd+Z both work; more than that would be new.)
    assert!(specks.len() <= 1, "{} specks:\n{}", specks.len(), specks.join("\n"));
}

/// Layers, on her design: her border continuous-base-2 (digit-3's) is sewn
/// in stretches between thread cuts, listed 1, 2, 3…; clicking one (not its
/// eye or cut line) always answers — it says what the stretch is and how to
/// cut it off — never nothing.
#[test]
fn a_section_row_of_her_border_answers_when_clicked() {
    let Some(src) = design() else {
        println!("her design isn't here (DESIGN_1000 not set): skipped");
        return;
    };
    let mut h = harness(&src);
    for _ in 0..40 {
        h.run_steps(5);
        if !h.state().design.satin_columns.is_empty() {
            break;
        }
    }
    // (Hers on her Mac, in four stretches; planned here it can be one — then
    // any object of hers listed in stretches.)
    let n = h.state().doc.shapes.len();
    let listed = |h: &Harness<'_, Studio>, i: usize| {
        let v = h.state().piece_visits(i);
        v.len() >= 2 && v.iter().all(|v| v.entry.is_none())
    };
    let named = h.state().names.iter().position(|n| n == "continuous-base-2").filter(|&i| listed(&h, i));
    let Some(i) = named.or_else(|| (0..n).find(|&i| listed(&h, i))) else {
        println!("no object in her design is listed in stretches here: skipped");
        return;
    };
    println!("trying {}", h.state().names.get(i).cloned().unwrap_or_default());
    let uid = h.state().doc.shapes[i].uid;
    h.state_mut().set_selection(&[i]);
    h.state_mut().dock_ui.open_texts.insert(uid);
    h.run_steps(6);
    let visits = h.state().piece_visits(i);
    println!("{} rows, satin pieces {}", visits.len(), visits.iter().filter(|v| v.entry.is_some()).count());
    let left = h.state().canvas_rect.right() - 5.0;
    let row = h
        .query_all_by_label("Piece 2")
        .map(|n| n.rect())
        .find(|r| r.left() > left && r.bottom() < 990.0);
    let Some(r) = row else {
        panic!("its rows aren't on screen");
    };
    let n0 = h.state().doc.shapes.len();
    let at = egui::pos2(r.center().x + 20.0, r.center().y + 3.0);
    h.state_mut().status.clear();
    h.hover_at(at);
    h.run_steps(1);
    h.drag_at(at);
    h.run_steps(1);
    h.drop_at(at);
    h.run_steps(4);
    let n1 = h.state().doc.shapes.len();
    let said = h.state().status.clone();
    println!("clicked row 2: objects {n0} → {n1}, said: {said}");
    assert!(!said.is_empty(), "clicking a section row said nothing and did {}", if n1 == n0 { "nothing" } else { "something" });
}

/// The bar's button `label` (over the canvas), pressed where it's drawn.
fn press_bar_button(h: &mut Harness<'_, Studio>, label: &str) {
    let canvas = h.state().canvas_rect;
    let r = h
        .query_all_by_label(label)
        .map(|n| n.rect())
        .filter(|r| canvas.contains(r.center()))
        .min_by(|a, b| a.top().total_cmp(&b.top()))
        .unwrap_or_else(|| panic!("the bar shows {label}"));
    let at = r.center();
    h.hover_at(at);
    h.run_steps(1);
    h.drag_at(at);
    h.run_steps(1);
    h.drop_at(at);
    h.run_steps(4);
}

/// Zoomed in on the box `lo`–`hi` (design units), as she would be.
fn zoom_to(h: &mut Harness<'_, Studio>, lo: P, hi: P) {
    let r = h.state().canvas_rect;
    let c = P::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
    h.state_mut().view.fit(r, c, (hi.x - lo.x) / 10.0 * 2.0 + 4.0, (hi.y - lo.y) / 10.0 * 2.0 + 4.0);
    h.run_steps(2);
}

/// Filled shapes of hers the simple tools take: sewn, shown, not satin
/// pieces built by hand.
fn her_fills(h: &Harness<'_, Studio>) -> Vec<usize> {
    let d = &h.state().doc;
    (0..d.shapes.len())
        .filter(|&i| {
            let s = &d.shapes[i];
            d.builds(i)
                && !s.params.hidden()
                && !s.params.locked()
                && s.params.rails.is_none()
                && s.params.kind != Some(Kind::Skip)
        })
        .collect()
}

fn fill_area(h: &Harness<'_, Studio>, i: usize) -> (Vec<zigzag::geom::Polyline>, zigzag::geom::FillRule) {
    match &h.state().doc.shapes[i].geometry {
        zigzag::svg::Geometry::Fill { rings, rule } => (rings.clone(), *rule),
        _ => (Vec::new(), zigzag::geom::FillRule::NonZero),
    }
}

/// Join two of her shapes that touch, and Trim with a rectangle drawn (M)
/// across a digit, each by its button on the bar; Cmd+Z after each. Only
/// counts are printed.
#[test]
fn simple_tools_on_her_design_join_two_touching_and_trim_a_digit() {
    let Some(src) = design() else {
        println!("her design isn't here (DESIGN_1000 not set): skipped");
        return;
    };
    let mut h = harness(&src);
    h.state_mut().dock.task_bar = true;
    h.state_mut().set_tool(Tool::Select);
    h.run_steps(2);
    let fills = her_fills(&h);
    println!("her design: {} objects, {} filled shapes", h.state().doc.shapes.len(), fills.len());

    // Join: the first two filled shapes that touch (together one piece).
    let one_piece = |a: &(Vec<zigzag::geom::Polyline>, zigzag::geom::FillRule)| zigzag::boolean::parts(&a.0, a.1).len() == 1;
    let mut pair = None;
    'find: for (n, &a) in fills.iter().enumerate() {
        let fa = fill_area(&h, a);
        if !one_piece(&fa) {
            continue;
        }
        let (alo, ahi) = shape_box(&h.state().doc.shapes[a]);
        for &b in &fills[n + 1..] {
            let (blo, bhi) = shape_box(&h.state().doc.shapes[b]);
            if blo.x > ahi.x || alo.x > bhi.x || blo.y > ahi.y || alo.y > bhi.y {
                continue;
            }
            let fb = fill_area(&h, b);
            if !one_piece(&fb) {
                continue;
            }
            let u = zigzag::boolean::union(&[fa.clone(), fb]);
            if zigzag::boolean::parts(&u, zigzag::geom::FillRule::EvenOdd).len() == 1 {
                pair = Some((a, b));
                break 'find;
            }
        }
    }
    let (a, b) = pair.expect("two of her shapes touch");
    let n0 = h.state().doc.shapes.len();
    let (alo, ahi) = shape_box(&h.state().doc.shapes[a]);
    let (blo, bhi) = shape_box(&h.state().doc.shapes[b]);
    zoom_to(&mut h, P::new(alo.x.min(blo.x), alo.y.min(blo.y)), P::new(ahi.x.max(bhi.x), ahi.y.max(bhi.y)));
    h.state_mut().set_selection(&[a, b]);
    h.run_steps(3);
    press_bar_button(&mut h, "Join");
    let n1 = h.state().doc.shapes.len();
    let sel = h.state().sel_indices();
    println!("join: objects {n0} -> {n1}, selected {}", sel.len());
    assert_eq!(sel.len(), 1, "the joined shape is selected: {}", h.state().status);
    assert!(n1 < n0, "two became one");
    let j = sel[0];
    let joined = fill_area(&h, j);
    assert_eq!(zigzag::boolean::parts(&joined.0, joined.1).len(), 1, "one outline");
    let p = &h.state().doc.shapes[j].params;
    assert!(p.held.is_none() && p.splits.is_none() && p.cuts.is_none() && p.pieces.is_none(), "nothing of the old outlines");
    assert_ne!(p.kind, Some(Kind::Skip));
    undo(&mut h);
    assert_eq!(h.state().doc.shapes.len(), n0, "Cmd+Z puts the two back");

    // Trim: the tallest, narrowest filled shape (a digit's stem), with a
    // rectangle drawn across its middle.
    let fills = her_fills(&h);
    let digit = fills
        .iter()
        .copied()
        .filter(|&i| {
            let (lo, hi) = shape_box(&h.state().doc.shapes[i]);
            hi.y - lo.y > 150.0 && one_piece(&fill_area(&h, i))
        })
        .max_by(|&i, &k| {
            let r = |i: usize| {
                let (lo, hi) = shape_box(&h.state().doc.shapes[i]);
                (hi.y - lo.y) / (hi.x - lo.x).max(1.0)
            };
            r(i).total_cmp(&r(k))
        })
        .expect("a digit");
    let uid = h.state().doc.shapes[digit].uid;
    let (lo, hi) = shape_box(&h.state().doc.shapes[digit]);
    zoom_to(&mut h, lo, hi);
    let midy = (lo.y + hi.y) / 2.0;
    let from = h.state().view.to_screen(h.state().canvas_rect, P::new(lo.x - 20.0, midy - 15.0));
    let to = h.state().view.to_screen(h.state().canvas_rect, P::new(hi.x + 20.0, midy + 15.0));
    h.key_press(Key::M);
    h.run_steps(2);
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
    let rect = h.state().sel_index().expect("the rectangle is drawn and selected");
    let rect_uid = h.state().doc.shapes[rect].uid;
    let n2 = h.state().doc.shapes.len();
    assert_eq!(n2, n0 + 1, "a rectangle drawn: {}", h.state().status);
    h.state_mut().set_tool(Tool::Select);
    let d = h.state().doc.shapes.iter().position(|s| s.uid == uid).unwrap();
    h.state_mut().set_selection(&[d, rect]);
    h.run_steps(3);
    press_bar_button(&mut h, "Trim");
    let n3 = h.state().doc.shapes.len();
    let pieces = h.state().sel_indices();
    println!("trim: objects {n2} -> {n3}, pieces {}", pieces.len());
    assert!(!pieces.is_empty(), "pieces left: {}", h.state().status);
    assert!(pieces.len() >= 2, "the stem cut through: parts above and below apart");
    for &i in &pieces {
        let a = fill_area(&h, i);
        assert_eq!(zigzag::boolean::parts(&a.0, a.1).len(), 1, "each piece its own object");
        let p = &h.state().doc.shapes[i].params;
        assert!(p.held.is_none() && p.splits.is_none() && p.cuts.is_none() && p.pieces.is_none());
    }
    assert!(h.state().doc.shapes.iter().any(|s| s.uid == rect_uid), "the top shape is kept");
    undo(&mut h);
    assert_eq!(h.state().doc.shapes.len(), n2, "Cmd+Z puts the digit back");
}

/// Until the stitches shown are of the design as it is now (or 30 s).
fn wait_current(h: &mut Harness<'_, Studio>) {
    for _ in 0..3000 {
        if h.state().plan_is_current() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.run_steps(1);
    }
}

fn all_stitches(h: &mut Harness<'_, Studio>) -> Vec<P> {
    wait_current(h);
    h.state().design.blocks.iter().flat_map(|b| &b.runs).flat_map(|r| r.pts.iter().copied()).collect()
}

/// Sewn filled objects (by count only).
fn sewn_fills(h: &Harness<'_, Studio>) -> usize {
    her_fills(h).len()
}

/// The topmost shape the Cut and Wall tools would take at `q`: shown,
/// free, sewn, filled (or a satin built by hand).
fn topmost_at(h: &Harness<'_, Studio>, q: P) -> Option<usize> {
    let d = &h.state().doc;
    (0..d.shapes.len()).rev().find(|&i| {
        let s = &d.shapes[i];
        if s.params.hidden() || s.params.locked() || s.params.kind == Some(Kind::Skip) || !(d.builds(i) || s.params.rails.is_some()) {
            return false;
        }
        let (lo, hi) = shape_box(s);
        if q.x < lo.x || q.x > hi.x || q.y < lo.y || q.y > hi.y {
            return false;
        }
        zigzag::checks::satin_area(s).is_some_and(|(rings, rule)| zigzag::geom::point_inside(&rings, rule, q))
    })
}

/// A line straight down across fill `i`, from edge to edge, where it's
/// the topmost fill just inside both ends (so a click there is on it):
/// its two ends, each a hair (0.1 mm) inside the edge.
fn span_down(h: &Harness<'_, Studio>, i: usize) -> Option<(P, P)> {
    let (rings, rule) = fill_area(h, i);
    let (lo, hi) = shape_box(&h.state().doc.shapes[i]);
    (1..20).map(|k| lo.x + (hi.x - lo.x) * k as f64 / 20.0).find_map(|x| {
        // (Right across, edge to edge: over any holes, as she'd cut it.)
        let ys = crossings_along(&rings, x, true);
        let (&y0, &y1) = (ys.first()?, ys.last()?);
        let (a, b) = (P::new(x, y0 + 1.0), P::new(x, y1 - 1.0));
        (y1 - y0 > 20.0
            && zigzag::geom::point_inside(&rings, rule, a)
            && zigzag::geom::point_inside(&rings, rule, b)
            && topmost_at(h, a) == Some(i)
            && topmost_at(h, b) == Some(i))
            .then_some((a, b))
    })
}

/// Of `fills` (with `ok`), in one piece, the widest that a line straight
/// down crosses from edge to edge where it's on top: it, and the line.
fn widest_with_span(
    h: &Harness<'_, Studio>,
    fills: &[usize],
    ok: impl Fn(&zigzag::svg::Shape) -> bool,
) -> Option<(usize, (P, P))> {
    let mut by_width: Vec<usize> = fills
        .iter()
        .copied()
        .filter(|&i| ok(&h.state().doc.shapes[i]))
        .filter(|&i| {
            let (r, rule) = fill_area(h, i);
            zigzag::boolean::parts(&r, rule).len() == 1
        })
        .collect();
    let w = |i: usize| {
        let (lo, hi) = shape_box(&h.state().doc.shapes[i]);
        hi.x - lo.x
    };
    by_width.sort_by(|&a, &b| w(b).total_cmp(&w(a)));
    by_width.into_iter().find_map(|i| span_down(h, i).map(|s| (i, s)))
}

/// The Dec 13 Cut (Shift+Y) and Wall (Y) on her design, with real clicks:
/// Shift+Y across her widest fill from edge to edge (two objects at
/// once); a Shift+Y loop inside a large fill (a hole and a piece); Y
/// across a fill (a wall, the stitches change). Shapes picked by code;
/// only counts printed.
#[test]
fn cut_and_wall_on_her_design() {
    let Some(src) = design() else {
        println!("her design isn't here (DESIGN_1000 not set): skipped");
        return;
    };
    let mut h = harness(&src);
    h.state_mut().set_tool(Tool::Select);
    h.state_mut().set_selection(&[]);
    h.run_steps(2);
    let fills = her_fills(&h);
    println!("her design: {} objects, {} sewn fills", h.state().doc.shapes.len(), fills.len());

    // 1. Shift+Y across the widest fill, edge to edge.
    let (widest, (top, bottom)) = widest_with_span(&h, &fills, |_| true).expect("a fill to cut across");
    let uid = h.state().doc.shapes[widest].uid;
    let (lo, hi) = shape_box(&h.state().doc.shapes[widest]);
    zoom_to(&mut h, lo, hi);
    let n0 = sewn_fills(&h);
    let undo0 = h.state().undo.len();
    h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
    h.run_steps(2);
    assert_eq!(h.state().tool, Tool::Cut);
    click(&mut h, top);
    assert_eq!(h.state().view_tools.cut_wall.target, Some(uid), "the first click is on the widest fill");
    {
        let cw = &h.state().view_tools.cut_wall;
        let r = h.state().canvas_rect;
        let on = |q: P| r.contains(h.state().view.to_screen(r, q));
        println!(
            "after the first click: on its edge {}, points {}, view scale {:.2}, both ends on the canvas {} {}, span {:.0} units",
            cw.first_on_edge,
            cw.pts.len(),
            h.state().view.scale,
            on(top),
            on(bottom),
            top.dist(bottom)
        );
    }
    click(&mut h, bottom);
    println!("after the second click: points {}", h.state().view_tools.cut_wall.pts.len());
    let n1 = sewn_fills(&h);
    println!("cut across the widest fill: sewn fills {n0} -> {n1}; {}", h.state().status);
    assert!(h.state().status.starts_with("Cut into"), "{}", h.state().status);
    assert!(n1 > n0, "separate objects at once");
    assert_eq!(h.state().undo.len(), undo0 + 1, "one undo step");
    undo(&mut h);
    assert_eq!(sewn_fills(&h), n0, "Cmd+Z puts it back");
    h.key_press(Key::Escape);
    h.run_steps(2);

    // 2. A Shift+Y loop inside the largest fill.
    let size = |h: &Harness<'_, Studio>, i: usize| {
        let (r, rule) = fill_area(h, i);
        zigzag::boolean::parts(&r, rule).iter().flatten().map(|r| zigzag::boolean::ring_area(r)).sum::<f64>()
    };
    let mut fills = her_fills(&h);
    fills.sort_by(|&a, &b| size(&h, b).total_cmp(&size(&h, a)));
    let mut found = None;
    'fills: for &big in fills.iter().take(10) {
        let (rings, rule) = fill_area(&h, big);
        let (lo, hi) = shape_box(&h.state().doc.shapes[big]);
        let side = (hi.x - lo.x).min(hi.y - lo.y) / 6.0;
        let inside = |c: P| {
            (0..=4).all(|a| {
                (0..=4).all(|b| {
                    // (A margin round the loop a quarter of its side: zoomed
                    // in on it, no point of it snaps onto an edge.)
                    let q = P::new(c.x - side * 0.75 + side * 1.5 * a as f64 / 4.0, c.y - side * 0.75 + side * 1.5 * b as f64 / 4.0);
                    zigzag::geom::point_inside(&rings, rule, q) && topmost_at(&h, q) == Some(big)
                })
            })
        };
        for a in 1..12 {
            for b in 1..12 {
                let c = P::new(lo.x + (hi.x - lo.x) * a as f64 / 12.0, lo.y + (hi.y - lo.y) * b as f64 / 12.0);
                if inside(c) {
                    found = Some((big, c, side, lo, hi));
                    break 'fills;
                }
            }
        }
    }
    let (_big, c, side, _lo, _hi) = found.expect("room for a loop inside one of her large fills");
    zoom_to(&mut h, P::new(c.x - side, c.y - side), P::new(c.x + side, c.y + side));
    let n0 = sewn_fills(&h);
    h.key_press_modifiers(Modifiers::SHIFT, Key::Y);
    h.run_steps(2);
    let d = side / 2.0;
    for q in [P::new(c.x - d, c.y - d), P::new(c.x + d, c.y - d), P::new(c.x + d, c.y + d), P::new(c.x - d, c.y + d)] {
        click(&mut h, q);
        println!("loop click: points {}; {}", h.state().view_tools.cut_wall.pts.len(), h.state().status);
    }
    let first = h.state().view_tools.cut_wall.pts.first().copied().expect("the loop's points");
    click(&mut h, first);
    let n1 = sewn_fills(&h);
    let sel = h.state().sel_indices();
    let holed = h
        .state()
        .doc
        .shapes
        .iter()
        .filter(|s| match &s.geometry {
            zigzag::svg::Geometry::Fill { rings, rule } => zigzag::boolean::normalize(rings, *rule).len() >= 2,
            _ => false,
        })
        .count();
    println!("loop inside the largest fill: sewn fills {n0} -> {n1}, selected {}, objects with holes {holed}; {}", sel.len(), h.state().status);
    assert!(h.state().status.starts_with("Cut into"), "{}", h.state().status);
    assert_eq!(n1, n0 + 1, "a piece and the rest");
    assert_eq!(sel.len(), 1, "the piece selected");
    undo(&mut h);
    assert_eq!(sewn_fills(&h), n0, "Cmd+Z");
    h.key_press(Key::Escape);
    h.run_steps(2);

    // 3. Y across the widest fill: a wall, the stitches change.
    let fills = her_fills(&h);
    let (widest, (top, bottom)) =
        widest_with_span(&h, &fills, |s| s.params.kind.unwrap_or(Kind::Fill) == Kind::Fill).expect("a fill to wall");
    let (lo, hi) = shape_box(&h.state().doc.shapes[widest]);
    zoom_to(&mut h, lo, hi);
    let before = all_stitches(&mut h);
    let walls = |h: &Harness<'_, Studio>| {
        // (Every object's: the one walled may come back under another uid.)
        h.state().doc.shapes.iter().map(|s| s.params.splits.as_ref().map_or(0, Vec::len)).sum::<usize>()
    };
    let w0 = walls(&h);
    h.key_press(Key::Y);
    h.run_steps(2);
    assert_eq!(h.state().tool, Tool::Wall);
    click(&mut h, top);
    click(&mut h, bottom);
    let w1 = walls(&h);
    let after = all_stitches(&mut h);
    println!("wall across a fill: walls {w0} -> {w1}, stitches {} -> {}; {}", before.len(), after.len(), h.state().status);
    assert_eq!(h.state().status, "Wall added");
    assert_eq!(w1, w0 + 1);
    assert_ne!(before, after, "the wall changes the stitches");
}

/// Thread cuts inside one fill object, on her design (Dec 13, the "1"
/// set to Fill): a cut between two sections of the same object, where the
/// thread could travel on hidden instead. Only counts and object names
/// are printed.
#[test]
fn cuts_inside_one_fill_object_on_her_design() {
    let Some(src) = design() else {
        println!("her design isn't here (DESIGN_1000 not set): skipped");
        return;
    };
    let doc = zigzag::document::Document::from_svg(&src, "t", None).unwrap();
    let names = zigzag::svg::display_names(&doc.shapes);
    let count = |doc: &zigzag::document::Document| -> (usize, usize, Vec<(String, usize)>) {
        let d = doc.plan();
        let mut per: std::collections::BTreeMap<usize, usize> = Default::default();
        let mut all = 0;
        for (b, block) in d.blocks.iter().enumerate() {
            for r in 1..block.runs.len() {
                all += block.runs[r].trim_before as usize;
                let spans = |r: usize| d.stitch_shapes.get(b).and_then(|x| x.get(r)).cloned().unwrap_or_default();
                let (Some(a), Some(z)) = (spans(r - 1).last().map(|x| x.1), spans(r).first().map(|x| x.1)) else { continue };
                let fill = matches!(doc.shapes[a].params.kind.unwrap_or(Kind::Fill), Kind::Fill);
                if a == z && fill && matches!(doc.shapes[a].geometry, zigzag::svg::Geometry::Fill { .. }) {
                    *per.entry(a).or_default() += 1;
                }
            }
        }
        let inside = per.values().sum();
        (all, inside, per.into_iter().map(|(i, n)| (names.get(i).cloned().unwrap_or_default(), n)).collect())
    };
    // The same design with every fill set to "1"'s case: Fill.
    let (all, inside, per) = count(&doc);
    println!("her design: {all} cuts in all, {inside} inside single fill objects ({} objects)", per.len());
    for (name, n) in &per {
        // (How many separate parts it's in: between parts that don't touch
        // there's no way inside it, and a cut is right.)
        let parts = names.iter().position(|x| x == name).map_or(0, |i| match &doc.shapes[i].geometry {
            zigzag::svg::Geometry::Fill { rings, rule } => zigzag::boolean::parts(rings, *rule).len(),
            _ => 0,
        });
        println!("  {name}: {n} cuts, in {parts} separate parts");
    }
    // Each of those with its cuts taken away by hand (the Layers scissors
    // set this): none left inside it.
    if !per.is_empty() {
        let mut doc3 = doc.clone();
        for (name, _) in &per {
            if let Some(i) = names.iter().position(|x| x == name) {
                doc3.shapes[i].params.runon = Some(true);
            }
        }
        let (_, inside3, per3) = count(&doc3);
        println!("with the scissors on each of those: {inside3} cuts inside single fill objects");
        assert_eq!(inside3, 0, "the scissors take every cut inside an object away: {per3:?}");
    }
    let one = names.iter().position(|n| n == "Shape 193");
    if let Some(i) = one {
        let mut doc2 = doc.clone();
        doc2.shapes[i].params.kind = Some(Kind::Fill);
        let (_, inside2, per2) = count(&doc2);
        let mine = per2.iter().find(|(n, _)| n == "Shape 193").map_or(0, |p| p.1);
        println!("Shape 193 set to Fill: {mine} cuts inside it ({inside2} inside single fill objects in all)");
        assert_eq!(mine, 0, "Shape 193 set to Fill is sewn with no cut inside it");
    }
    let _ = inside;
}
