// Measures over a recorded run of the blast demo (public/demo/record.js's dump): helpers the scenarios in
// scenarios.mjs combine. Units: world px and ticks in, SI out where a band is in SI. Nothing here judges.

export const at = (d, tick) => d.channels.tick.findIndex((t) => t >= tick);
export const ch = (d, name) => d.channels[name];
export const playTick = (d, i) => d.channels.tick[i] - d.meta.from;
export const markTick = (d, label) => d.events.marks.find((m) => m.label === label)?.tick;
export const max = (a) => a.reduce((m, v) => (v > m ? v : m), -Infinity);
export const min = (a) => a.reduce((m, v) => (v < m ? v : m), Infinity);
export const mean = (a) => (a.length ? a.reduce((s, v) => s + v, 0) / a.length : null);

export function quantile(a, q) {
  if (!a.length) return null;
  const s = [...a].sort((x, y) => x - y);
  return s[Math.min(s.length - 1, Math.floor(q * s.length))];
}

// Indices of the samples whose ticks fall in [t0, t1), play ticks.
export function span(d, t0, t1) {
  const out = [];
  d.channels.tick.forEach((t, i) => { const p = t - d.meta.from; if (p >= t0 && p < t1) out.push(i); });
  return out;
}

// Horizontal speed from positions, px/s, a sample to the next.
export function speedX(d) {
  const x = ch(d, 'fig_x'), t = ch(d, 'tick'), s = d.meta.tick_s;
  return x.map((v, i) => (i ? (v - x[i - 1]) / ((t[i] - t[i - 1]) * s) : 0));
}

// Times the ground contact changes over the samples given.
export function toggles(d, idx) {
  const g = ch(d, 'ground');
  let n = 0;
  for (let k = 1; k < idx.length; k++) if (g[idx[k]] !== g[idx[k - 1]]) n++;
  return n;
}

// The occupancy grid of a snapshot: rows from the bottom, 0 empty, 1 ground, 2 grains, 3 liquid.
export function occ(d, label) {
  const s = d.snaps[label];
  if (!s) return null;
  const a = new Uint8Array(s.occ.length);
  for (let i = 0; i < a.length; i++) a[i] = s.occ.charCodeAt(i) - 48;
  return a;
}

export function countKind(grid, kind) {
  let n = 0;
  for (const v of grid) if (v === kind) n++;
  return n;
}

// Particles of a snapshot as [x, y, vx, vy, material].
export function parts(d, label) {
  const c = d.snaps[label]?.copy ?? [];
  const out = [];
  for (let i = 0; i + 4 < c.length; i += 5) out.push([c[i], c[i + 1], c[i + 2], c[i + 3], c[i + 4]]);
  return out;
}

export const matId = (d, name) => d.meta.materials.find((m) => m.name === name)?.id;
export const family = (d, id) => d.meta.materials.find((m) => m.id === id)?.family;

// Ground taken between two snapshots inside a rectangle: the crater's pixels, its shape and a mask for the page.
// Circularity is 4 pi A / P^2 with P the 4-connected boundary length (a pixel disc reads about 0.7); depth is from
// the surface over the crater's middle to its lowest pixel, width its span; `largest` the share of the area in the
// biggest connected piece (a bowl is one piece, fragment tracks are many).
export function crater(d, before, after, [x0, y0, x1, y1]) {
  const a = occ(d, before), b = occ(d, after), W = d.meta.W, H = d.meta.H;
  if (!a || !b) return null;
  x0 = Math.max(0, Math.floor(x0)); y0 = Math.max(0, Math.floor(y0)); x1 = Math.min(W, Math.ceil(x1)); y1 = Math.min(H, Math.ceil(y1));
  const gone = new Uint8Array(W * H);
  let area = 0, lo = Infinity, cx0 = Infinity, cx1 = -Infinity, cy1 = -Infinity;
  for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) {
    const i = y * W + x;
    if (a[i] === 1 && b[i] !== 1) { gone[i] = 1; area++; lo = Math.min(lo, y); cx0 = Math.min(cx0, x); cx1 = Math.max(cx1, x); cy1 = Math.max(cy1, y); }
  }
  if (!area) return { area_px: 0, area_m2: 0, circularity: null, depth_width: null, pieces: 0, largest: null, mask: null };
  let per = 0;
  for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) {
    if (!gone[y * W + x]) continue;
    for (const [i, j] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) { const u = x + i, v = y + j; if (u < 0 || v < 0 || u >= W || v >= H || !gone[v * W + u]) per++; }
  }
  // Connected pieces, 8-connected.
  const seen = new Uint8Array(W * H);
  const sizes = [];
  let big = null;
  for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) {
    const s0 = y * W + x;
    if (!gone[s0] || seen[s0]) continue;
    let n = 0; const stack = [s0]; seen[s0] = 1;
    const bb = [x, y, x, y];
    while (stack.length) {
      const k = stack.pop(); n++;
      const kx = k % W, ky = (k - kx) / W;
      bb[0] = Math.min(bb[0], kx); bb[1] = Math.min(bb[1], ky); bb[2] = Math.max(bb[2], kx); bb[3] = Math.max(bb[3], ky);
      for (let j = -1; j <= 1; j++) for (let i = -1; i <= 1; i++) {
        const u = kx + i, v = ky + j, q = v * W + u;
        if (u >= 0 && v >= 0 && u < W && v < H && gone[q] && !seen[q]) { seen[q] = 1; stack.push(q); }
      }
    }
    sizes.push(n);
    if (!big || n > big.n) big = { n, bb };
  }
  const mid = Math.round((cx0 + cx1) / 2);
  let top = cy1;
  for (let y = H - 1; y >= 0; y--) if (a[y * W + mid] === 1) { top = y; break; }
  const width = cx1 - cx0 + 1, depth = Math.max(0, top - lo + 1);
  let mask = '';
  for (let y = cy1; y >= lo; y--) for (let x = cx0; x <= cx1; x++) mask += gone[y * W + x] ? '1' : '0';
  const px2 = d.meta.pixel_m ** 2;
  return {
    area_px: area, area_m2: area * px2, perimeter_px: per, circularity: (4 * Math.PI * area) / (per * per),
    width_px: width, depth_px: depth, depth_width: depth / width, pieces: sizes.length, largest: max(sizes) / area,
    bowl: bowl(a, W, big),
    mask: { x0: cx0, y0: lo, w: width, h: cy1 - lo + 1, bits: mask },
  };
}

// The biggest connected piece of a crater, as a player reads the hole: its width, and its depth from the old surface
// over its middle down to its lowest pixel.
function bowl(a, W, big) {
  const [x0, y0, x1, y1] = big.bb, mid = Math.round((x0 + x1) / 2);
  let top = y1;
  for (let y = y1 + 64; y >= y0; y--) if (a[y * W + mid] === 1) { top = y; break; }
  const width = x1 - x0 + 1, depth = Math.max(0, top - y0 + 1);
  return { width_px: width, depth_px: depth, depth_width: depth / width, area_px: big.n };
}

// The first tick from which the region stays still to the end: top speed under `vmax` and fewer than `moving`
// particles over the still speed. Seconds after `from` (a play tick), or null when it never does.
export function settle(d, region, from, vmax, moving) {
  const r = d.regions[region];
  if (!r) return null;
  let quiet = null;
  for (let k = 0; k < r.vmax.length; k++) {
    const i = r.from + k, t = d.channels.tick[i] - d.meta.from;
    if (t < from) continue;
    if (r.vmax[k] < vmax && r.moving[k] < moving) quiet ??= t;
    else quiet = null;
  }
  return quiet === null ? null : (quiet - from) * d.meta.tick_s;
}

// The run's guard: what could take the machine down, kept apart from the quality bands (docs/learnings/gpu-hangs.md).
// The engine's own top speed (an asynchronous reduction, a tick early or late) at its peak, the longest run of ticks
// over the viewer's 30 m/s pause speed, and substeps. The copy's top speed is beside it for reference.
export function guard(d) {
  const v = ch(d, 'vmax');
  let run = 0, longest = 0;
  for (const s of v) { run = s > 30 ? run + 1 : 0; longest = Math.max(longest, run); }
  return {
    speed_peak_m_s: max(v), fast_s: longest * d.meta.tick_s, substeps_peak: max(ch(d, 'substeps')),
    copy_vmax_peak: max(ch(d, 'copy_vmax')), ms_tick_p90: quantile(ch(d, 'ms'), 0.9),
  };
}

// Mass accounted between two snapshots: ground pixels lost against particles gained, each broken pixel being one
// particle of its debris. The error is what neither side holds (dust, refused, left through the top).
export function mass(d, before, after) {
  const a = occ(d, before), b = occ(d, after);
  const ia = at(d, d.snaps[before].tick), ib = at(d, d.snaps[after].tick);
  const g0 = countKind(a, 1), g1 = countKind(b, 1), p0 = ch(d, 'particles')[ia], p1 = ch(d, 'particles')[ib];
  const broken = g0 - g1, err = g0 + p0 - (g1 + p1);
  return { broken_px: broken, gained: p1 - p0, error_px: err, error_share: broken > 0 ? Math.abs(err) / broken : Math.abs(err) };
}

// Chip events after a tick: count and ejection speeds, m/s, as the engine launched them.
// Only chips born inside `rect` [x0, y0, x1, y1] when given: a grenade's fragments break things far off too.
export function ejecta(d, fromTick, rect) {
  const inside = (e) => !rect || (e.x >= rect[0] && e.x < rect[2] && e.y >= rect[1] && e.y < rect[3]);
  const c = d.events.chips.filter((e) => e.tick >= fromTick && inside(e));
  const v = c.map((e) => Math.hypot(e.vx, e.vy));
  return { count: c.length, p50: quantile(v, 0.5), p90: quantile(v, 0.9), max: v.length ? max(v) : null, speeds: v };
}

// The loose matter gained within `r` px of (x, y) between two snapshots over the chips born within it after
// `fromTick`: the share of what broke there that came down there (debris fragments broke far off is not counted).
export function landedWithin(d, before, after, [x, y], r, fromTick) {
  const grains = (lab) => parts(d, lab).filter((p) => family(d, p[4]) === 'granular');
  const near = (ps) => ps.filter((p) => Math.hypot(p[0] - x, p[1] - y) <= r).length;
  const born = d.events.chips.filter((e) => e.tick >= fromTick && Math.hypot(e.x - x, e.y - y) <= r).length;
  return born > 0 ? (near(grains(after)) - near(grains(before))) / born : null;
}

// A series cut to at most n points by taking every k-th, for the page's plots.
export function thin(a, n = 300) {
  if (!a || a.length <= n) return a;
  const k = Math.ceil(a.length / n);
  return a.filter((_, i) => i % k === 0);
}

// Plot helpers for the page: seconds of play on x.
export const sec = (d, ticks) => ticks * d.meta.tick_s;
export const tplay = (d) => d.channels.tick.map((t) => sec(d, t - d.meta.from));
export const plot = (d, label, unit, y, x = tplay(d)) => ({ label, unit, x: thin(x), y: thin(y) });
export const regionPlot = (d, k, f) => {
  const r = d.regions[k];
  return r ? plot(d, `${k} ${f}`, f === 'vmax' ? 'm/s' : '', r[f], tplay(d).slice(r.from)) : null;
};
// The film's changed pixels a frame: what visibly moves in the region.
export const filmPlot = (d, k) => {
  const r = d.regions[k];
  return r?.film ? plot(d, `${k} pixels changed`, '/frame', r.film.count, tplay(d).slice(r.from)) : null;
};
