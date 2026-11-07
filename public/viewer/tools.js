// The pointer's tools (ADR 0034, as Robin reshaped it 2026-10-07): two modes, each with its own material list.
// Drop pours liquids and grains and drops objects. Draw lays a stroke that holds still while the button is down
// and, on release, becomes its material and acts as it: drawn sand slumps, drawn water flows. Both paths take the
// same rectangles, so the tools carry over to the CPU sandbox as they are.

// The brush's rows as rectangles [x0, y0, x1, y1), ends exclusive, centred on pixel (x, y): the pixels whose centres
// lie within r/2 of the brush's centre. Every brush is round (pixel-game-4#68).
export function brushRows(x, y, r) {
  const x0 = x - (r >> 1), y0 = y - (r >> 1);
  const c = (r - 1) / 2, rr = (r / 2) * (r / 2);
  const rows = [];
  for (let j = 0; j < r; j++) {
    const dy = j - c;
    const half = Math.sqrt(Math.max(0, rr - dy * dy));
    const a = Math.ceil(c - half), b = Math.floor(c + half);
    if (b >= a) rows.push([x0 + a, y0 + j, x0 + b + 1, y0 + j + 1]);
  }
  return rows;
}

// Brushes along the segment from (ax, ay) to (bx, by), half a brush apart, so a fast drag leaves no gaps.
export function along(ax, ay, bx, by, r, f) {
  const dx = bx - ax, dy = by - ay;
  const n = Math.max(1, Math.ceil(Math.hypot(dx, dy) / Math.max(1, r / 2)));
  for (let i = 1; i <= n; i++) {
    for (const q of brushRows(Math.round(ax + dx * i / n), Math.round(ay + dy * i / n), r)) f(...q);
  }
}

// A stroke being drawn: the pixels it covers over the view, in world pixels from the view's corner (x0, y0). `fresh`
// holds the rectangles added since the overlay last drew them and `gen` counts emptyings, so the overlay paints only
// what is new (pixel-game-4#66).
export class Stroke {
  constructor(x0, y0, w, h) {
    Object.assign(this, { x0, y0, w, h, mask: new Uint8Array(w * h), any: false, fresh: [], gen: 0 });
  }

  add(x0, y0, x1, y1) {
    const ax = Math.max(x0 - this.x0, 0), bx = Math.min(x1 - this.x0, this.w);
    const ay = Math.max(y0 - this.y0, 0), by = Math.min(y1 - this.y0, this.h);
    if (bx <= ax || by <= ay) return;
    for (let y = ay; y < by; y++) this.mask.fill(1, y * this.w + ax, y * this.w + bx);
    this.any = true;
    this.fresh.push(ax, ay, bx, by);
  }

  clear() {
    this.mask.fill(0);
    this.any = false;
    this.fresh.length = 0;
    this.gen++;
  }

  // The stroke as one shape: its corner in world pixels, size, and mask rows from the bottom, cut to what was drawn;
  // then it is empty. Null if nothing was.
  take() {
    let [ax, ay, bx, by] = [this.w, this.h, 0, 0];
    for (let y = 0; y < this.h && this.any; y++) {
      for (let x = 0; x < this.w; x++) {
        if (this.mask[y * this.w + x]) { ax = Math.min(ax, x); bx = Math.max(bx, x + 1); ay = Math.min(ay, y); by = Math.max(by, y + 1); }
      }
    }
    if (bx <= ax) return null;
    const w = bx - ax, h = by - ay, mask = new Uint8Array(w * h);
    for (let y = 0; y < h; y++) mask.set(this.mask.subarray((ay + y) * this.w + ax, (ay + y) * this.w + bx), y * w);
    this.clear();
    return { x0: this.x0 + ax, y0: this.y0 + ay, w, h, mask };
  }

  // The stroke as runs along each row, world pixels, ends exclusive; then it is empty.
  commit(f) {
    for (let y = 0; y < this.h && this.any; y++) {
      let x = 0;
      while (x < this.w) {
        if (!this.mask[y * this.w + x]) { x++; continue; }
        const a = x;
        while (x < this.w && this.mask[y * this.w + x]) x++;
        f(this.x0 + a, this.y0 + y, this.x0 + x, this.y0 + y + 1);
      }
    }
    this.clear();
  }
}

// The brush's ring as offsets from its centre pixel, [dx, dy, edge] with edge 1 for the inner (tool's colour) pixel
// and 0 for the dark pixel outside it; one list per size, made once.
const rings = new Map();
function ringOf(r) {
  const key = r;
  let out = rings.get(key);
  if (out) return out;
  // The brush on a grid with a pixel of margin all round, centred where brushRows puts it.
  const n = r + 2, o = (r >> 1) + 1, grid = new Uint8Array(n * n);
  for (const [x0, y0, x1, y1] of brushRows(0, 0, r)) {
    for (let y = y0; y < y1; y++) grid.fill(1, (y + o) * n + x0 + o, (y + o) * n + x1 + o);
  }
  const inner = [], outer = new Set();
  for (let y = 1; y < n - 1; y++) {
    for (let x = 1; x < n - 1; x++) {
      if (!grid[y * n + x]) continue;
      let edge = false;
      for (const [a, b] of [[x - 1, y], [x + 1, y], [x, y - 1], [x, y + 1]]) {
        if (!grid[b * n + a]) { edge = true; outer.add(b * n + a); }
      }
      if (edge) inner.push(x - o, y - o, 1);
    }
  }
  out = [...inner];
  for (const k of outer) out.push((k % n) - o, Math.floor(k / n) - o, 0);
  out = Int32Array.from(out);
  rings.set(key, out);
  return out;
}

// What each overlay canvas holds between frames: its picture, the stroke generation and colour painted into it, and
// the pixels the last brush ring and marks covered, to put back.
const held = new WeakMap();

// The overlay at view resolution: the stroke in its material's colour, and the brush's outline at the pointer.
// The brush's edge is a ring two pixels deep, `ring` ([r, g, b], the tool's colour) inside and near black outside, so
// it reads on water, sand and the backdrop alike. Only what changed is painted and sent (pixel-game-4#66): the
// stroke's new rectangles, the last ring and marks put back from the stroke, the new ones, within one dirty rectangle.
export function drawOverlay(ctx, stroke, rgb, at, r, marks = [], ring = [230, 231, 234]) {
  const { w, h } = stroke;
  const [cr, cg, cb] = [(rgb >> 16) & 255, (rgb >> 8) & 255, rgb & 255];
  let s = held.get(ctx);
  let x0 = w, y0 = h, x1 = 0, y1 = 0;
  const grow = (ax, ay, bx, by) => { x0 = Math.min(x0, ax); y0 = Math.min(y0, ay); x1 = Math.max(x1, bx); y1 = Math.max(y1, by); };
  if (!s || s.img.width !== w || s.img.height !== h || s.stroke !== stroke || s.gen !== stroke.gen || s.rgb !== rgb) {
    // Anew: the whole stroke painted from its mask, everything sent.
    s = { img: s?.img.width === w && s.img.height === h ? s.img : ctx.createImageData(w, h), stroke, gen: stroke.gen, rgb, last: new Int32Array(0) };
    held.set(ctx, s);
    s.img.data.fill(0);
    const d = s.img.data;
    if (stroke.any) {
      for (let i = 0; i < w * h; i++) {
        if (!stroke.mask[i]) continue;
        const k = 4 * ((h - 1 - Math.floor(i / w)) * w + (i % w));
        d[k] = cr; d[k + 1] = cg; d[k + 2] = cb; d[k + 3] = 200;
      }
    }
    stroke.fresh.length = 0;
    grow(0, 0, w, h);
  }
  const d = s.img.data;
  // The stroke's new rectangles, view pixels from the bottom; the picture's rows run from the top.
  const f = stroke.fresh;
  for (let i = 0; i < f.length; i += 4) {
    const [ax, ay, bx, by] = [f[i], f[i + 1], f[i + 2], f[i + 3]];
    for (let y = ay; y < by; y++) {
      const row = 4 * (h - 1 - y) * w;
      for (let x = ax; x < bx; x++) { const k = row + 4 * x; d[k] = cr; d[k + 1] = cg; d[k + 2] = cb; d[k + 3] = 200; }
    }
    grow(ax, h - by, bx, h - ay);
  }
  f.length = 0;
  // The last ring and marks, put back to the stroke or to nothing.
  const last = s.last;
  for (let i = 0; i < last.length; i++) {
    const p = last[i], x = p % w, y = (p - x) / w, k = 4 * p;
    if (stroke.mask[(h - 1 - y) * w + x]) { d[k] = cr; d[k + 1] = cg; d[k + 2] = cb; d[k + 3] = 200; } else { d[k] = 0; d[k + 1] = 0; d[k + 2] = 0; d[k + 3] = 0; }
    grow(x, y, x + 1, y + 1);
  }
  // The new ring and marks, each pixel's index kept for the next frame.
  const now = [];
  const put = (wx, wy, c0, c1, c2, a) => {
    const vx = wx - stroke.x0, vy = wy - stroke.y0;
    if (vx < 0 || vy < 0 || vx >= w || vy >= h) return;
    const p = (h - 1 - vy) * w + vx, k = 4 * p;
    d[k] = c0; d[k + 1] = c1; d[k + 2] = c2; d[k + 3] = a;
    now.push(p);
    grow(vx, h - 1 - vy, vx + 1, h - vy);
  };
  if (at) {
    const o = ringOf(r);
    // The dark outside first, then the tool's colour, so an inner pixel always wins where both fall.
    for (const pass of [0, 1]) {
      for (let i = 0; i < o.length; i += 3) {
        if (o[i + 2] !== pass) continue;
        if (pass) put(at[0] + o[i], at[1] + o[i + 1], ring[0], ring[1], ring[2], 255);
        else put(at[0] + o[i], at[1] + o[i + 1], 8, 9, 12, 210);
      }
    }
  }
  // The hose's arrow and gauge (hose.js), world pixels; a third entry set draws the pixel dim.
  for (const [x, y, dim] of marks) {
    if (dim) put(x, y, 139, 142, 150, 150); else put(x, y, 255, 214, 120, 230);
  }
  s.last = Int32Array.from(now);
  if (x1 > x0 && y1 > y0) ctx.putImageData(s.img, 0, 0, x0, y0, x1 - x0, y1 - y0);
}

// A blob to the browser's downloads as `name`.
export function download(blob, name) {
  const a = document.createElement('a');
  a.href = URL.createObjectURL(blob);
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}

// Each mode's hint on each path.
export const HINT = {
  drop: { cpu: 'drag: pour; a solid: draw a body. drag a body: carry or throw it. shift-drag: erase. right-click: mode and material', gpu: 'drag: hose. A, D or left, right: aim. W, S or up, down: pressure 1 to max. shift-drag: erase. right-click: mode and material. alt-drag: push. space: pause. paused, . and , step a tick on and back. F: the last ten frames in a row' },
  erase: { cpu: 'drag: erase. right-click: mode and material', gpu: 'drag: erase. right-click: mode and material. alt-drag: push. space: pause. paused, . and , step a tick on and back. F: the last ten frames in a row' },
  gun: { cpu: 'weapons run on the webgpu path only', gpu: 'press: set the muzzle. drag: aim, the line shows it. release: one shot. hold: fires at the gun\'s rate. 1 rifle, 2 pistol, 3 shotgun. shift-drag: erase. right-click: mode. space: pause. X: weapons' },
  heat: { cpu: 'heat runs on the webgpu path only', gpu: 'drag: warm or cool, between -50 C and 3000 C, stronger the longer it is held (full after 4 s). T: temperature view. right-click: mode. alt-drag: push. space: pause. paused, . and , step a tick on and back. F: the last ten frames in a row' },
  draw: { cpu: 'drag: draw; on release it acts as its material, solids as ground. circle, rect, polygon, svg: a shape, packed, dropped or hung as the panel says. shift-drag: erase. right-click: mode and material', gpu: 'drag: draw; on release it acts as its material, a solid as ground in place. circle, rect, polygon, svg: a shape, packed, at a temperature, dropped or hung as the panel says. shift-drag: erase. right-click: mode and material. alt-drag: push. space: pause. paused, . and , step a tick on and back. F: the last ten frames in a row' },
};
