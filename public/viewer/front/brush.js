// The cursor: what the next press will do, at true size in the world. One canvas over the view, moved by a transform
// and painted again only when what it shows changes. Every shape is laid three times, black, white, then its own
// fill, so it reads over snow and over tar alike.

import { brushRows } from '../tools.js';

// The finger covers about this much around the touch, css px; the width is shown again this far above it.
const FINGER = 26, ABOVE = 66;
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
      // The nozzle's lower rim, where the stream leaves it: a grain in every column of the brush.
      const rim = [];
      for (let i = 0; i < px; i++) {
        const x = i - (px >> 1), half = Math.sqrt(Math.max(0, px * px / 4 - (i + 0.5 - px / 2) ** 2)), y = Math.floor(half);
        rim.push([x, y, x + 1, y + (px > 12 ? 2 : 1)]);
      }
      outline(rim, z, tile);
      // A few grains on their way down.
      const few = [];
      for (let n = 0; n < Math.min(5, Math.ceil(px / 3)); n++) {
        const i = (n * 7 + 3) % px, x = i - (px >> 1), half = Math.sqrt(Math.max(0, px * px / 4 - (i + 0.5 - px / 2) ** 2));
        const down = 4 + ((step + n * 5) % 12);
        if ((down + Math.max(0, Math.floor(half))) * z < side - 4) few.push([x, Math.floor(half) + down, x + 1, Math.floor(half) + down + 1]);
      }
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

  // Under a finger: the ring it hides, and the true width held out above it, tied back by two lines.
  const finger = (s) => {
    const w = s.px * s.z / 2, up = s.below ? 1 : -1, y = up * ABOVE;
    const path = (grow) => {
      g.beginPath();
      g.arc(0, 0, Math.max(FINGER, w), 0, 7);
      if (w < FINGER + 8) {
        g.moveTo(-w - 7, y - 8); g.lineTo(-w, y - 8); g.lineTo(-w, y + 8); g.lineTo(-w - 7, y + 8);
        g.moveTo(w + 7, y - 8); g.lineTo(w, y - 8); g.lineTo(w, y + 8); g.lineTo(w + 7, y + 8);
        g.moveTo(-w, y - up * 8); g.lineTo(-w, up * FINGER); g.moveTo(w, y - up * 8); g.lineTo(w, up * FINGER);
      }
      g.lineWidth = grow;
      g.stroke();
    };
    g.strokeStyle = '#000'; path(4.5);
    g.strokeStyle = '#fff'; path(1.75);
  };

  return {
    // s null hides it; else { x, y (px in the host), kind, px (world), z (css px a world px), tile, name, touch, below, dx, dy }
    show(s, now) {
      if (!s) { if (was) { was = ''; c.style.display = 'none'; } return; }
      c.style.transform = `translate3d(${s.x}px,${s.y}px,0)`;
      const step = !s.touch && (s.kind === 'pour' || s.kind === 'spark') ? Math.floor(now / FALL_MS) : 0;
      const turn = s.kind === 'push' ? Math.round(Math.atan2(s.dy, s.dx) * 8) : 0;
      const key = `${s.kind} ${s.px} ${s.z.toFixed(3)} ${s.name} ${s.touch} ${s.below} ${step} ${turn}`;
      if (key === was) return;
      if (!was) c.style.display = 'block';
      was = key;
      const k = Math.min(2, devicePixelRatio || 1);
      side = Math.ceil(Math.max(s.px * s.z / 2 + ROOM, s.touch ? ABOVE + 20 : 0));
      const n = Math.round(2 * side * k);
      if (c.width !== n) { c.width = c.height = n; c.style.width = c.style.height = `${2 * side}px`; c.style.margin = `${-side}px 0 0 ${-side}px`; }
      g.setTransform(k, 0, 0, k, 0, 0);
      g.clearRect(0, 0, 2 * side, 2 * side);
      g.translate(side, side);
      if (s.touch) finger(s); else paint({ ...s, step });
    },
    state: () => was,
  };
}
