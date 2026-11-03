// The incremental overlay (tools.js drawOverlay, pixel-game-4#66) against the whole-picture one it replaced: a run of
// frames with strokes growing, brushes of every shape and size moving, hose marks, a colour change and an emptying, the
// canvas each frame compared pixel for pixel with the picture redrawn from nothing. Non-zero on any difference.
// node tools/overlay-check.mjs
import { Stroke, drawOverlay, brushRows, along } from '../public/viewer/tools.js';

function reference(w, h, stroke, rgb, at, r, shape, marks, ring) {
  const d = new Uint8ClampedArray(w * h * 4);
  const [cr, cg, cb] = [(rgb >> 16) & 255, (rgb >> 8) & 255, rgb & 255];
  for (let i = 0; i < w * h; i++) {
    if (!stroke.mask[i]) continue;
    const k = 4 * ((h - 1 - Math.floor(i / w)) * w + (i % w));
    d[k] = cr; d[k + 1] = cg; d[k + 2] = cb; d[k + 3] = 200;
  }
  const put = (x, y, c, a) => {
    const vx = x - stroke.x0, vy = y - stroke.y0;
    if (vx < 0 || vy < 0 || vx >= w || vy >= h) return;
    const k = 4 * ((h - 1 - vy) * w + vx);
    d[k] = c[0]; d[k + 1] = c[1]; d[k + 2] = c[2]; d[k + 3] = a;
  };
  if (at) {
    const inside = new Set();
    for (const [x0, y0, x1, y1] of brushRows(at[0], at[1], r, shape)) for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) inside.add(`${x},${y}`);
    for (const key of inside) {
      const [x, y] = key.split(',').map(Number);
      const out = [[x - 1, y], [x + 1, y], [x, y - 1], [x, y + 1]].filter(([a, b]) => !inside.has(`${a},${b}`));
      if (!out.length) continue;
      put(x, y, ring, 255);
      for (const [a, b] of out) put(a, b, [8, 9, 12], 210);
    }
  }
  for (const [x, y, dim] of marks) put(x, y, dim ? [139, 142, 150] : [255, 214, 120], dim ? 150 : 230);
  return d;
}

const w = 160, h = 90, X0 = 4, Y0 = 4;
const screen = new Uint8ClampedArray(w * h * 4);
let sent = 0;
const ctx = {
  createImageData: (a, b) => ({ width: a, height: b, data: new Uint8ClampedArray(a * b * 4) }),
  putImageData(img, _x, _y, dx, dy, dw, dh) {
    sent += dw * dh;
    for (let y = dy; y < dy + dh; y++) screen.set(img.data.subarray(4 * (y * w + dx), 4 * (y * w + dx + dw)), 4 * (y * w + dx));
  },
};
let seed = 7;
const rnd = () => ((seed = (seed * 1103515245 + 12345) >>> 0) / 2 ** 32);
const stroke = new Stroke(X0, Y0, w, h);
let bad = 0, frames = 0, rgb = 0xc2a060, last = [X0 + 20, Y0 + 20];
for (let f = 0; f < 400; f++) {
  const r = [2, 3, 8, 13, 24, 48][Math.floor(rnd() * 6)], shape = rnd() < 0.5 ? 'circle' : 'square';
  const at = rnd() < 0.1 ? null : [X0 - 10 + Math.floor(rnd() * (w + 20)), Y0 - 10 + Math.floor(rnd() * (h + 20))];
  if (at && rnd() < 0.6) { along(last[0], last[1], at[0], at[1], r, shape, (a, b, c, d) => stroke.add(a, b, c, d)); last = at; }
  if (f === 150) rgb = 0x3070e0;
  if (f % 97 === 96) stroke.clear();
  const marks = rnd() < 0.3 && at ? Array.from({ length: 30 }, (_, i) => [at[0] + i - 15, at[1] + (i % 7), i % 3 === 0 ? 1 : 0]) : [];
  const ring = [Math.floor(rnd() * 255), 200, 90];
  const want = reference(w, h, stroke, rgb, at, r, shape, marks, ring);
  drawOverlay(ctx, stroke, rgb, at, r, shape, marks, ring);
  frames++;
  let diff = 0;
  for (let i = 0; i < want.length; i++) if (want[i] !== screen[i]) diff++;
  if (diff) { bad++; if (bad <= 3) { const i = want.findIndex((v, i) => v !== screen[i]); const p = i >> 2; console.log(`frame ${f}: ${diff} bytes differ (r ${r} ${shape} at ${at}) first px ${p % w},${Math.floor(p / w)} want ${[...want.slice(p * 4, p * 4 + 4)]} got ${[...screen.slice(p * 4, p * 4 + 4)]}`); } }
}
console.log(`${frames} frames, ${bad} differ, ${(sent / frames / (w * h) * 100).toFixed(1)} % of the picture sent a frame`);
process.exit(bad ? 1 : 0);
