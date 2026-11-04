// What every backdrop is made with (pixel-game-4#50, #177): a seeded random, the 4x4 Bayer dither, value noise in one
// and two dimensions, the layer painter (a pixel a play pixel, value-dithered) and the wind the snow and the leaves
// ride. A backdrop module's `build(W, H)` returns its layers back to front; backdrop.js composes and moves them.
//
// A layer: { c, par, drift, x, y, s, bob, anim }. `c` its canvas; `par` play px of shift at the pointer's full
// travel; `drift` play px a second, leftward, for a canvas twice as wide that wraps; `x`, `y` its top left in play
// px from the view's (default -MARGIN, so a full layer has room to shift); `s` play px a canvas px (a low-res canvas
// drawn crisp); `bob` [play px, seconds, phase] of a slow rise and fall; `anim(t, dt, pos)` redraws it a frame, `pos`
// the eased pointer in -1..1, for a layer that moves its own contents by depth.

// Play pixels of layer beyond the view on every side: room for the largest shift.
export const MARGIN = 12;

export function mulberry(a) {
  return () => { a = (a + 0x6d2b79f5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
}
export const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
export const smooth = (a, b, v) => { const t = clamp((v - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };
const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5].map((b) => (b + 0.5) / 16 - 0.5);
export const bayer = (x, y) => BAYER[(y & 3) * 4 + (x & 3)];

// A periodic 1D value noise of `n` knots over [0, n).
export function noise1(rand, n) {
  const k = Array.from({ length: n }, rand);
  return (u) => { const x = ((u % n) + n) % n, i = Math.floor(x), f = x - i, s = f * f * (3 - 2 * f); return k[i] * (1 - s) + k[(i + 1) % n] * s; };
}

// A w x h tile of fbm value noise, periodic both ways, 0..1: `cells` lattice cells across the first octave, each
// octave twice as fine at `gain` the weight. Built once; read with wrapped integer lookups.
export function tile(rand, w, h, cells, octaves = 4, gain = 0.5) {
  const out = new Float32Array(w * h);
  let amp = 1, sum = 0;
  for (let o = 0; o < octaves; o++) {
    const cx = cells << o, cy = Math.max(1, Math.round((cells * h) / w)) << o;
    const k = Float32Array.from({ length: cx * cy }, rand);
    for (let j = 0; j < h; j++) {
      const v = (j / h) * cy, j0 = Math.floor(v), fy = v - j0, sy = fy * fy * (3 - 2 * fy), r0 = j0 * cx, r1 = ((j0 + 1) % cy) * cx;
      for (let i = 0; i < w; i++) {
        const u = (i / w) * cx, i0 = Math.floor(u), fx = u - i0, sx = fx * fx * (3 - 2 * fx), i1 = (i0 + 1) % cx;
        const a = k[r0 + i0] + (k[r0 + i1] - k[r0 + i0]) * sx, b = k[r1 + i0] + (k[r1 + i1] - k[r1 + i0]) * sx;
        out[j * w + i] += amp * (a + (b - a) * sy);
      }
    }
    sum += amp; amp *= gain;
  }
  for (let i = 0; i < out.length; i++) out[i] /= sum;
  return out;
}

// The layer painter for a view of W x H play px: `colour(v, w)` gives a value's [r, g, b] 0..1 at tint w.
// `layer(paint, opts)` from paint(x, y) -> [value, alpha, tint] or null, in play px with y down from the view's top;
// `wide` repeats it twice across for drift; `step` the dither's levels of 255 in value; `w`, `h`, `x0`, `y0` a
// smaller canvas whose top left is at (x0, y0) of the view.
export function painter(W, H, colour) {
  const LW = W + 2 * MARGIN, LH = H + 2 * MARGIN;
  return function layer(paint, { wide = false, step = 2.2, w = LW, h = LH, x0 = -MARGIN, y0 = -MARGIN } = {}) {
    const cw = wide ? 2 * w : w;
    const c = document.createElement('canvas');
    c.width = cw; c.height = h;
    const g = c.getContext('2d'), img = g.createImageData(cw, h), d = img.data;
    for (let r = 0; r < h; r++) {
      for (let k = 0; k < cw; k++) {
        const p = paint((k % w) + x0, r + y0);
        if (!p) continue;
        const [v, a, t = 0] = p;
        // Dithered to `step` levels of 255 in value, so the gradients read as pixel art, not banding.
        const qv = Math.max(0, Math.round((v * 255) / step + bayer(k, r)) * step) / 255;
        const [cr, cg, cb] = colour(qv, t);
        const o = (r * cw + k) * 4;
        d[o] = clamp(cr * 255, 0, 255); d[o + 1] = clamp(cg * 255, 0, 255); d[o + 2] = clamp(cb * 255, 0, 255);
        d[o + 3] = clamp(Math.round(a * 8 + bayer(r, k)) / 8, 0, 1) * 255;
      }
    }
    g.putImageData(img, 0, 0);
    return c;
  };
}

// The wind over a view of W x H play px, in play px a second: the curl of a periodic noise potential, so the flow
// swirls without sources or sinks, two such fields sliding past each other and crossfading so the eddies change,
// a mean breeze to the right and gusts that come and go. `at(x, y, t, out)` writes [vx, vy] into `out`.
export function wind(rand, W, H, { breeze = 6, swirl = 14, gust = 10 } = {}) {
  const N = 48, M = 32, cell = Math.max(W / N, H / M) * 1.6;
  const curl = () => {
    const p = tile(rand, N, M, 3, 3, 0.55), u = new Float32Array(N * M), v = new Float32Array(N * M);
    for (let j = 0; j < M; j++) {
      for (let i = 0; i < N; i++) {
        const dy = p[((j + 1) % M) * N + i] - p[((j + M - 1) % M) * N + i], dx = p[j * N + ((i + 1) % N)] - p[j * N + ((i + N - 1) % N)];
        u[j * N + i] = dy; v[j * N + i] = -dx;
      }
    }
    // Scaled to a root mean square speed of 1, so `swirl` is a typical speed.
    let ss = 0;
    for (let i = 0; i < u.length; i++) ss += u[i] * u[i] + v[i] * v[i];
    const r = Math.sqrt(u.length / Math.max(1e-9, ss));
    for (let i = 0; i < u.length; i++) { u[i] *= r; v[i] *= r; }
    return [u, v];
  };
  const fields = [curl(), curl()], g = noise1(rand, 16);
  const sample = (f, gx, gy) => {
    const x = ((gx % N) + N) % N, y = ((gy % M) + M) % M, i0 = x | 0, j0 = y | 0, fx = x - i0, fy = y - j0;
    const i1 = (i0 + 1) % N, j1 = (j0 + 1) % M, a = j0 * N, b = j1 * N;
    return (f[a + i0] * (1 - fx) + f[a + i1] * fx) * (1 - fy) + (f[b + i0] * (1 - fx) + f[b + i1] * fx) * fy;
  };
  const k = swirl;
  return {
    gustAt: (t) => clamp((g(t * 0.07) - 0.35) * 2.2, 0, 1),
    at(x, y, t, out) {
      const m = 0.5 + 0.5 * Math.sin(t * 0.05);
      const ax = x / cell + t * 0.05, ay = y / cell + t * 0.02, bx = x / cell - t * 0.03, by = y / cell + t * 0.04;
      const gs = this.gustAt(t);
      out[0] = breeze * (1 + 1.5 * gs) + k * (sample(fields[0][0], ax, ay) * m + sample(fields[1][0], bx, by) * (1 - m)) + gust * gs;
      out[1] = k * (sample(fields[0][1], ax, ay) * m + sample(fields[1][1], bx, by) * (1 - m));
      return out;
    },
  };
}
