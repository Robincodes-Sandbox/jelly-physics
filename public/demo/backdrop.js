// The demo's backdrop (pixel-game-4#13): a grey, quiet scene behind the engine's canvas, which draws its air clear
// (`view.clear_air`). Fog rising in value toward a low horizon, monoliths at three distances, soft and pale far off,
// hard and dark near; behind the ground a dark back wall, so a crater shows earth rather than sky. Depth is by value
// alone. Every layer is built once, a pixel a world pixel, from a fixed seed, dithered so the gradients do not band;
// each frame only composes the cached layers, and only when the camera has moved or the fog's slow drift is due.
// Reads the level's shape and the camera, decides nothing about the game (G8).
// POTENTIAL: layers keyed to a level's biome; a far light that swings with the hour of a long round.

const SEED = 13;
// Layer pixels beyond the frame on every side, room for the parallax before the camera moves far.
const MARGIN = 96;
// The fog's drift in world px a second, and how often a drifting backdrop is composed again.
const DRIFT = [0.18, 0.31];
const DRIFT_EVERY_MS = 100;

function mulberry(a) {
  return () => { a = (a + 0x6d2b79f5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
}
const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
const smooth = (a, b, v) => { const t = clamp((v - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };
// Interleaved gradient noise: an even, patternless dither for one 8-bit step.
const ign = (x, y) => { const f = 0.06711056 * x + 0.00583715 * y; return (52.9829189 * (f - Math.floor(f))) % 1; };

// A periodic 1D value noise of `n` knots, for fog wisps that wrap as they drift.
function wisp(rand, n) {
  const k = Array.from({ length: n }, rand);
  return (u) => { const x = ((u % n) + n) % n, i = Math.floor(x), f = x - i, s = f * f * (3 - 2 * f); return k[i] * (1 - s) + k[(i + 1) % n] * s; };
}

// Signed distance from (px, py) to a polygon, negative inside.
function sdPoly(v, px, py) {
  let d = (px - v[0][0]) ** 2 + (py - v[0][1]) ** 2, s = 1;
  for (let i = 0, j = v.length - 1; i < v.length; j = i, i++) {
    const ex = v[j][0] - v[i][0], ey = v[j][1] - v[i][1], wx = px - v[i][0], wy = py - v[i][1];
    const h = clamp((wx * ex + wy * ey) / (ex * ex + ey * ey), 0, 1);
    d = Math.min(d, (wx - ex * h) ** 2 + (wy - ey * h) ** 2);
    const c1 = py >= v[i][1], c2 = py < v[j][1], c3 = ex * wy > ey * wx;
    if ((c1 && c2 && c3) || (!c1 && !c2 && !c3)) s = -s;
  }
  return s * Math.sqrt(d);
}

// A monolith's outline, world px, y up, from its base centre: a slab that may lean, its top flat, cut at a slant,
// or broken off in a jagged line.
function outline(m, rand) {
  const { x, y, w, h, lean = 0, top = 'flat' } = m;
  const l = x - w / 2, r = x + w / 2;
  // The foot runs on below the base, into the fog and behind the ground, so no edge of it shows.
  const v = [[l - lean * 0.3, y - h * 0.3], [r - lean * 0.3, y - h * 0.3]];
  // Weathering: a chip or two out of the right edge, a V a pixel or two deep.
  for (let k = 0; k < (m.chips ?? 0); k++) {
    const f = 0.25 + 0.5 * ((k + rand()) / m.chips), d = 1 + rand() * 1.5;
    const ex = r + lean * f, ey = y + h * f * 0.7;
    v.push([ex, ey - 2], [ex - d, ey], [ex, ey + 1.5]);
  }
  if (top === 'flat') v.push([r + lean, y + h], [l + lean, y + h]);
  else if (top === 'slant') v.push([r + lean, y + h * 0.9], [l + lean, y + h]);
  else {
    // Broken: the right shoulder lower, a few teeth across, the left standing tallest.
    const steps = 4, hi = y + h, lo = y + h * 0.72;
    v.push([r + lean * 0.72, lo]);
    for (let k = steps - 1; k >= 1; k--) {
      const u = k / steps, ty = lo + (hi - lo) * (1 - u) * (0.55 + 0.45 * rand()) + (k % 2 ? -h * 0.05 : h * 0.03);
      v.push([l + w * u + lean * (ty - y) / h, ty]);
    }
    v.push([l + lean, hi]);
  }
  return v;
}

export function backdrop(canvas, { W, H, scale, level, still = false }) {
  canvas.width = W; canvas.height = H;
  canvas.style.width = `${W * scale}px`; canvas.style.height = `${H * scale}px`;
  const out = canvas.getContext('2d');
  const LW = W + 2 * MARGIN, LH = H + 2 * MARGIN;
  const hz = H * 0.42;
  const rand = mulberry(SEED);

  // The fog's value at height y: dark overhead, brightest at the horizon, a lit patch low on one side.
  const glow = [W * 0.64, hz + 6];
  const fog = (x, y) => {
    const up = clamp((y - hz) / (H - hz), 0, 1), down = clamp((hz - y) / hz, 0, 1);
    const g = Math.exp(-(((x - glow[0]) / (W * 0.28)) ** 2) - (((y - glow[1]) / (H * 0.16)) ** 2));
    const edge = Math.abs(x / W - 0.5) * 2;
    return 0.47 - 0.31 * up ** 0.62 - 0.1 * down + 0.07 * g - 0.06 * edge ** 2.2 * (0.4 + up);
  };

  function layer(paint) {
    const c = document.createElement('canvas');
    c.width = LW; c.height = LH;
    const g = c.getContext('2d'), img = g.createImageData(LW, LH), d = img.data;
    for (let r = 0; r < LH; r++) {
      for (let q = 0; q < LW; q++) {
        // The one conversion (G10): a layer's column and row from the top to world px, y up.
        const x = q - MARGIN, y = LH - 1 - r - MARGIN;
        const p = paint(x, y);
        if (!p) continue;
        const [v, a, tint = 0] = p;
        const n = (ign(q, r) - 0.5) * 2.2 / 255 + (rand() - 0.5) * 0.045 * v;
        const k = (r * LW + q) * 4, av = clamp(a, 0, 1);
        d[k] = clamp((v + n + tint) * 255, 0, 255);
        d[k + 1] = clamp((v + n) * 255, 0, 255);
        d[k + 2] = clamp((v + n - tint * 0.6) * 255 + 1, 0, 255);
        d[k + 3] = clamp(av * 255 + (ign(r, q) - 0.5) * (av > 0 && av < 1 ? 1.6 : 0), 0, 255);
      }
    }
    g.putImageData(img, 0, 0);
    return c;
  }

  // Monoliths at one distance: value, softness of the edge in px, how far their bases sink into the ground fog.
  function stones(list, { value, soft, fade, rim = 0 }) {
    const shapes = list.map((m) => {
      const s = { ...m, w: m.w * (0.92 + 0.16 * rand()), h: m.h * (0.92 + 0.16 * rand()) };
      const v = outline(s, rand);
      const xs = v.map((p) => p[0]), ys = v.map((p) => p[1]);
      return { v, base: s.y, h: s.h, box: [Math.min(...xs) - soft - 2, Math.min(...ys) - soft - 2, Math.max(...xs) + soft + 2, Math.max(...ys) + soft + 2] };
    });
    return layer((x, y) => {
      for (const s of shapes) {
        const [x0, y0, x1, y1] = s.box;
        if (x < x0 || x > x1 || y < y0 || y > y1) continue;
        const dist = sdPoly(s.v, x + 0.5, y + 0.5);
        const a = soft > 0 ? 1 - smooth(-soft, soft, dist) : dist < 0 ? 1 : 0;
        if (a <= 0) continue;
        // The base dissolves into the fog; near ones catch a line of the far light down their lit side.
        const sink = Math.exp(-Math.max(0, y - s.base) / fade);
        let v = value + (fog(x, y) - value) * sink * 0.85;
        if (rim && dist > -1.2 && (x - (s.box[0] + s.box[2]) / 2) * (glow[0] - x) > 0) v += rim * (1 - sink);
        return [v, a];
      }
      return null;
    });
  }

  // Fog in front of a distance: a band about the horizon, broken into slow wisps along x. Built one period wide
  // (LW), so a drift wraps.
  function veil({ y0, thick, alpha, knots }) {
    const n = wisp(rand, knots), m = wisp(rand, knots * 3);
    return layer((x, y) => {
      const u = (x + MARGIN) / LW;
      const band = Math.exp(-(((y - y0) / thick) ** 2));
      const a = alpha * band * (0.2 + 0.65 * n(u * knots) + 0.3 * m(u * knots * 3));
      return a > 0.004 ? [fog(x, y) + 0.04, a] : null;
    });
  }

  const sky = layer((x, y) => [fog(x, y), 1]);
  const ground = hz - 4;
  const far = stones([
    { x: W * 0.1, y: ground, w: 7, h: 52 },
    { x: W * 0.445, y: ground, w: 4, h: 46, lean: 1 },
    { x: W * 0.475, y: ground, w: 3, h: 29 },
    { x: W * 0.83, y: ground, w: 19, h: 22, top: 'slant' },
  ], { value: 0.31, soft: 1.3, fade: 7 });
  const mid = stones([
    { x: W * 0.35, y: ground - 10, w: 13, h: 92, lean: -10, chips: 1 },
    { x: W * 0.69, y: ground - 10, w: 27, h: 54, top: 'broken' },
  ], { value: 0.2, soft: 0.6, fade: 14 });
  const near = stones([
    { x: W * 0.07, y: ground - 30, w: 24, h: 178, lean: -4, top: 'slant', chips: 2 },
    { x: W * 0.955, y: ground - 30, w: 23, h: 128, top: 'broken', chips: 1 },
  ], { value: 0.085, soft: 0, fade: 30, rim: 0.05 });
  const veils = [
    veil({ y0: ground + 2, thick: 13, alpha: 0.55, knots: 7 }),
    veil({ y0: ground - 8, thick: 20, alpha: 0.4, knots: 5 }),
  ];
  // The back wall behind the level's ground and inside the bunker: what a hole in the matter shows.
  const [bx, by, bw, bh] = level.bunker;
  const wall = wisp(rand, 23);
  const earth = layer((x, y) => {
    const inside = x >= bx + 2 && x < bx + bw - 2 && y >= by && y < by + bh - 2;
    const below = y < level.top(clamp(Math.round(x), 0, W - 1)) - 2;
    if (!inside && !below) return null;
    const strata = 0.012 * Math.sin(y * 0.55 + 3 * wall((x / W) * 23 + y * 0.02)) + 0.008 * wall(y * 0.31);
    return [0.07 + strata - 0.025 * (1 - y / H) + (inside ? 0.02 : 0), 1, inside ? 0 : 0.01];
  });
  // Back to front, each with its parallax: the share of the camera's travel it moves.
  const stack = [[sky, 0.02], [far, 0.08], [veils[0], 0.14, 0], [mid, 0.22], [veils[1], 0.32, 1], [near, 0.45], [earth, 1]];

  let last = '';
  return {
    // Composes the layers for the camera's offset in world px; `ms` the page's clock, for the drift.
    frame(cam, ms) {
      const tick = still ? 0 : Math.floor(ms / DRIFT_EVERY_MS);
      const key = `${cam.x.toFixed(2)},${cam.y.toFixed(2)},${tick}`;
      if (key === last) return;
      last = key;
      const s = (tick * DRIFT_EVERY_MS) / 1000;
      out.clearRect(0, 0, W, H);
      for (const [c, par, drift] of stack) {
        // Screen column cx shows the layer at world x = cx + cam.x par, row cr at world y = H - 1 - cr + cam.y par.
        const dx = -(cam.x * par + MARGIN), dy = cam.y * par - MARGIN;
        if (drift === undefined) { out.drawImage(c, dx, dy); continue; }
        const shift = ((s * DRIFT[drift]) % LW + LW) % LW;
        out.drawImage(c, dx + shift, dy);
        out.drawImage(c, dx + shift - LW, dy);
      }
    },
  };
}
