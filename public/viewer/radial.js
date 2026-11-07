// The right button's menu: a pie around the pointer. The modes fill an inner ring, the materials of the mode under
// the pointer fill an outer ring, the sectors edge to edge. What the pointer points at is read from its angle and
// distance, so a gesture works without landing on a label: press, move into a mode, on into a material, release.
// Clicks work too. A mode with no materials (erase) is picked itself. Escape, the centre, or a click well outside
// closes it.

const HOLE = 22, MODES = 72;
// The outer ring's depth, and the arc an item needs at its middle, px.
const DEPTH = 82, ITEM = 54;
// The modes' sectors by their order: centred upper left, upper right, below, 120 degrees each.
const MODE_CENTRES = [210, 330, 90];
const SVG = 'http://www.w3.org/2000/svg';

import { target, keyOf, bind } from './prefs.js';

let root = null, onkey = null, pad = null;

const rad = (d) => (d * Math.PI) / 180;
const pt = (r, a) => `${(Math.cos(rad(a)) * r).toFixed(2)} ${(Math.sin(rad(a)) * r).toFixed(2)}`;

// An annular sector from angle a0 to a1 (degrees, clockwise on screen), radii ri to ro.
function sector(ri, ro, a0, a1) {
  const big = a1 - a0 > 180 ? 1 : 0;
  return `M ${pt(ro, a0)} A ${ro} ${ro} 0 ${big} 1 ${pt(ro, a1)} L ${pt(ri, a1)} A ${ri} ${ri} 0 ${big} 0 ${pt(ri, a0)} Z`;
}

function el(name, attrs, parent) {
  const e = document.createElementNS(SVG, name);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  parent?.append(e);
  return e;
}

// Opens at client (x, y). `modes` is [[mode, label], ...]; `items(mode)` gives [[id, name, '#rrggbb', label?], ...], the label shown in place of the name;
// `choose(mode, id)` takes the pick; `current` is [mode, id] to mark.
export function openRadial(x, y, modes, items, choose, current) {
  closeRadial();
  const lists = Object.fromEntries(modes.map(([m]) => [m, items(m)]));
  const most = Math.max(...Object.values(lists).map((l) => l.length), 1);
  const outer = Math.max(MODES + DEPTH, (most * ITEM) / (2 * Math.PI) + DEPTH / 2);
  const cx = Math.min(Math.max(x, outer + 4), Math.max(outer + 4, innerWidth - outer - 4));
  const cy = Math.min(Math.max(y, outer + 4), Math.max(outer + 4, innerHeight - outer - 4));

  root = document.createElement('div');
  root.id = 'radial';
  const svg = el('svg', { width: innerWidth, height: innerHeight }, root);
  const g = el('g', { transform: `translate(${cx} ${cy})` }, svg);
  const ring = el('g', {}, g);
  const inner = el('g', {}, g);
  el('circle', { r: HOLE, class: 'hole' }, g);
  let shown = lists[current[0]] ? current[0] : modes[0][0], hot = null;

  const modeAt = (k) => [MODE_CENTRES[k % 3] - 60, MODE_CENTRES[k % 3] + 60];
  const itemAt = (k, n) => [-90 + (360 * k) / n, -90 + (360 * (k + 1)) / n];
  // What a client point is over: ['mode', mode], ['item', mode, id], ['centre'] or ['out'].
  const hit = (px, py) => {
    const dx = px - cx, dy = py - cy, d = Math.hypot(dx, dy);
    const a = ((Math.atan2(dy, dx) * 180) / Math.PI + 360) % 360;
    const within = (a0, a1) => (((a - a0) % 360) + 360) % 360 < a1 - a0;
    if (d < HOLE) return ['centre'];
    if (d < MODES) {
      const k = modes.findIndex((_, k) => within(...modeAt(k)));
      return k < 0 ? ['out'] : ['mode', modes[k][0]];
    }
    const list = lists[shown];
    if (d < outer + DEPTH && list.length) {
      const k = list.findIndex((_, k) => within(...itemAt(k, list.length)));
      if (k >= 0) return ['item', shown, list[k][0]];
    }
    return ['out'];
  };

  const draw = () => {
    inner.replaceChildren();
    modes.forEach(([mode, label], k) => {
      const [a0, a1] = modeAt(k);
      const cls = `mode${mode === shown ? ' on' : ''}${hot?.[0] === 'mode' && hot[1] === mode ? ' hot' : ''}`;
      el('path', { d: sector(HOLE, MODES, a0, a1), class: cls }, inner);
      el('text', { transform: `translate(${pt((HOLE + MODES) / 2, (a0 + a1) / 2)})` }, inner).textContent = label;
      tag(inner, pt(MODES - 8, (a0 + a1) / 2), target(mode));
    });
    ring.replaceChildren();
    const list = lists[shown];
    list.forEach(([id, name, colour, label], k) => {
      const [a0, a1] = itemAt(k, list.length);
      const a1c = Math.min(a1, a0 + 359.9);
      const mark = current[0] === shown && current[1] === id;
      const lit = hot?.[0] === 'item' && hot[2] === id;
      el('path', { d: sector(MODES, outer, a0, a1c), class: `item${mark ? ' on' : ''}${lit ? ' hot' : ''}` }, ring);
      el('path', { d: sector(outer - 6, outer, a0, a1c), fill: colour, class: 'band' }, ring);
      el('text', { transform: `translate(${pt((MODES + outer - 6) / 2, (a0 + a1) / 2)})` }, ring).textContent = label ?? name;
      tag(ring, pt(outer - 16, a0 + 5), target(shown, name));
    });
  };

  const take = (h) => {
    if (h[0] === 'item') { choose(h[1], h[2]); closeRadial(); return true; }
    if (h[0] === 'mode' && !lists[h[1]].length) { choose(h[1], 0); closeRadial(); return true; }
    return false;
  };
  // A digit over a wedge binds it (prefs.js); backspace unbinds.
  onkey = (e) => {
    const t = hot?.[0] === 'mode' ? target(hot[1]) : hot?.[0] === 'item' ? target(hot[1], lists[hot[1]].find((i) => i[0] === hot[2])?.[1]) : null;
    if (t && /^[0-9]$/.test(e.key)) bind(t, e.key);
    else if (t && (e.key === 'Backspace' || e.key === 'Delete')) bind(t, null);
    else return;
    draw();
  };
  let far = false;
  root.onpointermove = (e) => {
    if (Math.hypot(e.clientX - x, e.clientY - y) > 12) far = true;
    const h = hit(e.clientX, e.clientY);
    if (h[0] === 'mode') shown = h[1];
    if (JSON.stringify(h) !== JSON.stringify(hot)) { hot = h; draw(); }
  };
  root.onpointerup = (e) => {
    if (e.button !== 2 || !far) return;
    const h = hit(e.clientX, e.clientY);
    if (!take(h) && h[0] !== 'mode') closeRadial();
  };
  root.onpointerdown = (e) => {
    if (e.button === 2) return;
    const h = hit(e.clientX, e.clientY);
    if (take(h)) return;
    if (h[0] === 'mode') { shown = h[1]; draw(); return; }
    if (h[0] === 'centre' || Math.hypot(e.clientX - cx, e.clientY - cy) > outer + 24) closeRadial();
  };
  // A controller's stick points into the ring of the mode shown: (dx, dy) a direction, its length 0 to 1; near the
  // middle it points at nothing. `next` shows the next mode's ring; `take` picks what it points at (a mode without
  // materials, erase, is taken as shown), or closes.
  pad = {
    steer(dx, dy) {
      const m = Math.hypot(dx, dy);
      const h = m < 0.5 ? ['centre'] : hit(cx + (dx / m) * (MODES + outer) / 2, cy + (dy / m) * (MODES + outer) / 2);
      if (JSON.stringify(h) !== JSON.stringify(hot)) { hot = h; draw(); }
    },
    next() { shown = modes[(modes.findIndex(([m]) => m === shown) + 1) % modes.length][0]; hot = null; draw(); },
    take() {
      const h = hot?.[0] === 'item' ? hot : lists[shown].length ? null : ['mode', shown];
      if (!(h && take(h))) closeRadial();
    },
    hot: () => hot,
  };
  root.oncontextmenu = (e) => e.preventDefault();
  addEventListener('keydown', escape, true);
  document.body.append(root);
  draw();
}

// A wedge's hotkey, small at `at` ("x y").
function tag(parent, at, t) {
  const d = keyOf(t);
  if (d) el('text', { transform: `translate(${at})`, class: 'key' }, parent).textContent = d;
}

export function closeRadial() {
  root?.remove();
  root = null;
  onkey = null;
  pad = null;
  removeEventListener('keydown', escape, true);
}

export const radialOpen = () => root !== null;
// The open menu's controller hooks (steer, next, take, hot), or null.
export const radialPad = () => pad;

function escape(e) {
  if (e.key === 'Escape') { e.stopPropagation(); closeRadial(); }
  else if (/^[0-9]$|^(Backspace|Delete)$/.test(e.key)) { e.stopPropagation(); onkey?.(e); }
}
