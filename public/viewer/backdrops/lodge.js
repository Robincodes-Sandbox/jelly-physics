// The red room (#203), seen isometrically (#213): a back corner of red velvet curtains, two walls meeting in a rounded
// fold, the chevron floor running along both walls, and along them, as in The Return's Part 2, a cone uplighter at
// each end, low club chairs whose arms are banded in wood, the white statue between them, a small table with the
// green Saturn lamp, Cooper upright in the black velvet chair beside it, the old one-armed man in a tweed jacket and
// turtleneck in the next, and the Evolution of the Arm, a bare silver tree with a ball of flesh on top, before the
// fold. Flat polygons, two or three tones a surface, no outlines. A parallel 2:1 pixel projection, no vanishing
// point: floor lines run 2 px across to 1 down, verticals stay vertical, and everything facing out is seen from 30
// degrees above, so seats and arm pads show their tops. Only the curtains move, a slow breath through the pleats,
// a quarter of their rows a frame. Robin, 6 Nov: "update the background so it's isometric ... match look of cooper,
// seats, lamps, curtains, MIKE, tree". References: docs/plans/lodge.md.
// POTENTIAL: a strobe flicker of the lamps now and then; the seated man's head turning once in a long while.
import { MARGIN, mulberry, smooth, clamp, bayer, noise1, painter } from './kit.js';

const SEED = 203;
// Hues a value multiplies, by index (integer tints, no mixing): curtain red, floor cream, skin, suit, tweed, the
// chairs' velvet, flesh, the arms' wood, lamp glow, brushed silver, marble, Saturn green, the floor's dark maroon.
const RED = 0, CREAM = 1, SKIN = 2, SUIT = 3, TWEED = 4, VELVET = 5, FLESH = 6, WOOD = 7, GLOW = 8, SILVER = 9, MARBLE = 10, GREEN = 11, MAROON = 12;
const HUES = [
  [1.5, 0.17, 0.13], [1.12, 0.99, 0.88], [1.3, 0.93, 0.74], [0.82, 0.88, 1.05], [1.18, 0.96, 0.78],
  [0.92, 1.0, 0.97], [1.45, 0.78, 0.74], [1.3, 0.86, 0.5], [1.45, 1.12, 0.62], [0.94, 0.98, 1.06],
  [1.06, 1.03, 0.97], [0.78, 1.25, 0.92], [1.5, 0.52, 0.44],
];
const colour = (v, t) => {
  const i = Math.max(0, Math.min(HUES.length - 1, Math.floor(t))), f = t - i, a = HUES[i], b = HUES[Math.min(i + 1, HUES.length - 1)];
  return a.map((c, k) => v * (c + (b[k] - c) * f));
};
// The projection: the back corner's foot as a share of H, its rounding (px), px a metre across the screen for
// something facing out, and a vertical metre against that (cos 30 degrees). Along a wall a metre is K / sqrt 2 across
// and half that down.
const ISO = { corner: 0.29, round: 7, K: 40, up: 0.866 };
// The chevrons, screen px: a band's height, and the zig's rise; its run is twice the rise, so each leg lies along a
// wall, a turn of 90 degrees on the floor.
const ZIG = { band: 5, rise: 13 };
// The curtains: pleat spacing (px), the breath's amplitude (px) and periods (s), row phases.
const PLEAT = 6.5, BREATH = [0.8, 9, 5.3], PHASES = 4, LEVEL = 2.2 / 255;
// Left to right along the walls: a share of the width, and px in front of the curtains' foot.
const PLACES = {
  lampL: [0.06, 9], chairL: [0.165, 12], table: [0.265, 10], cooper: [0.355, 13], tree: [0.5, 30],
  mike: [0.645, 13], statue: [0.75, 5], chairR: [0.845, 12], lampR: [0.94, 9],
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
const box = (x0, y0, x1, y1) => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
// A value snapped to the painter's levels, so a flat face stays one colour under its dither.
const flat = (v) => (Math.round((v * 255) / 2.2) * 2.2) / 255;

// Parts are in metres as drawn: x across, y up the screen, so a top seen from above adds height (a metre deep shows
// as 0.58 m). `poly`, `seg` (with `px` half-width in pixels), `ell` [x, y, rx, ry] (with `a`: a shadow's alpha),
// `fn` over `box` returning [v, tint] or null. The last part is on top.

// A club chair from The Return: low and wide, black velvet tufted in a grid, the seat's top lit from above, the
// arms' rounded fronts banded in three strips of wood. `cloth(x, y)` the velvet's value about its base.
function chair(cloth = () => 0) {
  const vel = (base) => (x, y) => [base + cloth(x, y), VELVET];
  const tuft = (x, y) => { const a = ((x + 0.5) / 0.14) % 1, b = ((y - 0.6) / 0.13) % 1; return (a < 0.2 && b < 0.25 ? -0.035 : 0) + cloth(x, y); };
  const arm = (s) => {
    const xs = s < 0 ? [-0.46, -0.28] : [0.28, 0.46], lit = s < 0 ? 1 : 0.6;
    return [
      // The pad along the top, going back.
      { poly: [[xs[0], 0.56], [xs[1], 0.56], [xs[1] - s * 0.01, 0.96], [xs[0] + s * 0.02, 0.98]], fn: vel(0.1 * lit + 0.03) },
      // The front: velvet with three bands of wood curving down it.
      {
        poly: [[xs[0], 0.02], [xs[1], 0.02], [xs[1], 0.58], [(xs[0] + xs[1]) / 2, 0.63], [xs[0], 0.58]],
        fn(x) {
          const u = (x - xs[0]) / (xs[1] - xs[0]), b = Math.floor(u * 7);
          return b % 2 && b < 6 ? [0.3 * lit + 0.06, WOOD] : [0.05 * lit + 0.02 + cloth(x, 0), VELVET];
        },
      },
    ];
  };
  return [
    { ell: [0, 0.02, 0.6, 0.17], a: 0.65 },
    // The back, rounded at its top corners, tufted, its top edge catching the light.
    { poly: [[-0.42, 0.55], [0.42, 0.55], [0.42, 1.06], [0.36, 1.13], [-0.36, 1.13], [-0.42, 1.06]], fn: (x, y) => [0.075 + tuft(x, y), VELVET] },
    { poly: [[-0.36, 1.09], [0.36, 1.09], [0.36, 1.13], [-0.36, 1.13]], fn: vel(0.12) },
    // The seat: its top going back, its front.
    { poly: box(-0.28, 0.42, 0.28, 0.74), fn: vel(0.12) },
    { poly: box(-0.28, 0.05, 0.28, 0.42), fn: vel(0.05) },
    { poly: box(-0.28, 0.4, 0.28, 0.44), fn: vel(0.16) },
    ...arm(-1), ...arm(1),
  ];
}

// The black chair Cooper sits in, crushed velvet with a pale bloom pattern.
function velvetChair(rand) {
  const n = noise1(rand, 23), m = noise1(rand, 31);
  const cloth = (x, y) => { const p = n(x * 9 + 3) + m(y * 11 + x * 4); return p > 1.15 ? 0.05 : p < 0.7 ? -0.02 : 0; };
  return chair(cloth).map((p, i) => (i === 1 ? { ...p, poly: [[-0.42, 0.55], [0.42, 0.55], [0.44, 1.12], [0.3, 1.24], [-0.3, 1.24], [-0.44, 1.12]] } : p));
}

// Cooper, sitting upright in it: hands flat on his knees, staring straight out. The suit lit on its left, the white
// shirt and black tie, the face pale with two shadowed eyes, dark hair parted on his right.
function cooper() {
  const side = (pts, l, r, t) => [{ poly: pts, v: l, t }, { poly: mirror(pts), v: r, t }];
  return [
    // Shoes, shins, the thighs going back from the knees.
    ...side([[-0.2, 0.02], [-0.05, 0.02], [-0.06, 0.08], [-0.19, 0.08]], 0.05, 0.03, SUIT),
    ...side([[-0.18, 0.08], [-0.07, 0.08], [-0.07, 0.48], [-0.18, 0.48]], 0.1, 0.055, SUIT),
    ...side([[-0.19, 0.48], [-0.02, 0.48], [-0.03, 0.72], [-0.18, 0.72]], 0.17, 0.095, SUIT),
    // The jacket, the shirt's V and the tie.
    ...side([[-0.22, 0.7], [0, 0.7], [0, 1.25], [-0.12, 1.27], [-0.23, 1.22]], 0.13, 0.065, SUIT),
    { poly: [[-0.07, 1.26], [0.07, 1.26], [0, 1.0]], v: 0.62, t: CREAM },
    { poly: [[-0.02, 1.25], [0.02, 1.25], [0.025, 1.03], [0, 0.98], [-0.025, 1.03]], v: 0.03, t: SUIT },
    // Arms down the sides, forearms forward to the knees, hands flat on them.
    ...side([[-0.3, 1.21], [-0.21, 1.23], [-0.2, 0.86], [-0.3, 0.86]], 0.16, 0.075, SUIT),
    ...side([[-0.3, 0.88], [-0.2, 0.88], [-0.1, 0.62], [-0.19, 0.58]], 0.12, 0.06, SUIT),
    ...side([[-0.19, 0.5], [-0.07, 0.5], [-0.07, 0.6], [-0.19, 0.61]], 0.46, 0.28, SKIN),
    // Neck, head, the lit side of the face, eyes, hair.
    { poly: box(-0.04, 1.24, 0.04, 1.31), v: 0.24, t: SKIN },
    { poly: [[-0.05, 1.29], [0.05, 1.29], [0.09, 1.36], [0.095, 1.49], [-0.095, 1.49], [-0.09, 1.36]], v: 0.32, t: SKIN },
    { poly: [[-0.09, 1.36], [-0.095, 1.49], [-0.04, 1.49], [-0.035, 1.3], [-0.05, 1.29]], v: 0.52, t: SKIN },
    ...side(box(-0.065, 1.42, -0.02, 1.445), 0.17, 0.13, SKIN),
    { poly: [[-0.1, 1.47], [-0.098, 1.54], [-0.05, 1.585], [0.06, 1.585], [0.1, 1.54], [0.1, 1.47], [0.08, 1.5], [-0.035, 1.53], [-0.06, 1.515]], v: 0.035, t: SUIT },
    { poly: [[-0.06, 1.55], [-0.035, 1.53], [0.04, 1.565], [-0.04, 1.575]], v: 0.09, t: SUIT },
  ];
}

// MIKE, Phillip Gerard as The Return has him: old, a grey-brown beard, grey hair swept back, a dark brown tweed
// jacket over a black turtleneck, sitting forward; his right hand on his knee, the left sleeve empty and pinned.
function mike(rand) {
  const fleck = noise1(rand, 41);
  const tweed = (base) => (x, y) => [base + (fleck(x * 37 + y * 53) > 0.72 ? 0.035 : 0), TWEED];
  return [
    // Black trousers: shins, thighs going back.
    { poly: [[-0.21, 0.02], [-0.05, 0.02], [-0.06, 0.08], [-0.2, 0.08]], v: 0.03, t: SUIT },
    { poly: [[0.05, 0.02], [0.21, 0.02], [0.2, 0.08], [0.06, 0.08]], v: 0.02, t: SUIT },
    { poly: box(-0.19, 0.08, -0.07, 0.48), v: 0.05, t: SUIT },
    { poly: box(0.07, 0.08, 0.19, 0.48), v: 0.035, t: SUIT },
    { poly: [[-0.2, 0.48], [-0.02, 0.48], [-0.03, 0.72], [-0.19, 0.72]], v: 0.07, t: SUIT },
    { poly: [[0.02, 0.48], [0.2, 0.48], [0.19, 0.72], [0.03, 0.72]], v: 0.045, t: SUIT },
    // The jacket, open over the turtleneck.
    { poly: [[-0.25, 0.68], [-0.02, 0.68], [-0.04, 1.23], [-0.14, 1.27], [-0.26, 1.21]], fn: tweed(0.13) },
    { poly: [[0.02, 0.68], [0.25, 0.68], [0.26, 1.21], [0.14, 1.27], [0.04, 1.23]], fn: tweed(0.075) },
    { poly: [[-0.07, 0.72], [0.07, 0.72], [0.08, 1.25], [-0.08, 1.25]], v: 0.025, t: SUIT },
    { poly: [[-0.13, 1.27], [-0.07, 1.25], [-0.03, 0.95], [-0.08, 1.0]], fn: tweed(0.19) },
    { poly: [[0.13, 1.27], [0.07, 1.25], [0.03, 0.95], [0.08, 1.0]], fn: tweed(0.11) },
    // His right arm, on our left, the hand on his knee.
    { poly: [[-0.33, 1.2], [-0.24, 1.24], [-0.22, 0.86], [-0.32, 0.84]], fn: tweed(0.15) },
    { poly: [[-0.32, 0.86], [-0.22, 0.86], [-0.12, 0.62], [-0.21, 0.58]], fn: tweed(0.12) },
    { poly: [[-0.2, 0.5], [-0.08, 0.5], [-0.08, 0.61], [-0.2, 0.62]], v: 0.42, t: SKIN },
    // The empty left sleeve, on our right: flat, folded up and pinned at the shoulder.
    { poly: [[0.24, 1.24], [0.31, 1.2], [0.29, 1.04], [0.22, 1.05]], fn: tweed(0.06) },
    { poly: [[0.29, 1.04], [0.22, 1.05], [0.16, 1.1], [0.17, 1.15], [0.27, 1.12]], fn: tweed(0.09) },
    { poly: box(0.16, 1.11, 0.19, 1.14), v: 0.6, t: SILVER },
    // The turtleneck's roll, neck, head, beard, swept back hair.
    { poly: [[-0.07, 1.24], [0.07, 1.24], [0.065, 1.31], [-0.065, 1.31]], v: 0.04, t: SUIT },
    { poly: [[-0.055, 1.3], [0.055, 1.3], [0.095, 1.38], [0.1, 1.5], [0.08, 1.56], [-0.08, 1.56], [-0.1, 1.5], [-0.095, 1.38]], v: 0.3, t: SKIN },
    { poly: [[-0.095, 1.38], [-0.1, 1.5], [-0.08, 1.56], [-0.035, 1.56], [-0.04, 1.31], [-0.055, 1.3]], v: 0.48, t: SKIN },
    { poly: [[-0.095, 1.36], [-0.06, 1.3], [0.06, 1.3], [0.095, 1.36], [0.09, 1.42], [0.04, 1.4], [-0.04, 1.4], [-0.09, 1.42]], v: 0.27, t: TWEED },
    { poly: [[-0.03, 1.39], [0.03, 1.39], [0.025, 1.405], [-0.025, 1.405]], v: 0.12, t: SKIN },
    ...[[-0.065, 1.455, -0.022], [0.022, 1.455, 0.065]].map(([a, y, b], i) => ({ poly: box(a, y, b, y + 0.022), v: i ? 0.14 : 0.19, t: SKIN })),
    { poly: [[-0.1, 1.5], [-0.105, 1.56], [-0.06, 1.61], [0.07, 1.61], [0.105, 1.56], [0.1, 1.5], [0.07, 1.555], [-0.07, 1.555]], v: 0.3, t: MARBLE },
    { poly: [[-0.06, 1.61], [0.07, 1.61], [0.04, 1.585], [-0.05, 1.59]], v: 0.42, t: MARBLE },
  ];
}

// The statue between the chairs: a white marble Venus, one arm across her breast, the other low, on a plinth.
function statue() {
  const L = 0.74, R = 0.52;
  return [
    { ell: [0, 0.02, 0.3, 0.09], a: 0.5 },
    { poly: box(-0.16, 0.02, 0.16, 0.24), v: 0.5, t: MARBLE },
    { poly: box(0.0, 0.02, 0.16, 0.24), v: 0.38, t: MARBLE },
    { poly: box(-0.16, 0.24, 0.16, 0.33), v: 0.66, t: MARBLE },
    // Legs together, a knee forward, hips, waist, shoulders.
    { poly: [[-0.09, 0.3], [-0.01, 0.3], [0.0, 0.62], [-0.02, 0.98], [-0.12, 0.98], [-0.1, 0.62]], v: L, t: MARBLE },
    { poly: [[0.01, 0.3], [0.08, 0.3], [0.1, 0.64], [0.12, 0.98], [-0.02, 0.98], [0.0, 0.62]], v: R, t: MARBLE },
    { poly: [[-0.13, 0.96], [0.13, 0.96], [0.1, 1.16], [0.13, 1.38], [-0.13, 1.38], [-0.1, 1.16]], v: L, t: MARBLE },
    { poly: [[0.02, 0.96], [0.13, 0.96], [0.1, 1.16], [0.13, 1.38], [0.03, 1.38]], v: R, t: MARBLE },
    // Her right arm (our left) bent across to the breast; the left down across the hips.
    { poly: [[-0.15, 1.37], [-0.08, 1.38], [-0.08, 1.2], [0.06, 1.26], [0.07, 1.2], [-0.12, 1.12], [-0.16, 1.2]], v: 0.62, t: MARBLE },
    { poly: [[0.12, 1.37], [0.17, 1.33], [0.15, 1.12], [0.04, 0.98], [-0.02, 0.98], [0.1, 1.14]], v: 0.46, t: MARBLE },
    // Neck, head turned a little, hair knotted up.
    { poly: box(-0.025, 1.37, 0.03, 1.43), v: 0.6, t: MARBLE },
    { ell: [0.0, 1.49, 0.065, 0.075], v: 0.7, t: MARBLE },
    { poly: [[0.0, 1.43], [0.065, 1.47], [0.06, 1.53], [0.02, 1.5]], v: 0.5, t: MARBLE },
    { ell: [-0.01, 1.565, 0.05, 0.035], v: 0.55, t: MARBLE },
  ];
}

// The small table by Cooper's chair, and on it the Saturn lamp: a green glass ball with a ring round it.
function table() {
  const ring = (front) => ({
    box: [-0.22, 0.79, 0.22, 0.91],
    fn(x, y) {
      const e = (x / 0.2) ** 2 + ((y - 0.85) / 0.05) ** 2, f = (x / 0.155) ** 2 + ((y - 0.85) / 0.032) ** 2;
      return e < 1 && f > 1 && (y < 0.85) === front ? [front ? 0.66 : 0.42, GREEN] : null;
    },
  });
  return [
    { ell: [0, 0.02, 0.3, 0.09], a: 0.55 },
    ...[-0.17, 0.17].map((x, i) => ({ seg: [x, 0.03, x * 0.8, 0.5], px: 0.6, v: i ? 0.06 : 0.1, t: WOOD })),
    ...[-0.11, 0.11].map((x, i) => ({ seg: [x, 0.2, x * 0.8, 0.6], px: 0.5, v: i ? 0.04 : 0.07, t: WOOD })),
    { poly: box(-0.21, 0.46, 0.21, 0.5), v: 0.07, t: WOOD },
    { poly: box(-0.21, 0.5, 0.21, 0.66), v: 0.12, t: WOOD },
    { poly: box(-0.025, 0.62, 0.025, 0.74), v: 0.25, t: SILVER },
    ring(false),
    {
      box: [-0.13, 0.72, 0.13, 0.98],
      fn(x, y) {
        const dx = x / 0.115, dy = (y - 0.85) / 0.115;
        if (dx * dx + dy * dy > 1) return null;
        return [dx < -0.2 && dy > -0.1 ? 0.72 : dx > 0.45 || dy < -0.55 ? 0.38 : 0.55, GREEN];
      },
    },
    ring(true),
  ];
}

// The Evolution of the Arm: a bare tree, silver grey, its thin branches fanning wide, and on top of the trunk a ball
// of flesh, pink and red, lit from the upper left.
function tree(rand) {
  const parts = [
    { ell: [0, 0.02, 0.32, 0.09], a: 0.5 },
    { seg: [0, 0, 0.0, 0.9], px: 1.3, v: 0.4, t: SILVER },
    { seg: [0.0, 0.9, 0.03, 1.9], px: 0.95, v: 0.42, t: SILVER },
  ];
  // Branches leave the trunk from 0.8 m up, alternately to each side, rising and fanning out; each splits into twigs.
  const branch = (x, y, a, len, depth) => {
    const x1 = x + Math.cos(a) * len, y1 = y + Math.sin(a) * len;
    parts.push({ seg: [x, y, x1, y1], px: depth > 1 ? 0.45 : depth ? 0.55 : 0.75, v: Math.cos(a) < 0 ? 0.44 : 0.33, t: SILVER });
    if (depth >= 3) return;
    const n = depth ? 2 : 3;
    for (let k = 0; k < n; k++) {
      const u = 0.35 + 0.6 * ((k + rand() * 0.5) / n);
      branch(x + (x1 - x) * u, y + (y1 - y) * u, a + (rand() - 0.3) * 1.1 * Math.sign(Math.cos(a) || 1), len * (0.42 + 0.2 * rand()), depth + 1);
    }
  };
  for (const [y, side, a, len] of [[0.78, -1, 0.42, 0.8], [0.98, 1, 0.36, 0.82], [1.18, -1, 0.5, 0.68], [1.36, 1, 0.55, 0.62], [1.55, -1, 0.7, 0.48], [1.7, 1, 0.8, 0.4]]) {
    const x = 0.03 * ((y - 0.9) / 1.0);
    branch(x, y, side < 0 ? Math.PI - a : a, len, 0);
  }
  const top = [0.035, 2.02], r = 0.155;
  parts.push({
    box: [top[0] - r - 0.02, top[1] - r - 0.02, top[0] + r + 0.02, top[1] + r + 0.02],
    fn(x, y) {
      const dx = (x - top[0]) / r, dy = (y - top[1]) / r, d = dx * dx + dy * dy;
      if (d > 1 + 0.08 * Math.sin(7 * Math.atan2(dy, dx))) return null;
      // A lit cap at the upper left, a dark underside, a deeper red bruise.
      let v = dx < -0.1 && dy > 0.1 ? 0.62 : dy < -0.45 || dx > 0.55 ? 0.3 : 0.46;
      if ((dx - 0.25) ** 2 + (dy + 0.05) ** 2 < 0.12) v *= 0.72;
      return [v, FLESH];
    },
  });
  return parts;
}

// A cone uplighter: a round foot, a thin brushed silver pole, a flared metal cone open at the top, and inside it the
// light, seen from above as a glowing ellipse.
function lamp() {
  return [
    { ell: [0, 0.02, 0.3, 0.09], a: 0.45 },
    { ell: [0, 0.035, 0.14, 0.045], v: 0.32, t: SILVER },
    { ell: [-0.03, 0.045, 0.08, 0.025], v: 0.55, t: SILVER },
    { seg: [0, 0.05, 0, 1.6], px: 0.7, v: 0.55, t: SILVER },
    {
      box: [-0.2, 1.56, 0.2, 1.86],
      fn(x, y) {
        const u = (y - 1.57) / 0.24;
        if (u < 0 || u > 1) return null;
        const half = 0.02 + 0.17 * u ** 1.6;
        if (Math.abs(x) > half) return null;
        return [0.66 - 0.32 * smooth(-0.6, 0.9, x / half), SILVER];
      },
    },
    { ell: [0, 1.81, 0.17, 0.05], v: 0.42, t: SILVER },
    { ell: [0, 1.812, 0.155, 0.038], v: 0.98, t: GLOW },
  ];
}

export function build(W, H) {
  const rand = mulberry(SEED), paint = painter(W, H, colour), LW = W + 2 * MARGIN;
  const cx = Math.round(W / 2), yc = Math.round(ISO.corner * H), R = ISO.round, K = ISO.K, KY = K * ISO.up;
  // The curtains' foot along the two walls, a rounded V.
  const foot = (x) => yc - R + Math.sqrt(((x - cx) / 2) ** 2 + R * R);
  const at = (name) => { const [u, out] = PLACES[name], x = Math.round(u * W); return [x, Math.round(foot(x)) + out]; };
  const lampFeet = ['lampL', 'lampR'].map(at), lampAt = lampFeet.map(([x, f]) => [x, f - 1.81 * KY]);

  // The curtains' light, wherever they show above the floor: darker high up and at the hem, the right wall a little
  // more lit than the left and the fold between them in shadow, the cone lamps' light thrown up the velvet above
  // them, bounce from the floor and a dark line at the foot. `hang` how far a point hangs, for the breath.
  const CH = Math.ceil(Math.max(foot(-MARGIN), foot(W + MARGIN))) + 4 + MARGIN;
  const light = new Float32Array(LW * CH), hang = new Float32Array(LW * CH);
  // Each row's run of columns under the floor (skipped: the floor covers it), from the V's inverse.
  const skip0 = new Int16Array(CH), skip1 = new Int16Array(CH);
  for (let j = 0; j < CH; j++) {
    const y = j - MARGIN, d = y - 3 - yc + R;
    const half = d > R ? 2 * Math.sqrt(d * d - R * R) : 0;
    skip0[j] = half ? clamp(Math.ceil(cx - half) + MARGIN, 0, LW) : 0;
    skip1[j] = half ? clamp(Math.floor(cx + half) + MARGIN + 1, 0, LW) : 0;
    for (let i = 0; i < LW; i++) {
      if (i >= skip0[j] && i < skip1[j]) continue;
      const x = i - MARGIN, h = (foot(x) - y) / KY;
      let l = (0.5 + 0.36 * Math.exp(-(((h - 2.0) / 1.7) ** 2))) * (0.72 + 0.28 * smooth(0, 1.1, h));
      l *= (0.7 + 0.3 * smooth(-2 * R, 2 * R, x - cx)) * (1 - 0.42 * Math.exp(-(((x - cx) / (1.6 * R)) ** 2)));
      for (const [lx, ly] of lampAt) if (Math.abs(x - lx) < 0.2 * W) l += 0.55 * Math.exp(-(((x - lx) / (0.06 * W)) ** 2) - (((y - ly + 0.5 * KY) / (0.22 * H)) ** 2));
      l += 0.1 * smooth(0.5, 0, h);
      if (h * KY < 1.5) l *= 0.45;
      light[j * LW + i] = l;
      hang[j * LW + i] = BREATH[0] * (0.25 + 0.75 * smooth(4, 0, h));
    }
  }
  // The pleats: a phase per column whose rate wanders, so the folds are 5..9 px apart; the crests lit on the side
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
  const run = (j, i0, i1) => {
    const row = j * LW, b4 = (j & 3) * 4;
    for (let i = i0; i < i1; i++) {
      const k = (phase256[i] - hang[row + i] * shift[i]) & 255;
      const q = (light[row + i] * (toward[i] ? shadeR[k] : shadeL[k]) + dith[b4 + (i & 3)] + 0.5) | 0;
      px[row + i] = lut[q < 0 ? 0 : q > levels ? levels : q];
    }
  };
  const curtains = {
    c: cc, par: 0.8,
    // The breath: a slow wave along the walls, more at the hem than up high.
    anim(t, dt) {
      const all = !dt, r0 = all ? 0 : Math.floor((band * CH) / PHASES), r1 = all ? CH : Math.floor(((band + 1) * CH) / PHASES);
      const w1 = (2 * Math.PI * t) / BREATH[1], w2 = (2 * Math.PI * t) / BREATH[2];
      for (let i = 0; i < LW; i++) shift[i] = rate[i] * (Math.sin(w1 + i * 0.045) * 0.7 + 0.3 * Math.sin(w2 - i * 0.11)) * 256;
      for (let j = r0; j < r1; j++) {
        if (skip1[j] > skip0[j]) { run(j, 0, skip0[j]); run(j, skip1[j], LW); } else run(j, 0, LW);
      }
      cg.putImageData(img, 0, 0, 0, r0, LW, r1 - r0);
      if (!all) band = (band + 1) % PHASES;
    },
  };

  // The floor: maroon and cream bands zigzagging along both walls, each leg 2 px across to 1 down, so a turn is a
  // right angle on the floor. Lit by the lamps at their feet, a red bounce under the curtains, and much darker toward
  // the front, where the matter piles.
  const tri = (u) => Math.abs((((u % 1) + 1) % 1) * 2 - 1);
  const floor = paint((x, y) => {
    const f = foot(x + 0.5);
    if (y + 0.5 < f) return null;
    const z = y + 0.5 - ZIG.rise * tri((x + 0.5 - cx) / (4 * ZIG.rise));
    const cream = Math.floor(z / ZIG.band) & 1;
    let l = (0.82 + 0.18 * smooth(f, f + 0.1 * H, y)) * (1 - 0.9 * smooth(0.6 * H, 0.97 * H, y));
    for (const [lx, ly] of lampFeet) if (Math.abs(x - lx) < 0.2 * W) l += 0.3 * Math.exp(-(((x - lx) / (0.07 * W)) ** 2) - (((y - ly) / (0.035 * W)) ** 2));
    if (y < f + 1) l *= 0.5;
    const red = Math.exp(-(y - f) / 5);
    return cream ? [0.43 * l * (1 - 0.3 * red), 1, CREAM] : [0.095 * l * (1 + 0.6 * red), 1, MAROON];
  });

  // A sprite: parts in metres about the feet at (x0, feet), K px a metre across and KY up, rasterised per pixel with
  // hard edges, the last part on top; a part's alpha only for shadows on the floor.
  function sprite(parts, [x0, feet], par) {
    let bx0 = Infinity, by0 = Infinity, bx1 = -Infinity, by1 = -Infinity;
    const grow = (x, y) => { bx0 = Math.min(bx0, x); bx1 = Math.max(bx1, x); by0 = Math.min(by0, y); by1 = Math.max(by1, y); };
    // Each part's own bounds too, so a pixel tests only the parts over it.
    const bbs = parts.map((p) => {
      const b = [Infinity, Infinity, -Infinity, -Infinity], g = (x, y) => { b[0] = Math.min(b[0], x); b[2] = Math.max(b[2], x); b[1] = Math.min(b[1], y); b[3] = Math.max(b[3], y); };
      if (p.poly) p.poly.forEach(([x, y]) => g(x, y));
      if (p.seg) { const m = (p.px + 0.5) / KY; g(Math.min(p.seg[0], p.seg[2]) - m, Math.min(p.seg[1], p.seg[3]) - m); g(Math.max(p.seg[0], p.seg[2]) + m, Math.max(p.seg[1], p.seg[3]) + m); }
      if (p.ell) { g(p.ell[0] - p.ell[2], p.ell[1] - p.ell[3]); g(p.ell[0] + p.ell[2], p.ell[1] + p.ell[3]); }
      if (p.box) { g(p.box[0], p.box[1]); g(p.box[2], p.box[3]); }
      grow(b[0], b[1]); grow(b[2], b[3]);
      return b;
    });
    const sx = Math.floor(x0 + bx0 * K) - 2, sy = Math.floor(feet - by1 * KY) - 2;
    const w = Math.ceil(x0 + bx1 * K) + 2 - sx, h = Math.ceil(feet - by0 * KY) + 2 - sy;
    const c = paint((i, j) => {
      const X = (sx + i + 0.5 - x0) / K, Y = (feet - (sy + j + 0.5)) / KY;
      for (let n = parts.length - 1; n >= 0; n--) {
        const p = parts[n], b = bbs[n];
        if (X < b[0] || X > b[2] || Y < b[1] || Y > b[3]) continue;
        if (p.poly) {
          if (!inside(p.poly, X, Y)) continue;
          if (p.fn) { const r = p.fn(X, Y); return [flat(r[0]), 1, r[1]]; }
          return [flat(p.v), 1, p.t];
        }
        if (p.seg && toSegment(X, Y, ...p.seg) * K <= p.px) return [flat(p.v), 1, p.t];
        if (p.box && X >= p.box[0] && X <= p.box[2] && Y >= p.box[1] && Y <= p.box[3]) { const r = p.fn(X, Y); if (r) return [flat(r[0]), 1, r[1]]; }
        if (p.ell) {
          const e = ((X - p.ell[0]) / p.ell[2]) ** 2 + ((Y - p.ell[1]) / p.ell[3]) ** 2;
          if (e < 1) return p.a ? [0, p.a * (1 - e), 0] : [flat(p.v), 1, p.t];
        }
      }
      return null;
    }, { w, h, x0: 0, y0: 0 });
    return { c, x: sx, y: sy, par };
  }

  // Everything on the floor moves with it, so nothing slides; drawn back to front by where its feet are.
  const FLOOR_PAR = 1.4;
  const things = [
    [lamp(), 'lampL'], [chair(), 'chairL'], [table(), 'table'], [[...velvetChair(rand), ...cooper()], 'cooper'],
    [tree(rand), 'tree'], [[...chair(), ...mike(rand)], 'mike'], [statue(), 'statue'], [chair(), 'chairR'], [lamp(), 'lampR'],
  ].map(([parts, name]) => [parts, at(name)]).sort((a, b) => a[1][1] - b[1][1]).map(([parts, xy]) => sprite(parts, xy, FLOOR_PAR));
  return [curtains, { c: floor, par: FLOOR_PAR }, ...things];
}
