// The shape tools beside the draw tool's pen (pixel-game-4#245, ADR 0106): a circle, a rectangle, a polygon and an
// SVG path, each laid as one shape of the picked material. The panel sets how tightly a grain packs (loose to its
// dense density, ADR 0102), optionally from the shape's centre to its edge, the temperature on the same pattern, and
// whether the shape drops or hangs. The pen draws as it always has; the settings are the shapes'.
//
// The preview is the draw stroke itself (tools.js Stroke), refilled as the pointer moves, so the overlay shows the
// shape in its material's colour; on commit the stroke's mask is the shape's, cut to the view.

import { slider } from './slider.js';

const KINDS = [['pen', 'freehand, as before'], ['circle', 'press the centre, drag out the radius'], ['rect', 'drag corner to corner'],
  ['polygon', 'click the points; click the first again, double-click or Enter closes it; Backspace takes one back, Escape drops it'],
  ['svg', 'paste a path or load an .svg, size it, click to place']];
// The packing steps, shares of the loose-to-dense range.
const PACK = [0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1];
// The temperature steps, C, kept to the row's range; its phase points are added and marked.
const TEMPS_C = [-40, -20, -5, 0, 20, 40, 80, 95, 200, 400, 600, 1000, 1400, 2000];
// An SVG's size, world pixels across its larger side.
const SIZES = [12, 16, 24, 32, 48, 64, 96, 128, 192, 256];
const STAR = 'M50 0 L61 35 L98 35 L68 57 L79 91 L50 70 L21 91 L32 57 L2 35 L39 35 Z';

let jp = null, get = null, redraw = () => {};
let kind = 'pen', on = false, info = null, marks = null, split = false, hang = false;
let pack = { c: 0, e: 0 }, temp = { c: null, e: null }, size = 5, svgD = STAR, svgMask = null;
// The shape in hand: the press (circle, rect), the points (polygon), the last pointer.
let from = null, points = [], at = null;
let el = null;

const $ = (id) => document.getElementById(id);
const make = (tag, props = {}, ...kids) => { const e = Object.assign(document.createElement(tag), props); e.append(...kids); return e; };
const kg = (v) => `${Math.round(v)} kg/m³`;

// The panel, made once, after the temperature bar. `getter()` gives { pane, material, stroke, tempKept }.
export function init(jpIn, getter, dirty) {
  jp = jpIn; get = getter; redraw = dirty;
  el = make('div', { id: 'shape-set', hidden: true });
  const kinds = make('div', { className: 'row kinds' });
  for (const [k, say] of KINDS) {
    const b = make('button', { textContent: k, title: `${k}: ${say}` });
    b.dataset.kind = k;
    b.onclick = () => pick(k);
    kinds.append(b);
  }
  const row = (id, lbl, title) => make('div', { className: 'row', id: `${id}-row`, title },
    make('span', { className: 'lbl', textContent: lbl }), make('div', { id, className: 'steps', ariaLabel: `${lbl}` }), make('span', { id: `${id}-v` }));
  const svg = make('div', { id: 'shape-svg', hidden: true },
    make('textarea', { id: 'shape-d', rows: 3, spellcheck: false, placeholder: 'an SVG path\'s d, or a whole <svg>', value: svgD }),
    make('div', { className: 'row' }, make('button', { id: 'shape-load', textContent: 'load .svg' }), make('input', { id: 'shape-file', type: 'file', accept: '.svg,image/svg+xml', hidden: true }), make('span', { id: 'shape-svg-why' })),
    row('shape-size', 'size', 'the SVG\'s larger side, world pixels'));
  el.append(
    kinds,
    make('div', { className: 'row' }, make('span', { className: 'lbl', textContent: 'place' }),
      make('button', { id: 'shape-drop', textContent: 'drop' }), make('button', { id: 'shape-hang', textContent: 'hang' }),
      make('button', { id: 'shape-split', textContent: 'centre/edge', title: 'set the centre and the edge apart: the centre is the point deepest inside the shape, and the values run linearly out to the edge' })),
    make('div', { id: 'shape-place', className: 'say' }),
    row('shape-pc', 'pack', 'how tightly the grains are packed: loose (the row\'s own density) to its dense density, ADR 0102'),
    row('shape-pe', 'edge', 'the packing at the shape\'s edge'),
    make('div', { id: 'shape-pack-why', className: 'say' }),
    row('shape-tc', 'temp', 'the temperature the shape starts at; "bar" is the temperature bar\'s'),
    row('shape-te', 'edge', 'the temperature at the shape\'s edge'),
    make('div', { id: 'shape-temp-why', className: 'say' }),
    svg,
    make('div', { id: 'shape-report', className: 'say' }));
  $('temp-set').after(el);
  for (const id of ['shape-pc', 'shape-pe', 'shape-tc', 'shape-te', 'shape-size']) slider($(id));
  $('shape-pc').oninput = () => { pack.c = PACK[Number($('shape-pc').value)]; if (!split) pack.e = pack.c; say(); };
  $('shape-pe').oninput = () => { pack.e = PACK[Number($('shape-pe').value)]; say(); };
  $('shape-tc').oninput = () => { temp.c = stops()[Number($('shape-tc').value)].c; if (!split) temp.e = temp.c; say(); };
  $('shape-te').oninput = () => { temp.e = stops()[Number($('shape-te').value)].c; say(); };
  $('shape-size').oninput = () => { size = Number($('shape-size').value); svgMask = null; say(); move(at); };
  $('shape-drop').onclick = () => { hang = false; say(); };
  $('shape-hang').onclick = () => { hang = true; say(); };
  $('shape-split').onclick = () => {
    split = !split;
    // Split, the centre starts denser than the edge; joined, both take the centre's.
    if (split && pack.c === pack.e) { pack.e = pack.c < 1 ? pack.c : 0; pack.c = 1; }
    if (!split) { pack.e = pack.c; temp.e = temp.c; }
    refresh();
  };
  $('shape-d').oninput = () => { svgD = $('shape-d').value; svgMask = null; move(at); };
  $('shape-load').onclick = () => $('shape-file').click();
  $('shape-file').onchange = async () => {
    const f = $('shape-file').files[0];
    if (!f) return;
    svgD = await f.text();
    $('shape-d').value = svgD;
    svgMask = null;
    move(at);
  };
  $('shape-size').max = SIZES.length - 1;
  $('shape-size').value = size;
}

// The panel shown in draw mode, its facts for the picked material.
export function show(drawing) {
  if (!el) return;
  on = drawing;
  el.hidden = !on;
  if (!on) cancel();
  refresh();
}

function pick(k) {
  cancel();
  kind = k;
  refresh();
  move(at);
}

// The view's facts for the picked row: the panel's (both paths) and the temperature bar's (GPU only, the CPU has no heat).
function facts() {
  const { pane, material } = get();
  if (!pane || !material) return [null, null];
  let i = null;
  if (pane.view) i = JSON.parse(pane.view.shape_info(material));
  else {
    const p = jp.jp_shape_info(pane.h, material);
    i = JSON.parse(new TextDecoder().decode(new Uint8Array(jp.memory.buffer, p, jp.jp_name_len()).slice()));
  }
  return [i, pane.view ? JSON.parse(pane.view.spawn_marks(material)) : null];
}

// The temperature steps for the row: the bar's first, then the list within the range with the phase points marked.
function stops() {
  if (!marks) return [{ c: null, say: 'bar' }];
  const m = marks, at = new Map();
  for (const c of TEMPS_C) if (c >= m.lo && c <= m.hi) at.set(c, { c, say: `${c} °C`, mark: false });
  for (const c of [m.melt, m.boil]) if (c !== null && c >= m.lo && c <= m.hi) at.set(Math.round(c), { c: Math.round(c), say: `${Math.round(c)} °C`, mark: true });
  return [{ c: null, say: 'bar' }, ...[...at.values()].sort((a, b) => a.c - b.c)];
}

// What a temperature does to the row on arrival, or ''.
function phase(c) {
  const m = marks;
  if (!m || c === null) return '';
  if (m.boil !== null && c > m.boil) return `boils on arrival (${Math.round(m.boil)} °C)`;
  if (m.melt !== null && m.freezes && c < m.melt) return `freezes on arrival (${Math.round(m.melt)} °C)`;
  if (m.melt !== null && !m.freezes && c > m.melt) return `melts on arrival (${Math.round(m.melt)} °C)`;
  return '';
}

export function refresh() {
  if (!el) return;
  for (const b of el.querySelectorAll('.kinds button')) b.classList.toggle('on', b.dataset.kind === kind);
  [info, marks] = on ? facts() : [null, null];
  const shapes = kind !== 'pen';
  for (const id of ['shape-pc-row', 'shape-pe-row', 'shape-tc-row', 'shape-te-row', 'shape-place', 'shape-pack-why', 'shape-temp-why', 'shape-report']) $(id).hidden = !shapes;
  for (const id of ['shape-drop', 'shape-hang', 'shape-split']) $(id).parentElement.hidden = !shapes;
  $('shape-svg').hidden = kind !== 'svg';
  if (!shapes || !info) return;
  if (!info.hangs) hang = false;
  $('shape-hang').disabled = !info.hangs;
  $('shape-hang').title = info.hangs ? 'held where it is drawn until a cut or a break takes its support' : info.hang_why;
  $('shape-split').setAttribute('aria-pressed', String(split));
  for (const id of ['shape-pc', 'shape-pe']) $(id).max = PACK.length - 1;
  $('shape-pc').value = PACK.indexOf(pack.c);
  $('shape-pe').value = PACK.indexOf(pack.e);
  $('shape-pc-row').firstChild.textContent = split ? 'centre' : 'pack';
  $('shape-pe-row').hidden = !split || !info.packs;
  const t = stops(), ti = (c) => Math.max(0, t.findIndex((s) => s.c === c));
  for (const id of ['shape-tc', 'shape-te']) { $(id).max = t.length - 1; $(id).marks = t.flatMap((s, k) => (s.mark ? [k] : [])); }
  if (!t.some((s) => s.c === temp.c)) temp.c = null;
  if (!t.some((s) => s.c === temp.e)) temp.e = null;
  $('shape-tc').value = ti(temp.c);
  $('shape-te').value = ti(temp.e);
  $('shape-tc-row').firstChild.textContent = split ? 'centre' : 'temp';
  $('shape-tc-row').hidden = !marks;
  $('shape-te-row').hidden = !split || !marks;
  for (const id of ['shape-pc', 'shape-pe']) { $(id).style.opacity = info.packs ? '' : '0.35'; $(id).style.pointerEvents = info.packs ? '' : 'none'; $(id).tabIndex = info.packs ? 0 : -1; }
  say();
}

// The words beside the controls: what the placing makes, the densities, the temperatures and what they do.
function say() {
  if (!info || kind === 'pen') return;
  $('shape-drop').classList.toggle('on', !hang);
  $('shape-hang').classList.toggle('on', hang);
  $('shape-place').textContent = hang
    ? (info.family === 'solid' ? 'held: fixed ground where it is drawn' : 'held where it is drawn; a cut or a break lets go what loses its support')
    : `dropped: ${info.drop}`;
  if (!info.hangs) $('shape-place').textContent += `. ${info.hang_why}, so it does not hang`;
  const rho = (f) => info.rho + (info.dense - info.rho) * f;
  $('shape-pc-v').textContent = info.packs ? `${Math.round(pack.c * 100)} %` : '';
  $('shape-pe-v').textContent = info.packs ? `${Math.round(pack.e * 100)} %` : '';
  $('shape-pack-why').textContent = !info.packs ? `${info.why}` : split ? `${kg(rho(pack.c))} at the centre, ${kg(rho(pack.e))} at the edge (${kg(info.rho)} to ${kg(info.dense)})` : `${kg(rho(pack.c))} (${kg(info.rho)} loose to ${kg(info.dense)} dense)`;
  const tsay = (c) => (c === null ? 'bar' : `${c} °C`);
  $('shape-tc-v').textContent = tsay(temp.c);
  $('shape-te-v').textContent = tsay(temp.e);
  const words = [...new Set([temp.c, split ? temp.e : temp.c].map((c) => phase(c ?? get().tempKept ?? null)).filter(Boolean))];
  $('shape-temp-why').textContent = !marks ? '' : (hang && info.family === 'granular' && temp.c === null && temp.e === null ? 'held at its own temperature' : '') + words.join('; ');
}

// The shape's mask from the pointer, world pixels y up: { x0, y0, w, h, mask } with rows from the bottom, or null.
function circle(cx, cy, r) {
  const x0 = Math.floor(cx - r), y0 = Math.floor(cy - r), w = Math.ceil(cx + r) - x0, h = Math.ceil(cy + r) - y0;
  const mask = new Uint8Array(w * h);
  for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) {
    const dx = x0 + i + 0.5 - cx, dy = y0 + j + 0.5 - cy;
    mask[j * w + i] = dx * dx + dy * dy <= r * r ? 1 : 0;
  }
  return { x0, y0, w, h, mask };
}
function rect(ax, ay, bx, by) {
  const x0 = Math.min(ax, bx), y0 = Math.min(ay, by), w = Math.abs(bx - ax) + 1, h = Math.abs(by - ay) + 1;
  return { x0, y0, w, h, mask: new Uint8Array(w * h).fill(1) };
}
// Even-odd at pixel centres, the vertices at theirs.
function polygon(pts) {
  const xs = pts.map((p) => p[0]), ys = pts.map((p) => p[1]);
  const x0 = Math.min(...xs), y0 = Math.min(...ys), w = Math.max(...xs) - x0 + 1, h = Math.max(...ys) - y0 + 1;
  const mask = new Uint8Array(w * h);
  for (let j = 0; j < h; j++) {
    const y = y0 + j;
    for (let i = 0; i < w; i++) {
      const x = x0 + i;
      let inside = false;
      for (let a = 0, b = pts.length - 1; a < pts.length; b = a++) {
        const [ax, ay] = pts[a], [bx, by] = pts[b];
        if ((ay > y) !== (by > y) && x < ((bx - ax) * (y - ay)) / (by - ay) + ax) inside = !inside;
      }
      // The outline belongs to the shape, so a thin polygon still has its edges.
      mask[j * w + i] = inside ? 1 : 0;
    }
  }
  for (let a = 0, b = pts.length - 1; a < pts.length; b = a++) line(pts[b], pts[a], (x, y) => { mask[(y - y0) * w + (x - x0)] = 1; });
  return { x0, y0, w, h, mask };
}
function line([ax, ay], [bx, by], f) {
  const n = Math.max(Math.abs(bx - ax), Math.abs(by - ay), 1);
  for (let k = 0; k <= n; k++) f(Math.round(ax + ((bx - ax) * k) / n), Math.round(ay + ((by - ay) * k) / n));
}
// The SVG's path (a d, or every <path> of a whole SVG) filled at the size, centred on (0, 0) before placing.
function svgShape() {
  if (svgMask) return svgMask;
  let ds = [svgD.trim()];
  if (/<svg[\s>]/i.test(svgD)) ds = [...new DOMParser().parseFromString(svgD, 'image/svg+xml').querySelectorAll('path')].map((p) => p.getAttribute('d')).filter(Boolean);
  const probe = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  probe.setAttribute('style', 'position:absolute;width:0;height:0;visibility:hidden');
  document.body.append(probe);
  let box = null;
  try {
    for (const d of ds) {
      const p = document.createElementNS('http://www.w3.org/2000/svg', 'path');
      p.setAttribute('d', d);
      probe.append(p);
      const b = p.getBBox();
      box = box ? { x: Math.min(box.x, b.x), y: Math.min(box.y, b.y), r: Math.max(box.r, b.x + b.width), b: Math.max(box.b, b.y + b.height) } : { x: b.x, y: b.y, r: b.x + b.width, b: b.y + b.height };
    }
  } finally { probe.remove(); }
  if (!box || !(box.r > box.x || box.b > box.y)) { $('shape-svg-why').textContent = 'no path to fill'; return null; }
  const px = SIZES[size], k = px / Math.max(box.r - box.x, box.b - box.y);
  const w = Math.max(1, Math.ceil((box.r - box.x) * k)), h = Math.max(1, Math.ceil((box.b - box.y) * k));
  const c = new OffscreenCanvas(w, h).getContext('2d', { willReadFrequently: true });
  c.setTransform(k, 0, 0, k, -box.x * k, -box.y * k);
  for (const d of ds) c.fill(new Path2D(d));
  const a = c.getImageData(0, 0, w, h).data, mask = new Uint8Array(w * h);
  // The canvas's rows run from the top, the world's from the bottom.
  for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) mask[(h - 1 - j) * w + i] = a[4 * (j * w + i) + 3] >= 128 ? 1 : 0;
  $('shape-svg-why').textContent = `${w} by ${h} px`;
  svgMask = { w, h, mask };
  return svgMask;
}

// The shape as it stands with the pointer at (x, y), or null.
function current(x, y) {
  if (kind === 'circle' && from) return circle(from[0] + 0.5, from[1] + 0.5, Math.hypot(x - from[0], y - from[1]) + 0.5);
  if (kind === 'rect' && from) return rect(from[0], from[1], x, y);
  if (kind === 'polygon' && points.length) return polygon(at ? [...points, [x, y]] : points);
  if (kind === 'svg' && at) {
    const s = svgShape();
    return s && { x0: x - (s.w >> 1), y0: y - (s.h >> 1), w: s.w, h: s.h, mask: s.mask };
  }
  return null;
}

// The preview: the stroke refilled with the shape.
function preview(s) {
  const { stroke } = get();
  if (!stroke) return;
  stroke.clear();
  if (s) for (let j = 0; j < s.h; j++) {
    let i = 0;
    while (i < s.w) {
      if (!s.mask[j * s.w + i]) { i++; continue; }
      const a = i;
      while (i < s.w && s.mask[j * s.w + i]) i++;
      stroke.add(s.x0 + a, s.y0 + j, s.x0 + i, s.y0 + j + 1);
    }
  }
  redraw();
}

// A press at world pixel (x, y) in draw mode: true when a shape tool takes it, the pen otherwise.
export function down(x, y) {
  if (!on || kind === 'pen') return false;
  if (kind === 'circle' || kind === 'rect') from = [x, y];
  at = [x, y];
  preview(current(x, y));
  return true;
}

// The pointer at (x, y), or off the view (null).
export function move(p) {
  at = p;
  if (!on || kind === 'pen') return;
  if (p) preview(current(p[0], p[1]));
  else if (!from && !points.length) preview(null);
}

// The release: the circle, the rectangle and the SVG are made; the polygon takes a point, or closes on its first.
export function up(x, y) {
  if (kind === 'polygon') {
    const near = points.length >= 3 && Math.hypot(x - points[0][0], y - points[0][1]) <= 2;
    if (near) { close(); return; }
    const last = points[points.length - 1];
    if (!last || last[0] !== x || last[1] !== y) points.push([x, y]);
    preview(current(x, y));
    return;
  }
  const s = current(x, y);
  from = null;
  commit(s);
  if (kind === 'svg') preview(current(x, y));
}

export function dbl() { if (on && kind === 'polygon') close(); }

function close() {
  const s = points.length >= 3 ? polygon(points) : null;
  points = [];
  commit(s);
}

export function cancel() {
  from = null;
  points = [];
  if (get?.().stroke) preview(null);
}

// Enter closes a polygon, Backspace takes its last point back, Escape drops the shape in hand. True when taken.
export function key(e) {
  if (!on || kind === 'pen') return false;
  if (e.key === 'Escape' && (from || points.length)) { cancel(); return true; }
  if (kind !== 'polygon' || !points.length) return false;
  if (e.key === 'Enter') { close(); return true; }
  if (e.key === 'Backspace') { points.pop(); move(at); return true; }
  return false;
}

// The shape made: the stroke's mask (cut to the view) at the panel's settings, the report shown and returned.
function commit(s) {
  const { pane, material, stroke, tempKept } = get();
  preview(s);
  const m = stroke.take();
  redraw();
  if (!m || !pane || !material) return null;
  const bar = tempKept ?? NaN;
  const tc = temp.c ?? bar, te = (split ? temp.e : temp.c) ?? bar;
  const pe = split ? pack.e : pack.c;
  let r;
  if (pane.view) r = JSON.parse(pane.view.shape(material, m.x0, m.y0, m.w, m.h, m.mask, pack.c, pe, tc, te, hang));
  else {
    { const to = jp.jp_inbox(m.mask.length); new Uint8Array(jp.memory.buffer, to, m.mask.length).set(m.mask); }
    jp.jp_shape(pane.h, material, m.x0, m.y0, m.w, m.h, pack.c, pe, tc, te, hang ? 1 : 0);
    r = { made: 'queued', pixels: m.mask.reduce((a, b) => a + b, 0) };
  }
  report(r);
  globalThis.jpShapes?.push({ kind, material, x0: m.x0, y0: m.y0, w: m.w, h: m.h, pack: [pack.c, pe], temp: [tc, te], hang, report: r });
  return r;
}

function report(r) {
  const t = (c) => (c === null || c === undefined ? 'its own' : `${Math.round(c)} °C`);
  const out = {
    grains: () => `${r.particles} particles over ${r.pixels} px, ${r.kg.toFixed(3)} kg (${r.want_kg.toFixed(3)} by its density), ${t(r.t_centre)} to ${t(r.t_edge)}${r.refused ? `; ${r.refused} on ground left out` : ''}`,
    held: () => `held: ${r.particles} particles over ${r.pixels} px, ${r.kg.toFixed(3)} kg`,
    ground: () => `fixed ground over ${r.pixels} px`,
    body: () => `one body of ${r.pixels} px`,
    queued: () => `${r.pixels} px queued`,
    nothing: () => `nothing made${r.why ? `: ${r.why}` : ''}`,
  }[r.made];
  $('shape-report').textContent = out ? out() : JSON.stringify(r);
}

// Whether the draw tool keeps a liquid or a grain picked: the shapes take any row, the pen only solids.
export const takes = () => kind !== 'pen';

export const state = () => ({ kind, on, hang, split, pack: { ...pack }, temp: { ...temp }, size: SIZES[size], points: points.length });
export { pick };
