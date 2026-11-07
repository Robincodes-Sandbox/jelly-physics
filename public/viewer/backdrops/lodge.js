// The red room (#203): pleated red curtains all round, a black and cream zigzag floor running back to them, two
// standing lamps, angular lounge chairs, and three figures drawn as flat polygons, a few large faces of two or three
// tones each, no outlines: a man in a dark suit sitting upright in a chair staring out, an old man in a coat with
// one sleeve empty and pinned, and a bare sapling whose top is a knot like a brain. Seen from a little under standing eye height;
// everything on the floor is scaled by where its feet are, so the floor, the chairs and the figures share one
// perspective. Only the curtains move, a slow breath through the pleats, a quarter of their rows a frame.
// #235: the lodge follows the world scale. The room is one of many standing open on a zigzag floor that does not end:
// its curtains 9 m high and 32 m across, the painting keeping its real size as the camera draws back and up, and
// beyond it rows of rooms like it, then halls that are the room fifteen times over, then rooms a hundred and sixty
// times over whose curtains go up 1.5 km into the dark. Each has its standing lamps, scaled with it, lit by Allard's
// law and pooling on the floor; between them the floor is dark. Smoke lies along the floor (Koschmieder), so from
// the room the far rooms are ghosts and from high up the lamps go on for kilometres. Now and then someone stands in one.
// POTENTIAL: a strobe flicker of the lamps now and then; the seated man's head turning once in a long while.
import { MARGIN, mulberry, smooth, clamp, bayer, noise1, painter, camera, haze, hash, sheet, PAR } from './kit.js';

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
// metres.
const ROOM = { horizon: 0.42, foot: 0.545, eye: 1.35 };
// The zigzag: depth of a band (m), the zig's period across (m) and its throw in bands.
const ZIG = { band: 1.2, period: 1.5, throw: 1.1 };
// The curtains: pleat spacing (px), the breath's amplitude (px) and periods (s), row phases.
const PLEAT = 8.5, BREATH = [0.8, 9, 5.3], PHASES = 4, LEVEL = 2.2 / 255;
// Left to right, a share of the width and the row (share of H) the feet stand on; the lamps a little farther back.
const PLACES = {
  lampL: [0.075, 0.585], chairL: [0.19, 0.625], cooper: [0.345, 0.64], tree: [0.525, 0.6],
  mike: [0.695, 0.655], chairR: [0.83, 0.615], lampR: [0.93, 0.59],
};


// #235, the room in metres: curtains 9 m high (a theatre proscenium's opening is commonly 6 to 10 m high) and 16 m
// either side of the middle, their sides coming 14 m forward, out of the view at x1.
const WALL = { high: 9, half: 16, side: 14 };
// Rooms like it in rows on a grid of cells, `sc` times its size: the rooms themselves; halls 15.4 times over, so
// their curtains stand 139 m, as high as the Vehicle Assembly Building's doors, the tallest doors built; and rooms
// 167 times over, 1.5 km, which nothing hung is, and which is the point. A row every `grow` farther out from `from`
// to `to` m, a room in a cell with chance `p`, `wide` and `deep` in the room's metres, two lamps each with chance
// `lit`, and now and then (`who`) someone standing in one of the rooms.
const TIERS = [
  { sc: 1, from: 4, to: 4000, grow: 1.12, cell: 34, p: 0.5, lit: 0.6, who: 0.15 },
  { sc: 15.4, from: 240, to: 60000, grow: 1.16, cell: 520, p: 0.5, lit: 0.8, who: 0 },
  { sc: 167, from: 2800, to: 160000, grow: 1.22, cell: 5600, p: 0.55, lit: 0.9, who: 0 },
];
const ROOMS = { wide: [7, 22], deep: [6, 14], pleat: 0.4, lamp: 1.47 };
// The lodge's air: a smoke lying on the floor, 500 m visibility in its lowest 2 m (haze proper starts at 1 km, WMO),
// thinning over a 40 m scale height to 30 km above it, a haze lit red. From the room's eye a sight line stays in it and the rooms a
// few hundred metres off are ghosts; from 200 m up it is crossed in a short slant and the lamps carry for kilometres.
const AIR = { V0: 500, V1: 30000, Hs: 40, y0: 2 };
// Lamps by Allard's law (1876), E = I exp(-sigma d) / d^2, shown on a log scale over E0 (the eye's response is near
// logarithmic, Weber-Fechner), `k` a decade, as the hall shows them; a room's standing lamp intensity 1 and a scaled
// room's lamps sc^2, its shade's area. Their pools on the floor `sx` by `sz` m about a point `fwd` m nearer.
const ALLARD = { E0: 1e-8, k: 0.11, max: 0.85 };
const POOL = { sx: 0.96, sz: 3.5, fwd: 1.4, I: 0.5 };
// The floor away from the rooms' light, a share of the room's own.
const AMBIENT = 0.45;
// The curtains' parallax at x1; the lodge keeps this gentler parallax than kit's law at every depth, by its ratio.
const CURTAIN_PAR = 0.8;
// The curtain breath's footprint averaging: a pixel spanning this share of a pleat or more sees it smoothed.
const BLUR = [0, 0.15, 0.3, 0.5, 0.75, 1];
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

// The lodge for a view of W x H play pixels at m metres a play pixel (#235). At x1 the painting as it was; past it the
// painting keeps its real size inside the world in metres, laid out once whatever the scale.
export function build(W, H, m = 0.015) {
  const rand = mulberry(SEED), paint = painter(W, H, colour), LW = W + 2 * MARGIN, LH = H + 2 * MARGIN;
  const HOR = ROOM.horizon * H, FOOT = Math.round(ROOM.foot * H), cx = W / 2;
  const ppm = (feet) => (feet - HOR) / ROOM.eye;
  const lampAt = [PLACES.lampL, PLACES.lampR].map(([u, f]) => [u * W, f * H - 1.47 * ppm(f * H)]);
  const cam = camera(W, H, m, HOR), cam1 = camera(W, H, 0.015, HOR);
  const { f, D0, h } = cam;
  // The room's floor: the painting's eye height under the x1 eye; the whole world stands on it.
  const FY = cam1.h - ROOM.eye;
  const through = haze({ ...AIR, y0: FY + AIR.y0 });
  // The wall at x1 stands where the painting's floor meets it; the lodge's parallax is the kit law times kappa.
  const kc = ppm(FOOT), ZC = f / kc, wallZw = ZC - cam1.D0;
  const kappa = CURTAIN_PAR / cam1.par(ZC);
  // A painted thing at Z1 at x1, now seen from D0 + Z1 - D0_1 at its real size: screen x shows the painting's
  // X(x), row y its Y(y), `s` painting px a pixel; its parallax its x1 value grown as kit's law grows it there.
  const mapping = (Z1, Yref = FY + 1.5) => {
    const Zm = D0 + Z1 - cam1.D0, q = Z1 / Zm, dy = HOR + (f * (h - cam1.h)) / Zm;
    return {
      Z1, Zm, q, s: 1 / q, dy, a: smooth(0.08, 0.25, q), T: Math.min(1, through(Zm, h, Yref) / through(Z1, cam1.h, Yref)),
      X: (x) => cx + (x - cx) / q, Y: (y) => HOR + (y - dy) / q, par: (p) => Math.min(PAR, (p * q * D0) / cam1.D0),
    };
  };
  // The air's light, by the angle off the horizon so a scale leaves it be: black overhead, a red glow low down, the smoke lit by the lamps that are too far to see.
  const airAt = (x, y) => { const a = (y + 0.5 - HOR) / f; return 0.012 + 0.12 * Math.exp(-((a / 0.13) ** 2)); };
  const AIRHUE = 0.15;

  // The curtains' light: shadow under the rail, the lamps' warm pools, a band of light at head height, bounce
  // from the floor and a dark line where they meet it. In the painting's px; past its edges, dimmer toward the
  // wall's ends and going up into the dark.
  const wallLight = (x, y) => {
    const yn = y / H;
    let l = (0.2 + 0.8 * smooth(-0.04, 0.34, yn)) * (0.42 + 0.3 * Math.exp(-(((y - 0.4 * H) / (0.18 * H)) ** 2)));
    l *= 0.85 + 0.15 * Math.exp(-(((x - 0.45 * W) / (0.35 * W)) ** 2));
    for (const [lx, ly] of lampAt) l += 0.62 * Math.exp(-(((x - lx) / (0.085 * W)) ** 2) - (((y - ly) / (0.24 * H)) ** 2));
    l += 0.12 * smooth(FOOT - 0.12 * H, FOOT, y);
    if (y >= FOOT - 1) l *= 0.45;
    l *= 1 - 0.5 * smooth(LW / 2, WALL.half * kc, Math.abs(x - cx));
    return l;
  };
  // Above the painting the curtains go up into the smoke, not to a rail.
  const lost = (y) => (y < -MARGIN ? Math.exp((y + MARGIN) / (0.12 * H)) : 1);
  // The pleats: a phase per column whose rate wanders, so the folds are 7..11 px apart; the crests lit on the side
  // toward the nearer lamp. Past the painting's edges the same, out to the wall's real ends. Shading by phase in
  // tables (light from the left, from the right), 256 steps, and each averaged over a pixel's share of a pleat.
  const wander = noise1(rand, 61), wander2 = noise1(rand, 37);
  const WX0 = Math.floor(cx - WALL.half * kc), WX1 = Math.ceil(cx + WALL.half * kc), WY0 = Math.floor(FOOT - WALL.high * kc), NC = WX1 - WX0;
  const rateAt = (x) => (1 / PLEAT) * (0.8 + 0.45 * wander((x + MARGIN) / 23) + 0.15 * wander2((x + MARGIN) / 9));
  const phase = new Float32Array(NC), rate = new Float32Array(NC), toward = new Uint8Array(NC);
  let ph = 0;
  for (let x = -MARGIN; x < WX1; x++) { const r = rateAt(x); phase[x - WX0] = ph; rate[x - WX0] = r; ph += r; }
  ph = 0;
  for (let x = -MARGIN - 1; x >= WX0; x--) { const r = rateAt(x); ph -= r; phase[x - WX0] = ph; rate[x - WX0] = r; }
  for (let j = 0; j < NC; j++) {
    const x = WX0 + j, near = lampAt.reduce((a, b) => (Math.abs(b[0] - x) < Math.abs(a[0] - x) ? b : a));
    toward[j] = near[0] < x ? 0 : 1;
  }
  const shade = [0, 1].map((s) => Float32Array.from({ length: 256 }, (_, k) => {
    const a = (k / 256) * 2 * Math.PI, c = Math.cos(a);
    let v = 0.22 + 0.78 * ((1 + c) / 2) ** 1.4;
    if (c < -0.82) v *= 0.45;
    v += 0.42 * smooth(0.82, 1, Math.cos(a - (s ? 0.85 : -0.85)));
    return v;
  }));
  const blurred = shade.map((t) => BLUR.map((w) => {
    if (!w) return t;
    const n = Math.max(1, Math.round(w * 256)), out = new Float32Array(256);
    for (let k = 0; k < 256; k++) { let s = 0; for (let d = 0; d < n; d++) s += t[(k - (n >> 1) + d) & 255]; out[k] = s / n; }
    return out;
  }));
  const blurOf = (cyc) => { let b = 0; for (let i = 1; i < BLUR.length; i++) if (Math.abs(BLUR[i] - cyc) < Math.abs(BLUR[b] - cyc)) b = i; return b; };
  const levels = Math.ceil(1.6 / LEVEL), dith = Float32Array.from({ length: 16 }, (_, n) => bayer(n & 3, n >> 2));
  const tabs = blurred.flatMap((bs) => bs.map((t) => t.map((v) => (v * 0.36) / LEVEL)));

  // The wall as the painting draws it, mapped to its distance now; its breath as before, a quarter of its rows a frame.
  const MW = mapping(ZC);
  let curtains = null;
  if (MW.a >= 0.02) {
    const sxA = cx + (WX0 - cx) * MW.q, sxB = cx + (WX1 - cx) * MW.q, syA = MW.dy + (WY0 - HOR) * MW.q, syB = MW.dy + (FOOT - HOR) * MW.q;
    const bx = Math.max(-MARGIN, Math.floor(sxA)), by = Math.max(-MARGIN, Math.floor(syA));
    const cw = Math.max(1, Math.min(W + MARGIN, Math.ceil(sxB)) - bx), ch = Math.max(1, Math.min(H + MARGIN, Math.ceil(syB)) - by);
    const scol = new Int32Array(cw), tb = new Uint8Array(cw), srow = new Int32Array(ch), hangRow = new Float32Array(ch);
    for (let i = 0; i < cw; i++) {
      const xs = Math.floor(MW.X(bx + i + 0.5)), j = xs - WX0;
      scol[i] = j >= 0 && j < NC ? j : -1;
      if (j >= 0 && j < NC) tb[i] = toward[j] * BLUR.length + blurOf(MW.s * rate[j]);
    }
    for (let r = 0; r < ch; r++) {
      const ys = Math.floor(MW.Y(by + r + 0.5));
      srow[r] = ys >= WY0 && ys < FOOT ? ys : -1e9;
      hangRow[r] = BREATH[0] * (0.25 + 0.75 * smooth(0, FOOT, ys));
    }
    const lq = new Float32Array(cw * ch), aq = new Float32Array(cw * ch);
    for (let r = 0; r < ch; r++) for (let i = 0; i < cw; i++) {
      if (scol[i] < 0 || srow[r] < -1e8) continue;
      const T = MW.T * lost(srow[r]);
      lq[r * cw + i] = wallLight(WX0 + scol[i], srow[r]) * T;
      aq[r * cw + i] = (airAt(bx + i, by + r) * (1 - T)) / LEVEL;
    }
    const lut = new Uint32Array(levels + 1), alpha = Math.round(MW.a * 255);
    for (let n = 0; n <= levels; n++) {
      const [r, g, b] = colour(n * LEVEL, RED).map((v) => Math.round(clamp(v, 0, 1) * 255));
      lut[n] = ((alpha << 24) | (b << 16) | (g << 8) | r) >>> 0;
    }
    const ph256 = phase.map((p) => p * 256), shift = new Float32Array(cw);
    const cc = document.createElement('canvas');
    cc.width = cw; cc.height = ch;
    const cg = cc.getContext('2d'), img = cg.createImageData(cw, ch), px = new Uint32Array(img.data.buffer);
    let band = 0;
    curtains = {
      c: cc, x: bx, y: by, par: MW.par(CURTAIN_PAR),
      // The breath: a slow wave along the wall, more at the hem than at the rail.
      anim(t, dt) {
        const all = !dt, r0 = all ? 0 : Math.floor((band * ch) / PHASES), r1 = all ? ch : Math.floor(((band + 1) * ch) / PHASES);
        const w1 = (2 * Math.PI * t) / BREATH[1], w2 = (2 * Math.PI * t) / BREATH[2];
        // The wave's shift of each column's phase, once a frame; a row scales it by how far down it hangs.
        for (let i = 0; i < cw; i++) {
          const j = scol[i];
          if (j < 0) continue;
          const i0 = WX0 + j + MARGIN;
          shift[i] = rate[j] * (Math.sin(w1 + i0 * 0.045) * 0.7 + 0.3 * Math.sin(w2 - i0 * 0.11)) * 256;
        }
        for (let r = r0; r < r1; r++) {
          if (srow[r] < -1e8) continue;
          const hang = hangRow[r], row = r * cw, b4 = (r & 3) * 4;
          for (let i = 0; i < cw; i++) {
            const j = scol[i];
            if (j < 0) continue;
            const k = (ph256[j] - hang * shift[i]) & 255;
            const q = (lq[row + i] * tabs[tb[i]][k] + aq[row + i] + dith[b4 + (i & 3)] + 0.5) | 0;
            px[row + i] = lut[q < 0 ? 0 : q > levels ? levels : q];
          }
        }
        cg.putImageData(img, 0, 0, 0, r0, cw, r1 - r0);
        if (!all) band = (band + 1) % PHASES;
      },
    };
  }

  // The world beyond, one raster with each pixel's distance: the floor, then the rooms, the people and the lamps
  // drawn far to near over it. `occ` is what a standing thing hides; the floor hides nothing that stands on it.
  const val = new Float32Array(LW * LH), tin = new Float32Array(LW * LH).fill(AIRHUE);
  const dist = new Float32Array(LW * LH).fill(Infinity), occ = new Float32Array(LW * LH).fill(Infinity);
  const air = new Float32Array(LW * LH);
  const at = (x, y) => (y + MARGIN) * LW + x + MARGIN;
  for (let y = -MARGIN; y < H + MARGIN; y++) for (let x = -MARGIN; x < W + MARGIN; x++) val[at(x, y)] = air[at(x, y)] = airAt(x, y);

  // The rooms, laid out once on each tier's grid whatever the scale; a cell's room from its own hash.
  const wob = noise1(mulberry(SEED + 1), 61);
  const rooms = [], lamps = [], people = [];
  const reach = (Zw) => ((LW / 2 + 4) * Math.max(1, D0 + Zw)) / f;
  TIERS.forEach((P, ti) => {
    for (let n = 0, Zr = P.from; Zr < P.to; n++, Zr *= P.grow) {
      const half = reach(Zr) + ROOMS.wide[1] * P.sc;
      for (let c = Math.floor(-half / P.cell); c * P.cell < half; c++) {
        const r = mulberry(Math.floor(hash(c, n, SEED + 10 * ti) * 2 ** 31));
        if (r() > P.p) continue;
        const wide = (ROOMS.wide[0] + (ROOMS.wide[1] - ROOMS.wide[0]) * r()) * P.sc, deep = (ROOMS.deep[0] + (ROOMS.deep[1] - ROOMS.deep[0]) * r()) * P.sc;
        const Xa = c * P.cell + r() * (P.cell - wide), Xb = Xa + wide, Zw = Zr * (0.96 + 0.08 * r());
        if (ti === 0 && Xb > -WALL.half - 4 && Xa < WALL.half + 4 && Zw - deep < wallZw + 4) continue;
        rooms.push({ sc: P.sc, Xa, Xb, Zw, deep, light: r() < 0.5 ? 0 : 1 });
        const inset = 1.5 * P.sc;
        for (const X of [Xa + inset, Xb - inset]) if (r() < P.lit) lamps.push({ X, Zw: Zw - inset, sc: P.sc, I: P.sc * P.sc });
        if (r() < P.who) people.push({ X: (Xa + Xb) / 2 + (r() - 0.5) * wide * 0.4, Zw: Zw - deep * (0.25 + 0.3 * r()) });
      }
    }
  });
  // The room itself, under its painting, and its lamps as lights once their paintings go under a pixel.
  rooms.push({ sc: 1, Xa: -WALL.half, Xb: WALL.half, Zw: wallZw, deep: WALL.side, light: 0 });
  const roomLamps = [[PLACES.lampL, 0], [PLACES.lampR, 1]].map(([[u, fe]]) => {
    const Z1 = (f * ROOM.eye) / (fe * H - HOR);
    return { X: ((u * W - cx) * Z1) / f, Zw: Z1 - cam1.D0, sc: 1, I: 1 - mapping(Z1).a, pool: 1 };
  });
  lamps.push(...roomLamps);

  // The lamps' pools on the floor, into a buffer the floor reads.
  const rowZ = new Float64Array(LH);
  for (let y = -MARGIN; y < H + MARGIN; y++) rowZ[y + MARGIN] = y + 0.5 > HOR ? cam.hit(y + 0.5, FY) : Infinity;
  const pool = new Float32Array(LW * LH);
  for (const L of lamps) {
    const sx = POOL.sx * L.sc, sz = POOL.sz * L.sc, Zc = D0 + L.Zw - POOL.fwd * L.sc;
    const Zn = Math.max(0.3, Zc - 2.5 * sz), Zf = Zc + 2.5 * sz;
    if (Zf < 0.3 || (f * sx) / Zc < 0.35) continue;
    const xa = Math.max(-MARGIN, Math.floor(cam.sx(L.X - 2.5 * sx, Zn))), xb = Math.min(W + MARGIN - 1, Math.ceil(cam.sx(L.X + 2.5 * sx, Zn)));
    const ya = Math.max(-MARGIN, Math.floor(cam.sy(FY, Zf))), yb = Math.min(H + MARGIN - 1, Math.ceil(cam.sy(FY, Zn)));
    for (let y = ya; y <= yb; y++) {
      const Z = rowZ[y + MARGIN];
      if (!(Z >= Zn && Z <= Zf)) continue;
      const ez = ((Z - Zc) / sz) ** 2;
      for (let x = xa; x <= xb; x++) {
        const g = Math.exp(-(((cam.X(x + 0.5, Z) - L.X) / sx) ** 2) - ez);
        if (g > 0.003) pool[at(x, y)] += POOL.I * g;
      }
    }
  }

  // The floor: bands across zigzagging, black and cream, in metres from the play plane. Where a pixel holds less
  // than a band, coverage from 4 x 4 samples and the Bayer threshold picks black or cream as the painting did; where
  // it holds more, their mean. Lit in the room as the painting lit it, dim between the rooms but for the lamps'
  // pools, darker toward the front where the matter piles, and lost into the smoke.
  const tri = (u) => Math.abs((((u % 1) + 1) % 1) * 2 - 1);
  // The painting drew its bands through a lens of focal W; through kit's they are this deep, and counted from the x1
  // eye, so x1 is as it was.
  const BAND = (ZIG.band * f) / W, Z0 = cam1.D0 - D0;
  const Zs = new Float64Array(4);
  for (let y = Math.max(-MARGIN, Math.floor(HOR)); y < H + MARGIN; y++) {
    const Z = rowZ[y + MARGIN];
    if (!(Z < 1e7)) continue;
    const T = through(Z, h, FY), Zw = Z - D0, pxX = Z / f, pxZ = (Z * Z) / (f * Math.max(h - FY, 1e-3));
    const res = smooth(0.3, 0.9, Math.max(pxZ / BAND, (2 * pxX) / ZIG.period));
    if (res < 1) for (let s = 0; s < 4; s++) Zs[s] = cam.hit(y + (s + 0.5) / 4, FY);
    const front = 1 - 0.92 * smooth(0.64 * H, 0.94 * H, y);
    for (let x = -MARGIN; x < W + MARGIN; x++) {
      const i = at(x, y), X = cam.X(x + 0.5, Z);
      let cov = 0.5;
      if (res < 1) {
        let c = 0;
        for (let sy = 0; sy < 4; sy++) for (let sx = 0; sx < 4; sx++) {
          const Xs = cam.X(x + (sx + 0.5) / 4, Zs[sy]);
          c += Math.floor((Zs[sy] + Z0) / BAND + ZIG.throw * tri(Xs / ZIG.period)) & 1;
        }
        cov = (c / 16 > 0.5 - bayer(x, y) * 0.95 ? 1 : 0) * (1 - res) + 0.5 * res;
      }
      const inRoom = smooth(WALL.half + 6, WALL.half, Math.abs(X)) * smooth(wallZw + 2, wallZw, Zw);
      let l = (AMBIENT + inRoom * (0.45 - AMBIENT + 0.55 * smooth(0, 11.2, wallZw - Zw))) * front + pool[i];
      const back = wallZw - Zw;
      if (inRoom > 0.5 && back >= 0 && back < 2 * pxZ) l *= 0.55;
      const red = inRoom * (back >= 0 ? Math.exp(-back / 4) : 0);
      const v = (0.03 + 0.3 * cov) * l * (1 + 0.25 * red), t = 0.35 + cov * (0.65 - 0.45 * red);
      val[i] = v * T + air[i] * (1 - T); tin[i] = t * T + AIRHUE * (1 - T); dist[i] = Z;
    }
  }

  // A curtain's light at Y over the floor in its room's metres: as the painting's, without its lamps' pools; and how
  // much of it is left going up into the smoke well before the rail.
  const hangLight = (yr) => (0.2 + 0.8 * smooth(6.2, 2.2, yr)) * (0.42 + 0.3 * Math.exp(-(((yr - 1.53) / 1.9) ** 2))) + 0.12 * smooth(1.27, 0, yr) + 0.22 * Math.exp(-(((yr - 1.47) / 2.4) ** 2));
  const rise = (yr) => 1 - smooth(4.5, 9, yr);
  const pleatK = (u) => (((u % 1) + 1) % 1 * 256) & 255;
  // A curtain facing us, Xa..Xb at Zw, `sc` times the room's; partial cover at its edges so a far one is a smear.
  function facing(R) {
    const Z = D0 + R.Zw;
    if (Z < 0.3) return;
    const px = Z / f, top = FY + WALL.high * R.sc, pleat = ROOMS.pleat * R.sc;
    const x0 = Math.max(-MARGIN, Math.floor(cam.sx(R.Xa, Z))), x1 = Math.min(W + MARGIN - 1, Math.floor(cam.sx(R.Xb, Z)));
    const y0 = Math.max(-MARGIN, Math.floor(cam.sy(top, Z))), y1 = Math.min(H + MARGIN - 1, Math.floor(cam.sy(FY, Z)));
    if (x0 > x1 || y0 > y1) return;
    const tab = blurred[R.light][blurOf(Math.min(1, px / pleat))];
    for (let y = y0; y <= y1; y++) {
      const Y = cam.Y(y + 0.5, Z), cy = clamp((Math.min(Y + px / 2, top) - Math.max(Y - px / 2, FY)) / px, 0, 1);
      if (cy <= 0) continue;
      const yr = (Y - FY) / R.sc, T = through(Z, h, Y) * rise(yr), Lr = 0.36 * hangLight(yr);
      for (let x = x0; x <= x1; x++) {
        const i = at(x, y);
        if (occ[i] <= Z) continue;
        const X = cam.X(x + 0.5, Z), c = cy * clamp((Math.min(X + px / 2, R.Xb) - Math.max(X - px / 2, R.Xa)) / px, 0, 1);
        if (c <= 0) continue;
        const u = X / pleat, o = Lr * tab[pleatK(u + 0.6 * wob(u / 3.1))] * T + air[i] * (1 - T);
        val[i] = o * c + val[i] * (1 - c); tin[i] = RED * c + tin[i] * (1 - c);
        if (c > 0.5) { dist[i] = occ[i] = Z; }
      }
    }
  }
  // A side curtain at X running from Zw - deep to Zw, seen edge on: a column's distance where its ray meets it.
  function sideways(R, X) {
    const ZA = Math.max(0.3, D0 + R.Zw - R.deep), ZB = D0 + R.Zw;
    if (ZB <= ZA) return;
    const top = FY + WALL.high * R.sc, pleat = ROOMS.pleat * R.sc;
    const xa = cam.sx(X, ZA), xb = cam.sx(X, ZB);
    const x0 = Math.max(-MARGIN, Math.floor(Math.min(xa, xb))), x1 = Math.min(W + MARGIN - 1, Math.floor(Math.max(xa, xb)));
    for (let x = x0; x <= x1; x++) {
      const Z = (f * X) / (x + 0.5 - cx);
      if (!(Z >= ZA && Z <= ZB)) continue;
      const px = Z / f, along = (Z * Z) / (f * Math.abs(X)), tab = blurred[R.light][blurOf(Math.min(1, along / pleat))];
      const y0 = Math.max(-MARGIN, Math.floor(cam.sy(top, Z))), y1 = Math.min(H + MARGIN - 1, Math.floor(cam.sy(FY, Z)));
      const u = (Z - D0) / pleat, k = pleatK(u + 0.6 * wob(u / 3.1 + 17));
      for (let y = y0; y <= y1; y++) {
        const i = at(x, y);
        if (occ[i] <= Z) continue;
        const Y = cam.Y(y + 0.5, Z), c = clamp((Math.min(Y + px / 2, top) - Math.max(Y - px / 2, FY)) / px, 0, 1);
        if (c <= 0) continue;
        const yr = (Y - FY) / R.sc, T = through(Z, h, Y) * rise(yr), o = 0.27 * hangLight(yr) * tab[k] * T + air[i] * (1 - T);
        val[i] = o * c + val[i] * (1 - c); tin[i] = RED * c + tin[i] * (1 - c);
        if (c > 0.5) { dist[i] = occ[i] = Z; }
      }
    }
  }
  // Someone standing at real size, the one-armed man's shape, once they are five pixels tall.
  const shape = oneArmed().filter((p) => !p.ell);
  function person(P) {
    const Z = D0 + P.Zw, k = f / Z;
    if (Z < 0.3 || 1.8 * k < 5) return;
    const fx = cam.sx(P.X, Z), fy = cam.sy(FY, Z), T = through(Z, h, FY + 1);
    const x0 = Math.max(-MARGIN, Math.floor(fx - 0.35 * k)), x1 = Math.min(W + MARGIN - 1, Math.ceil(fx + 0.35 * k));
    const y0 = Math.max(-MARGIN, Math.floor(fy - 1.8 * k)), y1 = Math.min(H + MARGIN - 1, Math.ceil(fy));
    for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) {
      const i = at(x, y);
      if (occ[i] <= Z) continue;
      const Xm = (x + 0.5 - fx) / k, Ym = (fy - (y + 0.5)) / k;
      for (let n = shape.length - 1; n >= 0; n--) {
        const p = shape[n];
        if ((p.poly && inside(p.poly, Xm, Ym)) || (p.seg && toSegment(Xm, Ym, ...p.seg) * k <= p.px)) {
          val[i] = flat(p.v) * T + air[i] * (1 - T); tin[i] = p.t; dist[i] = occ[i] = Z;
          break;
        }
      }
    }
  }
  // A lamp: a pixel at its brightness by Allard's law, scattered into a halo by the smoke it is seen through.
  function light(L) {
    const Z = D0 + L.Zw, Y = FY + ROOMS.lamp * L.sc;
    if (Z <= 0.3 || L.I <= 0) return;
    const sx = cam.sx(L.X, Z), sy = cam.sy(Y, Z);
    if (sx < -MARGIN - 3 || sx >= W + MARGIN + 3 || sy < -MARGIN - 3 || sy >= H + MARGIN + 3) return;
    const T = through(Z, h, Y), E = (L.I * T) / (Z * Z + (Y - h) ** 2);
    const lv = Math.min(ALLARD.max, ALLARD.k * Math.log10(E / ALLARD.E0));
    if (lv < 0.02) return;
    const sg = 0.55 + 1.6 * (1 - T), R = Math.ceil(2.2 * sg);
    for (let dy = -R; dy <= R; dy++) for (let dx = -R; dx <= R; dx++) {
      const x = Math.floor(sx) + dx, y = Math.floor(sy) + dy;
      if (x < -MARGIN || x >= W + MARGIN || y < -MARGIN || y >= H + MARGIN) continue;
      const i = at(x, y);
      if (occ[i] < Z - 0.5 * L.sc) continue;
      const g = (dx === 0 && dy === 0 ? 1 : 0.45) * lv * Math.exp(-((x + 0.5 - sx) ** 2 + (y + 0.5 - sy) ** 2) / (2 * sg * sg));
      if (g < 0.004) continue;
      val[i] += g * (1 - val[i]);
      tin[i] = g > 0.3 ? GLOW : tin[i] + (CREAM - tin[i]) * Math.min(1, g * 3);
      if (dist[i] === Infinity) dist[i] = Z;
    }
  }
  const items = [];
  for (const R of rooms) {
    items.push({ Z: R.Zw, draw: () => facing(R) });
    if (R.deep > 0) for (const X of [R.Xa, R.Xb]) items.push({ Z: R.Zw - R.deep / 2, draw: () => sideways(R, X) });
  }
  for (const P of people) items.push({ Z: P.Zw, draw: () => person(P) });
  for (const L of lamps) items.push({ Z: L.Zw - 0.01, draw: () => light(L) });
  items.sort((a, b) => b.Z - a.Z);
  for (const it of items) it.draw();

  // Into bands by distance, each nearer band a subset of the farther, as the hall does; a band's parallax the
  // median distance of what it alone shows, by the lodge's gentler law.
  const BANDS = [Infinity, 40, 7, 3, 1.6].map((b) => b * D0);
  const bands = BANDS.map(() => sheet(W, H, colour)), own = BANDS.map(() => []);
  for (let i = 0; i < val.length; i++) {
    const Z = dist[i];
    if (Z === Infinity) continue;
    const x = (i % LW) - MARGIN, y = ((i / LW) | 0) - MARGIN;
    let last = 0;
    for (let b = 0; b < BANDS.length; b++) if (Z < BANDS[b]) { bands[b].over(x, y, val[i], 1, tin[i]); last = b; }
    if ((i & 3) === 0) own[last].push(Z);
  }
  const median = (a) => { a.sort((p, q) => p - q); return a[a.length >> 1]; };
  const layers = [{ c: paint((x, y) => [air[at(x, y)], 1, AIRHUE]), par: 0.1 }];
  bands.forEach((b, k) => { if (own[k].length > 20) layers.push({ c: b.canvas(), par: kappa * cam.par(Math.max(median(own[k]), k ? BANDS[k] : 7 * D0)) }); });
  if (curtains) layers.push(curtains);

  // A sprite: parts in metres about the feet at (u W, feet), scaled for that depth and mapped to where that depth is
  // now, rasterised per pixel with hard edges, the last part on top; a part's alpha only for shadows on the floor.
  function sprite(parts, [u, fe], par) {
    const feet1 = fe * H, k1 = ppm(feet1), M = mapping(f / k1);
    const k = k1 * M.q, x0 = cx + (u * W - cx) * M.q, feet = M.dy + (feet1 - HOR) * M.q;
    if (M.a < 0.02 || 1.8 * k < 3) return null;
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
    const fog = (v, i, j) => (M.T < 1 ? v * M.T + airAt(sx + i, sy + j) * (1 - M.T) : v);
    const c = paint((i, j) => {
      const X = (sx + i + 0.5 - x0) / k, Y = (feet - (sy + j + 0.5)) / k;
      for (let n = parts.length - 1; n >= 0; n--) {
        const p = parts[n];
        if (p.poly && inside(p.poly, X, Y)) return [fog(flat(p.v), i, j), M.a, p.t];
        if (p.seg && toSegment(X, Y, ...p.seg) * k <= p.px) return [fog(flat(p.v), i, j), M.a, p.t];
        if (p.fn && X >= p.box[0] && X <= p.box[2] && Y >= p.box[1] && Y <= p.box[3]) { const r = p.fn(X, Y); if (r) return [fog(flat(r[0]), i, j), M.a, r[1]]; }
        if (p.ell) {
          const e = ((X - p.ell[0]) / p.ell[2]) ** 2 + ((Y - p.ell[1]) / p.ell[3]) ** 2;
          if (e < 1) return p.a ? [0, p.a * (1 - e) * M.a, 0] : [fog(flat(p.v), i, j), M.a, p.t];
        }
      }
      return null;
    }, { w, h, x0: 0, y0: 0 });
    return { c, x: sx, y: sy, par: M.par(par) };
  }
  // Parallax by depth: the floor's at the curtains' foot to its value lower down.
  const depth = (f) => 1.2 + 2.2 * smooth(ROOM.foot, 0.75, f);

  // The near curtains, parted at both sides, tied back: deep pleats almost black, the inner edge catching light. They
  // hang at the play plane, so they go first as the camera draws back.
  const nearPleat = noise1(rand, 17);
  const nearAt = (x, y) => {
    const yn = y / H, w = W * (0.022 + 0.022 * yn * yn);
    const e = x < W / 2 ? w - x : x - (W - w);
    if (e < 0) return null;
    const c = Math.cos(2 * Math.PI * (x / 6 + 0.4 * nearPleat(x / 5)));
    let v = 0.03 + 0.05 * ((1 + c) / 2) ** 2;
    if (e < 1.2) v += 0.05 * (0.4 + 0.6 * smooth(0, 0.5, yn));
    return [v * (1 - 0.6 * smooth(0.75, 1, yn)), 1, RED];
  };
  const MN = mapping(cam1.D0), nearA = smooth(0.4, 0.8, MN.q);
  const near = nearA < 0.02 ? null : paint((x, y) => {
    const x1 = Math.floor(MN.X(x + 0.5)), y1 = Math.floor(MN.Y(y + 0.5));
    if (y1 < -MARGIN || y1 >= H + MARGIN) return null;
    const p = nearAt(x1, y1);
    return p && [p[0], nearA, p[2]];
  });

  const things = [
    [lamp(), PLACES.lampL], [lamp(), PLACES.lampR], [chair(), PLACES.chairL], [chair(), PLACES.chairR],
    [sapling(rand), PLACES.tree], [[...chair(), ...seated()], PLACES.cooper], [oneArmed(), PLACES.mike],
  ].sort((a, b) => a[1][1] - b[1][1]).map(([parts, at]) => sprite(parts, at, depth(at[1]))).filter(Boolean);
  layers.push(...things);
  if (near) layers.push({ c: near, par: MN.par(9) });
  return layers;
}
