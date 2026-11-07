// What every backdrop is made with (pixel-game-4#50, #177): a seeded random, the 4x4 Bayer dither, value noise in one
// and two dimensions, the layer painter (a pixel a play pixel, value-dithered) and the wind the snow and the leaves
// ride. A backdrop module's `build(W, H, m)` returns its layers back to front for a world of m metres a play pixel
// (pixel-game-4#235: 0.015 at x1 up to 15 at x1000); backdrop.js composes and moves them. Since #235 the camera, the
// air's extinction, noise in metres and an object raster are here too, so every backdrop is one place seen through one
// lens at any scale.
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
        pixel(d, (r * cw + k) * 4, k, r, p[0], p[1], p[2] ?? 0, step, colour);
      }
    }
    g.putImageData(img, 0, 0);
    return c;
  };
}
// One pixel of a layer: value dithered to `step` levels of 255, so the gradients read as pixel art, not banding; alpha
// to eighths on the transposed grid.
function pixel(d, o, k, r, v, a, t, step, colour) {
  const qv = Math.max(0, Math.round((v * 255) / step + bayer(k, r)) * step) / 255;
  const [cr, cg, cb] = colour(qv, t);
  d[o] = clamp(cr * 255, 0, 255); d[o + 1] = clamp(cg * 255, 0, 255); d[o + 2] = clamp(cb * 255, 0, 255);
  d[o + 3] = clamp(Math.round(a * 8 + bayer(r, k)) / 8, 0, 1) * 255;
}

// An object raster (#235): a layer's value, alpha and tint as arrays, for things drawn one at a time back to front
// (trees, pillars, lamps) rather than asked per pixel; `over` lays a pixel on what is there, `canvas` dithers it as
// `painter` does.
export function sheet(W, H, colour, { w = W + 2 * MARGIN, h = H + 2 * MARGIN, x0 = -MARGIN, y0 = -MARGIN } = {}) {
  const v = new Float32Array(w * h), a = new Float32Array(w * h), t = new Float32Array(w * h);
  return {
    w, h, x0, y0, v, a, t,
    over(x, y, val, al, ti) {
      const i = (x | 0) - x0, j = (y | 0) - y0;
      if (i < 0 || j < 0 || i >= w || j >= h || al <= 0) return;
      const k = j * w + i;
      if (al >= 1 || a[k] === 0) { v[k] = val; t[k] = ti; a[k] = Math.max(a[k], al); return; }
      const A = al + a[k] * (1 - al);
      v[k] = (val * al + v[k] * a[k] * (1 - al)) / A; t[k] = (ti * al + t[k] * a[k] * (1 - al)) / A; a[k] = A;
    },
    canvas(step = 2.2) {
      const c = document.createElement('canvas');
      c.width = w; c.height = h;
      const g = c.getContext('2d'), img = g.createImageData(w, h), d = img.data;
      for (let r = 0; r < h; r++) for (let k = 0; k < w; k++) { const n = r * w + k; if (a[n] > 0) pixel(d, n * 4, k, r, v[n], a[n], t[n], step, colour); }
      g.putImageData(img, 0, 0);
      return c;
    },
  };
}

// Hashed value noise in any units, not periodic, 0..1: for a world laid out in metres (#235), where a tile would
// repeat across a 6 km view. `fbm` sums `oct` octaves, each twice as fine at `gain` the weight.
export function hash(i, j, s = 0) {
  let h = Math.imul(i | 0, 0x27d4eb2d) ^ Math.imul(j | 0, 0x165667b1) ^ Math.imul(s | 0, 0x9e3779b9);
  h = Math.imul(h ^ (h >>> 15), 0x85ebca6b); h = Math.imul(h ^ (h >>> 13), 0xc2b2ae35);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}
export function vnoise(x, y, s = 0) {
  const i = Math.floor(x), j = Math.floor(y), fx = x - i, fy = y - j, sx = fx * fx * (3 - 2 * fx), sy = fy * fy * (3 - 2 * fy);
  const a = hash(i, j, s), b = hash(i + 1, j, s), c = hash(i, j + 1, s), d = hash(i + 1, j + 1, s);
  return a + (b - a) * sx + (c - a + (a - b - c + d) * sx) * sy;
}
export function fbm(x, y, s = 0, oct = 4, gain = 0.5) {
  let v = 0, amp = 1, sum = 0;
  for (let o = 0; o < oct; o++) { v += amp * vnoise(x, y, s + o * 101); sum += amp; amp *= gain; x *= 2.03; y *= 2.03; }
  return v / sum;
}

// The camera every backdrop is seen through (#235). It frames the play plane, the sandbox's W x H play pixels of m
// metres each, from a distance D0 = f m, where f is the focal length in play pixels for a 50 degree field across (a
// 39 mm lens on 35 mm film, about the eye's natural view). Lens shift, not tilt: the horizon sits on row `hor`,
// verticals stay vertical, and the eye is h = (H - hor) m above the sandbox's floor, which meets the play plane at
// the bottom row. So zooming out is the camera backing off and rising: at hor = H / 2 the eye is 1.7 m up at x1, 17 m
// at x10, 168 m at x100. World coordinates: X across from the view's middle, Y up from the sandbox's floor, Z the
// distance from the eye along the view, all metres; a backdrop's things lie beyond the play plane, Z > D0.
// The earth curves away below a long view: a drop of Z^2 / 2R, with R the earth's 6371 km over 1 - k for standard
// refraction k = 0.13 (the surveyor's coefficient; Bomford, Geodesy, 1980), so the horizon dips at altitude.
export const FOV = (50 * Math.PI) / 180;
const R_EFF = 6.371e6 / (1 - 0.13);
// The pointer's parallax: a layer at PAR_Z play-plane distances shifts PAR play px at full travel, nearer ones up to
// PAR (under MARGIN), farther ones as 1 / Z; the eye moving sideways a fixed share of the view.
export const PAR = 9.5, PAR_Z = 1.6;
// Where a ray sloping s down from the eye (radians, negative up) first reaches a plane dh below the eye (negative:
// above), over an earth that curves away beneath it, so a ray's height above the ground is h - s Z + Z^2 / 2R. Written
// to keep its digits when Z is small next to R. Infinity when it never does.
export function cross(s, dh) {
  const q = s * s - (2 * dh) / R_EFF;
  if (dh >= 0) return q < 0 || s <= 0 ? (dh === 0 ? 0 : Infinity) : (2 * dh) / (s + Math.sqrt(q));
  return s > 0 ? R_EFF * (s + Math.sqrt(q)) : (-2 * dh) / (Math.sqrt(q) - s);
}
export function camera(W, H, m, hor) {
  const f = W / 2 / Math.tan(FOV / 2), D0 = f * m, h = (H - hor) * m, cx = W / 2;
  return {
    W, H, m, f, D0, h, hor, cx,
    // Decades above x1: 0 at x1, 1 at x10, 3 at x1000; the art's continuous knob.
    u: Math.log10(m / 0.015),
    sx: (X, Z) => cx + (f * X) / Z,
    sy: (Y, Z) => hor + (f * (h - Y + (Z * Z) / (2 * R_EFF))) / Z,
    X: (x, Z) => ((x - cx) * Z) / f,
    // Where row y's ray first reaches height Y, curvature included, or Infinity if it never does: down to a plane
    // below the eye, or up to one above it. Written to keep its digits when Z is small next to R.
    hit(y, Y) { return cross((y - hor) / f, h - Y); },
    // The height of row y's ray at distance Z.
    Y: (y, Z) => h - ((y - hor) * Z) / f + (Z * Z) / (2 * R_EFF),
    par: (Z) => Math.min(PAR, (PAR * PAR_Z * D0) / Z),
  };
}

// The air's extinction (#235). Koschmieder (1924): a dark object's apparent contrast against the horizon sky falls as
// exp(-sigma d), and the meteorological visibility V is the distance where it reaches the eye's 2 % threshold, so
// sigma = ln 50 / V = 3.912 / V; what is lost is made up by airlight, L = L0 T + L_air (1 - T). Mist lies low: sigma
// runs from 3.912 / V0 at and below y0 to 3.912 / V1 far above, falling off over a scale height Hs, the shape of a
// radiation fog or a dust haze that settles. `haze(...)(Z, ya, yb)` is the transmittance along a sight line of
// horizontal length Z between heights ya and yb, integrated exactly over that profile.
export const KOSCHMIEDER = 3.912;
export function haze({ V0, V1 = V0, Hs = 1, y0 = 0 }) {
  const b0 = KOSCHMIEDER / V0, b1 = KOSCHMIEDER / V1, db = b0 - b1;
  const beta = (y) => (y <= y0 ? b0 : b1 + db * Math.exp(-(y - y0) / Hs));
  const F = (y) => (y <= y0 ? b0 * (y - y0) - db * Hs : b1 * (y - y0) - db * Hs * Math.exp(-(y - y0) / Hs));
  return (Z, ya, yb) => {
    const dy = yb - ya, L = Math.hypot(Z, dy);
    const mean = Math.abs(dy) < 1e-3 ? beta(ya) : (F(yb) - F(ya)) / dy;
    return Math.exp(-L * mean);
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
