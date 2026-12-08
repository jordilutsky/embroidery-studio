// Runs ZigZag's stitch engine off the page's main thread, so planning a
// design never freezes the canvas.
import init, * as Z from './zigzag_web.js';

const ready = init();

self.onmessage = async (e) => {
  const { id, fn, args } = e.data;
  try {
    await ready;
    const r = Z[fn](...args);
    if (r instanceof Uint8Array) self.postMessage({ id, ok: true, r }, [r.buffer]);
    else self.postMessage({ id, ok: true, r });
  } catch (err) {
    self.postMessage({ id, ok: false, err: String(err && err.message || err) });
  }
};
ready.then(() => self.postMessage({ id: 0, ok: true, r: Z.engine_version() }),
  (err) => self.postMessage({ id: 0, ok: false, err: String(err && err.message || err) }));
