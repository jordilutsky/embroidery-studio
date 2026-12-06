//! Shift+Y as a Y line: the shape cut along a wall without redrawing a
//! thing. Each piece is the outline exactly as it was — its own anchors
//! and handles — split right where the wall meets the edge (as Add Anchor
//! splits a curve: the curve doesn't move), and closed along the wall,
//! the straight edge the two pieces share.

use crate::bezier::{self, Anchor, BezPath, SubPath};
use crate::geom::{FillRule, P, Polyline, point_inside};

/// How far past its ends a wall reaches for the edge (design units): a
/// wall drawn onto the edge, a hair short of it, still cuts there.
const REACH: f64 = 3.0;
/// Two crossings this close are one (a wall through a corner point).
const ONE: f64 = 0.5;
const STEPS: usize = 48;

#[derive(Clone, Copy)]
struct Hit {
    s: usize,
    a: usize,
    t: f64,
    p: P,
    /// Where along the wall (segment index + fraction).
    along: f64,
}

fn cross(p1: P, p2: P, q1: P, q2: P) -> Option<(f64, f64)> {
    let r = p2 - p1;
    let s = q2 - q1;
    let d = r.x * s.y - r.y * s.x;
    if d.abs() < 1e-12 {
        return None;
    }
    let w = q1 - p1;
    let t = (w.x * s.y - w.y * s.x) / d;
    let u = (w.x * r.y - w.y * r.x) / d;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((t, u))
}

fn hits(path: &BezPath, wall: &[P]) -> Vec<Hit> {
    let mut out: Vec<Hit> = Vec::new();
    for (s, sp) in path.iter().enumerate() {
        if !sp.closed {
            continue;
        }
        for (a, b) in sp.segments() {
            let c = sp.cubic(a, b);
            let straight = c[1] == c[0] && c[2] == c[3];
            let n = if straight { 1 } else { STEPS };
            for k in 0..n {
                let (t0, t1) = (k as f64 / n as f64, (k + 1) as f64 / n as f64);
                let (p0, p1) = (bezier::cubic_at(&c, t0), bezier::cubic_at(&c, t1));
                for w in 0..wall.len() - 1 {
                    if let Some((f, u)) = cross(p0, p1, wall[w], wall[w + 1]) {
                        // (A straight edge: exactly where the wall crosses
                        // it — its fractions along aren't the cubic's.)
                        let (t, p) = if straight {
                            let p = p0.lerp(p1, f);
                            (closest_t(&c, p), p)
                        } else {
                            let t = t0 + (t1 - t0) * f;
                            (t, bezier::cubic_at(&c, t))
                        };
                        // (One crossing per point of each ring: a wall through
                        // a corner meets both its segments there. Another
                        // ring touching at that point has its own.)
                        if out.iter().all(|h| h.s != s || h.p.dist(p) > ONE) {
                            out.push(Hit { s, a, t, p, along: w as f64 + u });
                        }
                    }
                }
            }
        }
    }
    out
}

/// [`hits`], and where the wall's own ends (before they reach on) sit on
/// the outline — on a corner point or along an edge. (A wall through a
/// point exactly: the two segments meeting there can each miss it by a
/// hair, so it's found here.)
fn hits_and_ends(path: &BezPath, wall: &[P], w: &[P]) -> Vec<Hit> {
    let mut out = hits(path, w);
    let n = wall.len();
    if n < 2 {
        return out;
    }
    let ends = [
        (wall[0], REACH / w[0].dist(w[1]).max(1e-9)),
        (wall[n - 1], (n - 2) as f64 + 1.0 - REACH / w[n - 2].dist(w[n - 1]).max(1e-9)),
    ];
    for (q, along) in ends {
        // The nearest point of the outline.
        let mut best: Option<(f64, usize, usize, f64, P)> = None;
        for (s, sp) in path.iter().enumerate() {
            if !sp.closed {
                continue;
            }
            for (a, b) in sp.segments() {
                let c = sp.cubic(a, b);
                let t = closest_t(&c, q);
                let p = bezier::cubic_at(&c, t);
                let d = p.dist(q);
                if best.is_none_or(|x| d < x.0) {
                    best = Some((d, s, a, t, p));
                }
            }
        }
        let Some((d, s, a, t, p)) = best else { continue };
        if d > ONE || out.iter().any(|h| h.s == s && h.p.dist(p) <= ONE) {
            continue;
        }
        out.push(Hit { s, a, t, p, along });
    }
    out
}

/// The wall with its ends reaching a little further.
fn reached(wall: &[P]) -> Vec<P> {
    let mut w = wall.to_vec();
    let n = w.len();
    let out = |from: P, to: P| {
        let d = to - from;
        let l = d.len().max(1e-9);
        to + d * (REACH / l)
    };
    w[0] = out(wall[1], wall[0]);
    w[n - 1] = out(wall[n - 2], wall[n - 1]);
    w
}

fn flat(sp: &SubPath) -> Polyline {
    let mut v = Vec::new();
    for (a, b) in sp.segments() {
        let pts = bezier::sample(&sp.cubic(a, b), 16);
        v.extend_from_slice(&pts[..pts.len() - 1]);
    }
    v
}

fn area(r: &[P]) -> f64 {
    let n = r.len();
    (0..n).map(|k| { let (p, q) = (r[k], r[(k + 1) % n]); p.x * q.y - q.x * p.y }).sum::<f64>() / 2.0
}

fn corner_ring(pts: &[P]) -> SubPath {
    SubPath { anchors: pts.iter().map(|&p| Anchor::corner(p)).collect(), closed: true }
}

/// The other subpaths (holes, islands) each go with the piece they're in.
fn hand_out(pieces: &mut [BezPath], others: Vec<SubPath>, rule: FillRule) {
    for o in others {
        let at = o.anchors.first().map(|a| a.p).unwrap_or_default();
        let k = (0..pieces.len())
            .find(|&k| {
                let rings: Vec<Polyline> = pieces[k].iter().map(flat).collect();
                point_inside(&rings, rule, at)
            })
            .unwrap_or(0);
        pieces[k].push(o);
    }
}

/// Shape outline `path` cut along `wall` (a line of points; `closed`: it
/// comes back round to its start, a shape drawn inside). The pieces, the
/// first the one the object keeps; None if this wall isn't the plain
/// case (crossing the edge just twice, or a loop clear of the edge), for
/// the caller to cut it another way.
pub(super) fn cut(path: &BezPath, wall: &[P], closed: bool, rule: FillRule) -> Option<Vec<BezPath>> {
    if wall.len() < 2 {
        return None;
    }
    if closed {
        let ring: Vec<P> = wall.to_vec();
        let mut loop_ring = ring.clone();
        loop_ring.push(ring[0]);
        if !hits(path, &loop_ring).is_empty() || ring.len() < 3 {
            return None;
        }
        // Inside the shape at all?
        let rings: Vec<Polyline> = path.iter().map(flat).collect();
        if !point_inside(&rings, rule, ring[0]) {
            return None;
        }
        // The outline keeps everything, with the loop as a hole (wound
        // against the outline round it); the loop is a piece of its own.
        let outer_sign = path.iter().map(|sp| area(&flat(sp))).max_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(1.0).signum();
        let mut hole: Vec<P> = ring.clone();
        if area(&hole).signum() == outer_sign {
            hole.reverse();
        }
        let mut inner_pts = ring.clone();
        if area(&inner_pts).signum() != outer_sign {
            inner_pts.reverse();
        }
        // Holes of the shape inside the loop go with the loop piece.
        let (inside, outside): (Vec<SubPath>, Vec<SubPath>) = path.iter().cloned().partition(|sp| {
            sp.anchors.iter().all(|a| point_inside(&[ring.clone()], FillRule::EvenOdd, a.p))
        });
        let mut outer = outside;
        outer.push(corner_ring(&hole));
        let mut inner = vec![corner_ring(&inner_pts)];
        inner.extend(inside);
        return Some(vec![outer, inner]);
    }
    let w = reached(wall);
    let hs = hits_and_ends(path, wall, &w);
    if hs.len() != 2 || hs[0].s != hs[1].s {
        // (Across more than one edge — a shape of many parts, or with
        // holes: still exactly, every crossing at once.)
        return cut_many(path, wall, rule);
    }
    // (Across the shape between them — not two touches of its edge with
    // the outside between — or it's the general case.)
    let rings: Vec<Polyline> = path.iter().map(flat).collect();
    let mid = (hs[0].along + hs[1].along) / 2.0;
    let k = (mid.floor() as usize).min(w.len() - 2);
    if !point_inside(&rings, rule, w[k].lerp(w[k + 1], mid - k as f64)) {
        return cut_many(path, wall, rule);
    }
    cut_two(path, wall, rule, &hs).or_else(|| cut_many(path, wall, rule))
}

/// [`cut`]'s plain case: one ring, crossed twice.
fn cut_two(path: &BezPath, wall: &[P], rule: FillRule, hs: &[Hit]) -> Option<Vec<BezPath>> {
    let s = hs[0].s;
    let (first, last) = if hs[0].along <= hs[1].along { (&hs[0], &hs[1]) } else { (&hs[1], &hs[0]) };
    // The wall's own points between the crossings, in order.
    let between: Vec<P> = (0..wall.len())
        .filter(|&k| (k as f64) > first.along && (k as f64) < last.along)
        .map(|k| wall[k])
        .collect();
    // Points on the outline where it's crossed: split exactly there
    // (later ones first, so earlier indices hold).
    let mut sp = path[s].clone();
    let mut order = [first, last];
    order.sort_by(|x, y| (y.a, y.t).partial_cmp(&(x.a, x.t)).unwrap());
    let mut on_seg_t: Option<f64> = None;
    for h in order {
        // (Right on a point already: that point it is.)
        if h.t < 1e-4 || h.t > 1.0 - 1e-4 {
            continue;
        }
        // Two on one segment: the second split is on what's left of it.
        // (Found by where it is on what's left: a straight segment's
        // points don't sit at the same fractions once it's split.)
        let t = match on_seg_t {
            Some(_) if order[0].a == h.a => closest_t(&sp.cubic(h.a, (h.a + 1) % sp.anchors.len()), h.p),
            _ => h.t,
        };
        if !(1e-4..=1.0 - 1e-4).contains(&t) {
            continue;
        }
        let mut one = vec![sp];
        bezier::split(&mut one, 0, h.a, t);
        sp = one.pop()?;
        on_seg_t = Some(h.t);
    }
    let find = |sp: &SubPath, h: &Hit| -> Option<usize> {
        sp.anchors
            .iter()
            .enumerate()
            .min_by(|x, y| x.1.p.dist(h.p).total_cmp(&y.1.p.dist(h.p)))
            .filter(|(_, a)| a.p.dist(h.p) < ONE * 2.0)
            .map(|(k, _)| k)
    };
    let i1 = find(&sp, first)?;
    let i2 = find(&sp, last)?;
    if i1 == i2 {
        return None;
    }
    let n = sp.anchors.len();
    let walk = |from: usize, to: usize| -> Vec<Anchor> {
        let mut v = Vec::new();
        let mut k = from;
        loop {
            v.push(sp.anchors[k]);
            if k == to {
                break;
            }
            k = (k + 1) % n;
        }
        // The wall leaves straight from both ends.
        if let Some(a) = v.first_mut() {
            a.h_in = a.p;
        }
        if let Some(a) = v.last_mut() {
            a.h_out = a.p;
        }
        v
    };
    // A: round the outline from the last crossing to the first, then
    // along the wall back to the last. B: the rest of the way round, then
    // the wall the other way.
    let mut a = walk(i2, i1);
    a.extend(between.iter().map(|&p| Anchor::corner(p)));
    let mut b = walk(i1, i2);
    b.extend(between.iter().rev().map(|&p| Anchor::corner(p)));
    if a.len() < 3 || b.len() < 3 {
        return None;
    }
    let mut pieces = vec![vec![SubPath { anchors: a, closed: true }], vec![SubPath { anchors: b, closed: true }]];
    // The bigger keeps the object.
    if area(&flat(&pieces[1][0])).abs() > area(&flat(&pieces[0][0])).abs() {
        pieces.swap(0, 1);
    }
    let others: Vec<SubPath> = path.iter().enumerate().filter(|(k, _)| *k != s).map(|(_, x)| x.clone()).collect();
    hand_out(&mut pieces, others, rule);
    Some(pieces)
}

/// [`cut`] for a wall crossing the outline more than twice, or crossing
/// more than one of its rings (holes, separate parts): every ring split
/// exactly where the wall crosses it, nothing redrawn, and the pieces
/// traced round — along the outline to a crossing, along the wall to
/// where it comes out, along the outline again — until each closes. None
/// if the wall doesn't go cleanly across (starts or ends inside, or just
/// touches an edge), for the caller to cut it another way.
fn dump(hs: &[Hit], w: &[P]) {
    if std::env::var_os("TQ_TIME").is_some() {
        eprintln!("          wall {:?}", w.iter().map(|p| (p.x.round(), p.y.round())).collect::<Vec<_>>());
        for h in hs {
            eprintln!("          hit ring {} seg {} t {:.3} at ({:.1},{:.1}) along {:.3}", h.s, h.a, h.t, h.p.x, h.p.y, h.along);
        }
    }
}

fn cut_many(path: &BezPath, wall: &[P], rule: FillRule) -> Option<Vec<BezPath>> {
    let why = |r: &str| {
        if std::env::var_os("TQ_TIME").is_some() {
            eprintln!("        exact cut, many crossings: no — {r}");
        }
    };
    let rings: Vec<Polyline> = path.iter().map(flat).collect();
    let inside = |q: P| point_inside(&rings, rule, q);
    // Every ring the same way round, the shape on the same side of each:
    // outlines one way, holes the other.
    let big = rings.iter().map(|r| area(r)).max_by(|a, b| a.abs().total_cmp(&b.abs()))?.signum();
    let path: BezPath = path
        .iter()
        .enumerate()
        .map(|(k, sp)| {
            if !sp.closed || rings[k].len() < 3 {
                return sp.clone();
            }
            let at = rings[k][0];
            let depth = rings
                .iter()
                .enumerate()
                .filter(|(j, r)| *j != k && r.len() >= 3 && point_inside(std::slice::from_ref(*r), FillRule::EvenOdd, at))
                .count();
            let want = if depth % 2 == 0 { big } else { -big };
            if area(&rings[k]).signum() == want { sp.clone() } else { reversed(sp) }
        })
        .collect();
    let w = reached(wall);
    let mut hs = hits_and_ends(&path, wall, &w);
    hs.sort_by(|x, y| x.along.total_cmp(&y.along));
    // The stretches of the wall through the shape, each from where it
    // goes in to where it comes out. (Where it only touches the edge in
    // between — an inside corner, a curve's side — that's no crossing;
    // nor where it touches from outside. A wall starting on a corner
    // point, the shape on both sides of it there, cuts from that point.)
    let at_along = |x: f64| {
        let k = (x.floor() as usize).min(w.len() - 2);
        w[k].lerp(w[k + 1], x - k as f64)
    };
    let n = hs.len();
    let gap_in = |k: usize| inside(at_along((hs[k].along + hs[k + 1].along) / 2.0));
    let all_hs = hs.clone();
    let mut keep = vec![false; n];
    let mut k = 0;
    while k + 1 < n {
        if !gap_in(k) {
            k += 1;
            continue;
        }
        let mut j = k + 1;
        while j + 1 < n && gap_in(j) {
            j += 1;
        }
        if hs[k].p.dist(hs[j].p) > ONE {
            keep[k] = true;
            keep[j] = true;
        }
        k = j + 1;
    }
    let mut i = 0;
    hs.retain(|_| {
        i += 1;
        keep[i - 1]
    });
    if hs.len() < 2 {
        if std::env::var_os("TQ_TIME").is_some() { eprintln!("        crossings: {n}"); }
        { why("nowhere across the shape"); dump(&all_hs, &w); return None; }
    }
    // Each ring split where it's crossed (later points first, so earlier
    // indices hold; a second on one segment found on what's left of it).
    let mut subs: Vec<SubPath> = path.clone();
    let mut order: Vec<usize> = (0..hs.len()).collect();
    order.sort_by(|&x, &y| (hs[y].s, hs[y].a, hs[y].t).partial_cmp(&(hs[x].s, hs[x].a, hs[x].t)).unwrap_or(std::cmp::Ordering::Equal));
    let mut last: Option<(usize, usize)> = None;
    for &k in &order {
        let h = &hs[k];
        let n = subs[h.s].anchors.len();
        let t = if last == Some((h.s, h.a)) { closest_t(&subs[h.s].cubic(h.a, (h.a + 1) % n), h.p) } else { h.t };
        last = Some((h.s, h.a));
        if !(1e-4..=1.0 - 1e-4).contains(&t) {
            continue;
        }
        let mut one = vec![subs[h.s].clone()];
        bezier::split(&mut one, 0, h.a, t);
        subs[h.s] = one.pop()?;
    }
    // Each crossing's point on its ring.
    let mut idx: Vec<usize> = Vec::with_capacity(hs.len());
    for h in &hs {
        let k = subs[h.s]
            .anchors
            .iter()
            .enumerate()
            .min_by(|x, y| x.1.p.dist(h.p).total_cmp(&y.1.p.dist(h.p)))
            .filter(|(_, a)| a.p.dist(h.p) < ONE * 2.0)
            .map(|(k, _)| k);
        let Some(k) = k else {
            why("a crossing point not found on its ring");
            dump(&hs, &w);
            return None;
        };
        idx.push(k);
    }
    // The next crossing round the same ring (each ring crossed at least twice).
    let mut next = vec![usize::MAX; hs.len()];
    for s in 0..subs.len() {
        let mut on: Vec<usize> = (0..hs.len()).filter(|&k| hs[k].s == s).collect();
        if on.is_empty() {
            continue;
        }
        if on.len() < 2 {
            { why("a ring crossed only once"); dump(&hs, &w); return None; }
        }
        on.sort_by_key(|&k| idx[k]);
        for j in 0..on.len() {
            if idx[on[j]] == idx[on[(j + 1) % on.len()]] {
                { why("two crossings at one point"); dump(&hs, &w); return None; }
            }
            next[on[j]] = on[(j + 1) % on.len()];
        }
    }
    // Where the wall comes out again: crossings pair up along it.
    let partner = |k: usize| k ^ 1;
    let between = |from: usize, to: usize| -> Vec<P> {
        let (lo, hi) = (hs[from].along.min(hs[to].along), hs[from].along.max(hs[to].along));
        let mut v: Vec<P> = (0..wall.len()).filter(|&j| (j as f64) > lo && (j as f64) < hi).map(|j| wall[j]).collect();
        if hs[from].along > hs[to].along {
            v.reverse();
        }
        v
    };
    let mut used = vec![false; hs.len()];
    let mut pieces: Vec<BezPath> = Vec::new();
    for start in 0..hs.len() {
        if used[start] {
            continue;
        }
        let mut ring: Vec<Anchor> = Vec::new();
        let mut cur = start;
        for _ in 0..=hs.len() {
            used[cur] = true;
            let nx = next[cur];
            let sp = &subs[hs[cur].s];
            let n = sp.anchors.len();
            let mut arc: Vec<Anchor> = Vec::new();
            let mut k = idx[cur];
            loop {
                arc.push(sp.anchors[k]);
                if k == idx[nx] {
                    break;
                }
                k = (k + 1) % n;
            }
            // (The wall leaves the outline straight, both ways.)
            arc[0].h_in = arc[0].p;
            let l = arc.len() - 1;
            arc[l].h_out = arc[l].p;
            ring.extend(arc);
            let p = partner(nx);
            ring.extend(between(nx, p).into_iter().map(Anchor::corner));
            cur = p;
            if cur == start {
                break;
            }
        }
        if cur != start || ring.len() < 3 {
            { why("a piece did not close"); dump(&hs, &w); return None; }
        }
        pieces.push(vec![SubPath { anchors: ring, closed: true }]);
    }
    if pieces.len() < 2 {
        { why("only one piece"); return None; }
    }
    // The biggest keeps the object.
    pieces.sort_by(|a, b| area(&flat(&b[0])).abs().total_cmp(&area(&flat(&a[0])).abs()));
    let crossed: Vec<usize> = hs.iter().map(|h| h.s).collect();
    let others: Vec<SubPath> = path.iter().enumerate().filter(|(k, _)| !crossed.contains(k)).map(|(_, x)| x.clone()).collect();
    hand_out(&mut pieces, others, rule);
    Some(pieces)
}

/// `sp` the other way round (each point's handles swapped to match).
fn reversed(sp: &SubPath) -> SubPath {
    SubPath {
        anchors: sp.anchors.iter().rev().map(|a| Anchor { p: a.p, h_in: a.h_out, h_out: a.h_in }).collect(),
        closed: sp.closed,
    }
}

/// Lines (running stitch, outlines) cut where the line from `a` to `b`
/// crosses them — exactly there, nothing redrawn: each piece is the line
/// as it was between two crossings. The pieces, the first with every
/// subpath the line didn't cross; None if it crosses nothing.
pub(super) fn cut_lines(path: &BezPath, a: P, b: P) -> Option<Vec<BezPath>> {
    let wall = reached(&[a, b]);
    let mut first: BezPath = Vec::new();
    let mut rest: Vec<BezPath> = Vec::new();
    let mut any = false;
    for sp0 in path {
        // Crossings on this subpath, split exactly there.
        let mut hs: Vec<(usize, f64, P)> = Vec::new();
        for (x, y) in sp0.segments() {
            let c = sp0.cubic(x, y);
            let straight = c[1] == c[0] && c[2] == c[3];
            let n = if straight { 1 } else { STEPS };
            for k in 0..n {
                let (t0, t1) = (k as f64 / n as f64, (k + 1) as f64 / n as f64);
                let (p0, p1) = (bezier::cubic_at(&c, t0), bezier::cubic_at(&c, t1));
                if let Some((f, _)) = cross(p0, p1, wall[0], wall[1]) {
                    let (t, p) = if straight {
                        let p = p0.lerp(p1, f);
                        (closest_t(&c, p), p)
                    } else {
                        let t = t0 + (t1 - t0) * f;
                        (t, bezier::cubic_at(&c, t))
                    };
                    if hs.iter().all(|h| h.2.dist(p) > ONE) {
                        hs.push((x, t, p));
                    }
                }
            }
        }
        if hs.is_empty() {
            first.push(sp0.clone());
            continue;
        }
        any = true;
        hs.sort_by(|p, q| (q.0, q.1).partial_cmp(&(p.0, p.1)).unwrap());
        let mut sp = sp0.clone();
        let mut last: Option<(usize, f64)> = None;
        for &(x, t, hp) in &hs {
            if t < 1e-4 || t > 1.0 - 1e-4 {
                continue;
            }
            // (A second crossing on one segment: found by where it is on
            // what's left of it.)
            let local = match last {
                Some((lx, _)) if lx == x => {
                    let n = sp.anchors.len();
                    let nx = if sp.closed { (x + 1) % n } else { (x + 1).min(n - 1) };
                    closest_t(&sp.cubic(x, nx), hp)
                }
                _ => t,
            };
            if !(1e-4..=1.0 - 1e-4).contains(&local) {
                continue;
            }
            let mut one = vec![sp];
            bezier::split(&mut one, 0, x, local);
            sp = one.pop()?;
            last = Some((x, t));
        }
        let mut at: Vec<usize> = hs
            .iter()
            .filter_map(|h| {
                sp.anchors
                    .iter()
                    .enumerate()
                    .min_by(|p, q| p.1.p.dist(h.2).total_cmp(&q.1.p.dist(h.2)))
                    .filter(|(_, x)| x.p.dist(h.2) < ONE * 2.0)
                    .map(|(k, _)| k)
            })
            .collect();
        at.sort_unstable();
        at.dedup();
        let n = sp.anchors.len();
        let piece = |from: usize, to: usize| -> SubPath {
            let mut v = Vec::new();
            let mut k = from;
            loop {
                v.push(sp.anchors[k]);
                if k == to {
                    break;
                }
                k = (k + 1) % n;
            }
            // (Its ends are ends now: no handle out past them.)
            if let Some(e) = v.first_mut() {
                e.h_in = e.p;
            }
            if let Some(e) = v.last_mut() {
                e.h_out = e.p;
            }
            SubPath { anchors: v, closed: false }
        };
        let mut pieces: Vec<SubPath> = Vec::new();
        if sp.closed {
            // Round from each crossing to the next (once crossed: opened
            // there, one piece all the way round).
            for (j, &from) in at.iter().enumerate() {
                let to = at[(j + 1) % at.len()];
                if at.len() == 1 {
                    let mut p = piece(from, (from + n - 1) % n);
                    p.anchors.push(sp.anchors[from]);
                    if let Some(e) = p.anchors.last_mut() {
                        e.h_out = e.p;
                    }
                    pieces.push(p);
                } else {
                    pieces.push(piece(from, to));
                }
            }
        } else {
            let mut cuts = vec![0];
            cuts.extend(at.iter().copied().filter(|&k| k > 0 && k < n - 1));
            cuts.push(n - 1);
            for w in cuts.windows(2) {
                pieces.push(piece(w[0], w[1]));
            }
        }
        for p in pieces.into_iter().filter(|p| p.anchors.len() >= 2) {
            rest.push(vec![p]);
        }
    }
    if !any || rest.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    let mut lead = rest.remove(0);
    lead.extend(first);
    out.push(lead);
    out.extend(rest);
    Some(out)
}

/// Where along a cubic it comes closest to `q` (0..1).
fn closest_t(c: &[P; 4], q: P) -> f64 {
    let at = |t: f64| bezier::cubic_at(c, t).dist(q);
    let n = 64;
    let mut best = (0..=n).map(|k| k as f64 / n as f64).min_by(|x, y| at(*x).total_cmp(&at(*y))).unwrap_or(0.5);
    let mut step = 1.0 / n as f64;
    for _ in 0..30 {
        let (l, r) = ((best - step).max(0.0), (best + step).min(1.0));
        best = [l, best, r].into_iter().min_by(|x, y| at(*x).total_cmp(&at(*y))).unwrap_or(best);
        step *= 0.5;
    }
    best
}

/// Two pieces cut apart along `wall` (Shift+Y, or a wall made a cut) put
/// back together exactly: each one's outline kept as it is up to where it
/// meets the wall, the two joined there — the inverse of [`cut`], nothing
/// redrawn. None if they don't meet along it.
pub(super) fn join(a: &BezPath, b: &BezPath, wall: &[(P, P)]) -> Option<BezPath> {
    let on = |p: P| wall.iter().any(|&(x, y)| seg_dist_p(p, x, y) < ONE);
    let all_on = |sp: &SubPath| sp.anchors.iter().all(|x| on(x.p));
    // A shape cut out of the middle: the hole it left, filled again.
    for (outer, inner) in [(a, b), (b, a)] {
        if let Some(hole) = outer.iter().position(|sp| sp.closed && sp.anchors.len() >= 3 && all_on(sp))
            && let Some(cut_out) = inner.iter().position(|sp| sp.closed && all_on(sp))
        {
            let mut out: BezPath = outer.iter().enumerate().filter(|(k, _)| *k != hole).map(|(_, s)| s.clone()).collect();
            out.extend(inner.iter().enumerate().filter(|(k, _)| *k != cut_out).map(|(_, s)| s.clone()));
            return Some(out);
        }
    }
    // Cut across: each outline's way round, without the wall.
    let arc = |path: &BezPath| -> Option<(usize, Vec<Anchor>)> {
        for (s, sp) in path.iter().enumerate() {
            let n = sp.anchors.len();
            if !sp.closed || n < 3 {
                continue;
            }
            let w: Vec<bool> = sp.anchors.iter().map(|x| on(x.p)).collect();
            if w.iter().filter(|&&x| x).count() < 2 || w.iter().all(|&x| x) {
                continue;
            }
            // The run of points on the wall (round the ring): its last, then
            // round the outline back to its first.
            // (The longest run: a cut through corner points can leave
            // another point of the outline lying on the wall's line too.)
            let mut best: Option<(f64, usize, usize)> = None;
            for st in (0..n).filter(|&k| w[k] && !w[(k + n - 1) % n]) {
                let mut en = st;
                while w[(en + 1) % n] && (en + 1) % n != st {
                    en = (en + 1) % n;
                }
                let len = sp.anchors[st].p.dist(sp.anchors[en].p);
                if best.is_none_or(|b| len > b.0) {
                    best = Some((len, st, en));
                }
            }
            let (_, start, end) = best?;
            let mut v = Vec::new();
            let mut k = end;
            loop {
                v.push(sp.anchors[k]);
                if k == start {
                    break;
                }
                k = (k + 1) % n;
            }
            return Some((s, v));
        }
        None
    };
    if std::env::var_os("TRACE_JOIN").is_some() {
        for (name, path) in [("a", a), ("b", b)] {
            for (s, sp) in path.iter().enumerate() {
                let w: Vec<bool> = sp.anchors.iter().map(|x| on(x.p)).collect();
                let runs = (0..w.len()).filter(|&k| w[k] && !w[(k + w.len() - 1) % w.len()]).count();
                eprintln!("TRACE join {name} sub {s}: closed {} points {} on wall {} runs {runs}", sp.closed, w.len(), w.iter().filter(|&&x| x).count());
            }
        }
        eprintln!("TRACE join wall stretches {}", wall.len());
    }
    let (sa, mut va) = arc(a)?;
    let (sb, mut vb) = arc(b)?;
    let near = |x: P, y: P| x.dist(y) < ONE * 2.0;
    if std::env::var_os("TRACE_JOIN").is_some() {
        let ends = |v: &Vec<Anchor>, w: &Vec<Anchor>| (v.last().unwrap().p.dist(w.first().unwrap().p), v.last().unwrap().p.dist(w.last().unwrap().p));
        eprintln!("TRACE join arcs: a {} pts, b {} pts; a end→b first/last {:?}; a start→b first/last {:?}", va.len(), vb.len(), ends(&va, &vb), (va[0].p.dist(vb[0].p), va[0].p.dist(vb.last().unwrap().p)));
    }
    // B's way round has to start where A's ends.
    if !near(va.last()?.p, vb.first()?.p) {
        vb.reverse();
        for x in vb.iter_mut() {
            std::mem::swap(&mut x.h_in, &mut x.h_out);
        }
    }
    if !near(va.last()?.p, vb.first()?.p) || !near(vb.last()?.p, va.first()?.p) {
        return None;
    }
    // Where they meet: A's handle coming in, B's going out (and round).
    let last = va.len() - 1;
    va[last].h_out = vb[0].h_out;
    let b_end = *vb.last()?;
    va[0].h_in = b_end.h_in;
    va.extend(vb[1..vb.len() - 1].iter().copied());
    let mut out: BezPath = vec![SubPath { anchors: va, closed: true }];
    out.extend(a.iter().enumerate().filter(|(k, _)| *k != sa).map(|(_, s)| s.clone()));
    out.extend(b.iter().enumerate().filter(|(k, _)| *k != sb).map(|(_, s)| s.clone()));
    Some(out)
}

fn seg_dist_p(p: P, a: P, b: P) -> f64 {
    let ab = b - a;
    let l2 = ab.x * ab.x + ab.y * ab.y;
    let t = if l2 > 0.0 { (((p - a).x * ab.x + (p - a).y * ab.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (a + ab * t).dist(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f64, y: f64, w: f64) -> SubPath {
        corner_ring(&[P::new(x, y), P::new(x + w, y), P::new(x + w, y + w), P::new(x, y + w)])
    }

    fn kept_all(before: &BezPath, after: &[BezPath]) -> bool {
        before.iter().flat_map(|sp| sp.anchors.iter()).all(|a| after.iter().flatten().flat_map(|sp| sp.anchors.iter()).any(|b| b.p.dist(a.p) < 1e-6))
    }

    /// A ring (a square with a square hole) cut straight across: two
    /// pieces, each a U, every point it had kept; a hole's way round
    /// doesn't matter.
    #[test]
    fn a_line_across_a_ring_cuts_it_in_two_exactly() {
        for hole_reversed in [false, true] {
            let hole = square(30.0, 30.0, 40.0);
            let hole = if hole_reversed { reversed(&hole) } else { hole };
            let path: BezPath = vec![square(0.0, 0.0, 100.0), hole];
            let pieces = cut(&path, &[P::new(-10.0, 50.0), P::new(110.0, 50.0)], false, FillRule::EvenOdd).expect("cut");
            assert_eq!(pieces.len(), 2, "reversed {hole_reversed}");
            assert!(kept_all(&path, &pieces));
            for p in &pieces {
                assert_eq!(p.len(), 1, "a U: one outline, no hole");
                let a = area(&flat(&p[0])).abs();
                assert!((a - (100.0 * 50.0 - 40.0 * 20.0)).abs() < 1.0, "half the ring: {a}");
            }
        }
    }

    /// Two separate squares and a hole in one, one line across both:
    /// each square cut in two (four pieces); a hole the line misses stays
    /// with the piece it's in.
    #[test]
    fn a_line_across_several_parts_cuts_each_exactly() {
        let path: BezPath = vec![square(0.0, 0.0, 100.0), square(200.0, 0.0, 100.0), square(10.0, 10.0, 20.0)];
        let pieces = cut(&path, &[P::new(-10.0, 60.0), P::new(310.0, 60.0)], false, FillRule::EvenOdd).expect("cut");
        assert_eq!(pieces.len(), 4);
        assert!(kept_all(&path, &pieces));
        let with_hole = pieces.iter().filter(|p| p.len() == 2).count();
        assert_eq!(with_hole, 1, "the hole went with its piece");
        // A line that ends inside the second: the first cut in two, the
        // second left whole (with the piece the object keeps).
        let pieces = cut(&path, &[P::new(-10.0, 60.0), P::new(250.0, 60.0)], false, FillRule::EvenOdd).expect("cut");
        assert_eq!(pieces.len(), 2);
        assert!(kept_all(&path, &pieces));
    }

    /// Her pump jack: a leg standing on a hill, the line from one inside
    /// corner point to the other (where the leg's sides meet the hill), at
    /// coordinates that aren't round — the leg cut off exactly.
    #[test]
    fn a_line_from_inside_corner_to_inside_corner_cuts_the_leg_off() {
        for (dx, dy, k) in [(0.0, 0.0, 1.0), (0.3137, 0.7713, 1.0), (13.37, 4.21, 1.37), (0.1, 0.2, 0.913)] {
            let p = |x: f64, y: f64| P::new(dx + x * k + y * 0.0137 * k, dy + y * k - x * 0.0213 * k);
            // The hill (a wide base) with a leg standing up from it.
            let shape = corner_ring(&[p(0.0, 100.0), p(0.0, 60.0), p(40.0, 60.0), p(45.0, 0.0), p(55.0, 0.0), p(60.0, 60.0), p(100.0, 60.0), p(100.0, 100.0)]);
            for sp in [shape.clone(), reversed(&shape)] {
                let path: BezPath = vec![sp];
                let pieces = cut(&path, &[p(40.0, 60.0), p(60.0, 60.0)], false, FillRule::EvenOdd).unwrap_or_else(|| panic!("cut at {dx},{dy},{k}"));
                assert_eq!(pieces.len(), 2, "{dx},{dy},{k}");
                assert!(kept_all(&path, &pieces), "{dx},{dy},{k}");
                let n: usize = pieces.iter().flatten().map(|sp| sp.anchors.len()).sum();
                assert_eq!(n, 8 + 2, "{dx},{dy},{k}: nothing new but the line's two ends, once on each piece");
            }
        }
    }

    /// Her move: from an inside corner point straight across to the edge,
    /// every way into the shape (along an edge, the shape behind the
    /// point, or the notch behind it): two pieces, exactly — every point
    /// kept, nothing new but where the line meets the edge.
    #[test]
    fn a_line_from_an_inside_corner_point_to_the_edge_cuts_it_exactly() {
        let l = corner_ring(&[P::new(0.0, 0.0), P::new(100.0, 0.0), P::new(100.0, 50.0), P::new(50.0, 50.0), P::new(50.0, 100.0), P::new(0.0, 100.0)]);
        for (l, name) in [(l.clone(), "one way round"), (reversed(&l), "the other way round")] {
            let path: BezPath = vec![l];
            let c = P::new(50.0, 50.0);
            for (to, edge) in [
                (P::new(50.0, -20.0), P::new(50.0, 0.0)),
                (P::new(-20.0, 50.0), P::new(0.0, 50.0)),
                (P::new(150.0, 0.0), P::new(100.0, 25.0)),
                (P::new(-30.0, -30.0), P::new(0.0, 0.0)),
                (P::new(-20.0, 85.0), P::new(0.0, 75.0)),
            ] {
                let pieces = cut(&path, &[c, to], false, FillRule::EvenOdd).unwrap_or_else(|| panic!("{name}: cut towards {to:?}"));
                assert_eq!(pieces.len(), 2, "{name} towards {to:?}");
                assert!(kept_all(&path, &pieces), "{name} towards {to:?}");
                let all: Vec<P> = pieces.iter().flatten().flat_map(|sp| sp.anchors.iter().map(|a| a.p)).collect();
                assert!(all.iter().all(|q| path[0].anchors.iter().any(|a| a.p.dist(*q) < 1e-6) || q.dist(edge) < 1e-6), "{name} towards {to:?}: {all:?}");
                let total: f64 = pieces.iter().map(|p| area(&flat(&p[0])).abs()).sum();
                assert!((total - 7500.0).abs() < 1.0, "{name} towards {to:?}: {total}");
            }
        }
    }
}
