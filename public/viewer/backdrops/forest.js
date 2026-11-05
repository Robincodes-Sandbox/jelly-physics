// A quiet old forest (#177): pale trunks disappear into the clearing, shafts cross
// the middle distance, black branches frame it. Only the falling leaves redraw.
import { MARGIN, mulberry, smooth, noise1, tile, painter, wind } from './kit.js';
import { leaves } from './leaves.js';

const SEED = 17704;
const LOOK = { shade: [0.78, 1, 0.92], light: [1.35, 1.12, 0.7], base: 0.065, mist: 0.29, floor: 0.88 };
const colour = (v, t) => LOOK.shade.map((c, i) => v * (c + (LOOK.light[i] - c) * t));
// Noise tiles, bark and canopy choices are in play pixels; depths are pointer travel.
const TEX = { w: 256, h: 128, canopyCells: 9, barkKnots: 127 };
const FAR = { n: 22, width: [2, 4], base: 0.72, spread: 0.12, value: 0.14, haze: 0.65, par: 1.4 };
const MID = { positions: [-0.025, 0.12, 0.285, 0.69, 0.84, 1.025], width: [6, 12], base: 0.9, spread: 0.06, value: 0.055, haze: 0.13, par: 4 };
const NEAR = { positions: [0.01, 1.025], width: [25, 34], base: 1.08, spread: 0, value: 0.012, haze: 0, par: 9 };
const SHAFTS = [[0.16, 0.025, 0.16], [0.28, 0.045, 0.12], [0.39, 0.018, 0.09]];
const mix = (a, b, k) => a + (b - a) * k;

export function build(W, H) {
  const rand = mulberry(SEED), paint = painter(W, H, colour), unit = W / 400;
  const canopy = tile(rand, TEX.w, TEX.h, TEX.canopyCells, 4, 0.55), bark = noise1(rand, TEX.barkKnots);
  const grain = (x, y) => canopy[(((Math.floor(y) % TEX.h) + TEX.h) % TEX.h) * TEX.w + ((Math.floor(x) % TEX.w) + TEX.w) % TEX.w];
  const air = (x, y) => {
    const yn = y / H, clearing = Math.exp(-(((x / W - 0.43) / 0.45) ** 2) - (((yn - 0.45) / 0.35) ** 2));
    const floor = 1 - LOOK.floor * smooth(0.58, 1.02, yn), roof = 0.6 + 0.4 * smooth(-0.1, 0.3, yn);
    return (LOOK.base + LOOK.mist * clearing) * floor * roof;
  };
  const sky = paint((x, y) => [air(x, y), 1, 0.2 + 0.45 * (1 - smooth(0, 0.75, y / H))]);

  function trees(spec) {
    const positions = spec.positions || Array.from({ length: spec.n }, (_, i) => (i + rand() * 0.7) / (spec.n - 1));
    return positions.map((u) => {
      const x = u * W, width = mix(...spec.width, rand()) * unit, base = H * (spec.base + spec.spread * (rand() - 0.5));
      const bend = (rand() - 0.5) * width * 1.5, phase = rand() * TEX.barkKnots;
      const branches = Array.from({ length: spec === FAR ? 2 : 4 }, (_, i) => {
        const side = i % 2 ? -1 : 1, y = H * (0.08 + 0.12 * i + rand() * 0.06);
        return { y, side, reach: width * (2 + 2 * rand()), rise: H * (0.05 + 0.05 * rand()) };
      });
      return { x, width, base, bend, phase, branches };
    });
  }
  function trunks(spec, list) {
    return paint((x, y) => {
      for (const tree of list) {
        if (y > tree.base) continue;
        const yn = y / tree.base, centre = tree.x + tree.bend * (1 - yn) ** 2;
        const root = smooth(0.72, 1, yn), half = tree.width * (0.32 + 0.18 * yn + 0.8 * root ** 3);
        const dx = x - centre, edge = 0.6 * unit * (bark(y * 0.12 + tree.phase) - 0.5);
        let inside = Math.abs(dx) < half + edge, limb = false;
        if (!inside) for (const branch of tree.branches) {
          const along = dx * branch.side, u = along / branch.reach;
          if (u <= 0 || u >= 1) continue;
          const line = branch.y - branch.rise * u + tree.width * 0.2 * Math.sin(u * Math.PI);
          if (Math.abs(y - line) < Math.max(0.5, tree.width * 0.14 * (1 - u))) { inside = true; limb = true; break; }
        }
        if (!inside) continue;
        // Long split bark, small horizontal scars and roots catching the clearing.
        const streak = bark((dx + tree.phase) * 1.3 + 0.16 * bark(y * 0.17));
        const ridge = bark(dx * 2 + tree.phase + Math.floor(y / 13) * 0.17);
        const lightSide = dx < -half + 1.4 * unit && x > W * 0.3;
        let v = spec.value * (0.72 + 0.42 * streak + 0.18 * ridge);
        if (lightSide) v += spec === NEAR ? 0.012 : 0.027;
        if (limb) v *= 0.85;
        const fog = spec.haze + (1 - spec.haze) * 0.75 * smooth(0.62, 1.04, yn);
        return [mix(v, air(x, y), fog * (spec === NEAR ? 0 : 1)), 1, lightSide ? 0.65 : 0.06];
      }
      return null;
    });
  }
  function crown({ bottom, amplitude, value, haze, offset, density }) {
    return paint((x, y) => {
      const noise = grain(x * 0.65 + offset, y * 0.7), fine = grain(x * 2 + offset, y * 2);
      const edge = H * (bottom + amplitude * (noise - 0.5));
      if (y > edge || noise + fine * 0.23 < density + 0.2 * smooth(-0.05, bottom, y / H)) return null;
      const light = 0.7 + 0.4 * noise + 0.12 * fine;
      return [mix(value * light, air(x, y), haze), 1, 0.12];
    });
  }
  const farTrees = trees(FAR), midTrees = trees(MID), nearTrees = trees(NEAR);
  const far = trunks(FAR, farTrees), mid = trunks(MID, midTrees), near = trunks(NEAR, nearTrees);
  const farCrown = crown({ bottom: 0.28, amplitude: 0.27, value: 0.12, haze: 0.45, offset: 0, density: 0.22 });
  const midCrown = crown({ bottom: 0.16, amplitude: 0.22, value: 0.041, haze: 0.1, offset: 91, density: 0.27 });
  const shafts = paint((x, y) => {
    const yn = y / H;
    let alpha = 0;
    for (const [start, width, strength] of SHAFTS) {
      const centre = W * (start + 0.36 * yn), half = W * width * (0.45 + yn);
      alpha += strength * (1 - smooth(half * 0.7, half, Math.abs(x - centre)));
    }
    alpha *= smooth(-0.02, 0.12, yn) * (1 - smooth(0.45, 0.9, yn));
    // Alpha is Bayer-quantised by the painter; the light stays a thin veil.
    return alpha > 0 ? [0.46, alpha, 0.94] : null;
  });
  const wisps = noise1(rand, 17);
  const mist = paint((x, y) => {
    const low = Math.exp(-(((y / H - 0.65) / 0.07) ** 2)), high = Math.exp(-(((y / H - 0.43) / 0.06) ** 2));
    const opacity = (0.24 * low + 0.08 * high) * (0.4 + 0.6 * wisps((x + MARGIN) * 17 / (W + 2 * MARGIN)));
    return [air(x, y) * 1.2 + 0.025, opacity, 0.25];
  });
  const hanging = paint((x, y) => {
    const edge = H * (0.035 + 0.15 * grain(x * 0.8 + 37, 13));
    const n = grain(x * 1.7, y * 1.5 + 49), tip = grain(x * 4, y * 2);
    if (y > edge || n + tip * 0.3 < 0.48 + 0.28 * smooth(0, edge, y)) return null;
    return [0.012 + 0.009 * n, 1, 0];
  });
  const shoots = Array.from({ length: Math.ceil(W / 4) }, (_, i) => {
    const x = i * 4 + rand() * 4, y = H * (0.94 + rand() * 0.06), height = H * (0.015 + rand() * 0.06);
    return { x, y, height, lean: (rand() - 0.5) * height };
  });
  const undergrowth = paint((x, y) => {
    const edge = H * (0.965 - 0.025 * grain(x * 0.6, 71));
    if (y >= edge) return [0.012 + 0.008 * grain(x, y), 1, 0.1];
    if (y < H * 0.85) return null;
    for (const shoot of shoots) {
      const u = (shoot.y - y) / shoot.height;
      if (u < 0 || u > 1) continue;
      const dx = x - shoot.x - shoot.lean * u;
      const stem = Math.abs(dx) < 0.45;
      const frond = Math.abs(dx) < shoot.height * 0.32 * (1 - u) && Math.abs(((u * 5) % 1) - Math.abs(dx) / shoot.height) < 0.13;
      if (stem || frond) return [0.018 + 0.012 * (1 - u), 1, 0.1];
    }
    return null;
  });
  const flow = wind(rand, W, H, { breeze: 3, swirl: 8, gust: 5 });
  return [
    { c: sky, par: 0.3 }, { c: far, par: FAR.par }, { c: farCrown, par: 1.8 },
    { c: shafts, par: 2.3 }, { c: mid, par: MID.par }, { c: midCrown, par: 4.3 },
    leaves(W, H, rand, flow, { n: 140, z0: 0, z1: 0.5, size: 0 }),
    { c: mist, par: 4.6 }, { c: near, par: NEAR.par }, { c: hanging, par: 9.5 }, { c: undergrowth, par: 9 },
    leaves(W, H, rand, flow, { n: 60, z0: 0.5, z1: 1, size: 1 }),
  ];
}
