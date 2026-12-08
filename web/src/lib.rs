//! ZigZag's stitch engine, for the browser (Stitch Studio).
//!
//! The page hands over an SVG (each object's stitch settings written in its
//! id, as ZigZag reads them) and gets back ZigZag's own stitches and files.
//! Nothing here changes how ZigZag stitches: it only calls the engine.

use wasm_bindgen::prelude::*;
use zigzag::document::Document;
use zigzag::formats::{self, Op};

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

/// Plan the design and return JSON:
/// { cmds: [[x_mm, y_mm, op], …], colors: ["#rrggbb", …], notes: ["…"],
///   stitches: n, trims: n, stops: n }
/// op: 0 stitch, 1 jump, 2 trim, 3 color change, 4 end.
/// Positions are in millimetres, centred on the hoop as ZigZag centres them.
#[wasm_bindgen]
pub fn plan_json(svg: &str, fabric: &str) -> Result<String, JsValue> {
    let d = open(svg, fabric)?;
    let design = d.plan();
    let cmds = formats::dst::stream(&design);
    let (mut stitches, mut trims, mut stops) = (0usize, 0usize, 0usize);
    let mut out = String::with_capacity(cmds.len() * 18);
    out.push_str("{\"cmds\":[");
    for (i, c) in cmds.iter().enumerate() {
        let op = match c.op {
            Op::Stitch => {
                stitches += 1;
                0
            }
            Op::Jump => 1,
            Op::Trim => {
                trims += 1;
                2
            }
            Op::ColorChange => {
                stops += 1;
                3
            }
            Op::End => 4,
        };
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!("[{:.1},{:.1},{}]", c.x / 10.0, c.y / 10.0, op));
    }
    out.push_str("],\"colors\":");
    let colors: Vec<String> = design
        .blocks
        .iter()
        .map(|b| format!("#{:02x}{:02x}{:02x}", b.color[0], b.color[1], b.color[2]))
        .collect();
    out.push_str(&serde_json::to_string(&colors).map_err(err)?);
    out.push_str(",\"notes\":");
    let notes: Vec<String> = design.notes.iter().map(|(_, m)| m.clone()).collect();
    out.push_str(&serde_json::to_string(&notes).map_err(err)?);
    out.push_str(&format!(
        ",\"stitches\":{stitches},\"trims\":{trims},\"stops\":{stops}}}"
    ));
    Ok(out)
}

/// The design as a machine file: "dst", "pes", "exp", "jef" or "vp3".
#[wasm_bindgen]
pub fn machine_file(svg: &str, fabric: &str, ext: &str) -> Result<Vec<u8>, JsValue> {
    let d = open(svg, fabric)?;
    formats::write_format(&d.plan(), ext).map_err(err)
}

/// The engine's version, so the page can show which ZigZag it runs.
#[wasm_bindgen]
pub fn engine_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
