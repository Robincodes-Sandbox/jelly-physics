// The red room (#203): pleated red curtains all round, a black and cream zigzag floor running back to them, two
// standing lamps, angular lounge chairs, and three figures drawn as flat polygons, a few large faces of two or three
// tones each, no outlines: a man in a dark suit sitting upright in a chair staring out, an old man in a coat with
// one sleeve empty and pinned, and a bare sapling whose top is a knot like a brain. Seen from a little under standing eye height;
// everything on the floor is scaled by where its feet are, so the floor, the chairs and the figures share one
// perspective. Only the curtains move, a slow breath through the pleats, a quarter of their rows a frame.
// POTENTIAL: a strobe flicker of the lamps now and then; the seated man's head turning once in a long while.
import { MARGIN, mulberry, smooth, clamp, bayer, noise1, painter } from './kit.js';

const SEED = 203;
// Hues a value multiplies, by index; a fractional tint mixes neighbours. Red cloth, cream (the floor, shirts, the
// lamps' shades), skin, a cool suit grey, a brown-grey coat, the chairs' cloth, the brain's pink grey, wood.
const RED = 0, CREAM = 1, SKIN = 2, SUIT = 3, COAT = 4, CLOTH = 5, BRAIN = 6, WOOD = 7, GLOW = 8;
const HUES = [
  [1.5, 0.17, 0.13], [1.12, 1.0, 0.84], [1.3, 0.93, 0.74], [0.82, 0.88, 1.05], [1.08, 0.97, 0.82],
  [1.0, 0.86, 0.8], [1.3, 0.95, 0.97], [1.15, 0.86, 0.66], [1.45, 1.12, 0.62],
];
const colour = (v, t) => {
  const i = Math.max(0, Math.min(HUES.length - 1, Math.floor(t))), f = t - i, a = HUES[i], b = HUES[Math.min(i + 1, HUES.length - 1)];
  return a.map((c, k) => v * (c + (b[k] - c) * f));
};
// The room as shares of the view's height: the vanishing line, the curtains' foot on the floor; eye height in
// metres; the floor's focal length as a share of the width.
const ROOM = { horizon: 0.42, foot: 0.545, eye: 1.35, focal: 1.0 };
// The zigzag: depth of a band (m), the zig's period across (m) and its throw in bands.
const ZIG = { band: 1.2, period: 1.5, throw: 1.1 };
// The curtains: pleat spacing (px), the breath's amplitude (px) and periods (s), row phases.
const PLEAT = 8.5, BREATH = [0.8, 9, 5.3], PHASES = 4, LEVEL = 2.2 / 255;
// Left to right, a share of the width and the row (share of H) the feet stand on; the lamps a little farther back.
const PLACES = {
  lampL: [0.075, 0.585], chairL: [0.19, 0.625], cooper: [0.345, 0.64], tree: [0.525, 0.6],
  mike: [0.695, 0.655], chairR: [0.83, 0.615], lampR: [0.93, 0.59],
};

// Inside a polygon of [x, y] points (ray casting).
function inside(pts, x, y) {
  let r = false;
  for (let i = 0, j = pts.length - 1; i < pts.length; j = i++) {
    const [xi, yi] = pts[i], [xj, yj] = pts[j];
    if ((yi > y) !== (yj > y) && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) r = !r;
  }
  return r;
}
// Distance from (x, y) to the segment a-b.
function toSegment(x, y, ax, ay, bx, by) {
  const dx = bx - ax, dy = by - ay, l = dx * dx + dy * dy, u = l ? clamp(((x - ax) * dx + (y - ay) * dy) / l, 0, 1) : 0;
  return Math.hypot(x - ax - u * dx, y - ay - u * dy);
}
const mirror = (pts) => pts.map(([x, y]) => [-x, y]).reverse();
// A value snapped to the painter's levels, so a flat face stays one colour under its dither.
const flat = (v) => (Math.round((v * 255) / 2.2) * 2.2) / 255;

// The chair, origin at the floor under its middle, metres, y up: a raked back whose top corners flare into wings,
// flared boxy arms, a deep seat, a skirt, short splayed wooden legs. Lit from the left.
function chair() {
  const wing = [[-0.34, 0.44], [0.34, 0.44], [0.4, 0.9], [0.47, 0.98], [0.3, 0.95], [-0.3, 0.95], [-0.47, 0.98], [-0.4, 0.9]];
  return [
    { ell: [0, 0.01, 0.62, 0.075], v: 0, a: 0.6 },
    { poly: wing, v: 0.15, t: CLOTH },
    { poly: [[-0.34, 0.44], [0, 0.44], [0, 0.95], [-0.3, 0.95], [-0.47, 0.98], [-0.4, 0.9]], v: 0.2, t: CLOTH },
    { poly: [[-0.3, 0.95], [0.3, 0.95], [0.47, 0.98], [0.36, 1.01], [-0.36, 1.01], [-0.47, 0.98]], v: 0.3, t: CLOTH },
    { seg: [-0.37, 0.12, -0.44, 0], px: 0.7, v: 0.16, t: WOOD },
    { seg: [0.37, 0.12, 0.44, 0], px: 0.7, v: 0.09, t: WOOD },
    { poly: [[-0.32, 0.12], [0.32, 0.12], [0.32, 0.3], [-0.32, 0.3]], v: 0.08, t: CLOTH },
    { poly: [[-0.3, 0.42], [0.3, 0.42], [0.29, 0.52], [-0.29, 0.52]], v: 0.27, t: CLOTH },
    { poly: [[-0.3, 0.3], [0.3, 0.3], [0.3, 0.42], [-0.3, 0.42]], v: 0.13, t: CLOTH },
    { poly: [[-0.43, 0.12], [-0.3, 0.12], [-0.29, 0.6], [-0.49, 0.63]], v: 0.18, t: CLOTH },
    { poly: [[-0.5, 0.63], [-0.29, 0.6], [-0.3, 0.66], [-0.49, 0.69]], v: 0.31, t: CLOTH },
    { poly: mirror([[-0.43, 0.12], [-0.3, 0.12], [-0.29, 0.6], [-0.49, 0.63]]), v: 0.1, t: CLOTH },
    { poly: mirror([[-0.5, 0.63], [-0.29, 0.6], [-0.3, 0.66], [-0.49, 0.69]]), v: 0.22, t: CLOTH },
  ];
}

// The seated man, on the chair's seat: upright, hands flat on his knees, staring straight out. A dark suit lit on
// its left half, a pale shirt and a dark tie, the face a plane of shadow with a lit edge and a brow.
function seated() {
  const L = 0.13, R = 0.065;
  const side = (pts, l, r, t) => [{ poly: pts, v: l, t }, { poly: mirror(pts), v: r, t }];
  return [
    // Shoes, shins, the tops of the thighs coming toward us.
    ...side([[-0.2, 0], [-0.06, 0], [-0.07, 0.07], [-0.18, 0.07]], 0.05, 0.03, SUIT),
    ...side([[-0.18, 0.07], [-0.07, 0.07], [-0.07, 0.47], [-0.18, 0.47]], 0.1, 0.055, SUIT),
    ...side([[-0.19, 0.47], [-0.02, 0.47], [-0.02, 0.6], [-0.19, 0.6]], 0.17, 0.09, SUIT),
    // The jacket.
    ...side([[-0.21, 0.58], [0, 0.58], [0, 1.0], [-0.11, 1.01], [-0.23, 0.96]], L, R, SUIT),
    { poly: [[-0.065, 1.0], [0.065, 1.0], [0, 0.78]], v: 0.56, t: CREAM },
    { poly: [[-0.02, 0.99], [0.02, 0.99], [0.025, 0.8], [0, 0.76], [-0.025, 0.8]], v: 0.03, t: SUIT },
    // Arms down the sides, forearms forward to the knees, hands flat on them.
    ...side([[-0.29, 0.95], [-0.2, 0.96], [-0.19, 0.66], [-0.29, 0.66]], 0.16, 0.075, SUIT),
    ...side([[-0.3, 0.68], [-0.19, 0.68], [-0.09, 0.56], [-0.17, 0.52]], 0.12, 0.06, SUIT),
    ...side([[-0.18, 0.47], [-0.07, 0.47], [-0.07, 0.56], [-0.18, 0.57]], 0.44, 0.27, SKIN),
    // Neck, head, hair, the shadowed face.
    { poly: [[-0.04, 0.98], [0.04, 0.98], [0.04, 1.05], [-0.04, 1.05]], v: 0.2, t: SKIN },
    { poly: [[-0.045, 1.03], [0.045, 1.03], [0.09, 1.1], [0.095, 1.22], [-0.095, 1.22], [-0.09, 1.1]], v: 0.25, t: SKIN },
    { poly: [[-0.09, 1.1], [-0.095, 1.22], [-0.055, 1.22], [-0.05, 1.05], [-0.045, 1.03]], v: 0.46, t: SKIN },
    ...side([[-0.065, 1.17], [-0.02, 1.17], [-0.02, 1.195], [-0.065, 1.195]], 0.16, 0.13, SKIN),
    { poly: [[-0.1, 1.2], [-0.095, 1.27], [-0.05, 1.31], [0.06, 1.31], [0.1, 1.27], [0.1, 1.2], [0.07, 1.235], [-0.06, 1.245]], v: 0.03, t: SUIT },
  ];
}

// The one-armed man, standing: an old man's long dark coat, his right arm at his side, the left sleeve empty,
// folded up and pinned at the shoulder; grey hair at the temples only.
function oneArmed() {
  return [
    { ell: [0, 0.01, 0.4, 0.06], v: 0, a: 0.55 },
    { poly: [[-0.15, 0], [-0.03, 0], [-0.04, 0.06], [-0.14, 0.06]], v: 0.04, t: SUIT },
    { poly: [[0.03, 0], [0.15, 0], [0.14, 0.06], [0.04, 0.06]], v: 0.025, t: SUIT },
    { poly: [[-0.14, 0.06], [-0.04, 0.06], [-0.03, 0.62], [-0.15, 0.62]], v: 0.08, t: SUIT },
    { poly: [[0.04, 0.06], [0.14, 0.06], [0.15, 0.62], [0.03, 0.62]], v: 0.045, t: SUIT },
    // The coat, its two halves meeting down the front, a collar.
    { poly: [[-0.25, 0.55], [0, 0.55], [0, 1.42], [-0.12, 1.47], [-0.23, 1.43], [-0.22, 1.0]], v: 0.15, t: COAT },
    { poly: [[0, 0.55], [0.25, 0.55], [0.22, 1.0], [0.23, 1.43], [0.12, 1.47], [0, 1.42]], v: 0.08, t: COAT },
    { poly: [[-0.06, 1.47], [0.06, 1.47], [0, 1.3]], v: 0.42, t: CREAM },
    { poly: [[-0.13, 1.48], [-0.06, 1.47], [0, 1.3], [-0.05, 1.33]], v: 0.21, t: COAT },
    { poly: [[0.13, 1.48], [0.06, 1.47], [0, 1.3], [0.05, 1.33]], v: 0.11, t: COAT },
    // His right arm, on our left; the empty left sleeve on our right, folded to the chest, a pin.
    { poly: [[-0.31, 1.4], [-0.22, 1.44], [-0.2, 0.84], [-0.29, 0.83]], v: 0.18, t: COAT },
    { poly: [[-0.29, 0.83], [-0.2, 0.84], [-0.21, 0.74], [-0.28, 0.74]], v: 0.4, t: SKIN },
    { poly: [[0.22, 1.44], [0.29, 1.41], [0.27, 1.22], [0.2, 1.22]], v: 0.06, t: COAT },
    { poly: [[0.27, 1.22], [0.2, 1.22], [0.1, 1.27], [0.1, 1.33], [0.2, 1.29], [0.28, 1.26]], v: 0.13, t: COAT },
    { poly: [[0.08, 1.28], [0.12, 1.28], [0.12, 1.32], [0.08, 1.32]], v: 0.66, t: CREAM },
    // Neck, a long head, the face in shadow, grey hair at the sides and a pale scalp.
    { poly: [[-0.04, 1.45], [0.04, 1.45], [0.04, 1.52], [-0.04, 1.52]], v: 0.19, t: SKIN },
    { poly: [[-0.04, 1.5], [0.04, 1.5], [0.085, 1.57], [0.09, 1.71], [0.06, 1.77], [-0.06, 1.77], [-0.09, 1.71], [-0.085, 1.57]], v: 0.22, t: SKIN },
    { poly: [[-0.085, 1.57], [-0.09, 1.71], [-0.06, 1.77], [-0.03, 1.77], [-0.045, 1.52], [-0.04, 1.5]], v: 0.42, t: SKIN },
    { poly: [[-0.06, 1.66], [-0.02, 1.66], [-0.02, 1.68], [-0.06, 1.68]], v: 0.17, t: SKIN },
    { poly: [[0.02, 1.66], [0.06, 1.66], [0.06, 1.68], [0.02, 1.68]], v: 0.13, t: SKIN },
    { poly: [[-0.095, 1.69], [-0.07, 1.7], [-0.06, 1.75], [-0.09, 1.73]], v: 0.33, t: CREAM },
    { poly: [[0.07, 1.7], [0.095, 1.69], [0.09, 1.73], [0.06, 1.75]], v: 0.2, t: CREAM },
  ];
}

// The tree: a bare sapling, a thin trunk leaning a little, a few spindly branches, and at its top a knot like a
// brain, pink grey, folded with dark grooves, lit from the left.
function sapling(rand) {
  const groove = noise1(rand, 29);
  const top = [0.03, 1.5], rx = 0.2, ry = 0.15;
  const parts = [
    { ell: [0, 0.01, 0.3, 0.05], v: 0, a: 0.5 },
    { seg: [0, 0, 0.01, 0.7], px: 1.2, v: 0.11, t: WOOD },
    { seg: [0.01, 0.7, top[0], top[1] - 0.08], px: 0.9, v: 0.12, t: WOOD },
  ];
  // Branches: from the trunk out and up, a twig off each.
  for (const [y, dx, dy, twig] of [[0.62, -0.28, 0.42, 1], [0.86, 0.3, 0.38, -1], [1.08, -0.22, 0.3, 1], [1.22, 0.18, 0.26, 1]]) {
    const x0 = 0.01 + (top[0] - 0.01) * ((y - 0.7) / 0.72), x1 = x0 + dx, y1 = y + dy;
    parts.push({ seg: [x0, y, x1, y1], px: 0.6, v: 0.13, t: WOOD });
    parts.push({ seg: [x0 + dx * 0.55, y + dy * 0.55, x0 + dx * 0.55 + twig * 0.08, y + dy * 0.55 + 0.14], px: 0.5, v: 0.12, t: WOOD });
  }
  parts.push({
    box: [top[0] - rx - 0.04, top[1] - ry - 0.04, top[0] + rx + 0.04, top[1] + ry + 0.04],
    fn(x, y) {
      const dx = (x - top[0]) / rx, dy = (y - top[1]) / ry, a = Math.atan2(dy, dx);
      // A lumpy edge: lobes and a flattened underside.
      const r = 1 + 0.12 * Math.sin(5 * a + 1) + 0.08 * Math.sin(9 * a) - (dy < -0.5 ? 0.15 : 0);
      if (dx * dx + dy * dy > r * r) return null;
      const folds = Math.abs(Math.sin(11 * dx + 4.5 * Math.sin(8 * dy + 2 * groove(dx * 6 + 9)) + 3 * dy));
      const lit = dx < -0.25 && dy > -0.4 ? 1 : dy < -0.45 || dx > 0.45 ? -1 : 0;
      let v = lit > 0 ? 0.5 : lit < 0 ? 0.27 : 0.38;
      if (folds < 0.32) v *= 0.55;
      return [v, BRAIN];
    },
  });
  return parts;
}

// A standing lamp: a round foot, a thin stem, a tapered pleated shade lit from within.
function lamp() {
  return [
    { ell: [0, 0.01, 0.36, 0.05], v: 0, a: 0.45 },
    { ell: [0, 0.025, 0.14, 0.03], v: 0.08, t: WOOD },
    { seg: [0, 0.03, 0, 1.32], px: 0.75, v: 0.1, t: WOOD },
    {
      box: [-0.24, 1.28, 0.24, 1.66],
      fn(x, y) {
        const u = (y - 1.3) / 0.34, half = 0.22 - 0.1 * u;
        if (u < 0 || u > 1 || Math.abs(x) > half) return null;
        const pleat = Math.abs(((x / half) * 3.5 + 10) % 1 - 0.5) < 0.14;
        let v = 0.78 - 0.18 * u - 0.2 * Math.max(0, x / half);
        if (pleat) v -= 0.1;
        if (u < 0.08) v = 0.95;
        return [v, GLOW];
      },
    },
  ];
}

export function build(W, H) {
  const rand = mulberry(SEED), paint = painter(W, H, colour), LW = W + 2 * MARGIN;
  const HOR = ROOM.horizon * H, FOOT = Math.round(ROOM.foot * H), F = ROOM.focal * W, cx = W / 2;
  const ppm = (feet) => (feet - HOR) / ROOM.eye;
  const lampAt = [PLACES.lampL, PLACES.lampR].map(([u, f]) => [u * W, f * H - 1.47 * ppm(f * H)]);

  // The curtains' light: shadow under the rail, the lamps' warm pools, a band of light at head height, bounce
  // from the floor and a dark line where they meet it.
  const CH = FOOT + 4 + MARGIN;
  const light = new Float32Array(LW * CH);
  for (let j = 0; j < CH; j++) {
    const y = j - MARGIN, yn = y / H;
    for (let i = 0; i < LW; i++) {
      const x = i - MARGIN;
      let l = (0.2 + 0.8 * smooth(-0.04, 0.34, yn)) * (0.42 + 0.3 * Math.exp(-(((y - 0.4 * H) / (0.18 * H)) ** 2)));
      l *= 0.85 + 0.15 * Math.exp(-(((x - 0.45 * W) / (0.35 * W)) ** 2));
      for (const [lx, ly] of lampAt) l += 0.62 * Math.exp(-(((x - lx) / (0.085 * W)) ** 2) - (((y - ly) / (0.24 * H)) ** 2));
      l += 0.12 * smooth(FOOT - 0.12 * H, FOOT, y);
      if (y >= FOOT - 1) l *= 0.45;
      light[j * LW + i] = l;
    }
  }
  // The pleats: a phase per column whose rate wanders, so the folds are 7..11 px apart; the crests lit on the side
  // toward the nearer lamp. Shading by phase in two tables (light from the left, from the right), 256 steps.
  const wander = noise1(rand, 61), wander2 = noise1(rand, 37);
  const phase = new Float32Array(LW), rate = new Float32Array(LW), toward = new Uint8Array(LW);
  let ph = 0;
  for (let i = 0; i < LW; i++) {
    const r = (1 / PLEAT) * (0.8 + 0.45 * wander(i / 23) + 0.15 * wander2(i / 9));
    phase[i] = ph; rate[i] = r; ph += r;
    const x = i - MARGIN, near = lampAt.reduce((a, b) => (Math.abs(b[0] - x) < Math.abs(a[0] - x) ? b : a));
    toward[i] = near[0] < x ? 0 : 1;
  }
  const shade = [0, 1].map((s) => Float32Array.from({ length: 256 }, (_, k) => {
    const a = (k / 256) * 2 * Math.PI, c = Math.cos(a);
    let v = 0.22 + 0.78 * ((1 + c) / 2) ** 1.4;
    if (c < -0.82) v *= 0.45;
    v += 0.42 * smooth(0.82, 1, Math.cos(a - (s ? 0.85 : -0.85)));
    return v;
  }));
  const levels = Math.ceil(1.6 / LEVEL);
  const lut = new Uint32Array(levels + 1);
  for (let q = 0; q <= levels; q++) {
    const [r, g, b] = colour(q * LEVEL, RED).map((v) => Math.round(clamp(v, 0, 1) * 255));
    lut[q] = (255 << 24) | (b << 16) | (g << 8) | r;
  }
  // Per pixel only lookups: phases in 256ths, the shading pre-scaled into dither levels, the Bayer offsets.
  const phase256 = phase.map((p) => p * 256), shift = new Float32Array(LW);
  const [shadeL, shadeR] = shade.map((a) => a.map((v) => (v * 0.36) / LEVEL));
  const dith = Float32Array.from({ length: 16 }, (_, n) => bayer(n & 3, n >> 2));
  const cc = document.createElement('canvas');
  cc.width = LW; cc.height = CH;
  const cg = cc.getContext('2d'), img = cg.createImageData(LW, CH), px = new Uint32Array(img.data.buffer);
  let band = 0;
  const curtains = {
    c: cc, par: 0.8,
    // The breath: a slow wave along the wall, more at the hem than at the rail.
    anim(t, dt) {
      const all = !dt, r0 = all ? 0 : Math.floor((band * CH) / PHASES), r1 = all ? CH : Math.floor(((band + 1) * CH) / PHASES);
      const w1 = (2 * Math.PI * t) / BREATH[1], w2 = (2 * Math.PI * t) / BREATH[2];
      // The wave's shift of each column's phase, once a frame; a row scales it by how far down it hangs.
      for (let i = 0; i < LW; i++) shift[i] = rate[i] * (Math.sin(w1 + i * 0.045) * 0.7 + 0.3 * Math.sin(w2 - i * 0.11)) * 256;
      for (let j = r0; j < r1; j++) {
        const hang = BREATH[0] * (0.25 + 0.75 * smooth(0, FOOT, j - MARGIN)), row = j * LW, b4 = (j & 3) * 4;
        for (let i = 0; i < LW; i++) {
          const k = (phase256[i] - hang * shift[i]) & 255;
          const q = (light[row + i] * (toward[i] ? shadeR[k] : shadeL[k]) + dith[b4 + (i & 3)] + 0.5) | 0;
          px[row + i] = lut[q < 0 ? 0 : q > levels ? levels : q];
        }
      }
      cg.putImageData(img, 0, 0, 0, r0, LW, r1 - r0);
      if (!all) band = (band + 1) % PHASES;
    },
  };

  // The floor: bands across the room zigzagging, black and cream, projected from (X across, Z back) in metres.
  // Coverage from 4 x 4 samples a pixel, then the Bayer threshold picks black or cream, so far off where the bands
  // are finer than a pixel they break up into an even dither, not aliasing. Lit by the lamps, darker going back
  // and much darker toward the front, where the matter piles.
  const tri = (u) => Math.abs((((u % 1) + 1) % 1) * 2 - 1);
  const floor = paint((x, y) => {
    if (y < FOOT) return null;
    let c = 0;
    for (let sy = 0; sy < 4; sy++) {
      const d = y + (sy + 0.5) / 4 - HOR, Z = (ROOM.eye * F) / d;
      for (let sx = 0; sx < 4; sx++) {
        const X = ((x + (sx + 0.5) / 4 - cx) * ROOM.eye) / d;
        c += Math.floor(Z / ZIG.band + ZIG.throw * tri(X / ZIG.period)) & 1;
      }
    }
    const cream = c / 16 > 0.5 - bayer(x, y) * 0.95;
    let l = (0.45 + 0.55 * smooth(FOOT, FOOT + 0.14 * H, y)) * (1 - 0.92 * smooth(0.64 * H, 0.94 * H, y));
    for (const [lx] of lampAt) l += 0.5 * Math.exp(-(((x - lx) / (0.07 * W)) ** 2) - (((y - 0.6 * H) / (0.05 * H)) ** 2));
    if (y < FOOT + 2) l *= 0.55;
    const red = Math.exp(-(y - FOOT) / (0.03 * H));
    return [(cream ? 0.33 : 0.03) * l * (1 + 0.25 * red), 1, cream ? 1 - 0.45 * red : 0.35];
  });

  // A sprite: parts in metres about the feet at (u W, feet), scaled for that depth, rasterised per pixel with hard
  // edges, the last part on top; a part's alpha only for shadows on the floor.
  function sprite(parts, [u, f], par) {
    const feet = f * H, k = ppm(feet), x0 = u * W;
    let bx0 = Infinity, by0 = Infinity, bx1 = -Infinity, by1 = -Infinity;
    const grow = (x, y) => { bx0 = Math.min(bx0, x); bx1 = Math.max(bx1, x); by0 = Math.min(by0, y); by1 = Math.max(by1, y); };
    for (const p of parts) {
      if (p.poly) p.poly.forEach(([x, y]) => grow(x, y));
      if (p.seg) { grow(p.seg[0], p.seg[1]); grow(p.seg[2], p.seg[3]); }
      if (p.ell) { grow(p.ell[0] - p.ell[2], p.ell[1] - p.ell[3]); grow(p.ell[0] + p.ell[2], p.ell[1] + p.ell[3]); }
      if (p.box) { grow(p.box[0], p.box[1]); grow(p.box[2], p.box[3]); }
    }
    const sx = Math.floor(x0 + bx0 * k) - 2, sy = Math.floor(feet - by1 * k) - 2;
    const w = Math.ceil(x0 + bx1 * k) + 2 - sx, h = Math.ceil(feet - by0 * k) + 2 - sy;
    const c = paint((i, j) => {
      const X = (sx + i + 0.5 - x0) / k, Y = (feet - (sy + j + 0.5)) / k;
      for (let n = parts.length - 1; n >= 0; n--) {
        const p = parts[n];
        if (p.poly && inside(p.poly, X, Y)) return [flat(p.v), 1, p.t];
        if (p.seg && toSegment(X, Y, ...p.seg) * k <= p.px) return [flat(p.v), 1, p.t];
        if (p.fn && X >= p.box[0] && X <= p.box[2] && Y >= p.box[1] && Y <= p.box[3]) { const r = p.fn(X, Y); if (r) return [flat(r[0]), 1, r[1]]; }
        if (p.ell) {
          const e = ((X - p.ell[0]) / p.ell[2]) ** 2 + ((Y - p.ell[1]) / p.ell[3]) ** 2;
          if (e < 1) return p.a ? [0, p.a * (1 - e), 0] : [flat(p.v), 1, p.t];
        }
      }
      return null;
    }, { w, h, x0: 0, y0: 0 });
    return { c, x: sx, y: sy, par };
  }
  // Parallax by depth: the floor's at the curtains' foot to its value lower down.
  const depth = (f) => 1.2 + 2.2 * smooth(ROOM.foot, 0.75, f);

  // The near curtains, parted at both sides, tied back: deep pleats almost black, the inner edge catching light.
  const nearPleat = noise1(rand, 17);
  const near = paint((x, y) => {
    const yn = y / H, w = W * (0.022 + 0.022 * yn * yn);
    const e = x < W / 2 ? w - x : x - (W - w);
    if (e < 0) return null;
    const c = Math.cos(2 * Math.PI * (x / 6 + 0.4 * nearPleat(x / 5)));
    let v = 0.03 + 0.05 * ((1 + c) / 2) ** 2;
    if (e < 1.2) v += 0.05 * (0.4 + 0.6 * smooth(0, 0.5, yn));
    return [v * (1 - 0.6 * smooth(0.75, 1, yn)), 1, RED];
  });

  const things = [
    [lamp(), PLACES.lampL], [lamp(), PLACES.lampR], [chair(), PLACES.chairL], [chair(), PLACES.chairR],
    [sapling(rand), PLACES.tree], [[...chair(), ...seated()], PLACES.cooper], [oneArmed(), PLACES.mike],
  ].sort((a, b) => a[1][1] - b[1][1]).map(([parts, at]) => sprite(parts, at, depth(at[1])));
  return [curtains, { c: floor, par: depth(ROOM.foot + 0.06) }, ...things, { c: near, par: 9 }];
}
