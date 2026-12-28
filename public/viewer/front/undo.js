// Undo: the world as it was before each press, kept as the engine's own snapshots (crates/webgpu/src/snapshot.rs),
// blobs included. A press is a step of its own from the moment it lands: the engine sets the world aside at once and
// the bytes arrive a few frames later.

const KEEP = 6;
// Bytes held in all; a crowded world on a phone keeps fewer steps.
const MOST = 96e6;
// Frames to wait for the GPU's copy before giving a step up.
const TRIES = 120;

// view() is the running engine or null, tag() what else belongs to a step (the scene, the backdrop), held() whether
// the world is paused, changed(tag) redraws the button.
export function undo(view, tag, held, changed) {
  // { held: the engine's copy, bytes: null until it lands, tag, left, keep }
  let steps = [], going = null, asked = null;
  const last = { ms: 0, bytes: 0, load: 0, frames: 0 };
  const ask = () => {
    const v = view();
    if (!v) return null;
    const t = performance.now();
    const s = { held: v.hold_setup(), bytes: null, tag: tag(), left: TRIES };
    last.ms = performance.now() - t;
    return s;
  };
  const drop = (s) => { s?.held.free(); };
  // True once it has settled, with bytes or without.
  const land = (s) => {
    if (s.bytes) return true;
    s.bytes = s.held.take(view()) ?? null;
    if (s.bytes) { last.bytes = s.bytes.length; last.frames = TRIES - s.left + 1; return true; }
    return s.held.failed() || --s.left <= 0;
  };
  const load = (bytes, kept) => {
    const v = view(), t = performance.now();
    if (!v) return;
    v.load_setup_snapshot(bytes);
    if (kept) v.return_held_blobs(kept);
    if (held()) v.tick_held();
    last.load = performance.now() - t;
  };
  const trim = () => {
    let all = steps.reduce((n, s) => n + (s.bytes?.length ?? 0), 0);
    while (steps.length > 1 && (steps.length > KEEP || all > MOST)) { const s = steps.shift(); all -= s.bytes?.length ?? 0; drop(s); }
  };
  const go = (s) => { load(s.bytes, s.held); drop(s); changed(s.tag); };
  return {
    load,
    // Before a press changes anything.
    mark() { const s = ask(); if (s) { steps.push(s); trim(); changed(); } },
    // One snapshot for the caller, null when it never came.
    grab(keep) { const s = ask(); if (s) asked = { ...s, keep }; else keep(null); },
    // The press turned out to be nothing (the first finger of a pinch, a blob with no room).
    forget() { drop(steps.pop()); changed(); },
    // Each frame, after the engine's.
    poll() {
      if (!view()) return;
      if (asked && land(asked)) { const a = asked; asked = null; drop(a); a.keep(a.bytes); }
      if (going && land(going)) { const s = going; going = null; if (s.bytes) go(s); else { drop(s); changed(); } }
      const lost = steps.filter((s) => !s.bytes && land(s) && !s.bytes);
      if (lost.length) { steps = steps.filter((s) => !lost.includes(s)); lost.forEach(drop); changed(); }
      trim();
    },
    // Back to before the last press, at once or as soon as its copy lands.
    back() {
      const s = steps.pop();
      if (!s) return;
      drop(going);
      going = null;
      if (s.bytes) go(s); else { going = s; changed(); }
    },
    clear() { [...steps, going, asked].forEach(drop); steps = []; going = asked = null; changed(); },
    count: () => steps.length,
    state: () => ({ steps: steps.length, waiting: !!(going || asked || steps.some((s) => !s.bytes)), ...last }),
  };
}
