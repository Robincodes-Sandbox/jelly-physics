// The demo's recorder (pixel-game-4#9): a fixed set of channels sampled once a frame into typed arrays, plus the
// discrete events (shots, chips, impacts, blasts, flashes) and snapshots of the world at marked ticks. Off until
// `start`; every call is a return when off, so the page always loads it. `tools/game-check.mjs` reads `dump()`.
//
// A region asked for with `film` also keeps its picture: the occupancy kind of every pixel in it (0 empty, 1 ground,
// 2 grains, 3 liquid), the first frame whole and then only the pixels that changed each frame, so the harness can
// count what visibly moves (tools/game/film.mjs).
//
// Channels the character fills: `joints()` (angles, rad, in `jointNames` order) and `feet()` ([lx, ly, rx, ry] in
// world px). The stick figure has neither, so those channels stay empty until the IK character (ADR 0065) provides
// them; the harness reports their measures as absent rather than wrong.

const STILL_M_S = 0.05;
const CHANNELS = [
  'tick', 'dt', 'fig_x', 'fig_y', 'fig_vx', 'fig_vy', 'ground', 'face', 'key_l', 'key_r', 'key_jump', 'fire', 'aim', 'gun',
  'cam_x', 'cam_y', 'shake', 'particles', 'vmax', 'substeps', 'ms', 'copy_tick', 'copy_vmax', 'moving', 'shots', 'flashes',
  'rounds', 'nades',
];

class Series {
  constructor(n) { this.n = 0; this.cap = n; this.a = new Float32Array(n); }
  push(v) {
    if (this.n === this.cap) { const b = new Float32Array(this.cap * 2); b.set(this.a); this.a = b; this.cap *= 2; }
    this.a[this.n++] = v;
  }
  out() { return Array.from(this.a.subarray(0, this.n), (v) => (Number.isFinite(v) ? +v.toPrecision(6) : null)); }
}

// `api` is the page's state as functions and objects, read only: fig, keys, mouse, aim(), gun(), cam, flashes(),
// view, tick(), joints(), feet(), jointNames, W, H, pixel_m, tick_s, materials.
export function recorder(api) {
  let on = false, ch = {}, regions = {}, rch = {}, joints = null, feet = null, ev = null, snaps = {}, meta = {};

  function start(opts = {}) {
    on = true;
    ch = Object.fromEntries(CHANNELS.map((c) => [c, new Series(1024)]));
    joints = null; feet = null; snaps = {}; rch = {}; regions = {};
    ev = { shots: [], chips: [], impacts: [], ends: [], blasts: [], flashes: [], marks: [] };
    meta = { W: api.W, H: api.H, pixel_m: api.pixel_m, tick_s: api.tick_s, still_m_s: STILL_M_S, materials: api.materials, started: api.tick(), ...opts.meta };
    for (const [name, r] of Object.entries(opts.regions ?? {})) region(name, r);
  }

  // A rectangle [x0, y0, x1, y1] in world px whose particles get their own count, top speed and moving count.
  function region(name, r, film = false) {
    regions[name] = r;
    rch[name] = { n: new Series(1024), vmax: new Series(1024), moving: new Series(1024), ymax: new Series(1024), from: ch.tick.n };
    if (film) {
      const x0 = Math.max(0, Math.floor(r[0])), y0 = Math.max(0, Math.floor(r[1])), x1 = Math.min(api.W, Math.ceil(r[2])), y1 = Math.min(api.H, Math.ceil(r[3]));
      rch[name].film = { rect: [x0, y0, x1, y1], prev: null, first: '', count: new Series(1024), idx: new Series(4096), val: new Series(4096) };
    }
  }

  // The film's frame: the region's kinds against the frame before, the changed pixels as index (row from the region's
  // bottom) and new kind.
  function film(f) {
    const occ = api.occupancy(), [x0, y0, x1, y1] = f.rect, w = x1 - x0, cur = new Uint8Array(w * (y1 - y0));
    for (let y = y0; y < y1; y++) cur.set(occ.subarray(y * api.W + x0, y * api.W + x1), (y - y0) * w);
    if (!f.prev) { f.first = new TextDecoder().decode(cur.map((v) => 48 + v)); f.count.push(0); f.prev = cur; return; }
    let n = 0;
    for (let i = 0; i < cur.length; i++) if (cur[i] !== f.prev[i]) { f.idx.push(i); f.val.push(cur[i]); n++; }
    f.count.push(n); f.prev = cur;
  }

  function stop() { on = false; }

  // Once a frame, after the frame's ticks and its picture.
  function frame(ticks, ms) {
    if (!on) return;
    const { fig, keys, mouse, cam, view } = api;
    const copy = view.copy();
    let vmax = 0, moving = 0;
    const rs = Object.entries(regions).map(([k, r]) => [k, r, { n: 0, vmax: 0, moving: 0, ymax: -1 }]);
    for (let i = 0; i + 4 < copy.length; i += 5) {
      const s = Math.hypot(copy[i + 2], copy[i + 3]);
      if (s > vmax) vmax = s;
      if (s > STILL_M_S) moving++;
      for (const [, r, o] of rs) {
        if (copy[i] < r[0] || copy[i] >= r[2] || copy[i + 1] < r[1] || copy[i + 1] >= r[3]) continue;
        o.n++; if (s > o.vmax) o.vmax = s; if (s > STILL_M_S) o.moving++; if (copy[i + 1] > o.ymax) o.ymax = copy[i + 1];
      }
    }
    const flashes = api.flashes();
    const t = api.tick();
    for (const f of flashes) if (!f.seen) { f.seen = true; ev.flashes.push({ born: f.born, drawn: t, x: f.x, y: f.y, r: f.r }); }
    const row = {
      tick: t, dt: ticks * api.tick_s, fig_x: fig.x, fig_y: fig.y, fig_vx: fig.vx, fig_vy: fig.vy, ground: fig.ground ? 1 : 0,
      face: fig.face, key_l: keys.has('a') || keys.has('arrowleft') ? 1 : 0, key_r: keys.has('d') || keys.has('arrowright') ? 1 : 0,
      key_jump: keys.has(' ') || keys.has('w') || keys.has('arrowup') ? 1 : 0, fire: mouse.left ? 1 : 0, aim: api.aim(),
      gun: api.gunIndex(), cam_x: cam.x, cam_y: cam.y, shake: cam.shake, particles: view.particles(), vmax: view.vmax(),
      substeps: view.substeps(), ms, copy_tick: view.copy_tick(), copy_vmax: vmax, moving,
      shots: api.stats.shots, flashes: flashes.length, ...api.flying(),
    };
    for (const c of CHANNELS) ch[c].push(row[c]);
    for (const [k, , o] of rs) {
      rch[k].n.push(o.n); rch[k].vmax.push(o.vmax); rch[k].moving.push(o.moving); rch[k].ymax.push(o.ymax);
      if (rch[k].film) film(rch[k].film);
    }
    const j = api.joints?.() ?? [];
    if (j.length) { joints ??= j.map(() => new Series(1024)); j.forEach((v, i) => joints[i]?.push(v)); }
    const f = api.feet?.();
    if (f) { feet ??= f.map(() => new Series(1024)); f.forEach((v, i) => feet[i]?.push(v)); }
  }

  // A shot leaving the muzzle: `impulse` is the rounds' momentum, N s, the figure's recoil by the third law.
  function shot(gun, x, y, aim, pellets, impulse) {
    if (on) ev.shots.push({ tick: api.tick(), gun, x, y, aim, pellets, impulse });
  }

  // One `strike` call's answer: the round's end and its events (chips with their ejection velocity, sparks).
  function strike(out, mass, round) {
    if (!on || out.length <= 4) return;
    let chips = 0, sparks = 0;
    const mats = {};
    for (let i = 4; i + 5 < out.length; i += 6) {
      if (out[i] === 1) {
        chips++; mats[out[i + 5]] = (mats[out[i + 5]] ?? 0) + 1;
        ev.chips.push({ tick: api.tick(), x: out[i + 1], y: out[i + 2], vx: out[i + 3], vy: out[i + 4], mat: out[i + 5] });
      } else sparks++;
    }
    const mat = Object.entries(mats).sort((a, b) => b[1] - a[1])[0]?.[0];
    ev.impacts.push({ tick: api.tick(), round, x: out[0], y: out[1], mass, broken: chips, chips, sparks, mat: mat === undefined ? null : +mat });
  }

  // A chip of broken ground (ADR 0066), reported after the tick's strikes: it counts to the last impact of its tick,
  // or stands as one of its own when that strike raised no spark.
  function chip(x, y, vx, vy, m) {
    if (!on) return;
    const tick = api.tick();
    ev.chips.push({ tick, x, y, vx, vy, mat: m });
    const last = ev.impacts.at(-1);
    if (last && last.tick === tick) { last.chips++; last.broken++; last.mat ??= m; }
    else ev.impacts.push({ tick, round: null, x, y, mass: 0, broken: 1, chips: 1, sparks: 0, mat: m });
  }

  // A round's end: where it stopped, left the world or timed out, and its speed then, m/s.
  function end(round, x, y, v) { if (on) ev.ends.push({ tick: api.tick(), round, x, y, v }); }

  function blast(x, y) { if (on) ev.blasts.push({ tick: api.tick(), x, y }); }
  function mark(label) { if (on) ev.marks.push({ tick: api.tick(), label }); }

  // The world at a tick: occupancy (0 empty, 1 ground, 2 grains, 3 liquid) as a digit string, rows from the bottom,
  // and the particle copy.
  function snap(label) {
    if (!on) return;
    const occ = api.occupancy();
    snaps[label] = { tick: api.tick(), copy_tick: api.view.copy_tick(), occ: new TextDecoder().decode(occ.map((v) => 48 + v)), copy: Array.from(api.view.copy(), (v) => +v.toFixed(3)) };
  }

  function dump() {
    const out = { meta, channels: {}, regions: {}, joints: joints?.map((s) => s.out()) ?? [], jointNames: api.jointNames ?? [], feet: feet?.map((s) => s.out()) ?? [], events: ev, snaps };
    for (const c of CHANNELS) out.channels[c] = ch[c].out();
    for (const [k, r] of Object.entries(rch)) {
      out.regions[k] = { rect: regions[k], from: r.from, n: r.n.out(), vmax: r.vmax.out(), moving: r.moving.out(), ymax: r.ymax.out() };
      const f = r.film;
      if (f) out.regions[k].film = { rect: f.rect, first: f.first, count: f.count.out(), idx: f.idx.out(), val: f.val.out() };
    }
    return out;
  }

  return { start, stop, region, frame, shot, strike, chip, end, blast, mark, snap, dump, get on() { return on; } };
}
