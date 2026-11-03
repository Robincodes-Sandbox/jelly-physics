// The pointer's tools (ADR 0034, as Robin reshaped it 2026-10-07): two modes, each with its own material list.
// Drop pours liquids and grains and drops objects. Draw lays a stroke that holds still while the button is down
// and, on release, becomes its material and acts as it: drawn sand slumps, drawn water flows. Both paths take the
// same rectangles, so the tools carry over to the CPU sandbox as they are.

// The brush's rows as rectangles [x0, y0, x1, y1), ends exclusive, centred on pixel (x, y): a square r wide, or the
// pixels whose centres lie within r/2 of the brush's centre.
export function brushRows(x, y, r, shape) {
  const x0 = x - (r >> 1), y0 = y - (r >> 1);
  if (shape === 'square') return [[x0, y0, x0 + r, y0 + r]];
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
export function along(ax, ay, bx, by, r, shape, f) {
  const dx = bx - ax, dy = by - ay;
  const n = Math.max(1, Math.ceil(Math.hypot(dx, dy) / Math.max(1, r / 2)));
  for (let i = 1; i <= n; i++) {
    for (const q of brushRows(Math.round(ax + dx * i / n), Math.round(ay + dy * i / n), r, shape)) f(...q);
  }
}

// A stroke being drawn: the pixels it covers over the view, in world pixels from the view's corner (x0, y0).
export class Stroke {
  constructor(x0, y0, w, h) {
    Object.assign(this, { x0, y0, w, h, mask: new Uint8Array(w * h), any: false });
  }

  add(x0, y0, x1, y1) {
    const ax = Math.max(x0 - this.x0, 0), bx = Math.min(x1 - this.x0, this.w);
    for (let y = Math.max(y0 - this.y0, 0); y < Math.min(y1 - this.y0, this.h); y++) {
      if (bx > ax) { this.mask.fill(1, y * this.w + ax, y * this.w + bx); this.any = true; }
    }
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
    this.mask.fill(0);
    this.any = false;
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
    this.mask.fill(0);
    this.any = false;
  }
}

// The overlay at view resolution: the stroke in its material's colour, and the brush's outline at the pointer.
// The brush's edge is a ring two pixels deep, `ring` ([r, g, b], the tool's colour) inside and near black outside, so
// it reads on water, sand and the backdrop alike.
export function drawOverlay(ctx, stroke, rgb, at, r, shape, marks = [], ring = [230, 231, 234]) {
  const { w, h } = stroke;
  const img = ctx.createImageData(w, h);
  const d = img.data;
  const [cr, cg, cb] = [(rgb >> 16) & 255, (rgb >> 8) & 255, rgb & 255];
  if (stroke.any) {
    for (let i = 0; i < w * h; i++) {
      if (!stroke.mask[i]) continue;
      const k = 4 * ((h - 1 - Math.floor(i / w)) * w + (i % w));
      d[k] = cr; d[k + 1] = cg; d[k + 2] = cb; d[k + 3] = 200;
    }
  }
  if (at) {
    const inside = new Set();
    for (const [x0, y0, x1, y1] of brushRows(at[0], at[1], r, shape)) {
      for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) inside.add(`${x},${y}`);
    }
    const put = (x, y, c, a) => {
      const vx = x - stroke.x0, vy = y - stroke.y0;
      if (vx < 0 || vy < 0 || vx >= w || vy >= h) return;
      const k = 4 * ((h - 1 - vy) * w + vx);
      d[k] = c[0]; d[k + 1] = c[1]; d[k + 2] = c[2]; d[k + 3] = a;
    };
    for (const key of inside) {
      const [x, y] = key.split(',').map(Number);
      const out = [[x - 1, y], [x + 1, y], [x, y - 1], [x, y + 1]].filter(([a, b]) => !inside.has(`${a},${b}`));
      if (!out.length) continue;
      put(x, y, ring, 255);
      for (const [a, b] of out) put(a, b, [8, 9, 12], 210);
    }
  }
  // The hose's arrow and gauge (hose.js), world pixels; a third entry set draws the pixel dim.
  for (const [x, y, dim] of marks) {
    const vx = x - stroke.x0, vy = y - stroke.y0;
    if (vx < 0 || vy < 0 || vx >= w || vy >= h) continue;
    const k = 4 * ((h - 1 - vy) * w + vx);
    if (dim) { d[k] = 139; d[k + 1] = 142; d[k + 2] = 150; d[k + 3] = 150; } else { d[k] = 255; d[k + 1] = 214; d[k + 2] = 120; d[k + 3] = 230; }
  }
  ctx.putImageData(img, 0, 0);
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
  heat: { cpu: 'heat runs on the webgpu path only', gpu: 'drag: warm or cool, between -50 C and 1200 C, stronger the longer it is held (full after 4 s). T: temperature view. right-click: mode. alt-drag: push. space: pause. paused, . and , step a tick on and back. F: the last ten frames in a row' },
  draw: { cpu: 'drag: draw; on release it acts as its material, solids as ground for now. shift-drag: erase. right-click: mode and material', gpu: 'drag: draw; on release it acts as its material, a solid falls as one object, or stays as ground in place. shift-drag: erase. right-click: mode and material. alt-drag: push. space: pause. paused, . and , step a tick on and back. F: the last ten frames in a row' },
};
