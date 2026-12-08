# ZigZag engine for the browser (Stitch Studio)

This folder builds ZigZag's own stitch engine (the code in `../src`) as a
WebAssembly module the Stitch Studio page loads. It adds no stitching of its
own: `src/lib.rs` only opens the SVG with ZigZag and hands back ZigZag's
stitches (`plan_json`) and machine files (`machine_file`: DST, PES, …).

GitHub builds it (`.github/workflows/web-engine.yml`) on every push to the
`stitch-studio` branch; the built files are the `zigzag-web` artifact of that run.
