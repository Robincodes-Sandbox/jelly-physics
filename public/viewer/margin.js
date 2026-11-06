// The window round the view (pixel-game-4#231): the canvas keeps the world's aspect at whole pixels, so a margin is
// left on two sides or four. It is filled with the scene itself carried on, not a frame: each margin pixel takes a
// pixel of the view's edge band, the rock of the walls and floor out to the sides and below, the air (or the
// backdrop's top, where one is on) above. The source is the scene as built, before any start or stroke,
// so matter never shows in it. One canvas at the view's own pixels, aligned to the canvas's grid, under everything;
// drawn on a start, a resize and a change of backdrop, and still in between (the backdrop's parallax and weather stay
// inside the view). Off on a phone, whose view sits in its own box.

import * as backdrop from './backdrop.js';

// The sandbox's walls and floor, play pixels (crates/scene/src/scenes.rs WALL): the band mirrored at the sides and
// below. Above, the backdrop's own margin (backdrops/kit.js MARGIN) of air and sky.
const WALL_PX = 4;
const TOP_PX = 12;
// The engine's air (jp_render BACKGROUND, backdrop.js AIR), where the backdrop shows through.
const AIR = [20, 21, 24];

const box = document.createElement('div');
box.id = 'margin';
box.style.cssText = 'position:fixed;inset:0;overflow:hidden;pointer-events:none;z-index:0';
const out = document.createElement('canvas');
out.style.cssText = 'position:absolute;image-rendering:pixelated';
box.append(out);
let src = null;

// The scene's first frame, w x ht RGBA, and its pixels per play pixel.
export function source(rgba, w, ht, density) {
  src = { rgba: rgba.slice(), w, ht, side: WALL_PX * density, top: TOP_PX * density };
}

// i in a row or column of n, taken back into the band of lo or hi at whichever end it fell off: mirrored above (the
// air and the sky are smooth), and at the sides and below a pixel of the band picked by a hash of where it lands,
// since a mirrored band of rock four pixels wide repeats as stripes.
function fold(i, n, lo, hi, r) {
  if (i < 0) { if (r < 0) { const p = (-i - 1) % (2 * lo); return p < lo ? p : 2 * lo - 1 - p; } return r % lo; }
  if (i >= n) return n - 1 - (r % hi);
  return i;
}
// A well-mixed 32-bit hash of a margin pixel (the lowbias32 finaliser).
function hash(x, y) {
  let h = Math.imul(x, 0x9e3779b1) ^ Math.imul(y, 0x85ebca77);
  h ^= h >>> 16; h = Math.imul(h, 0x7feb352d); h ^= h >>> 15; h = Math.imul(h, 0x846ca68b); h ^= h >>> 16;
  return h >>> 0;
}

// The margin round `canvas` as it is laid out now; nothing when off.
export function paint(canvas, off) {
  if (off || !src || !canvas.isConnected) { box.remove(); return; }
  if (!box.isConnected) document.body.prepend(box);
  const { w, ht, side, top } = src;
  const r = canvas.getBoundingClientRect();
  const k = r.width / w;
  if (!(k > 0)) return;
  const ml = Math.max(0, Math.ceil(r.left / k)), mr = Math.max(0, Math.ceil((innerWidth - r.right) / k));
  const mt = Math.max(0, Math.ceil(r.top / k)), mb = Math.max(0, Math.ceil((innerHeight - r.bottom) / k));
  const W = ml + w + mr, H = mt + ht + mb;
  out.width = W; out.height = H;
  Object.assign(out.style, { left: `${r.left - ml * k}px`, top: `${r.top - mt * k}px`, width: `${W * k}px`, height: `${H * k}px` });
  // With a backdrop the view's air is the backdrop's: the margin's is too.
  let under = null;
  if (backdrop.on()) {
    const c = document.createElement('canvas');
    c.width = w; c.height = ht;
    const g = c.getContext('2d');
    backdrop.under(g, w, ht);
    under = g.getImageData(0, 0, w, ht).data;
  }
  const g = out.getContext('2d');
  const img = g.createImageData(W, H);
  const d = img.data, s = src.rgba;
  for (let Y = 0; Y < H; Y++) {
    const y = Y - mt;
    const inRows = y >= 0 && y < ht;
    for (let X = 0; X < W; X++) {
      const x = X - ml;
      if (inRows && x >= 0 && x < w) { X = ml + w - 1; continue; }
      const hv = hash(X, Y);
      const i = (fold(y, ht, top, side, y < 0 ? -1 : hv >>> 16) * w + fold(x, w, side, side, hv & 0xffff)) * 4, o = (Y * W + X) * 4;
      const air = s[i] === AIR[0] && s[i + 1] === AIR[1] && s[i + 2] === AIR[2];
      const p = under && air && under[i + 3] ? under : s;
      d[o] = p[i]; d[o + 1] = p[i + 1]; d[o + 2] = p[i + 2]; d[o + 3] = 255;
    }
  }
  g.putImageData(img, 0, 0);
}
