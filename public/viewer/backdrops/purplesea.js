// The purple sea (pixel-game-4#252): the sea of The Return's Part 3, drawn in our own hand and dim. A dark plum sky
// that is lighter only at the horizon, a flat sea of the same plum with a slow swell, a faint sheen on the crests,
// and one small dark block standing on the horizon. Robin, 6 Nov: "liminally purple and sort of darkly tinted", so
// nothing here is bright: the lightest value is a dusk you cannot place. The sky and the block are painted once; only
// the sea moves, a low-resolution canvas redrawn a frame (three play px a canvas px).
// POTENTIAL: the block's windows lighting one at a time; a second swell crossing the first.
import { MARGIN, mulberry, smooth, clamp, noise1, painter } from './kit.js';

const SEED = 252;
const HORIZON = 0.46, SCALE = 3;
const PLUM = [0.95, 0.78, 1.15];
const colour = (v, t) => PLUM.map((c) => v * c * (1 - 0.1 * t));

export function build(W, H) {
  const rand = mulberry(SEED), paint = painter(W, H, colour);
  const hy = H * HORIZON;
  const sky = paint((x, y) => {
    if (y > hy + 2) return null;
    const g = smooth(0, hy, y);
    return [0.07 + 0.1 * g * g, 1, 0];
  });
  const bw = Math.round(W * 0.05), bh = Math.round(H * 0.05), bx = Math.round(W * 0.62);
  const block = paint((x, y) => {
    if (x < bx || x >= bx + bw || y < hy - bh || y > hy + 1) return null;
    const roof = y < hy - bh + 3 && x > bx + bw * 0.25 && x < bx + bw * 0.75;
    return [roof ? 0.035 : 0.05, 1, 1];
  });
  // The sea: rows from the horizon down, a darker plum nearer the viewer, as water under a dim sky.
  const sw = Math.ceil((W + 2 * MARGIN) / SCALE), sh = Math.ceil((H - hy + MARGIN) / SCALE);
  const c = document.createElement('canvas');
  c.width = sw; c.height = sh;
  const g = c.getContext('2d'), swell = noise1(rand, 31);
  const base = document.createElement('canvas');
  base.width = sw; base.height = sh;
  const bg = base.getContext('2d');
  for (let r = 0; r < sh; r++) {
    const d = r / sh, v = 0.1 - 0.05 * d;
    const [cr, cg, cb] = colour(v, 0);
    bg.fillStyle = `rgb(${Math.round(cr * 255)},${Math.round(cg * 255)},${Math.round(cb * 255)})`;
    bg.fillRect(0, r, sw, 1);
  }
  const sheen = (() => { const [r, gg, b] = colour(0.2, 0); return `rgb(${Math.round(r * 255)},${Math.round(gg * 255)},${Math.round(b * 255)})`; })();
  const draw = (t) => {
    g.drawImage(base, 0, 0);
    g.fillStyle = sheen;
    for (let r = 2; r < sh; r += 2) {
      const d = r / sh, k = 0.12 + 0.5 * d, spd = 0.12 + 0.3 * d;
      for (let x = 0; x < sw; x++) {
        const a = Math.sin(x * k * 0.35 + t * spd * 2 + r * 0.9) + 0.6 * swell(x / 9 + t * 0.05 + r * 0.7) * 2;
        if (a > 1.55) g.fillRect(x, r - 1 + Math.round(Math.sin(x * 0.2 + t * 0.4 + r)), 1, 1);
      }
    }
  };
  draw(0);
  return [
    { c: sky, par: 0.3 },
    { c: block, par: 0.5 },
    { c, par: 1.2, s: SCALE, x: -MARGIN, y: Math.round(hy), anim(t) { draw(t); } },
  ];
}
