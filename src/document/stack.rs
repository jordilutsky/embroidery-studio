//! Varsity and base layers.
//!
//! Varsity (Object › Path › Varsity): a shape's outline made of straight
//! edges and sharp points. A curve that's nearly straight becomes straight,
//! and a short curve between two straight edges (a corner the trace rounded
//! off) becomes the sharp point where those edges meet. A curve that really
//! bends and isn't a corner (an arch, a dot) is left as it is.
//!
//! Base layers (Trace's "Solid shapes, smaller ones on top"): inside each
//! area a shape surrounds (a letter's border, say), the biggest colour is
//! made whole across the area, and everything smaller sits on top of it,
//! so nothing has holes for the others cut out of it. An area with nothing
//! in it (the middle of a 0) stays empty.

use super::Document;
use crate::bezier::{Anchor, BezPath, SubPath};
use crate::boolean::{self, PathOp};
use crate::geom::{FillRule, P, Polyline};
use crate::svg::Geometry;
use anyhow::Result;

/// How far `p` is from the line through `a` and `b`.
fn off_line(p: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l = (dx * dx + dy * dy).sqrt();
    if l < 1e-9 {
        return p.dist(a);
    }
    (dx * (p.y - a.y) - dy * (p.x - a.x)).abs() / l
}

/// Where the line through `a0`, `a1` meets the one through `b0`, `b1`;
/// none within about 10° of parallel (no corner there to make).
fn meet(a0: P, a1: P, b0: P, b1: P) -> Option<P> {
    let (rx, ry) = (a1.x - a0.x, a1.y - a0.y);
    let (sx, sy) = (b1.x - b0.x, b1.y - b0.y);
    let (lr, ls) = ((rx * rx + ry * ry).sqrt(), (sx * sx + sy * sy).sqrt());
    if lr < 1e-9 || ls < 1e-9 {
        return None;
    }
    let den = rx * sy - ry * sx;
    if (den / (lr * ls)).abs() < 0.17 {
        return None;
    }
    let t = ((b0.x - a0.x) * sy - (b0.y - a0.y) * sx) / den;
    Some(P::new(a0.x + rx * t, a0.y + ry * t))
}

/// Whether the segment from `a` to `b` is straight (no handles out).
fn straight(a: &Anchor, b: &Anchor) -> bool {
    a.h_out.dist(a.p) < 1e-6 && b.h_in.dist(b.p) < 1e-6
}

/// Varsity on one outline: `short` is the longest curve (design units)
/// still taken for a rounded corner. Whether anything changed.
pub(crate) fn varsity_subpath(sp: &mut SubPath, short: f64) -> bool {
    let mut changed = false;
    // Nearly straight curves: straight.
    for (a, b) in sp.segments() {
        if straight(&sp.anchors[a], &sp.anchors[b]) {
            continue;
        }
        let (pa, pb) = (sp.anchors[a].p, sp.anchors[b].p);
        let chord = pa.dist(pb);
        let bend = off_line(sp.anchors[a].h_out, pa, pb).max(off_line(sp.anchors[b].h_in, pa, pb));
        if bend <= (0.12 * chord).max(1.0) {
            sp.anchors[a].h_out = pa;
            sp.anchors[b].h_in = pb;
            changed = true;
        }
    }
    // Rounded corners between two straight edges: the sharp point.
    loop {
        let n = sp.anchors.len();
        if n < 4 {
            break;
        }
        let mut found = None;
        for k in 0..n {
            if k + 1 >= n && !sp.closed {
                break;
            }
            let k1 = (k + 1) % n;
            let (km, k2) = if sp.closed {
                ((k + n - 1) % n, (k1 + 1) % n)
            } else {
                if k == 0 || k1 + 1 >= n {
                    continue;
                }
                (k - 1, k1 + 1)
            };
            let (a, b) = (&sp.anchors[k], &sp.anchors[k1]);
            if straight(a, b) {
                continue;
            }
            let chord = a.p.dist(b.p);
            if chord > short {
                continue;
            }
            if !straight(&sp.anchors[km], a) || !straight(b, &sp.anchors[k2]) {
                continue;
            }
            let Some(x) = meet(sp.anchors[km].p, a.p, b.p, sp.anchors[k2].p) else {
                continue;
            };
            let reach = 2.0 * chord.max(1.0);
            if x.dist(a.p) > reach || x.dist(b.p) > reach {
                continue;
            }
            found = Some((k, k1, x));
            break;
        }
        let Some((k, k1, x)) = found else { break };
        sp.anchors[k] = Anchor::corner(x);
        sp.anchors.remove(k1);
        changed = true;
    }
    changed
}

/// The area of `rings` (even-odd: holes count against it).
fn area_of(rings: &[Polyline]) -> f64 {
    boolean::parts(rings, FillRule::EvenOdd)
        .iter()
        .map(|p| {
            let mut it = p.iter().map(|r| boolean::ring_area(r).abs());
            let outer = it.next().unwrap_or(0.0);
            (outer - it.sum::<f64>()).max(0.0)
        })
        .sum()
}

fn bounds(r: &[P]) -> (P, P) {
    let mut lo = P::new(f64::MAX, f64::MAX);
    let mut hi = P::new(f64::MIN, f64::MIN);
    for p in r {
        lo = P::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = P::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    (lo, hi)
}

/// Rings as an outline of straight edges, to write back.
fn as_path(rings: &[Polyline]) -> BezPath {
    rings
        .iter()
        .filter(|r| r.len() >= 3)
        .map(|r| SubPath {
            anchors: r.iter().map(|&p| Anchor::corner(p)).collect(),
            closed: true,
        })
        .collect()
}

impl Document {
    /// Varsity on the filled shapes among `indices`: straight edges and
    /// sharp points (see the module's notes). A curve up to `corner_mm`
    /// long between two straight edges is taken for a rounded corner.
    /// Returns how many shapes changed.
    pub fn varsity(&mut self, indices: &[usize], corner_mm: f64) -> Result<usize> {
        let mut edits = Vec::new();
        for &i in indices {
            if self.shapes.get(i).is_none_or(|s| !matches!(s.geometry, Geometry::Fill { .. })) {
                continue;
            }
            let Ok(mut path) = self.edit_path(i) else { continue };
            let mut changed = false;
            for sp in &mut path {
                changed |= varsity_subpath(sp, corner_mm * 10.0);
            }
            if changed {
                edits.push((i, path));
            }
        }
        let n = edits.len();
        if n > 0 {
            self.set_paths(&edits)?;
        }
        Ok(n)
    }

    /// Base layers for the filled shapes among `indices` (see the module's
    /// notes): each area a shape surrounds is filled in under its biggest
    /// colour, and the shapes are put in order biggest first, so the
    /// smaller ones are sewn on top. Returns how many shapes were made
    /// whole under others.
    pub fn stack_on_base(&mut self, indices: &[usize]) -> Result<usize> {
        let fills: Vec<usize> = indices
            .iter()
            .copied()
            .filter(|&i| {
                self.shapes
                    .get(i)
                    .is_some_and(|s| matches!(s.geometry, Geometry::Fill { .. }) && !s.params.hidden())
            })
            .collect();
        if fills.len() < 2 {
            return Ok(0);
        }
        let parts: Vec<Vec<Vec<Polyline>>> = fills
            .iter()
            .map(|&i| {
                let (r, f) = self.area(i);
                boolean::parts(&r, f)
            })
            .collect();
        // Every part of every shape: (shape, part, its area, its bounds).
        let mut all: Vec<(usize, usize, f64, (P, P))> = Vec::new();
        for (si, ps) in parts.iter().enumerate() {
            for (k, p) in ps.iter().enumerate() {
                if let Some(outer) = p.first() {
                    all.push((si, k, area_of(p), bounds(outer)));
                }
            }
        }
        let mut empty: Vec<Polyline> = Vec::new();
        let mut grow: Vec<Vec<Polyline>> = vec![Vec::new(); fills.len()];
        for (si, ps) in parts.iter().enumerate() {
            for (k, p) in ps.iter().enumerate() {
                for h in p.iter().skip(1) {
                    let ha = boolean::ring_area(h).abs();
                    // (Under a square millimetre: a speck, not an area.)
                    if ha < 100.0 {
                        continue;
                    }
                    let (hlo, hhi) = bounds(h);
                    let mut inside = vec![0.0; fills.len()];
                    for &(qs, qk, qa, (lo, hi)) in &all {
                        if (qs == si && qk == k) || qa <= 0.0 || qa > ha * 1.02 {
                            continue;
                        }
                        if lo.x < hlo.x - 2.0 || lo.y < hlo.y - 2.0 || hi.x > hhi.x + 2.0 || hi.y > hhi.y + 2.0 {
                            continue;
                        }
                        let both = boolean::pathfinder(
                            &[(parts[qs][qk].clone(), FillRule::EvenOdd), (vec![h.clone()], FillRule::NonZero)],
                            PathOp::Intersect,
                        );
                        let ia = area_of(&both);
                        if ia > 0.5 * qa {
                            inside[qs] += ia;
                        }
                    }
                    let best = inside
                        .iter()
                        .enumerate()
                        .filter(|(_, a)| **a > 0.0)
                        .max_by(|a, b| a.1.total_cmp(b.1))
                        .map(|(s, a)| (s, *a));
                    match best {
                        None => empty.push(h.clone()),
                        // (Already all but filled by the one colour: nothing to add.)
                        Some((s, a)) if a >= 0.97 * ha && inside.iter().filter(|x| **x > 0.0).count() == 1 => {
                            let _ = s;
                        }
                        Some((s, _)) => grow[s].push(h.clone()),
                    }
                }
            }
        }
        let mut edits = Vec::new();
        let mut areas: Vec<f64> = parts.iter().map(|ps| ps.iter().map(|p| area_of(p)).sum()).collect();
        for (s, holes) in grow.iter().enumerate() {
            if holes.is_empty() {
                continue;
            }
            let fill = boolean::difference(holes, FillRule::NonZero, &empty);
            let (own, rule) = self.area(fills[s]);
            let whole = boolean::union(&[(own, rule), (fill, FillRule::EvenOdd)]);
            if whole.is_empty() {
                continue;
            }
            areas[s] = area_of(&whole);
            edits.push((fills[s], as_path(&whole)));
        }
        let n = edits.len();
        if n > 0 {
            self.set_paths(&edits)?;
        }
        // Biggest first, in the places these shapes had: the smaller ones
        // are sewn on top.
        let uids: Vec<usize> = fills.iter().map(|&i| self.shapes[i].uid).collect();
        let mut order: Vec<usize> = (0..fills.len()).collect();
        order.sort_by(|&a, &b| areas[b].total_cmp(&areas[a]));
        if order.iter().enumerate().any(|(k, &o)| k != o) {
            let mut slots: Vec<usize> = uids
                .iter()
                .filter_map(|u| self.shapes.iter().position(|s| s.uid == *u))
                .collect();
            slots.sort_unstable();
            let taken: Vec<_> = order
                .iter()
                .filter_map(|&o| self.shapes.iter().find(|s| s.uid == uids[o]).cloned())
                .collect();
            if taken.len() == slots.len() {
                for (slot, s) in slots.into_iter().zip(taken) {
                    self.shapes[slot] = s;
                }
                self.sync()?;
            }
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(body: &str) -> Document {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">{body}</svg>"#
        );
        Document::from_svg(&svg, "t", None).unwrap()
    }

    fn at(d: &Document, name: &str) -> usize {
        d.shapes.iter().position(|s| s.id.starts_with(name)).unwrap_or_else(|| panic!("no {name}"))
    }

    /// The area of object `i`, mm².
    fn mm2(d: &Document, i: usize) -> f64 {
        let (r, f) = d.area(i);
        boolean::parts(&r, f).iter().map(|p| area_of(p)).sum::<f64>() / 100.0
    }

    #[test]
    fn varsity_turns_rounded_corners_into_sharp_points() {
        // A 40 mm square with its corners rounded off (3 mm), and a dot.
        let d0 = r##"<path id="sq" fill="#cc0000" d="M 13 10 L 47 10 C 48.6 10 50 11.4 50 13 L 50 47 C 50 48.6 48.6 50 47 50 L 13 50 C 11.4 50 10 48.6 10 47 L 10 13 C 10 11.4 11.4 10 13 10 Z"/>
            <circle id="dot" cx="80" cy="80" r="2" fill="#0000cc"/>"##;
        let mut d = doc(d0);
        let before = mm2(&d, at(&d, "sq"));
        let dot = mm2(&d, at(&d, "dot"));
        let all: Vec<usize> = (0..d.shapes.len()).collect();
        assert_eq!(d.varsity(&all, 5.0).unwrap(), 1, "the square changes, the dot doesn't");
        let i = at(&d, "sq");
        let after = mm2(&d, i);
        // Full corners: 1600 mm², up from 1600 less the four rounded bits.
        assert!(before < 1599.0, "{before}");
        assert!((after - 1600.0).abs() < 1.0, "{after}");
        let path = d.edit_path(i).unwrap();
        assert_eq!(path[0].anchors.len(), 4, "four sharp points: {:?}", path[0].anchors);
        assert!((mm2(&d, at(&d, "dot")) - dot).abs() < 0.01, "the dot stays round");
    }

    #[test]
    fn a_letter_traced_in_pieces_becomes_a_whole_base_with_the_rest_on_top() {
        // A white border round a letter; inside it, yellow at the top and a
        // navy skyline along the bottom (each cut out of the other, as a
        // trace comes in). And a 0: a border round navy, with an empty middle
        // inside its own white ring.
        let one = r##"
            <path id="border" fill="#ffffff" fill-rule="evenodd" d="M 5 5 H 45 V 95 H 5 Z M 10 10 V 90 H 40 V 10 Z"/>
            <path id="yellow" fill="#ffcc00" d="M 10 10 H 40 V 60 H 10 Z"/>
            <path id="navy" fill="#000033" d="M 10 60 H 40 V 90 H 10 Z"/>
            <path id="ring" fill="#ffffff" fill-rule="evenodd" d="M 60 20 H 80 V 80 H 60 Z M 65 25 V 75 H 75 V 25 Z"/>
            <path id="zero" fill="#000033" fill-rule="evenodd" d="M 55 10 H 85 V 90 H 55 Z M 60 20 V 80 H 80 V 20 Z"/>
            <path id="zborder" fill="#ffffff" fill-rule="evenodd" d="M 50 5 H 90 V 95 H 50 Z M 55 10 V 90 H 85 V 10 Z"/>
        "##;
        let mut d = doc(one);
        let all: Vec<usize> = (0..d.shapes.len()).collect();
        let made = d.stack_on_base(&all).unwrap();
        let report: Vec<String> = d.shapes.iter().enumerate().map(|(i, s)| format!("{} {:.0} {:?}", s.id, mm2(&d, i), d.area(i).0.iter().map(|r| (r.len(), boolean::ring_area(r) / 100.0)).collect::<Vec<_>>())).collect();
        assert!(made >= 2, "{made}");
        // The yellow is the whole inside of its border now: 30 × 80.
        let y = at(&d, "yellow");
        assert!((mm2(&d, y) - 2400.0).abs() < 2.0, "{}", mm2(&d, y));
        // The navy skyline sews after it, on top.
        assert!(at(&d, "navy") > y, "smaller on top");
        // The 0's navy fills under its white ring, but its middle stays empty.
        let z = at(&d, "zero");
        assert!((mm2(&d, z) - (2400.0 - 500.0)).abs() < 2.0, "{} {report:#?}", mm2(&d, z));
        assert!(at(&d, "ring") > z);
        // It saves and opens again the same.
        let again = Document::from_svg(&d.to_svg().unwrap(), "t", None).unwrap();
        assert_eq!(again.shapes.len(), d.shapes.len());
    }
}
