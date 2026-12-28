// The cursor: what the next press will do, at true size in the world. One canvas over the view, moved by a transform
// and painted again only when what it shows changes. Every shape is laid three times, black, white, then its own
// fill, so it reads over snow and over tar alike.

import { brushRows } from '../tools.js';

// The finger covers about this much around the touch, css px; the width is shown again this far above it.
const FINGER = 26, ABOVE = 72;
const ROOM = 60;
const FALL_MS = 70;

export function brush(host) {
  const c = document.createElement('canvas');
  c.id = 'brush-cursor';
  c.setAttribute('aria-hidden', 'true');
  host.append(c);
  const g = c.getContext('2d');
  let was = '', side = 0;

  const outline = (rows, z, fill) => {
    for (const [grow, colour] of [[2.5, '#000'], [1.25, '#fff']]) {
      g.fillStyle = colour;
      for (const [x0, y0, x1, y1] of rows) g.fillRect(x0 * z - grow, y0 * z - grow, (x1 - x0) * z + 2 * grow, (y1 - y0) * z + 2 * grow);
    }
    if (fill === null) for (const [x0, y0, x1, y1] of rows) g.clearRect(x0 * z, y0 * z, (x1 - x0) * z, (y1 - y0) * z);
    else inside(rows, z, fill);
  };
  // The material's own pixels, one world pixel each.
  const inside = (rows, z, tile) => {
    if (!tile) return;
    g.save();
    g.beginPath();
    for (const [x0, y0, x1, y1] of rows) g.rect(x0 * z, y0 * z, (x1 - x0) * z, (y1 - y0) * z);
    g.clip();
    g.scale(z, z);
    g.imageSmoothingEnabled = false;
    g.fillStyle = g.createPattern(tile, 'repeat');
    const r = side / z;
    g.fillRect(-r, -r, 2 * r, 2 * r);
    g.restore();
  };

  const paint = (s) => {
    const { kind, px, z, tile, step } = s;
    // Screen rows run down, so the disc's rows are turned over with it; a disc is the same either way.
    const disc = brushRows(0, 0, px);
    if (kind === 'pour') {
      // An opening as wide as the stream, its ends turned down, and grains falling from it.
      const l = -(px >> 1), t = Math.max(1, Math.round(3 / z)), cap = Math.max(2, Math.round(9 / z));
      outline([[l, 0, l + px, t], [l - t, 0, l, cap], [l + px, 0, l + px + t, cap]], z, tile);
      const few = [], reach = Math.max(10, Math.round(34 / z));
      for (let n = 0; n < Math.min(9, Math.ceil(px / 2)); n++) few.push([l + (n * 7 + 3) % px, t + 2 + ((step + n * 5) % reach)]);
      for (const f of few) f.push(f[0] + 1, f[1] + 1);
      g.fillStyle = '#000';
      for (const [x0, y0, x1, y1] of few) g.fillRect(x0 * z - 1, y0 * z - 1, (x1 - x0) * z + 2, (y1 - y0) * z + 2);
      inside(few, z, tile);
    } else if (kind === 'draw' || kind === 'fall') {
      outline(disc, z, tile);
    } else if (kind === 'blob') {
      outline(disc, z, null);
      g.fillStyle = '#8fde56cc';
      for (const [x0, y0, x1, y1] of disc) g.fillRect(x0 * z, y0 * z, (x1 - x0) * z, (y1 - y0) * z);
    } else {
      outline(disc, z, null);
      if (kind === 'erase') {
        // Half the pixels already gone.
        g.fillStyle = '#000b';
        for (const [x0, y0, x1] of disc) for (let x = x0; x < x1; x++) if ((x + y0) & 1) g.fillRect(x * z, y0 * z, z, z);
      } else if (kind === 'push') {
        const r = Math.max(10, px * z / 2), a = Math.atan2(s.dy, s.dx);
        g.save(); g.rotate(a);
        for (const [w, col] of [[7, '#000'], [3, '#fff']]) {
          g.strokeStyle = col; g.lineWidth = w; g.lineCap = 'square';
          for (const o of [6, 14]) { g.beginPath(); g.moveTo(r + o, -7); g.lineTo(r + o + 7, 0); g.lineTo(r + o, 7); g.stroke(); }
        }
        g.restore();
      } else if (kind === 'spark') {
        const r = px / 2;
        for (let n = 0; n < 7; n++) {
          const a = n * 2.4 + step, d = r * ((n * 37 + step * 13) % 100) / 100, x = Math.round(Math.cos(a) * d), y = Math.round(Math.sin(a) * d);
          const k = Math.max(2, z);
          g.fillStyle = '#000'; g.fillRect(x * z - 1, y * z - 1, k + 2, k + 2);
          g.fillStyle = n & 1 ? '#ffd23f' : '#ff8a3d'; g.fillRect(x * z, y * z, k, k);
        }
      }
    }
  };

  // Under a finger: what it hides is held out above it at true size, a dotted line back to the point it acts on.
  const finger = (s) => {
    const w = s.px * s.z / 2;
    if (w > FINGER + 8) { paint(s); return; }
    const up = s.below ? 1 : -1, flat = s.kind === 'pour', y = up * (ABOVE + (flat ? 0 : w));
    for (const [d, col] of [[5, '#000'], [2.5, '#fff']]) {
      g.fillStyle = col;
      for (let a = 14; a < ABOVE - 8; a += 9) g.fillRect(-d / 2, up * a - d / 2, d, d);
    }
    g.save(); g.translate(0, y); paint(s); g.restore();
  };

  return {
    // s null hides it; else { x, y (px in the host), kind, px (world), z (css px a world px), tile, name, touch, below, dx, dy }
    show(s, now) {
      if (!s) { if (was) { was = ''; c.style.display = 'none'; } return; }
      c.style.transform = `translate3d(${s.x}px,${s.y}px,0)`;
      const step = (s.kind === 'pour' || s.kind === 'spark') ? Math.floor(now / FALL_MS) : 0;
      const turn = s.kind === 'push' ? Math.round(Math.atan2(s.dy, s.dx) * 8) : 0;
      const key = `${s.kind} ${s.px} ${s.z.toFixed(3)} ${s.name} ${s.touch} ${s.below} ${step} ${turn}`;
      if (key === was) return;
      if (!was) c.style.display = 'block';
      was = key;
      const k = Math.min(2, devicePixelRatio || 1);
      side = Math.ceil(Math.max(s.px * s.z / 2 + ROOM, s.touch ? ABOVE + 2 * FINGER + 44 : 0));
      const n = Math.round(2 * side * k);
      if (c.width !== n) { c.width = c.height = n; c.style.width = c.style.height = `${2 * side}px`; c.style.margin = `${-side}px 0 0 ${-side}px`; }
      g.setTransform(k, 0, 0, k, 0, 0);
      g.clearRect(0, 0, 2 * side, 2 * side);
      g.translate(side, side);
      if (s.touch) finger({ ...s, step }); else paint({ ...s, step });
    },
    state: () => was,
  };
}
