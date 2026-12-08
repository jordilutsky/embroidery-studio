# Stitch Studio branch

This branch (`stitch-studio`) is Jordi's Stitch Studio: a Cricut-simple
embroidery workspace with ZigZag's real stitch engine inside. The rest of the
repository is the ZigZag engine it is built on.

## Before any work

1. Read `studio/SPEC.md` in full. It is the agreement with Jordi. Every change
   is checked against its rules before she sees it.
2. Nothing new gets built while `studio/SPEC.md` says it is waiting for her
   approval.

## Working with Jordi

- She doesn't code. You lead: own all technical setup, decide, and explain in
  plain words. Don't hand decisions back to her that are yours to make.
- She dictates; keep replies short.
- When she says something doesn't make sense, explain or redo it. Never remove it.
- Do exactly what she asked, nothing extra.
- Before saying anything is done: test it on her Nashville 1, zoomed in, on the
  real published page, then send one clear screenshot.

## Where things are

- `web/`: ZigZag's engine for the browser (Rust, wasm-bindgen). GitHub Actions
  (`.github/workflows/web-engine.yml`) builds it on every push to this branch
  and publishes the result to the `stitch-studio-engine` branch
  (`zigzag_web.js`, `zigzag_web_bg.wasm`).
- `studio/`: the page. `head.html` (layout and styles) + `app1.js` to
  `app5.js` (model, engine bridge, tools, canvas, panels). `python3 build.py`
  writes `studio/index.html`. `engine/worker.js` runs the engine off the main
  thread; copy the two engine files from `stitch-studio-engine` into
  `studio/engine/` before publishing.
- `studio/t2.py`: Playwright harness. Set `PAPER_JS` and `CLIPPER_JS` to local
  copies of paper-core.min.js 0.12.17 and clipper-lib 6.4.2.

## Never

- Never commit Jordi's designs: this repository is public. Her sample goes in
  `studio/private/` (ignored by git).
- Never push to repositories that aren't hers (simpsoka/zigzag is upstream).
- Never hand-type engine settings into a design. ZigZag runs with its defaults
  plus only what she chose. (The `border` token once gave her ring two bands
  with yellow between; plain `satin` is right.)
