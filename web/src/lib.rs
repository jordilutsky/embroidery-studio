//! ZigZag's stitch engine for the browser (Stitch Studio).
//!
//! The page writes its design as an SVG in millimetres, each object's stitch
//! settings as ZigZag tokens in its id, and asks the engine for:
//! - `plan_json`: the stitches, colour blocks, trims and the planner's notes;
//! - `satin_json`: how each satin object will be sewn as columns, and the
//!   parts that can't be satin (and why);
//! - `columns_svg`: ZigZag's own Break into Columns, as SVG;
//! - `machine_file`: the machine file (dst, pes, exp, jef, vp3…).
//!
//! Every coordinate returned is in millimetres, in the SVG's own space.

use serde_json::{Value, json};
use wasm_bindgen::prelude::*;
use zigzag::document::Document;
use zigzag::formats::{self, Op};
use zigzag::geom::P;
use zigzag::params::Kind;

fn err(e: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&e.to_string())
}

fn open(svg: &str, fabric: &str) -> Result<Document, JsValue> {
    let mut d = Document::from_svg(svg, "design", None).map_err(err)?;
    if !fabric.is_empty() {
        d.settings.fabric = fabric.to_string();
    }
    Ok(d)
}

/// Engine units are 0.1 mm. Rounded to 0.01 mm to keep the JSON small.
fn mm(v: f64) -> f64 {
    (v * 10.0).round() / 100.0
}

fn flat(pts: &[P]) -> Vec<f64> {
    pts.iter().flat_map(|p| [mm(p.x), mm(p.y)]).collect()
}

/// The planned design: colour blocks of runs (flat x,y lists in mm, and
/// which object each stretch of stitches is for), the objects' ids, the
/// planner's notes, and the counts the machine file will have.
#[wasm_bindgen]
pub fn plan_json(svg: &str, fabric: &str) -> Result<String, JsValue> {
    let d = open(svg, fabric)?;
    let design = d.plan();
    let ids: Vec<&str> = d.shapes.iter().map(|s| s.id.as_str()).collect();
    let blocks: Vec<Value> = design
        .blocks
        .iter()
        .enumerate()
        .map(|(bi, b)| {
            let runs: Vec<Value> = b
                .runs
                .iter()
                .enumerate()
                .map(|(ri, r)| {
                    let owners = design
                        .stitch_shapes
                        .get(bi)
                        .and_then(|v| v.get(ri))
                        .cloned()
                        .unwrap_or_default();
                    json!({"trim": r.trim_before, "pts": flat(&r.pts), "own": owners})
                })
                .collect();
            json!({"color": format!("#{:02x}{:02x}{:02x}", b.color[0], b.color[1], b.color[2]), "runs": runs})
        })
        .collect();
    let cmds = formats::dst::stream(&design);
    let (mut stitches, mut trims, mut stops) = (0usize, 0usize, 0usize);
    for c in &cmds {
        match c.op {
            Op::Stitch => stitches += 1,
            Op::Trim => trims += 1,
            Op::ColorChange => stops += 1,
            _ => {}
        }
    }
    let notes: Vec<Value> = design.notes.iter().map(|(i, m)| json!([i, m])).collect();
    Ok(json!({
        "offset": [mm(d.offset.x), mm(d.offset.y)],
        "ids": ids,
        "blocks": blocks,
        "notes": notes,
        "covered": design.covered,
        "stitches": stitches,
        "trims": trims,
        "stops": stops,
    })
    .to_string())
}

/// For each satin object: the columns it will be sewn as (rails a and b, in
/// mm) and the parts that can't be satin, with the planner's reason.
#[wasm_bindgen]
pub fn satin_json(svg: &str, fabric: &str) -> Result<String, JsValue> {
    let d = open(svg, fabric)?;
    let out: Vec<Value> = d
        .shapes
        .iter()
        .filter(|s| s.params.kind == Some(Kind::Satin))
        .map(|s| {
            let mut columns = Vec::new();
            let mut problems = Vec::new();
            for r in zigzag::design::satin_rails(s) {
                match r {
                    Ok(r) => columns.push(json!({"a": flat(&r.a), "b": flat(&r.b), "closed": r.closed})),
                    Err((rings, why)) => problems.push(json!({
                        "why": why,
                        "rings": rings.iter().map(|r| flat(r)).collect::<Vec<_>>(),
                    })),
                }
            }
            json!({"id": s.id, "columns": columns, "problems": problems})
        })
        .collect();
    Ok(json!({"offset": [mm(d.offset.x), mm(d.offset.y)], "shapes": out}).to_string())
}

/// ZigZag's Break into Columns on the objects with these ids (comma
/// separated): the document after it, as SVG.
#[wasm_bindgen]
pub fn columns_svg(svg: &str, fabric: &str, ids: &str) -> Result<String, JsValue> {
    let mut d = open(svg, fabric)?;
    let want: Vec<&str> = ids.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
    let idx: Vec<usize> = d
        .shapes
        .iter()
        .enumerate()
        .filter(|(_, s)| want.contains(&s.id.as_str()))
        .map(|(i, _)| i)
        .collect();
    d.break_into_columns(&idx).map_err(err)?;
    d.to_svg().map_err(err)
}

/// The machine file for the design: `ext` is dst, pes, exp, jef, vp3…
#[wasm_bindgen]
pub fn machine_file(svg: &str, fabric: &str, ext: &str) -> Result<Vec<u8>, JsValue> {
    let d = open(svg, fabric)?;
    formats::write_format(&d.plan(), ext).map_err(err)
}

/// The fabrics the engine knows: [[id, name], …].
#[wasm_bindgen]
pub fn fabrics_json() -> String {
    let list: Vec<Value> = zigzag::params::FABRICS
        .iter()
        .map(|f| json!([f.id, f.name]))
        .collect();
    Value::Array(list).to_string()
}

#[wasm_bindgen]
pub fn engine_version() -> String {
    "ZigZag 0.1.19 (simpsoka/zigzag d34c542)".to_string()
}
