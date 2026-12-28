// Undo: the world as it was before each press, kept as the engine's own snapshots (crates/webgpu/src/snapshot.rs).
// A snapshot is asked for at the press and its bytes arrive a few frames later, when the GPU's copy lands, so a press
// never waits for it. Presses that come while one is still in flight belong to the same step back.

const KEEP = 6;
// Bytes held in all; a crowded world on a phone keeps fewer steps.
const MOST = 96e6;
// Frames to wait for the GPU's copy before giving the step up.
const TRIES = 60;

// view() is the running engine or null, tag() what else belongs to a step (the backdrop), changed() redraws the button.
export function undo(view, tag, changed) {
  let steps = [], wait = null;
  const last = { ms: 0, bytes: 0, load: 0, frames: 0 };
  const ask = (job) => {
    const v = view();
    if (!v || wait) return false;
    const t = performance.now();
    v.cancel_setup_snapshot();
    if (!v.request_setup_snapshot()) return false;
    wait = { left: TRIES, then: [], tag: tag(), ...job };
    last.ms = performance.now() - t;
    return true;
  };
  const settle = (bytes) => {
    const w = wait;
    wait = null;
    if (w.keep) w.keep(bytes);
    else if (bytes && !w.dropped) {
      steps.push({ bytes, tag: w.tag });
      let all = steps.reduce((n, s) => n + s.bytes.length, 0);
      while (steps.length > 1 && (steps.length > KEEP || all > MOST)) all -= steps.shift().bytes.length;
    }
    for (const f of w.then) f();
    changed();
  };
  const load = (bytes) => {
    const t = performance.now();
    view()?.load_setup_snapshot(bytes);
    last.load = performance.now() - t;
  };
  return {
    load,
    // Before a press changes anything; `then` runs once the step is safely held, or at once where it cannot be.
    mark(then) {
      if (!wait && !ask({})) { then?.(); return; }
      if (then) wait.then.push(then);
    },
    // One snapshot for the caller, null when it never came.
    grab(keep) { if (!ask({ keep })) keep(null); },
    // The press turned out to be something else (the first finger of a pinch).
    forget() { if (wait && !wait.keep) wait.dropped = true; else steps.pop(); changed(); },
    // Each frame, after the engine's.
    poll() {
      const v = view();
      if (!wait || !v) return;
      const bytes = v.take_setup_snapshot();
      if (bytes) { last.bytes = bytes.length; last.frames = TRIES - wait.left + 1; settle(bytes); }
      else if (--wait.left <= 0) { v.cancel_setup_snapshot(); settle(null); }
    },
    // Back to before the last press: its tag, or null when there is none.
    back() {
      if (wait) { wait.then.push(() => this.back()); return null; }
      const s = steps.pop();
      if (!s || !view()) return null;
      load(s.bytes);
      changed(s.tag);
      return s.tag;
    },
    clear() { steps = []; wait = null; view()?.cancel_setup_snapshot(); changed(); },
    count: () => steps.length,
    state: () => ({ steps: steps.length, waiting: !!wait, ...last }),
  };
}
