// What a player would see move, from a region's film (public/demo/record.js): the occupancy kind of every pixel, a
// frame a tick. A pixel that changes kind between frames is a pixel that changes on screen; a grain that jiggles
// inside its pixel is invisible and is not counted. Heights are in px over the surface the film opened on, rows
// counted from the region's bottom. Nothing here judges; scenarios.mjs turns these into measures.

export const EMPTY = 0, GROUND = 1, GRAINS = 2, LIQUID = 3;

// The film lags the screen by two frames: the page reads the particles back from the GPU a frame or two after it
// draws them (measured by the audit, which finds the film's changes on screen two frames earlier).
export const LAG = 2;

// What is drawn, from what is occupied: liquid is drawn as a body, so a gap of up to `GAP` empty pixels with liquid
// on both sides, down a column or along a row, is drawn as water. Grains and ground are drawn a pixel each.
export const GAP = 3;
function fill(g, out, n, at, step) {
  let i = 0;
  while (i < n) {
    if (g[at(i)] !== EMPTY) { i++; continue; }
    let j = i;
    while (j + 1 < n && g[at(j + 1)] === EMPTY) j++;
    if (j - i < GAP && i > 0 && j + 1 < n && g[at(i - 1)] === LIQUID && g[at(j + 1)] === LIQUID) for (let q = i; q <= j; q++) out[at(q)] = LIQUID;
    i = j + 1;
  }
}
function drawn(g, w, h) {
  const out = g.slice();
  for (let x = 0; x < w; x++) fill(g, out, h, (y) => y * w + x);
  for (let y = 0; y < h; y++) fill(g, out, w, (x) => y * w + x);
  return out;
}

// The film of region `k`, or null: its rect, size, play tick per frame (the readback lag taken off), the pixels that
// change on screen per frame, and a replay of the frames as drawn.
export function film(d, k) {
  const r = d.regions[k], f = r?.film;
  if (!f) return null;
  const [x0, y0, x1, y1] = f.rect, w = x1 - x0, h = y1 - y0;
  const ticks = f.count.map((_, j) => d.channels.tick[r.from + j] - d.meta.from - LAG);
  const raw = new Uint8Array(w * h);
  for (let i = 0; i < raw.length; i++) raw[i] = f.first.charCodeAt(i) - 48;
  const first = drawn(raw, w, h);
  // Calls `fn(grid, j, changed)` for every frame j in order; `grid` is reused, copy it to keep it.
  function replay(fn) {
    const g = raw.slice();
    let at = 0, prev = first;
    for (let j = 0; j < f.count.length; j++) {
      const n = f.count[j];
      for (let q = 0; q < n; q++) g[f.idx[at + q]] = f.val[at + q];
      at += n;
      const s = drawn(g, w, h);
      let c = 0;
      for (let i = 0; i < s.length; i++) if (s[i] !== prev[i]) c++;
      prev = s;
      if (fn(s, j, j ? c : 0) === false) return;
    }
  }
  const count = [];
  replay((_, j, c) => { count.push(c); });
  // The grid at the first frame at or after play tick t.
  function grid(t) {
    let out = null;
    replay((g, j) => { if (ticks[j] >= t) { out = g.slice(); return false; } return true; });
    return out;
  }
  return { rect: f.rect, w, h, ticks, count, first, replay, grid };
}

// The highest row holding anything of `kinds` in each column, or -1.
export function tops(g, w, h, kinds = [GROUND, GRAINS, LIQUID]) {
  const t = new Int16Array(w).fill(-1);
  for (let x = 0; x < w; x++) for (let y = h - 1; y >= 0; y--) if (kinds.includes(g[y * w + x])) { t[x] = y; break; }
  return t;
}

// Pixels changed per second over [t0, t1) play ticks.
export function changeRate(fm, t0, t1) {
  let n = 0, frames = 0;
  fm.ticks.forEach((t, j) => { if (t >= t0 && t < t1 && j > 0) { n += fm.count[j]; frames++; } });
  return frames ? n / (frames / 60) : null;
}

// Seconds from play tick t0 until the picture stops moving: the start of the run of frames, lasting to the end of the
// film, in which no more than `quiet` pixels change a frame. Null when the last frame still moves or the quiet run is
// shorter than `hold` ticks (the film ended before the matter settled).
export function stillAfter(fm, t0, { quiet = 2, hold = 30 } = {}) {
  let start = null;
  for (let j = 1; j < fm.count.length; j++) {
    if (fm.ticks[j] < t0) continue;
    if (fm.count[j] <= quiet) start ??= fm.ticks[j]; else start = null;
  }
  if (start === null || fm.ticks.at(-1) - start < hold) return null;
  return (start - t0) / 60;
}

// Changed pixels per frame over a window, for the page's plots and the audit's comparison.
export function changes(fm, t0, t1) {
  const out = [];
  fm.ticks.forEach((t, j) => { if (t >= t0 && t < t1) out.push(fm.count[j]); });
  return out;
}

// Loose matter in flight after play tick t0: in each frame, the grain or liquid pixels standing more than `gap` px over
// the surface the matter finally comes to rest on (the last frame's tops, debris heaps included), and how high the
// `k`-th highest of them is over the surface the film opened on. A single pixel can be a one-frame glitch; the k-th
// is what reads as a throw. Returns the peak height, px, the frames with at least `k` pixels aloft and their span.
export function flight(fm, t0, { k = 5, gap = 2, kinds = [GRAINS] } = {}) {
  const { w, h } = fm, before = tops(fm.first, w, h);
  let last = null;
  fm.replay((g, j) => { if (j === fm.count.length - 1) last = g.slice(); });
  const rest = tops(last, w, h);
  let peak = 0, frames = 0, firstAloft = null, lastAloft = null, peakAloft = 0;
  fm.replay((g, j) => {
    if (fm.ticks[j] < t0) return;
    const hs = [];
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
      if (!kinds.includes(g[y * w + x]) || y <= rest[x] + gap) continue;
      hs.push(y - Math.max(before[x], 0));
    }
    if (hs.length < k) return;
    hs.sort((a, b) => b - a);
    peak = Math.max(peak, hs[k - 1]); frames++; peakAloft = Math.max(peakAloft, hs.length);
    firstAloft ??= fm.ticks[j]; lastAloft = fm.ticks[j];
  });
  return { peak_px: peak, frames, aloft_peak: peakAloft, span: firstAloft === null ? 0 : lastAloft - firstAloft + 1 };
}

// Liquid over the surface it opened on: the k-th highest liquid pixel over the starting surface of its column, peak
// over the frames after t0, px. Only columns that held liquid at the start count, so the bank does not.
export function splash(fm, t0, { k = 3 } = {}) {
  const { w, h } = fm, s0 = tops(fm.first, w, h, [LIQUID]);
  let peak = 0;
  fm.replay((g, j) => {
    if (fm.ticks[j] < t0) return;
    const hs = [];
    for (let x = 0; x < w; x++) {
      if (s0[x] < 0) continue;
      for (let y = h - 1; y > s0[x]; y--) if (g[y * w + x] === LIQUID) { hs.push(y - s0[x]); break; }
    }
    if (hs.length < k) return;
    hs.sort((a, b) => b - a);
    peak = Math.max(peak, hs[k - 1]);
  });
  return peak;
}

// How far from flat a liquid surface is at a frame: the spread of the top liquid row over the columns that held liquid
// at the start, `margin` columns from either bank left out. 0 is a level pool.
export function surfaceSpread(fm, g, margin = 3) {
  const { w, h } = fm, s0 = tops(fm.first, w, h, [LIQUID]), s = tops(g, w, h, [LIQUID]);
  const cols = [...s0.keys()].filter((x) => s0[x] >= 0);
  const inner = cols.slice(margin, cols.length - margin).map((x) => s[x]).filter((y) => y >= 0);
  return inner.length ? Math.max(...inner) - Math.min(...inner) : null;
}

// Ground pixels the region lost between two play ticks, and loose matter heaped over the starting surface at the end:
// the hole and the pile a figure has to cross.
export function relief(fm, tEnd) {
  const { w, h } = fm, end = fm.grid(tEnd) ?? fm.first;
  const before = tops(fm.first, w, h), after = tops(end, w, h);
  let deepest = 0, highest = 0;
  for (let x = 0; x < w; x++) { deepest = Math.max(deepest, before[x] - after[x]); highest = Math.max(highest, after[x] - before[x]); }
  return { hole_px: deepest, heap_px: highest };
}
