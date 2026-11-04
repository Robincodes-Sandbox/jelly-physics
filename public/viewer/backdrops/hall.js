// The underground hall (pixel-game-4#50), the sandbox's first backdrop and its default. Far off, colossal pillars and a
// dam wall with one lit door at its foot; nearer, stepped terraces, a viaduct on arches and a stair that stops in the
// air; nearest, the ceiling's beams and a pillar at the edge. A pale haze far off with the structures dark against
// it, darkest at the floor where matter piles (ADR 0083). Built once from a fixed seed; nothing is drawn a frame, the
// haze only drifts.
// POTENTIAL: a seed per start, so each sandbox opens on a different hall; a slow swing of the far door's light.
import { MARGIN, mulberry, smooth, noise1, painter } from './kit.js';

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

// The hall for a view of W x H play pixels: the layers, back to front, each a canvas (W + 2 MARGIN) wide (twice that
// for a drifting one) with its parallax in play px at the pointer's full travel.
export function build(W, H) {
  const rand = mulberry(SEED);
  const LW = W + 2 * MARGIN;
  // Rows from the top: the haze's brightest band, the far door, the abyss's fog line.
  const HZ = 0.47 * H, door = [Math.round(0.635 * W), Math.round(0.455 * H)];
  // The void's value at (x, y): dark overhead, a band of haze at mid height, a glow about the far door, a shaft of
  // light from the roof, and falling to near black toward the floor. `warm` 0..1 tints toward the light's colour.
  // The farthest rank of pillars is in it, a shade under the haze.
  const ghosts = Array.from({ length: 11 }, (_, i) => [((i + 0.3 + 0.4 * rand()) / 11) * W, 3 + 3 * rand()]);
  const void_ = (x, y) => {
    const yn = y / H, xn = x / W;
    const band = Math.exp(-(((y - HZ) / (0.22 * H)) ** 2));
    const g = Math.exp(-(((x - door[0]) / (0.15 * W)) ** 2) - (((y - door[1]) / (0.1 * H)) ** 2));
    const sx = (LOOK.shaft[0] + LOOK.shaft[1] * yn) * W, shaft = LOOK.shaft[2] * Math.exp(-(((x - sx) / (0.035 * W)) ** 2)) * (1 - smooth(0.15, 0.7, yn));
    const floor = 1 - 0.78 * smooth(0.5, 0.97, yn), roof = 0.45 + 0.55 * smooth(0.02, 0.32, yn);
    const edge = 1 - 0.4 * Math.abs(xn - 0.55) ** 2;
    let v = (LOOK.base + LOOK.haze * band + LOOK.door * g + shaft) * floor * roof * edge;
    if (ghosts.some(([gx, gw]) => Math.abs(x - gx) < gw / 2)) v *= 0.8 + 0.2 * smooth(0.3, 0.75, yn);
    return [v, 0.85 * g];
  };
  const layer = painter(W, H, colour);

  // Far: pillars from beyond the ceiling down into the abyss's fog, and between two of them a battered dam wall
  // in courses, slots in rows, a lit door at its foot. Values a shade under the haze, sinking into it lower down.
  const pillars = [[0.035, 13], [0.205, 15], [0.37, 11], [0.505, 9], [0.87, 16], [0.985, 12]].map(([u, w]) => [u * W, w * (W / 400)]);
  const dam = { x0: 0.53 * W, x1: 0.77 * W, top: 0.235 * H };
  // Slots in the dam's face: one pixel at the middle of a 5 x 6 cell, a third of the cells.
  const slot = (x, y) => x % 5 === 2 && y % 6 === 3 && mulberry(Math.floor(x / 5) * 977 + Math.floor(y / 6) * 31 + SEED)() < 0.34;
  const far = layer((x, y) => {
    const [hv, hw] = void_(x, y), yn = y / H;
    const sink = smooth(0.42, 0.72, yn);
    let v = null;
    for (const [px, pw] of pillars) {
      const dx = x - px;
      if (Math.abs(dx) > pw / 2) continue;
      v = hv * 0.6 + 0.004;
      // Joints every 22 px; the edge toward the door catches it.
      if (y % 22 === 0) v -= 0.004;
      if (Math.sign(door[0] - px) * dx > pw / 2 - 1.5) v += 0.01 * (1 - sink);
      break;
    }
    const batter = (y - dam.top) * 0.12;
    if (v === null && y >= dam.top && x >= dam.x0 - batter && x <= dam.x1 + batter) {
      v = hv * 0.7 + 0.003;
      if ((y - Math.round(dam.top)) % 4 === 0) v -= 0.004;
      if (slot(Math.round(x - dam.x0 + 400), Math.round(y - dam.top)) && yn < 0.42) v -= 0.014;
      // The crest: a lighter lip.
      if (y < dam.top + 1) v += 0.012;
      // The door: two wide, seven high, lit, with a spill on the ground before it.
      const ddx = x - door[0], ddy = door[1] - y;
      if (ddx >= 0 && ddx < 2 && ddy >= 0 && ddy < 7) return [0.19 - 0.012 * ddy, 1, 1];
      if (Math.abs(ddx - 0.5) <= 4 && ddy < 0 && ddy > -3) return [v + 0.035 * (1 - Math.abs(ddx - 0.5) / 5) * (1 + ddy / 3), 1, 1];
    }
    if (v === null) return null;
    return [v * (1 - sink) + hv * sink, 1, hw];
  });

  // Mid: stepped terraces on the left, a viaduct on arches across the upper left, and a stair rising leftward from
  // the right that stops in the air, a thin stringer under it. Darker than the far, lit on the door's side.
  const steps = [[-MARGIN, 0.3 * H], [0.06 * W, 0.34 * H], [0.11 * W, 0.39 * H], [0.155 * W, 0.45 * H], [0.195 * W, 0.52 * H], [0.23 * W, 0.6 * H]];
  const deck = { x0: 0.14 * W, x1: 0.6 * W, y0: 0.15 * H, y1: 0.18 * H };
  const piers = [0.14, 0.3, 0.45, 0.6].map((u) => u * W), pierW = 0.022 * W;
  const stair = { x0: 0.92 * W, y0: 0.62 * H, x1: 0.71 * W, y1: 0.3 * H };
  const mid = layer((x, y) => {
    const [hv, hw] = void_(x, y), yn = y / H;
    const sink = smooth(0.5, 0.8, yn);
    let v = null, lit = false;
    // Terraces: each step's top a lit line.
    for (let i = steps.length - 1; i >= 0; i--) {
      const [sx, sy] = steps[i], ex = i + 1 < steps.length ? steps[i + 1][0] : 0.27 * W;
      if (x >= sx && x < ex && y >= sy) { v = 0.032; lit = y < sy + 1; break; }
    }
    // The viaduct: deck, piers, round arches between them.
    if (v === null && x >= deck.x0 - pierW / 2 && x <= deck.x1 + pierW / 2 && y >= deck.y0) {
      const onDeck = y <= deck.y1;
      const pier = piers.some((p) => Math.abs(x - p) <= pierW / 2);
      let under = false;
      for (let i = 0; i + 1 < piers.length; i++) {
        const a = piers[i] + pierW / 2, b = piers[i + 1] - pierW / 2;
        if (x <= a || x >= b) continue;
        const cx = (a + b) / 2, rx = (b - a) / 2, ry = rx * 0.9;
        const e = ((x - cx) / rx) ** 2 + ((y - (deck.y1 + ry)) / ry) ** 2;
        under = y < deck.y1 + ry && e > 1 && y > deck.y1;
      }
      if (onDeck || pier || under) { v = 0.036; lit = onDeck && y < deck.y0 + 1; }
    }
    // The stair: a run of 2 x 2 px steps on a stringer 3 px deep, ending at its top in nothing.
    if (v === null && x >= stair.x1 && x <= stair.x0) {
      const t = (stair.x0 - x) / (stair.x0 - stair.x1), line = stair.y0 + (stair.y1 - stair.y0) * t;
      const tread = line - ((x - stair.x1) % 2);
      if (y >= tread && y <= line + 4) { v = 0.04; lit = y < tread + 1; }
      // Two thin legs from the stringer into the fog.
      if (v === null && (Math.abs(x - (0.85 * W)) < 1 || Math.abs(x - (0.78 * W)) < 1) && y > line + 4) v = 0.034;
    }
    if (v === null) return null;
    if (lit) v += 0.014;
    return [v * (1 - sink) + hv * 0.8 * sink, 1, lit ? hw * 0.6 : 0];
  });

  // Haze over the abyss and a thinner band higher, in slow wisps; periodic in x so it wraps as it drifts.
  const n1 = noise1(rand, 9), n2 = noise1(rand, 23);
  const haze = layer((x, y) => {
    const u = (x + MARGIN) / LW;
    const low = Math.exp(-(((y - 0.6 * H) / (0.09 * H)) ** 2)), high = Math.exp(-(((y - 0.33 * H) / (0.05 * H)) ** 2));
    const a = (0.7 * low + 0.25 * high) * (0.25 + 0.6 * n1(u * 9) + 0.3 * n2(u * 23));
    if (a < 0.03) return null;
    const [hv, hw] = void_(x, y);
    return [hv * 1.12 + 0.02, Math.min(a, 0.7), hw];
  }, { wide: true });

  // Near: the ceiling's slab with deep beams hanging from it, and a pillar at the left edge, nearly black, its right
  // edge lit.
  const beams = [0.1, 0.32, 0.56, 0.8].map((u) => u * W), beamW = 0.035 * W;
  const near = layer((x, y) => {
    const yn = y / H;
    const slab = yn < 0.045, beam = yn < 0.1 && beams.some((b) => Math.abs(x - b) <= beamW / 2);
    const pillar = x < 0.055 * W;
    if (!slab && !beam && !pillar) return null;
    let v = 0.013;
    if (beam && !slab && yn > 0.1 - 1.5 / H) v += 0.01;
    if (slab && yn > 0.045 - 1.5 / H && !pillar) v += 0.008;
    if (pillar && x > 0.055 * W - 1.5) v += 0.016 * (1 - smooth(0.4, 0.9, yn));
    return [v, 1, 0];
  });

  const sky = layer((x, y) => { const [v, w] = void_(x, y); return [v, 1, w]; });
  return [{ c: sky, par: 0.5 }, { c: far, par: 1.5 }, { c: mid, par: 3.5 }, { c: haze, par: 5, drift: DRIFT }, { c: near, par: 9 }];
}
