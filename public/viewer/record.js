// Session recordings (ADR 0049). From a scene's start every call the viewer makes into the GPU view is logged, small:
// a frame's arguments only when they change, its tick count as one character. Replayed into a fresh view of the same
// scene at the same surface size, the log gives the same run on the same device, bodies aside (their push comes back
// from the GPU when it is ready, not at a fixed tick). Pointer positions are rounded to 1/16 canvas pixel before the
// view sees them, so what is logged is what ran.

const Q = 16;
const q = (v) => Math.round(v * Q) / Q;
// An hour at 60 frames a second; past it the log stops and says so, and the recording keeps its stills and note.
const MAX_FRAMES = 216000, MAX_EVENTS = 200000;

// A body's mask as alternating run lengths, starting with zeros.
function runs(mask) {
  const out = [];
  let v = 0, n = 0;
  for (const b of mask) {
    const bit = b ? 1 : 0;
    if (bit === v) n++;
    else { out.push(n); v = bit; n = 1; }
  }
  out.push(n);
  return out;
}
function unruns(r, len) {
  const m = new Uint8Array(len);
  let i = 0;
  r.forEach((n, k) => { if (k % 2) m.fill(1, i, i + n); i += n; });
  return m;
}

export class Log {
  constructor(meta) {
    this.meta = meta;
    this.ticks = [];
    this.events = [];
    this.args = '0,0,0,0,0,0,0,0';
    this.samples = [];
    // [frame, "tick count hash"]: GpuView::take_print of a copy asked for after that frame.
    this.prints = [];
    this.full = false;
  }
  get frame() { return this.ticks.length; }
  event(op, a) {
    if (this.full) return;
    if (this.events.length >= MAX_EVENTS || this.ticks.length >= MAX_FRAMES) { this.full = true; return; }
    this.events.push([this.frame, op, ...a]);
  }
  step(ticks, a) {
    const s = a.join(',');
    if (s !== this.args) { this.event('p', a); this.args = s; }
    if (!this.full) this.ticks.push(ticks.toString(36));
  }
  toJSON() {
    return { meta: this.meta, ticks: this.ticks.join(''), events: this.events, samples: this.samples, prints: this.prints, full: this.full };
  }
}

// A shape's temperature, NaN for the spawn temperature, as JSON keeps it: null.
const nan = (v) => (Number.isNaN(v) ? null : v);

// `view` with its inputs logged into `log`; everything else passes through.
export function wrap(view, log) {
  const ops = {
    step(x,y,pour,push,r,m,aim,pressure) {
      const a = pour || push ? [q(x),q(y),pour?1:0,push?1:0,r,m,aim,pressure] : [0,0,0,0,0,0,0,0];
      log.step(1,a);
      return view.step(a[0],a[1],!!a[2],!!a[3],a[4],a[5],a[6],a[7]);
    },
    frame(ticks, x, y, pour, push, r, m, aim, pressure) {
      const held = pour || push;
      const a = held ? [q(x), q(y), pour ? 1 : 0, push ? 1 : 0, r, m, aim, pressure] : [0, 0, 0, 0, 0, 0, 0, 0];
      log.step(ticks, a);
      return view.frame(ticks, a[0], a[1], !!a[2], !!a[3], a[4], a[5], a[6], a[7]);
    },
    paint(m, x0, y0, x1, y1) { log.event('paint', [m, x0, y0, x1, y1]); return view.paint(m, x0, y0, x1, y1); },
    spawn_blob(x, y) {
      const id = view.spawn_blob(x, y);
      if (id != null) log.event('blob', [x, y]);
      return id;
    },
    spawn_blob_variant(x, y, size, colour) {
      const id = view.spawn_blob_variant(x, y, size, colour);
      if (id != null) log.event('blob_variant', [x, y, size, colour]);
      return id;
    },
    spawn_blob_shape(x, y, size, colour, shape, pressure) {
      const args = [x, y, size, colour, shape];
      if (pressure != null) args.push(pressure);
      const id = view.spawn_blob_shape(...args);
      if (id != null) log.event('blob_shape', args);
      return id;
    },
    spawn_prop(kind, x, y) {
      const id = view.spawn_prop(kind, x, y);
      if (id != null) log.event('prop', [kind, x, y]);
      return id;
    },
    spawn_gelatin_sized(x, y, fill, size) {
      const id = view.spawn_gelatin_sized(x, y, fill, size);
      if (id != null) log.event('gelatin', [x, y, fill, size]);
      return id;
    },
    remove_walls() { log.event('walls_open', []); return view.remove_walls(); },
    erase(x0, y0, x1, y1) { log.event('erase', [x0, y0, x1, y1]); return view.erase(x0, y0, x1, y1); },
    warm(x, y, r, sign) { log.event('warm', [q(x), q(y), r, sign]); return view.warm(q(x), q(y), r, sign); },
    place_growth(kind, x, y) {
      const a = [kind, q(x), q(y)];
      log.event('growth', a);
      return view.place_growth(...a);
    },
    spark(x, y, r) { log.event('spark', [q(x), q(y), r]); return view.spark(q(x), q(y), r); },
    light(x, y, r) { log.event('light', [q(x), q(y), r]); return view.light(q(x), q(y), r); },
    body(m, x0, y0, w, h, mask) { log.event('body', [m, x0, y0, w, h, runs(mask)]); return view.body(m, x0, y0, w, h, mask); },
    shape(m, x0, y0, w, h, mask, cc, ce, tc, te, hang) { log.event('shape', [m, x0, y0, w, h, runs(mask), cc, ce, nan(tc), nan(te), hang ? 1 : 0]); return view.shape(m, x0, y0, w, h, mask, cc, ce, tc, te, hang); },
    temperature_view(on) { log.event('tview', [on ? 1 : 0]); return view.temperature_view(on); },
    set_overlay(kind) { log.event('overlay', [kind]); return view.set_overlay(kind); },
    resize(w, h) { log.event('resize', [w, h]); return view.resize(w, h); },
    reset() { log.event('reset', []); return view.reset(); },
  };
  return new Proxy(view, {
    get(t, k) {
      if (k in ops) return ops[k];
      const v = t[k];
      return typeof v === 'function' ? v.bind(t) : v;
    },
  });
}

// One line a sample: frame, tick, particles, fastest matter m/s, substeps, fps.
export function sample(log, view, fps) {
  log.samples.push([log.frame, view.ticks(), view.particles(), +view.vmax().toFixed(3), view.substeps(), fps]);
}

// A recorded log fed back into a fresh view, a few recorded frames per animation frame: until `speed` x 2 ticks have
// run or the frames are used up, so paused stretches pass at once. `until` is the last frame to play. After each
// frame a print was asked at in the recording, the replay asks for one too; the two must match.
export class Replay {
  constructor(rec, until) {
    this.rec = rec;
    this.ticks = rec.ticks;
    this.until = Math.min(until ?? this.ticks.length, this.ticks.length);
    this.i = 0;
    this.e = 0;
    this.args = [0, 0, 0, 0, 0, 0, 0, 0];
    this.want = new Map(rec.prints ?? []);
    this.pending = null;
    this.prints = [];
  }
  get played() { return this.i >= this.until; }
  get done() { return this.played && this.pending === null; }
  // Plays on `view`; `canvas` takes each recorded surface size. Returns the ticks run.
  async step(view, canvas, speed = 1, current = () => true) {
    this.poll(view);
    let ran = 0;
    while (!this.played && ran < 2 * speed) {
      const ev = this.rec.events;
      while (this.e < ev.length && ev[this.e][0] <= this.i) this.apply(view, canvas, ev[this.e++]);
      const t = parseInt(this.ticks[this.i], 36);
      const a = this.args;
      // Recordings from before the hose (ADR 0051) have no aim or pressure: the tap.
      for(let k=0;k<t;k++){
        if (view.growth_needs_sense() || view.entities_active() || view.explosives_busy() || view.vessels_busy()) view.sense();
        view.step(a[0],a[1],!!a[2],!!a[3],a[4],a[5],a[6]??0,a[7]??0);
        await view.completed();
        if(!current())return ran;
      }
      view.present();
      ran += t;
      this.i++;
      this.poll(view);
      if (this.want.has(this.i)) {
        if (this.pending === null && view.request_print()) this.pending = this.i;
        else this.prints.push([this.i, this.want.get(this.i), 'busy']);
      }
    }
    return ran;
  }
  poll(view) {
    if (this.pending === null) return;
    const s = view.take_print();
    if (s) { this.prints.push([this.pending, this.want.get(this.pending), s]); this.pending = null; }
  }
  apply(view, canvas, [, op, ...a]) {
    if (op === 'p') this.args = a;
    else if (op === 'paint') view.paint(...a);
    else if (op === 'blob') view.spawn_blob(...a);
    else if (op === 'blob_variant') view.spawn_blob_variant(...a);
    else if (op === 'blob_shape') view.spawn_blob_shape(...a);
    else if (op === 'prop') view.spawn_prop(...a);
    else if (op === 'gelatin') view.spawn_gelatin_sized(a[0], a[1], a[2], a[3] ?? 0);
    else if (op === 'walls_open') view.remove_walls();
    else if (op === 'erase') view.erase(...a);
    else if (op === 'warm') view.warm(...a);
    else if (op === 'growth') view.place_growth(...a);
    else if (op === 'spark') view.spark(...a);
    else if (op === 'light') view.light(...a);
    else if (op === 'body') view.body(a[0], a[1], a[2], a[3], a[4], unruns(a[5], a[3] * a[4]));
    else if (op === 'shape') view.shape(a[0], a[1], a[2], a[3], a[4], unruns(a[5], a[3] * a[4]), a[6], a[7], a[8] ?? NaN, a[9] ?? NaN, !!a[10]);
    else if (op === 'tview') view.temperature_view(!!a[0]);
    else if (op === 'overlay') view.set_overlay(a[0]);
    else if (op === 'resize') { canvas.width = a[0]; canvas.height = a[1]; view.resize(a[0], a[1]); }
    else if (op === 'reset') view.reset();
  }
  // Each print: the frame, recorded and replayed, and whether they match.
  compare() {
    return this.prints.map(([frame, was, now]) => ({ frame, was, now, same: was === now }));
  }
}
