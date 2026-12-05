//! Raster logos (PNG, JPEG, WebP, GIF, BMP, TIFF) traced into SVG artwork for
//! stitching, with VectorCraft's Image Trace (vendor/vectorcraft-trace).
//!
//! Embroidery wants a few flat colours, clean closed regions without specks,
//! smooth outlines, and thin lines as single lines (run or satin stitches),
//! so the options here are said in those terms and mapped onto the tracer's:
//! flat art goes through its Flat Logo mode (edges placed to a fraction of a
//! pixel, corners restored, lines and circles exact); anything else, or a
//! request for centre lines, through its Color mode.

use anyhow::{Result, anyhow};
use vectorcraft_trace::{Mode, Palette, Raster, TraceError, TraceParams, TraceResult};

/// File extensions that open as traced images.
pub const IMAGE_FORMATS: [&str; 7] = ["png", "jpg", "jpeg", "webp", "gif", "bmp", "tiff"];

/// Whether `ext` (no dot, any case) is an image this module traces.
pub fn is_image(ext: &str) -> bool {
    let e = ext.to_ascii_lowercase();
    IMAGE_FORMATS.contains(&e.as_str()) || e == "tif"
}

/// How to trace an image for embroidery.
#[derive(Clone, Debug, PartialEq)]
pub struct TraceOptions {
    /// How many thread colours, 2–10; 0 finds them.
    pub colors: u32,
    /// Leave out the white background (and other white areas).
    pub remove_background: bool,
    /// Trace lines no wider than `line_width_mm` as single lines (run or
    /// satin stitches) instead of thin filled shapes.
    pub lines: bool,
    pub line_width_mm: f64,
    /// 0–100: how closely outlines follow the pixels (more detail, more points).
    pub detail: f64,
    /// Areas smaller than this across (mm) are dropped as specks.
    pub speckle_mm: f64,
    /// Width of the traced artwork (mm).
    pub width_mm: f64,
    /// Thread colours to use: each traced colour becomes the nearest of these.
    /// Empty keeps the image's own colours.
    pub threads: Vec<[u8; 3]>,
    /// Threads already in use (a design's own): a traced colour within
    /// `palette_reach` of one becomes it, before `threads` are looked at.
    pub palette: Vec<[u8; 3]>,
    /// How far (CIEDE2000) a colour may be from a palette thread and still
    /// become it.
    pub palette_reach: f64,
    /// Varsity: every corner sharp and every edge straight (see [`sharpen`]).
    pub sharp: bool,
}

impl Default for TraceOptions {
    fn default() -> Self {
        TraceOptions {
            colors: 0,
            remove_background: true,
            lines: false,
            line_width_mm: 1.5,
            detail: 60.0,
            speckle_mm: 1.0,
            width_mm: 80.0,
            threads: Vec::new(),
            palette: Vec::new(),
            palette_reach: 10.0,
            sharp: false,
        }
    }
}

/// A decoded image, ready to trace (decode once, trace many times).
#[derive(Clone)]
pub struct Image {
    raster: Raster,
}

impl Image {
    pub fn decode(bytes: &[u8]) -> Result<Image> {
        let raster = Raster::decode_to_fit(bytes).map_err(|e| anyhow!("{e}"))?;
        Ok(Image { raster })
    }
    pub fn size(&self) -> (u32, u32) {
        (self.raster.width, self.raster.height)
    }
    /// The image as RGBA bytes (for showing it).
    pub fn rgba(&self) -> &[u8] {
        &self.raster.rgba
    }
}

/// A trace, as SVG text in millimetres.
#[derive(Clone, Debug)]
pub struct Traced {
    pub svg: String,
    /// The thread colours used, most area first.
    pub colors: Vec<[u8; 3]>,
    pub shapes: usize,
    pub lines: usize,
    /// How it was traced, for the person: "flat logo" or "posterized".
    pub method: &'static str,
}

/// The most anchor points a trace may have before it is refused (a photo
/// traced in detail makes far more stitch-objects than anyone could sew).
const MAX_ANCHORS: usize = 60_000;

/// Trace an image file's bytes.
pub fn trace_bytes(bytes: &[u8], o: &TraceOptions) -> Result<Traced> {
    trace(&Image::decode(bytes)?, o)
}

/// Trace `img` with `o`.
pub fn trace(img: &Image, o: &TraceOptions) -> Result<Traced> {
    let r = &img.raster;
    let width_mm = if o.width_mm.is_finite() && o.width_mm > 1.0 {
        o.width_mm
    } else {
        80.0
    };
    // Millimetres per pixel.
    let mm = width_mm / f64::from(r.width.max(1));
    let px = |v_mm: f64| (v_mm / mm).max(0.0);
    let detail = if o.detail.is_finite() {
        o.detail.clamp(0.0, 100.0)
    } else {
        60.0
    };
    let speck_area = px(o.speckle_mm.max(0.0)).powi(2);
    let colors = if (2..=10).contains(&o.colors) {
        Some(o.colors)
    } else {
        None
    };

    let color_params = |method_colors: Option<u32>| TraceParams {
        mode: Mode::Color,
        palette: if method_colors.is_some() {
            Palette::Limited
        } else {
            Palette::Automatic
        },
        colors: method_colors.unwrap_or(6),
        color_detail: 85.0,
        paths: detail,
        corners: if o.sharp { 100.0 } else { 60.0 },
        noise: speck_area.round().clamp(0.0, 1e6) as u32,
        ignore_white: o.remove_background,
        snap_curves_to_lines: true,
        fills: true,
        strokes: o.lines,
        stroke_width: px(o.line_width_mm).max(1.0),
        ..TraceParams::default()
    };
    let logo_params = TraceParams {
        mode: Mode::Logo,
        colors: colors.unwrap_or(8),
        paths: detail,
        corners: if o.sharp { 100.0 } else { 50.0 },
        // Logo mode drops areas under noise/10 px².
        noise: (speck_area * 10.0).round().clamp(0.0, 1e7) as u32,
        ignore_white: o.remove_background,
        snap_curves_to_lines: true,
        ..TraceParams::default()
    };

    // Flat Logo first (it has no centre lines); anything that isn't flat art
    // is posterized instead.
    let (result, method) = if o.lines {
        (run(r, &color_params(colors))?, "posterized")
    } else {
        match vectorcraft_trace::trace_within(r, &logo_params, MAX_ANCHORS) {
            Ok(t) => (t, "flat logo"),
            Err(TraceError::NotFlat { .. }) => (run(r, &color_params(colors))?, "posterized"),
            Err(e) => return Err(explain(e)),
        }
    };
    Ok(to_svg(
        &result,
        r,
        mm,
        &o.threads,
        (&o.palette, o.palette_reach),
        o.remove_background,
        method,
        o.sharp.then(|| px(2.0).max(4.0)),
    ))
}

fn run(r: &Raster, p: &TraceParams) -> Result<TraceResult> {
    vectorcraft_trace::trace_within(r, p, MAX_ANCHORS).map_err(explain)
}

fn explain(e: TraceError) -> anyhow::Error {
    match e {
        TraceError::TooComplex { .. } => anyhow!(
            "this image has too much detail to stitch. Try fewer colours, less detail or a bigger speck size, or start from a simpler logo"
        ),
        e => anyhow!("{e}"),
    }
}

fn nearest_with_dist(c: [u8; 3], threads: &[[u8; 3]]) -> ([u8; 3], f64) {
    let mut best: Option<([u8; 3], f64)> = None;
    for &t in threads {
        let d = crate::formats::perceptual_distance(c, t);
        if best.is_none_or(|(_, bd)| d.total_cmp(&bd) == std::cmp::Ordering::Less) {
            best = Some((t, d));
        }
    }
    best.unwrap_or((c, 0.0))
}

/// Write SVG path data for a kurbo path directly into `d`, numbers to 3 decimal places.
fn write_svg_d(d: &mut String, path: &kurbo::BezPath) {
    use crate::bezier::write_num;
    use kurbo::PathEl;
    let pt = |d: &mut String, p: kurbo::Point| {
        write_num(d, p.x);
        d.push(' ');
        write_num(d, p.y);
    };
    let mut first = true;
    for el in path.elements() {
        if !first {
            d.push(' ');
        }
        first = false;
        match *el {
            PathEl::MoveTo(p) => {
                d.push('M');
                pt(d, p);
            }
            PathEl::LineTo(p) => {
                d.push('L');
                pt(d, p);
            }
            PathEl::QuadTo(a, p) => {
                d.push('Q');
                pt(d, a);
                d.push(' ');
                pt(d, p);
            }
            PathEl::CurveTo(a, b, p) => {
                d.push('C');
                pt(d, a);
                d.push(' ');
                pt(d, b);
                d.push(' ');
                pt(d, p);
            }
            PathEl::ClosePath => d.push('Z'),
        }
    }
}

/// How far `p` is from the line through `a` and `b`.
fn off_line(p: kurbo::Point, a: kurbo::Point, b: kurbo::Point) -> f64 {
    let ab = b - a;
    let l = ab.hypot();
    if l < 1e-9 {
        return (p - a).hypot();
    }
    ab.cross(p - a).abs() / l
}

/// Where the line through `a0`, `a1` meets the one through `b0`, `b1`;
/// none if they're within about 10° of parallel (no corner to make).
fn meet(a0: kurbo::Point, a1: kurbo::Point, b0: kurbo::Point, b1: kurbo::Point) -> Option<kurbo::Point> {
    let (r, s) = (a1 - a0, b1 - b0);
    let (lr, ls) = (r.hypot(), s.hypot());
    if lr < 1e-9 || ls < 1e-9 {
        return None;
    }
    let den = r.cross(s);
    if (den / (lr * ls)).abs() < 0.17 {
        return None;
    }
    Some(a0 + r * ((b0 - a0).cross(s) / den))
}

/// Varsity: a traced outline made of straight edges and sharp corners.
/// A curve that's nearly straight becomes straight; a short curve (chord
/// under `short` px) between two straight edges, a corner the tracer
/// rounded off, becomes the sharp corner where those edges meet. A curve
/// that really bends and isn't a corner (an arch, a dot) stays a curve.
fn sharpen(path: &kurbo::BezPath, short: f64) -> kurbo::BezPath {
    use kurbo::{PathEl, Point};
    #[derive(Clone, Copy)]
    enum Seg {
        Line(Point),
        Curve(Point, Point, Point),
    }
    fn end(s: &Seg) -> Point {
        match *s {
            Seg::Line(p) | Seg::Curve(_, _, p) => p,
        }
    }
    // Each subpath: its start, its segments, whether it's closed.
    let mut subs: Vec<(Point, Vec<Option<Seg>>, bool)> = Vec::new();
    for el in path.elements() {
        let at = |subs: &Vec<(Point, Vec<Option<Seg>>, bool)>| {
            subs.last().map(|s| s.1.last().and_then(|x| x.as_ref()).map(end).unwrap_or(s.0))
        };
        match *el {
            PathEl::MoveTo(p) => subs.push((p, Vec::new(), false)),
            PathEl::LineTo(p) => {
                if let Some(s) = subs.last_mut() {
                    s.1.push(Some(Seg::Line(p)));
                }
            }
            PathEl::QuadTo(a, p) => {
                if let Some(p0) = at(&subs) {
                    let c1 = p0 + (a - p0) * (2.0 / 3.0);
                    let c2 = p + (a - p) * (2.0 / 3.0);
                    subs.last_mut().unwrap().1.push(Some(Seg::Curve(c1, c2, p)));
                }
            }
            PathEl::CurveTo(a, b, p) => {
                if let Some(s) = subs.last_mut() {
                    s.1.push(Some(Seg::Curve(a, b, p)));
                }
            }
            PathEl::ClosePath => {
                if let Some(s) = subs.last_mut() {
                    s.2 = true;
                }
            }
        }
    }
    let mut out = kurbo::BezPath::new();
    for (mut start, mut segs, closed) in subs {
        // A closed outline's last edge back to its start, as an edge of its own.
        if closed {
            let last = segs.last().and_then(|x| x.as_ref()).map(end).unwrap_or(start);
            if (last - start).hypot() > 1e-6 {
                segs.push(Some(Seg::Line(start)));
            }
        }
        let n = segs.len();
        // Where segment `i` starts.
        let begin = |segs: &Vec<Option<Seg>>, start: Point, i: usize| -> Point {
            (0..i).rev().find_map(|j| segs[j].as_ref().map(end)).unwrap_or(start)
        };
        // Nearly straight curves: straight.
        for i in 0..n {
            if let Some(Seg::Curve(c1, c2, p)) = segs[i] {
                let p0 = begin(&segs, start, i);
                let chord = (p - p0).hypot();
                let bend = off_line(c1, p0, p).max(off_line(c2, p0, p));
                if bend <= (0.12 * chord).max(0.75) {
                    segs[i] = Some(Seg::Line(p));
                }
            }
        }
        // Rounded corners between two straight edges: sharp.
        for i in 0..n {
            let Some(Seg::Curve(_, _, p)) = segs[i] else { continue };
            let p0 = begin(&segs, start, i);
            let chord = (p - p0).hypot();
            if chord > short {
                continue;
            }
            let prev = if i > 0 {
                Some(i - 1)
            } else if closed && n > 1 {
                Some(n - 1)
            } else {
                None
            };
            let next = if i + 1 < n {
                Some(i + 1)
            } else if closed && n > 1 {
                Some(0)
            } else {
                None
            };
            let (Some(pi), Some(ni)) = (prev, next) else { continue };
            let (Some(Seg::Line(_)), Some(Seg::Line(pe))) = (segs[pi], segs[ni]) else { continue };
            let ps = begin(&segs, start, pi);
            let Some(x) = meet(ps, p0, p, pe) else { continue };
            let reach = 2.0 * chord.max(1.0);
            if (x - p0).hypot() > reach || (x - p).hypot() > reach {
                continue;
            }
            segs[pi] = Some(Seg::Line(x));
            if pi == n - 1 && closed {
                start = x;
            }
            segs[i] = None;
        }
        out.move_to(start);
        for s in segs.iter().flatten() {
            match *s {
                Seg::Line(p) => out.line_to(p),
                Seg::Curve(a, b, p) => out.curve_to(a, b, p),
            }
        }
        if closed {
            out.close_path();
        }
    }
    out
}

fn to_svg(
    t: &TraceResult,
    r: &Raster,
    mm: f64,
    threads: &[[u8; 3]],
    palette: (&[[u8; 3]], f64),
    remove_white: bool,
    method: &'static str,
    sharp: Option<f64>,
) -> Traced {
    use std::collections::HashMap;
    use std::fmt::Write as _;

    let (w, h) = (f64::from(r.width), f64::from(r.height));
    let mut svg = String::with_capacity(128 + t.paths.len() * 128);
    let _ = writeln!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{:.2}mm\" height=\"{:.2}mm\" viewBox=\"0 0 {w} {h}\">",
        w * mm,
        h * mm,
    );
    let mut color_cache: HashMap<[u8; 3], [u8; 3]> = HashMap::new();
    let mut used: Vec<([u8; 3], usize)> = Vec::new();
    let (mut shapes, mut lines) = (0, 0);
    for (k, p) in t.paths.iter().enumerate() {
        // White parts of lines (inside lettering, say) are background too.
        // (Within 30 levels of white, as the tracer's own Ignore White.)
        let white = p
            .color
            .iter()
            .map(|&v| (255.0 - f64::from(v)).powi(2))
            .sum::<f64>()
            <= 900.0;
        if remove_white && white && p.stroke.is_some() {
            continue;
        }
        // Thousandths of a pixel: plenty, and a third the size of kurbo's
        // full-precision numbers (every parse, undo step and save is faster).
        let mut bp = p.path.to_bezpath();
        if let Some(short) = sharp {
            bp = sharpen(&bp, short);
        }
        if bp.elements().is_empty() {
            continue;
        }
        // A thread already in use if one is near, else the chart's nearest (cached per unique color).
        let c = *color_cache.entry(p.color).or_insert_with(|| {
            if !palette.0.is_empty() {
                let (n, d) = nearest_with_dist(p.color, palette.0);
                if d <= palette.1 {
                    n
                } else {
                    nearest_with_dist(p.color, threads).0
                }
            } else {
                nearest_with_dist(p.color, threads).0
            }
        });
        match used.iter_mut().find(|(u, _)| *u == c) {
            Some(u) => u.1 += p.pixels,
            None => used.push((c, p.pixels)),
        }
        match p.stroke {
            Some(sw) => {
                lines += 1;
                let cap = if p.square_caps { "square" } else { "round" };
                let _ = write!(svg, "  <path id=\"trace_line_{k}\" d=\"");
                write_svg_d(&mut svg, &bp);
                let _ = writeln!(
                    svg,
                    "\" fill=\"none\" stroke=\"#{:02x}{:02x}{:02x}\" stroke-width=\"{sw:.2}\" stroke-linecap=\"{cap}\" stroke-linejoin=\"round\"/>",
                    c[0], c[1], c[2]
                );
            }
            None => {
                shapes += 1;
                let _ = write!(svg, "  <path id=\"trace_{k}\" d=\"");
                write_svg_d(&mut svg, &bp);
                let _ = writeln!(svg, "\" fill=\"#{:02x}{:02x}{:02x}\"/>", c[0], c[1], c[2]);
            }
        }
    }
    svg.push_str("</svg>\n");
    used.sort_by_key(|u| std::cmp::Reverse(u.1));
    Traced {
        svg,
        colors: used.into_iter().map(|u| u.0).collect(),
        shapes,
        lines,
        method,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A red disc and a blue bar on white, drawn in code.
    fn logo(w: u32, h: u32) -> Image {
        let raster = Raster::from_fn(w, h, |x, y| {
            let (fx, fy) = (x as f64 - w as f64 * 0.35, y as f64 - h as f64 * 0.5);
            if fx * fx + fy * fy < (h as f64 * 0.3).powi(2) {
                [220, 30, 40, 255]
            } else if x > w * 7 / 10 && x < w * 9 / 10 && y > h / 5 && y < h * 4 / 5 {
                [20, 60, 200, 255]
            } else {
                [255, 255, 255, 255]
            }
        });
        Image { raster }
    }

    #[test]
    fn a_colour_near_a_palette_thread_becomes_it_and_a_far_one_stays_its_own() {
        // The logo's red is a shade off the palette's; its blue is far from it.
        let o = TraceOptions {
            palette: vec![[200, 20, 35]],
            ..Default::default()
        };
        let t = trace(&logo(200, 100), &o).unwrap();
        assert!(t.colors.contains(&[200, 20, 35]), "{:?}", t.colors);
        assert!(!t.colors.contains(&[220, 30, 40]));
        assert!(
            t.colors.iter().any(|c| c[2] > 150),
            "the blue is kept: {:?}",
            t.colors
        );
        // Out of reach: the red keeps its own colour.
        let near = TraceOptions {
            palette_reach: 0.5,
            ..o
        };
        let t = trace(&logo(200, 100), &near).unwrap();
        assert!(!t.colors.contains(&[200, 20, 35]), "{:?}", t.colors);
    }

    #[test]
    fn varsity_makes_rounded_corners_sharp_and_keeps_an_arch() {
        use kurbo::{BezPath, PathEl, Point};
        // A square whose corners were rounded off (radius 3), and one long
        // arch on top that really bends.
        let mut p = BezPath::new();
        let k = 0.55 * 3.0;
        p.move_to((3.0, 0.0));
        p.line_to((97.0, 0.0));
        p.curve_to((97.0 + k, 0.0), (100.0, 3.0 - k), (100.0, 3.0));
        p.line_to((100.0, 97.0));
        p.curve_to((100.0, 97.0 + k), (97.0 + k, 100.0), (97.0, 100.0));
        // The arch: a big bulge, not a corner.
        p.curve_to((70.0, 160.0), (30.0, 160.0), (3.0, 100.0));
        p.curve_to((3.0 - k, 100.0), (0.0, 97.0 + k), (0.0, 97.0));
        p.line_to((0.0, 3.0));
        p.curve_to((0.0, 3.0 - k), (3.0 - k, 0.0), (3.0, 0.0));
        p.close_path();
        let s = sharpen(&p, 8.0);
        let pts: Vec<Point> = s
            .elements()
            .iter()
            .filter_map(|e| match *e {
                PathEl::MoveTo(q) | PathEl::LineTo(q) | PathEl::CurveTo(_, _, q) => Some(q),
                _ => None,
            })
            .collect();
        let has = |x: f64, y: f64| pts.iter().any(|q| (q.x - x).abs() < 1e-6 && (q.y - y).abs() < 1e-6);
        // The three corners between straight edges come out sharp.
        assert!(has(100.0, 0.0), "{pts:?}");
        assert!(has(0.0, 0.0), "{pts:?}");
        // The arch stays a curve.
        let curves = s.elements().iter().filter(|e| matches!(e, PathEl::CurveTo(..))).count();
        assert!(curves >= 1, "the arch is kept: {s:?}");
        // Nothing else rounded: only the arch and the corners beside it
        // (an edge meeting a curve isn't two edges) may still curve.
        assert!(curves <= 3, "{curves} curves left: {s:?}");
        // A nearly straight curve becomes a line.
        let mut q = BezPath::new();
        q.move_to((0.0, 0.0));
        q.curve_to((30.0, 0.5), (60.0, -0.5), (90.0, 0.0));
        let flat = sharpen(&q, 8.0);
        assert!(flat.elements().iter().all(|e| !matches!(e, PathEl::CurveTo(..))), "{flat:?}");
        // Off: a trace is as before; on: it still traces the logo.
        let o = TraceOptions { sharp: true, ..TraceOptions::default() };
        let t = trace(&logo(200, 100), &o).unwrap();
        assert_eq!(t.colors.len(), 2, "{:?}", t.colors);
    }

    #[test]
    fn a_flat_logo_traces_to_its_colours_at_the_asked_size() {
        let t = trace(&logo(200, 100), &TraceOptions::default()).unwrap();
        assert_eq!(t.method, "flat logo");
        assert_eq!(t.colors.len(), 2, "{:?}", t.colors);
        assert_eq!(t.shapes, 2);
        assert!(
            t.svg.contains("width=\"80.00mm\" height=\"40.00mm\""),
            "{}",
            t.svg
        );
        // It opens as a document with two filled objects.
        let d = crate::document::Document::from_svg(&t.svg, "logo", None).unwrap();
        assert_eq!(d.shapes.len(), 2);
        let b = crate::svg::shapes_bounds(&d.shapes);
        assert!(b.width() > 400.0 && b.width() < 800.0, "{b:?}");
    }

    #[test]
    fn colours_snap_to_the_threads_given() {
        let threads = vec![[0, 0, 0], [200, 0, 0], [0, 0, 180]];
        let o = TraceOptions {
            threads: threads.clone(),
            ..TraceOptions::default()
        };
        let t = trace(&logo(200, 100), &o).unwrap();
        assert!(
            t.colors.iter().all(|c| threads.contains(c)),
            "{:?}",
            t.colors
        );
        assert!(t.svg.contains("#c80000") && t.svg.contains("#0000b4"));
    }

    #[test]
    fn keeping_the_background_traces_white_too() {
        let o = TraceOptions {
            remove_background: false,
            ..TraceOptions::default()
        };
        let t = trace(&logo(200, 100), &o).unwrap();
        assert!(t.colors.contains(&[255, 255, 255]), "{:?}", t.colors);
    }

    #[test]
    fn thin_lines_become_stroked_lines() {
        // A 3 px black line on white, with a solid block.
        let raster = Raster::from_fn(200, 100, |x, y| {
            if (48..51).contains(&y) && (10..120).contains(&x) {
                [0, 0, 0, 255]
            } else if (160..164).contains(&x) && (30..70).contains(&y) {
                // A thin white bar cut into the block: background, not a line.
                [255, 255, 255, 255]
            } else if x > 140 && x < 190 && y > 20 && y < 80 {
                [0, 0, 0, 255]
            } else {
                [255, 255, 255, 255]
            }
        });
        let o = TraceOptions {
            lines: true,
            // 200 px = 80 mm: 3 px is 1.2 mm.
            line_width_mm: 2.0,
            ..TraceOptions::default()
        };
        let t = trace(&Image { raster }, &o).unwrap();
        assert!(t.lines >= 1, "{}", t.svg);
        assert!(
            !t.colors.iter().any(|c| c.iter().all(|&v| v > 200)),
            "no white lines: {:?}",
            t.colors
        );
        assert!(t.shapes >= 1, "{}", t.svg);
        let d = crate::document::Document::from_svg(&t.svg, "lines", None).unwrap();
        assert!(
            d.shapes
                .iter()
                .any(|s| matches!(s.geometry, crate::svg::Geometry::Stroke { .. }))
        );
    }

    #[test]
    fn a_photo_is_posterized_not_refused() {
        let raster = Raster::from_fn(96, 64, |x, y| {
            [(x * 2) as u8, (255 - y * 3) as u8, ((x + y) * 2) as u8, 255]
        });
        let o = TraceOptions {
            colors: 4,
            remove_background: false,
            ..TraceOptions::default()
        };
        let t = trace(&Image { raster }, &o).unwrap();
        assert_eq!(t.method, "posterized");
        assert!(
            !t.colors.is_empty() && t.colors.len() <= 4,
            "{:?}",
            t.colors
        );
    }

    #[test]
    fn garbage_is_an_error() {
        assert!(trace_bytes(b"not an image", &TraceOptions::default()).is_err());
    }
}
