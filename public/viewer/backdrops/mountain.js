// A cold valley beneath a broken sky (#177). Three ranges, five suspended stones;
// snow and sky move, all rock, mist and facets are painted only once.
import { MARGIN, mulberry, smooth, clamp, noise1, tile, painter, wind } from './kit.js';
import { churn, snow } from './weather.js';

const SEED = 177;
const LOOK = { cold: [0.86, 0.95, 1.1], pale: [1, 1.02, 1.06] };
const colour = (v, t) => LOOK.cold.map((c, i) => v * (c + (LOOK.pale[i] - c) * t));
const mix = (a, b, k) => a + (b - a) * k;

export function build(W, H) {
  const rand = mulberry(SEED), paint = painter(W, H, colour);
  const air = (y) => 0.25 + 0.17 * smooth(-0.05, 0.55, y / H) - 0.1 * smooth(0.6, 1, y / H);
  const sky = paint((x, y) => [air(y), 1, 0.5]);
  const flow = wind(rand, W, H, { breeze: 3, swirl: 13, gust: 8 });
  const ridge = () => {
    const ns = [noise1(rand, 11), noise1(rand, 23), noise1(rand, 47), noise1(rand, 97)];
    return (x) => ns.reduce((v, f, i) => v + (1 - Math.abs(2 * f(x * (1 << i) * 3.5 / W) - 1)) ** 1.5 / (1 << i), 0) / 1.875;
  };
  function range({ base, amp, rock, cap, haze, par, floor = 0, snowy: wet = 1, strata = 6, rim = 0.008 }) {
    const r = ridge(), seam = ridge(), fleck = noise1(rand, 499), grain = tile(rand, 256, 128, 10, 4, 0.5);
    const top = (x) => H * (base - amp * r(x));
    // The surface smoothed twice over: strata and facets follow this, so they run with the slope and
    // do not jitter from column to column the way the raw ridge does.
    const X0 = -MARGIN - 24, N = Math.ceil(W + 2 * MARGIN + 48);
    const blur = (a, k) => { const o = new Float32Array(N); for (let i = 0; i < N; i++) { let t = 0; for (let j = -k; j <= k; j++) t += a[clamp(i + j, 0, N - 1)]; o[i] = t / (2 * k + 1); } return o; };
    const raw = Float32Array.from({ length: N }, (_, i) => top(X0 + i));
    const sm = blur(blur(raw, 4), 4), bd = blur(blur(raw, 12), 12);
    const at = (a, x) => a[clamp(Math.round(x - X0), 0, N - 1)];
    const gr = (u, v) => grain[((v & 127) << 8) + (u & 255)];
    const c = paint((x, y) => {
      const ty = at(raw, x);
      if (y < ty) return null;
      const depth = y - ty, tm = at(sm, x), q = y - tm;
      const slope = (at(bd, x + 4) - at(bd, x - 4)) / 8, fine = (at(sm, x + 2) - at(sm, x - 2)) / 4;
      const alt = 1 - ty / H;
      const side = clamp(0.5 - 0.5 * slope, 0, 1);
      const sheet = Math.floor((q + 3 * seam(x * 0.4)) / strata);
      const edge = ((q + 3 * seam(x * 0.4)) / strata) - sheet;
      const facet = Math.floor((x + 0.7 * q * Math.sign(slope || 1)) / (6 + 8 * seam(sheet * 0.3 + x * 0.02)));
      const tone = Math.sin(facet * 12.9898 + sheet * 4.1) * 0.5;
      const bite = gr(Math.round(x * 1.6 + q * 0.5), Math.round(q * 0.9)) - 0.5;
      let lit = clamp(0.9 * side + 0.15 + 0.4 * tone - (edge < 0.18 && bite > -0.1 ? 0.16 : 0), 0.05, 1);
      lit = clamp(lit + 0.25 * bite, 0.03, 1);
      const flat = 1 - clamp(Math.abs(fine) * 0.9, 0, 1);
      const ragged = 5 * (gr(Math.round(x * 2), 40) - 0.5);
      const capDepth = H * (rim + 0.075 * alt * alt * wet) * (0.25 + 1.4 * gr(Math.round(x * 0.5), 90)) * (0.5 + 0.8 * flat) + ragged;
      const ledge = edge < 0.34 + 0.4 * flat && flat > 0.3 && gr(Math.round(x * 0.8 + q), sheet * 5) > 0.84 - 0.3 * alt * wet;
      const gully = gr(Math.round(x * 0.9 + q * 0.4), Math.round(q * 0.12)) > 0.8 - 0.25 * alt * wet && depth < H * 0.22 * wet && Math.abs(slope) > 0.25;
      const onSnow = depth < capDepth || ((ledge || gully) && depth < H * 0.3);
      let v = onSnow ? cap * (0.82 + 0.35 * lit) + 0.015 * (gr(x, y) - 0.5) : rock * (0.35 + 1.25 * lit);
      const fog = clamp(haze + (1 - haze) * smooth(base - 0.06, base + 0.19, y / H), 0, 1);
      v = mix(v, air(y), fog * (1 - floor));
      v *= 1 - floor * smooth(0.72, 1.06, y / H);
      return [v, 1, onSnow ? 0.8 : 0.1];
    });
    return { c, par };
  }
  function stone({ x, y, w, h, shape, par, haze, phase }) {
    const edge = noise1(rand, 37);
    const c = paint((px, py) => {
      const yy = py / h, shear = (yy - 0.5) * 2;
      const left = shape === 'shard' ? yy * w * 0.42 : 1 + shear;
      const right = shape === 'shard' ? w - yy * w * 0.42 : w - 2 + shear;
      if (px < left || px > right || py < 1 || py > h - 2) return null;
      if (shape === 'pierced' && px > w * 0.36 && px < w * 0.7 && yy > 0.25 && yy < 0.53) return null;
      let v = 0.07 + (px < left + 1.4 ? 0.065 : 0) + (px > right - 2 ? -0.025 : 0);
      v += 0.008 * edge(py * 0.7);
      if (shape === 'seam' && Math.abs(px - w * 0.58 - shear) < 0.5) v += 0.08;
      if (py < 2) v = 0.34;
      return [mix(v, air(y), haze), 1, 0.25];
    }, { w: Math.ceil(w + 3), h: Math.ceil(h), x0: 0, y0: 0 });
    return { c, x, y, par, bob: [1.5 + rand() * 1.5, 6 + rand() * 5, phase] };
  }
  const mistNoise = noise1(rand, 13);
  const mist = paint((x, y) => {
    const band = Math.exp(-(((y / H - 0.64) / 0.08) ** 2)) + 0.5 * Math.exp(-(((y / H - 0.8) / 0.05) ** 2));
    return [air(y) * 1.05, Math.min(0.55, band * (0.25 + 0.3 * mistNoise((x + MARGIN) * 13 / (W + 2 * MARGIN)))), 0.5];
  }, { wide: true });
  return [
    { c: sky, par: 0.2 }, churn(W, H, rand, { colour, base: air }),
    range({ base: 0.56, amp: 0.32, rock: 0.26, cap: 0.62, haze: 0.45, par: 1.2 }),
    stone({ x: W * 0.19, y: H * 0.16, w: 5, h: 20, par: 1.8, haze: 0.65, phase: 0 }),
    stone({ x: W * 0.76, y: H * 0.09, w: 9, h: 30, shape: 'pierced', par: 1.8, haze: 0.55, phase: 2 }),
    range({ base: 0.72, amp: 0.28, rock: 0.14, cap: 0.56, haze: 0.2, par: 3, snowy: 1.6 }),
    snow(W, H, rand, flow, { n: 500, z0: 0, z1: 0.5, colour }),
    stone({ x: W * 0.36, y: H * 0.34, w: 10, h: 32, shape: 'pierced', par: 4.5, haze: 0.22, phase: 1 }),
    stone({ x: W * 0.82, y: H * 0.4, w: 7, h: 30, shape: 'shard', par: 4.5, haze: 0.17, phase: 3 }),
    { c: mist, par: 4, drift: 0.45 },
    range({ base: 0.95, amp: 0.2, rock: 0.06, cap: 0.58, haze: 0, par: 6, floor: 0.7, snowy: 3, rim: 0.03 }),
    stone({ x: W * 0.57, y: H * 0.15, w: 17, h: 54, shape: 'seam', par: 8, haze: 0.02, phase: 4 }),
    snow(W, H, rand, flow, { n: 160, z0: 0.5, z1: 1, colour }),
  ];
}
