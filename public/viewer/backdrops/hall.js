// The underground hall (pixel-game-4#50), the sandbox's first backdrop and its default. Far off, colossal pillars and a
// dam wall with one lit door at its foot; nearer, stepped terraces, a viaduct on arches and a stair that stops in the
// air; nearest, the ceiling's beams and a pillar at the edge. A pale haze far off with the structures dark against
// it, darkest at the floor where matter piles (ADR 0083). Built once from a fixed seed; nothing is drawn a frame, the
// haze only drifts.
// #235: the hall follows the world scale. The painted hall above is one corner of a cavern laid out in metres: its
// layers stand 11 to 66 m off, at the distances their parallax always implied, and keep their real size as the camera
// draws back and up; behind them a hypostyle of 12 m arcades, viaducts on 49 m arches over the abyss, and a grid of
// pillars 120 m across that carry the vault 4 km up, lamps among them, mist lying in decks below. Fog by Koschmieder,
// lamps by Allard's law, so the farther and bigger it gets the more of it is lost, and lights are what carry.
// POTENTIAL: a seed per start, so each sandbox opens on a different hall; a slow swing of the far door's light.
import { MARGIN, mulberry, smooth, clamp, noise1, painter, sheet, camera, haze, hash, fbm, PAR, PAR_Z } from './kit.js';

const SEED = 50;
// The haze's drift, play px a second.
const DRIFT = 0.9;
// The light: a value's colour in shadow and in the light, the haze's peak, the door's glow, and the roof's shaft
// (its x at the top and its lean, as shares of the width, then its value). Chosen over a teal cistern and a warm
// dust (#50): cool slate sets off sand and lava and stays under water's blue.
// Robin, 2026-11-03 (#84): "light in the distance, but you can see the darkness of the structures": the void is a pale
// haze far off (`base`, `haze`), the structures dark against it, nearer ones darker (ADR 0083).
const LOOK = { cold: [0.84, 0.95, 1.13], warm: [1.45, 1.08, 0.62], base: 0.11, haze: 0.36, door: 0.05, shaft: [0.4, 0.12, 0.06] };
const colour = (v, w) => LOOK.cold.map((c, i) => v * (c + (LOOK.warm[i] - c) * w));

// The eye's level: the haze's brightest band, 0.47 of the way down, the eye (H - row) play px over the floor.
const HORIZON = 0.47;
// The cavern's air. Fog lies in the abyss, 900 m visibility at and below 40 m under the floor (fog is under 1 km by
// the WMO's definition), thinning over a 90 m scale height to 60 km in the still air above it, so a sight line
// along the floor loses everything in a kilometre or two and one from high up carries for tens of kilometres.
// Koschmieder's law through kit.haze; what is lost becomes the haze's own light, the void behind.
const FOG = { V0: 900, V1: 60000, Hs: 90, y0: -40 };
// The arcades, each a row of piers `span` apart and `pier` thick, round arches springing at `imp` over the row's floor,
// solid to `top`, the piers going down to `foot` (to the floor, or into the abyss), in courses `course` high.
// A hypostyle of 12 m arcades on terraces about the floor (Karnak's hypostyle hall: 10 to 21 m columns); viaducts on
// piers out of the abyss, decks 49 m over their springing floor (the Pont du Gard stands 48.8 m, arches to 24.5 m);
// and the cavern's own pillars, 120 m across on a 1.5 km grid, arched together at 2.7 km and carrying the vault at
// 4 km: nothing built is that big, which is the point, so they sit where fog hides them from the floor.
const HYPO = { from: 160, to: 2600, grow: 1.13, span: 7, pier: 1.6, imp: 8.2, top: 12, course: 1.1, v: 0.04, floor: [-24, 6], len: [60, 420], gap: [40, 700] };
const VIADUCT = { from: 600, to: 16000, grow: 1.22, span: 24, pier: 6.5, imp: 34, top: 49, course: 3.5, v: 0.036, floor: [10, 130], len: [300, 2500], gap: [800, 5000], foot: -3000 };
const TITAN = { from: 4500, to: 120000, row: 1900, span: 1500, pier: 120, imp: 2700, top: 4000, course: 16, v: 0.03, foot: -6000 };
const CEIL = TITAN.top;
// Lamps, by Allard's law (1876): a point source of intensity I seen at d gives E = I exp(-sigma d) / d^2 at the eye.
// Shown on a log scale above a threshold E0 (the eye's response is about logarithmic, Weber-Fechner), `k` a decade.
// Relative intensities: a lamp on a hypostyle pier 1, a viaduct's brazier 25, the great pillars' beacons 4000, the
// glows down in the abyss 300, the far door 3.
const ALLARD = { E0: 1e-8, k: 0.11, max: 0.85, hypo: 1, viaduct: 25, titan: 4000, abyss: 300, door: 3 };
// Mist in decks down the abyss, each at its height with its share of the haze's light.
const MIST = [{ Y: -70, a: 0.2 }, { Y: -260, a: 0.16 }, { Y: -800, a: 0.12 }, { Y: -2200, a: 0.1 }];

// The hall for a view of W x H play pixels at m metres a play pixel: the layers, back to front, each a canvas
// (W + 2 MARGIN) wide (twice that for a drifting one) with its parallax in play px at the pointer's full travel.
export function build(W, H, m = 0.015) {
  const rand = mulberry(SEED);
  const LW = W + 2 * MARGIN, LH = H + 2 * MARGIN;
  const cam = camera(W, H, m, HORIZON * H), cam1 = camera(W, H, 0.015, HORIZON * H);
  const { f, D0, h, hor, cx } = cam;
  const through = haze(FOG);
  const layer = painter(W, H, colour);

  // The painted hall, a layer at Z1 at x1 (where its parallax puts it), seen now from D0 + Z1 - D0_1 at its real
  // size: screen (x, y) shows the x1 painting's (x1, y1), `s` x1 px a pixel. Its detail goes as it falls under a pixel,
  // and the fog of the farther sight line closes over it.
  const mapping = (par) => {
    const Z1 = (PAR * PAR_Z * cam1.D0) / par, Zm = D0 + Z1 - cam1.D0, q = Z1 / Zm, dy = hor + (f * (h - cam1.h)) / Zm;
    const T = Math.min(1, through(Zm, h, 0) / through(Z1, cam1.h, 0));
    return { Z1, Zm, q, s: 1 / q, a: smooth(0.08, 0.25, q), T, par: cam.par(Zm), x: (x) => cx + (x - cx) / q, y: (y) => cam1.hor + (y - dy) / q };
  };
  const MF = mapping(1.5), MM = mapping(3.5), MH = mapping(5), MN = mapping(9);
  // Whether a line every P x1 px (offset 0) falls inside a pixel `s` x1 px across at y1; none once they crowd.
  const crossing = (y1, P, s) => s < P / 2.5 && Math.floor((y1 - 1e-6) / P) !== Math.floor((y1 + s - 1e-6) / P);
  const inside = (x1) => x1 >= -MARGIN && x1 < W + MARGIN;

  // Rows from the top in the x1 painting: the haze's brightest band, the far door.
  const HZ = HORIZON * H, door = [Math.round(0.635 * W), Math.round(0.455 * H)];
  // The void's value at screen (x, y): dark overhead, a band of haze at the eye's level, a glow about the far door, a
  // shaft of light from the roof, and falling to near black toward the floor, all by the angle off the horizon, which
  // a scale does not change; the door's glow and the shaft are where their layers are. `warm` 0..1 tints toward the
  // light's colour.
  const void_ = (x, y) => {
    const yn = (y - hor + HZ) / H, xn = x / W;
    const band = Math.exp(-(((yn * H - HZ) / (0.22 * H)) ** 2));
    const fx = MF.x(x), fy = MF.y(y);
    const g = MF.a * Math.exp(-(((fx - door[0]) / (0.15 * W)) ** 2) - (((fy - door[1]) / (0.1 * H)) ** 2)) * MF.T;
    const mx = MM.x(x), my = MM.y(y) / H;
    const sx = (LOOK.shaft[0] + LOOK.shaft[1] * my) * W, shaft = MM.a * LOOK.shaft[2] * Math.exp(-(((mx - sx) / (0.035 * W)) ** 2)) * (1 - smooth(0.15, 0.7, my));
    const floor = 1 - 0.78 * smooth(0.5, 0.97, yn), roof = 0.45 + 0.55 * smooth(0.02, 0.32, yn);
    const edge = 1 - 0.4 * Math.abs(xn - 0.55) ** 2;
    const v = (LOOK.base + LOOK.haze * band + LOOK.door * g + shaft) * floor * roof * edge;
    return [v, 0.85 * g];
  };
  const bgv = new Float32Array(LW * LH), bgw = new Float32Array(LW * LH);
  for (let j = 0; j < LH; j++) for (let i = 0; i < LW; i++) { const [v, w] = void_(i - MARGIN, j - MARGIN); bgv[j * LW + i] = v; bgw[j * LW + i] = w; }
  const bg = (x, y) => { const k = (clamp(Math.round(y), -MARGIN, H + MARGIN - 1) + MARGIN) * LW + clamp(Math.round(x), -MARGIN, W + MARGIN - 1) + MARGIN; return [bgv[k], bgw[k]]; };

  // A painted layer at its mapping: paint(x1, y1, s, hv) gives [v, warm] or null; the fog of the extra distance and
  // the fade as its detail goes under a pixel on top.
  const mapped = (M, paint, opts) => (M.a < 0.02 ? null : layer((x, y) => {
    const x1 = M.x(x + 0.5) - 0.5 * M.s, y1 = M.y(y + 0.5) - 0.5 * M.s;
    if (!inside(x1)) return null;
    const [hv, hw] = bg(x, y), p = paint(x1, y1, M.s, hv, hw);
    if (!p) return null;
    return [p[0] * M.T + hv * (1 - M.T), (p[2] ?? 1) * M.a, p[1]];
  }, opts));

  // Far: pillars from beyond the ceiling down into the abyss's fog, and between two of them a battered dam wall
  // in courses, slots in rows, a lit door at its foot. Values a shade under the haze, sinking into it lower down.
  const pillars = [[0.035, 13], [0.205, 15], [0.37, 11], [0.505, 9], [0.87, 16], [0.985, 12]].map(([u, w]) => [u * W, w * (W / 400)]);
  const dam = { x0: 0.53 * W, x1: 0.77 * W, top: 0.235 * H };
  // Slots in the dam's face: one pixel at the middle of a 5 x 6 cell, a third of the cells.
  const slot = (x, y) => x % 5 === 2 && y % 6 === 3 && mulberry(Math.floor(x / 5) * 977 + Math.floor(y / 6) * 31 + SEED)() < 0.34;
  const far = mapped(MF, (x, y, s, hv, hw) => {
    const yn = y / H, sink = smooth(0.42, 0.72, yn);
    let v = null;
    for (const [px, pw] of pillars) {
      const dx = x - px;
      if (Math.abs(dx) > pw / 2) continue;
      v = hv * 0.6 + 0.004;
      // Joints every 22 px; the edge toward the door catches it.
      if (crossing(y, 22, s)) v -= 0.004;
      if (Math.sign(door[0] - px) * dx > pw / 2 - 1.5 * s) v += 0.01 * (1 - sink);
      break;
    }
    const batter = (y - dam.top) * 0.12;
    if (v === null && y + s > dam.top && x >= dam.x0 - batter && x <= dam.x1 + batter) {
      v = hv * 0.7 + 0.003;
      if (crossing(y - Math.round(dam.top), 4, s)) v -= 0.004;
      if (s < 1.5 && slot(Math.floor(x - dam.x0 + 400), Math.floor(y - dam.top)) && yn < 0.42) v -= 0.014;
      // The crest: a lighter lip.
      if (y < dam.top + Math.max(1, s)) v += 0.012;
      // The door: two wide, seven high, lit, with a spill on the ground before it.
      const ddx = x - door[0], ddy = door[1] - y;
      if (ddx > -s && ddx < 2 && ddy > -s && ddy < 7) return [0.19 - 0.012 * Math.max(0, ddy), 1, 1];
      if (Math.abs(ddx - 0.5) <= 4 && ddy < 0 && ddy > -3) return [v + 0.035 * (1 - Math.abs(ddx - 0.5) / 5) * (1 + ddy / 3), 1, 1];
    }
    if (v === null) return null;
    return [v * (1 - sink) + hv * sink, hw];
  });

  // Mid: stepped terraces on the left, a viaduct on arches across the upper left, and a stair rising leftward from
  // the right that stops in the air, a thin stringer under it. Darker than the far, lit on the door's side.
  const steps = [[-MARGIN, 0.3 * H], [0.06 * W, 0.34 * H], [0.11 * W, 0.39 * H], [0.155 * W, 0.45 * H], [0.195 * W, 0.52 * H], [0.23 * W, 0.6 * H]];
  const deck = { x0: 0.14 * W, x1: 0.6 * W, y0: 0.15 * H, y1: 0.18 * H };
  const piers = [0.14, 0.3, 0.45, 0.6].map((u) => u * W), pierW = 0.022 * W;
  const stair = { x0: 0.92 * W, y0: 0.62 * H, x1: 0.71 * W, y1: 0.3 * H };
  const mid = mapped(MM, (x, y, s, hv, hw) => {
    const yn = y / H, sink = smooth(0.5, 0.8, yn), lip = Math.max(1, s);
    let v = null, lit = false;
    // Terraces: each step's top a lit line.
    for (let i = steps.length - 1; i >= 0; i--) {
      const [sx, sy] = steps[i], ex = i + 1 < steps.length ? steps[i + 1][0] : 0.27 * W;
      if (x >= sx && x < ex && y + s > sy) { v = 0.032; lit = y < sy + lip; break; }
    }
    // The viaduct: deck, piers, round arches between them.
    if (v === null && x >= deck.x0 - pierW / 2 && x <= deck.x1 + pierW / 2 && y + s > deck.y0) {
      const onDeck = y <= deck.y1;
      const pier = piers.some((p) => Math.abs(x - p) <= pierW / 2);
      let under = false;
      for (let i = 0; i + 1 < piers.length; i++) {
        const a = piers[i] + pierW / 2, b = piers[i + 1] - pierW / 2;
        if (x <= a || x >= b) continue;
        const ax = (a + b) / 2, rx = (b - a) / 2, ry = rx * 0.9;
        const e = ((x - ax) / rx) ** 2 + ((y - (deck.y1 + ry)) / ry) ** 2;
        under = y < deck.y1 + ry && e > 1 && y > deck.y1;
      }
      if (onDeck || pier || under) { v = 0.036; lit = onDeck && y < deck.y0 + lip; }
    }
    // The stair: a run of 2 x 2 px steps on a stringer 3 px deep, ending at its top in nothing.
    if (v === null && x >= stair.x1 && x <= stair.x0) {
      const t = (stair.x0 - x) / (stair.x0 - stair.x1), line = stair.y0 + (stair.y1 - stair.y0) * t;
      const tread = line - (s < 1.5 ? Math.floor(x - stair.x1) % 2 : 1);
      if (y + s > tread && y <= line + 4) { v = 0.04; lit = y < tread + lip; }
      // Two thin legs from the stringer into the fog, at least a pixel.
      const leg = Math.max(1, s * 0.6);
      if (v === null && (Math.abs(x - (0.85 * W)) < leg || Math.abs(x - (0.78 * W)) < leg) && y > line + 4) v = 0.034;
    }
    if (v === null) return null;
    if (lit) v += 0.014;
    return [v * (1 - sink) + hv * 0.8 * sink, lit ? hw * 0.6 : 0];
  });

  // Haze over the abyss and a thinner band higher, in slow wisps; periodic in x so it wraps as it drifts. (The x1
  // painting's rank of ghost pillars drew 22 numbers first; the great pillars are those now, the draws kept.)
  for (let i = 0; i < 22; i++) rand();
  const n1 = noise1(rand, 9), n2 = noise1(rand, 23);
  const wisps = MH.a >= 0.02 && layer((x, y) => {
    const u = (x + MARGIN) / LW, y1 = MH.y(y + 0.5);
    const low = Math.exp(-(((y1 - 0.6 * H) / (0.09 * H)) ** 2)), high = Math.exp(-(((y1 - 0.33 * H) / (0.05 * H)) ** 2));
    const a = MH.a * (0.7 * low + 0.25 * high) * (0.25 + 0.6 * n1(u * 9) + 0.3 * n2(u * 23));
    if (a < 0.03) return null;
    const [hv, hw] = bg(x, y);
    return [hv * 1.12 + 0.02, Math.min(a, 0.7), hw];
  }, { wide: true });

  // Near: the ceiling's slab with deep beams hanging from it, and a pillar at the left edge, nearly black, its right
  // edge lit. The slab is a few px thick over the x1 view's top; the pillar runs on up and down.
  const beams = [0.1, 0.32, 0.56, 0.8].map((u) => u * W), beamW = 0.035 * W;
  // It is the alcove's own roof: once the eye climbs past it, it goes, faster than its detail would.
  MN.a *= smooth(0.4, 0.8, MN.q);
  const near = mapped(MN, (x, y, s) => {
    const yn = y / H, top = y + s > -MARGIN - 6;
    const slab = top && yn < 0.045, beam = top && yn < 0.1 && beams.some((b) => Math.abs(x - b) <= beamW / 2);
    const pillar = x < 0.055 * W;
    if (!slab && !beam && !pillar) return null;
    let v = 0.013;
    if (beam && !slab && y > 0.1 * H - 1.5 * s) v += 0.01;
    if (slab && y > 0.045 * H - 1.5 * s && !pillar) v += 0.008;
    if (pillar && x > 0.055 * W - 1.5 * Math.max(1, s)) v += 0.016 * (1 - smooth(0.4, 0.9, yn));
    return [v, 0];
  });

  // The cavern beyond, drawn into one raster with each pixel's distance: the vault, the arcades and the lamps, each
  // only where it is nearer than what is there. A pixel starts as the void.
  const val = Float32Array.from(bgv), tin = Float32Array.from(bgw), dist = new Float32Array(LW * LH).fill(Infinity);
  const at = (x, y) => (y + MARGIN) * LW + x + MARGIN;

  // The vault, where each row above the eye meets it, ribbed along the great pillars' grid, nearly lost.
  for (let y = -MARGIN; y < Math.min(hor, H + MARGIN); y++) {
    const Z = cam.hit(y + 0.5, CEIL);
    if (!(Z < 4e5)) continue;
    const T = through(Z, h, CEIL);
    if (T < 0.01) continue;
    const pxX = Z / f, pxZ = (Z * Z) / (f * (CEIL - h)), Zw = Z - D0;
    const rib = (e, px, span) => (px > span / 4 ? 120 / span : clamp((60 - e) / px + 0.5, 0, 1));
    const ez = Math.abs(((Zw - TITAN.from) % TITAN.row + TITAN.row) % TITAN.row - TITAN.row / 2);
    for (let x = -MARGIN; x < W + MARGIN; x++) {
      const X = cam.X(x + 0.5, Z), lx = ((X % TITAN.span) + TITAN.span) % TITAN.span, ex = Math.min(lx, TITAN.span - lx);
      const r = Math.max(rib(ex, pxX, TITAN.span), rib(TITAN.row / 2 - ez, pxZ, TITAN.row));
      const v = 0.012 + 0.02 * r, i = at(x, y);
      val[i] = v * T + bgv[i] * (1 - T); dist[i] = Z;
    }
  }

  // An arcade row: R { Zw, Xa, Xb, Yf, X0 } of tier A. A pixel's cover is the share of it the masonry fills at its
  // height: piers, arch rings, the solid above; averaged once a bay is under two pixels, so a far arcade reads as its
  // banding, not as noise.
  function cover(A, R, X, Y, px) {
    const foot = A.foot ?? R.Yf;
    if (Y > R.Yf + A.top || Y < foot) return 0;
    const r = (A.span - A.pier) / 2, open = Y - (R.Yf + A.imp);
    if (px > A.span / 2) return open < 0 ? A.pier / A.span : open > r ? 1 : 1 - ((2 * r) / A.span) * Math.sqrt(1 - (open / r) ** 2);
    const loc = (((X - R.X0) % A.span) + A.span) % A.span, e = Math.min(loc, A.span - loc);
    const half = open < 0 ? A.pier / 2 : open > r ? A.span / 2 : A.span / 2 - Math.sqrt(r * r - open * open);
    return clamp((half - e) / px + 0.5, 0, 1);
  }
  function arcade(A, R) {
    const Z = D0 + R.Zw, px = Z / f;
    const x0 = Math.max(-MARGIN, Math.floor(cam.sx(R.Xa, Z))), x1 = Math.min(W + MARGIN - 1, Math.ceil(cam.sx(R.Xb, Z)));
    if (x0 > x1) return;
    const y0 = Math.max(-MARGIN, Math.floor(cam.sy(R.Yf + A.top, Z))), y1 = Math.min(H + MARGIN - 1, Math.ceil(cam.sy(A.foot ?? R.Yf, Z)));
    if (y0 > y1) return;
    const coursePx = A.course / px;
    for (let y = y0; y <= y1; y++) {
      const Y = cam.Y(y + 0.5, Z), T = through(Z, h, Y);
      if (T < 0.004) continue;
      let v = A.v;
      if (coursePx > 3 && Math.floor(Y / A.course) !== Math.floor((Y + px) / A.course)) v -= 0.006;
      if (Y > R.Yf + A.top - Math.max(px, 0.4)) v += 0.012;
      for (let x = x0; x <= x1; x++) {
        const i = at(x, y);
        if (dist[i] <= Z) continue;
        const X = cam.X(x + 0.5, Z);
        if (X < R.Xa || X > R.Xb) continue;
        const c = cover(A, R, X, Y, px);
        if (c <= 0) continue;
        const o = v * T + bgv[i] * (1 - T);
        val[i] = o * c + val[i] * (1 - c); tin[i] *= 1 - c;
        if (c > 0.5) dist[i] = Z;
      }
    }
  }
  // A lamp at (X, Y, Zw) of intensity I: a pixel at its brightness by Allard's law, scattered into a halo by the fog
  // it is seen through.
  function lamp(X, Y, Zw, I) {
    const Z = D0 + Zw;
    if (Z <= 1) return;
    const sx = cam.sx(X, Z), sy = cam.sy(Y, Z);
    if (sx < -MARGIN - 3 || sx >= W + MARGIN + 3 || sy < -MARGIN - 3 || sy >= H + MARGIN + 3) return;
    const T = through(Z, h, Y), d2 = Z * Z + (Y - h) ** 2, E = (I * T) / d2;
    const L = Math.min(ALLARD.max, ALLARD.k * Math.log10(E / ALLARD.E0));
    if (L < 0.02) return;
    const sg = 0.55 + 1.6 * (1 - T), R = Math.ceil(2.2 * sg);
    for (let dy = -R; dy <= R; dy++) for (let dx = -R; dx <= R; dx++) {
      const x = Math.floor(sx) + dx, y = Math.floor(sy) + dy;
      if (x < -MARGIN || x >= W + MARGIN || y < -MARGIN || y >= H + MARGIN) continue;
      const i = at(x, y);
      if (dist[i] < Z - 1) continue;
      const r2 = (x + 0.5 - sx) ** 2 + (y + 0.5 - sy) ** 2, g = (dx === 0 && dy === 0 ? 1 : 0.45) * L * Math.exp(-r2 / (2 * sg * sg));
      if (g < 0.004) continue;
      val[i] += g * (1 - val[i]); tin[i] = Math.max(tin[i], Math.min(1, g * 6));
      if (dist[i] === Infinity) dist[i] = Z;
    }
  }

  // The world, laid out once in metres from the play plane whatever the scale, wide enough for the widest view.
  const reach = (Zw) => (6600 + Zw) * 0.55;
  const items = [];
  const tierRows = (A, tier) => {
    let n = 0;
    for (let Zw = A.from; Zw < A.to; Zw *= A.grow, n++) {
      const r = mulberry(SEED * 1000 + tier * 100 + n), X1 = reach(Zw);
      let X = -X1 + r() * A.gap[1];
      while (X < X1) {
        const len = A.len[0] + (A.len[1] - A.len[0]) * r() ** 2, R = { Zw: Zw * (0.97 + 0.06 * r()), Xa: X, Xb: X + len, Yf: A.floor[0] + (A.floor[1] - A.floor[0]) * r(), X0: X + A.pier / 2 };
        items.push({ Z: R.Zw, draw: () => arcade(A, R) });
        const I = tier === 1 ? ALLARD.hypo : ALLARD.viaduct, k0 = Math.ceil((R.Xa - R.X0) / A.span), k1 = Math.floor((R.Xb - R.X0) / A.span);
        for (let k = k0; k <= k1; k++) {
          if (hash(k, n * 7 + tier, SEED + 60) > (tier === 1 ? 0.12 : 0.25)) continue;
          const Y = tier === 1 ? R.Yf + 3.2 : R.Yf + A.top + 1.2;
          items.push({ Z: R.Zw - A.pier, draw: () => lamp(R.X0 + k * A.span, Y, R.Zw - A.pier / 2 - 0.3, I) });
        }
        X += len + A.gap[0] + (A.gap[1] - A.gap[0]) * r();
      }
    }
  };
  tierRows(HYPO, 1);
  tierRows(VIADUCT, 2);
  for (let Zw = TITAN.from, n = 0; Zw < TITAN.to; Zw += TITAN.row, n++) {
    const X1 = reach(Zw), R = { Zw, Xa: -X1, Xb: X1, Yf: 0, X0: TITAN.span / 2 };
    items.push({ Z: Zw, draw: () => arcade(TITAN, R) });
    // Beacons in rings up the pillars, on the side toward the eye.
    for (let k = Math.ceil(-X1 / TITAN.span - 0.5); k * TITAN.span < X1; k++) for (const [j, Y, p] of [[0, 380, 0.4], [1, 1250, 0.12]]) {
      if (hash(k, n * 3 + j, SEED + 61) > p) continue;
      items.push({ Z: Zw - TITAN.pier, draw: () => lamp(R.X0 + k * TITAN.span, Y, Zw - TITAN.pier / 2 - 2, ALLARD.titan) });
    }
  }
  // Glows down in the abyss, under the mist.
  const ar = mulberry(SEED + 70);
  for (let n = 0; n < 500; n++) {
    const Zw = 500 * Math.exp(ar() * Math.log(120)), X = (2 * ar() - 1) * reach(Zw), Y = -150 - 2400 * ar() ** 2;
    items.push({ Z: Zw, draw: () => lamp(X, Y, Zw, ALLARD.abyss) });
  }
  // The far door, as a light once its painting has gone under a pixel.
  if (MF.a < 1) {
    const X = ((door[0] + 1 - cx) * MF.Z1) / f, Y = cam1.h - ((door[1] - 3 - cam1.hor) * MF.Z1) / f;
    items.push({ Z: MF.Z1 - cam1.D0, draw: () => lamp(X, Y, MF.Z1 - cam1.D0, ALLARD.door * (1 - MF.a)) });
  }
  items.sort((a, b) => b.Z - a.Z);
  for (const it of items) it.draw();

  // The mist decks: where a row below the eye passes down through a deck's height nearer than what is drawn, the
  // deck's light over it, in streaks along the view.
  const n3 = noise1(rand, 17);
  for (const D of MIST) {
    if (D.Y >= h) continue;
    for (let y = Math.ceil(hor); y < H + MARGIN; y++) {
      const Z = cam.hit(y + 0.5, D.Y);
      if (!(Z < 4e5)) continue;
      const T = through(Z, h, D.Y);
      if (T < 0.01) continue;
      const band = fbm(0, (Z - D0) / (0.08 * Z + 40), SEED + 80 - D.Y, 2);
      for (let x = -MARGIN; x < W + MARGIN; x++) {
        const i = at(x, y);
        if (dist[i] < Z) continue;
        const a = D.a * T * smooth(0.35, 0.7, band * (0.6 + 0.7 * n3(((x + MARGIN) / LW) * 17 - D.Y * 0.37)));
        if (a <= 0.002) continue;
        val[i] = val[i] * (1 - a) + (bgv[i] * 1.6 + 0.03) * a;
        if (dist[i] === Infinity) dist[i] = Z;
      }
    }
  }

  // Into bands by distance, each nearer band a subset of the farther, as the mountain does; a band's parallax the
  // median distance of what it alone shows.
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
  const median = (a) => { if (!a.length) return Infinity; a.sort((p, q) => p - q); return a[a.length >> 1]; };
  const bandZ = own.map((a, b) => Math.max(median(a), b ? BANDS[b] : 7 * D0));
  const sky = layer((x, y) => [bgv[at(x, y)], 1, bgw[at(x, y)]]);

  const ordered = [[Infinity, { c: sky, par: Math.min(0.5, cam.par(bandZ[0])) }]];
  bands.forEach((b, k) => own[k].length && ordered.push([bandZ[k], { c: b.canvas(), par: cam.par(bandZ[k]) }]));
  if (far) ordered.push([MF.Zm, { c: far, par: MF.par }]);
  if (mid) ordered.push([MM.Zm, { c: mid, par: MM.par }]);
  if (wisps) ordered.push([MH.Zm, { c: wisps, par: MH.par, drift: DRIFT * MH.q }]);
  if (near) ordered.push([MN.Zm, { c: near, par: MN.par }]);
  ordered.sort((a, b) => b[0] - a[0]);
  return ordered.map(([, l]) => l);
}
