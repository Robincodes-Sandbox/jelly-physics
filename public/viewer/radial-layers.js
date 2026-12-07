// Three-layer concentric right-click wheel for the uploadable simple viewer.
// Displays all palette materials in 3 concentric rings (10 per ring: essentials, solids & metals, specialty),
// filled with each material's pixel tile and a crisp label, plus a compact 4-tool bar underneath.
// Supports both right-click-then-left-click and right-press-drag-release.

const SVG = 'http://www.w3.org/2000/svg';
const TILE_PX = 24;
// Base radii for center hole and the 3 concentric rings (scaled down proportionally if viewport is tight).
const BASE_HOLE = 46;
const BASE_RINGS = [[50, 106], [110, 166], [170, 226]];

let root = null;
let lastState = { open: false, rings: [], hot: null };
let styled = false;

function ensureStyle() {
  if (styled) return;
  styled = true;
  const css = document.createElement('style');
  css.id = 'radial-layers-css';
  css.textContent = `
#radial-layers {
  position: fixed; inset: 0; z-index: 24;
  background: #05060a99;
  cursor: default;
  user-select: none;
}
#radial-layers svg { display: block; }
#radial-layers image { image-rendering: pixelated; }
#radial-layers path.seg { stroke: #0b0c0e; stroke-width: 2; }
#radial-layers path.seg.cur { stroke: var(--hot); stroke-width: 2.5; }
#radial-layers path.seg.hot { stroke: #fff; stroke-width: 3; filter: brightness(1.18); }
#radial-layers path.solid-arc { stroke: none; fill: var(--draw); pointer-events: none; }
#radial-layers rect.pill { fill: #0d0f14d9; pointer-events: none; }
#radial-layers text.lbl {
  fill: var(--ink); font: 10px ui-monospace, Menlo, monospace;
  text-anchor: middle; dominant-baseline: central;
  text-transform: uppercase; pointer-events: none;
}
#radial-layers text.lbl.hot { fill: #fff; font-weight: bold; }
#radial-layers .hole-bg { fill: #121316; stroke: var(--ink); stroke-width: 1.5; }
#radial-layers .hole-name {
  fill: #fff; font: bold 11px ui-monospace, Menlo, monospace;
  text-anchor: middle; dominant-baseline: central;
  text-transform: uppercase; pointer-events: none;
}
#radial-layers .hole-sub {
  fill: var(--dim); font: 9.5px ui-monospace, Menlo, monospace;
  text-anchor: middle; dominant-baseline: central;
  pointer-events: none;
}
#radial-layers .rl-tools {
  position: fixed;
  display: flex; gap: 4px;
  background: var(--panel);
  border: 1px solid var(--ink);
  box-shadow: 4px 4px 0 #000;
  padding: 4px;
}
#radial-layers .rl-tools button {
  height: 28px; padding: 0 10px;
  text-transform: uppercase; letter-spacing: .04em;
  font-size: 11px; box-shadow: none;
}
#radial-layers .rl-tools button.on {
  background: color-mix(in srgb, var(--c, var(--hose)) 24%, var(--panel));
  border-color: var(--c, var(--hose));
  color: #fff;
}
#radial-layers .rl-tools button.hot { border-color: #fff; color: #fff; }
`;
  document.head.append(css);
}

function el(name, attrs, parent) {
  const e = document.createElementNS(SVG, name);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  parent?.append(e);
  return e;
}

function sector(r0, r1, a0, a1) {
  const pt = (r, a) => `${(Math.sin(a) * r).toFixed(2)} ${(-Math.cos(a) * r).toFixed(2)}`;
  const big = a1 - a0 > Math.PI ? 1 : 0;
  return `M ${pt(r1, a0)} A ${r1} ${r1} 0 ${big} 1 ${pt(r1, a1)} L ${pt(r0, a1)} A ${r0} ${r0} 0 ${big} 0 ${pt(r0, a0)} Z`;
}

// Opens the 3-layer wheel at (x, y).
// `tiers`: array of up to 3 arrays, each containing { id, name, short, colour, tileUrl, solid }.
// `tools`: array of { mode, label, colour }.
// `current`: { mode, material }.
// `onPickMaterial(id)`, `onPickTool(mode)`.
export function openLayeredRadial(x, y, tiers, tools, current, onPickMaterial, onPickTool) {
  ensureStyle();
  closeLayeredRadial();

  const rings = tiers.filter((t) => t.length > 0);
  if (!rings.length) return;

  const toolBarH = 44;
  const maxOuter = BASE_RINGS[rings.length - 1][1];
  const fitR = Math.min(maxOuter, Math.floor((Math.min(innerWidth - 20, innerHeight - toolBarH - 24)) / 2));
  const sc = Math.max(0.62, fitR / maxOuter);
  const holeR = Math.round(BASE_HOLE * sc);
  const radii = rings.map((_, r) => [Math.round(BASE_RINGS[r][0] * sc), Math.round(BASE_RINGS[r][1] * sc)]);
  const outerR = radii[rings.length - 1][1];

  const cx = Math.min(Math.max(x, outerR + 10), Math.max(outerR + 10, innerWidth - outerR - 10));
  const cy = Math.min(Math.max(y, outerR + 10), Math.max(outerR + 10, innerHeight - outerR - toolBarH - 12));

  root = document.createElement('div');
  root.id = 'radial-layers';
  const svg = el('svg', { width: innerWidth, height: innerHeight }, root);
  const defs = el('defs', {}, svg);
  const g = el('g', { transform: `translate(${cx} ${cy})` }, svg);
  const segGroup = el('g', {}, g);
  const lblGroup = el('g', {}, g);

  // Build patterns and sectors for each ring.
  const segEls = [];
  rings.forEach((ring, r) => {
    const [r0, r1] = radii[r];
    const rm = (r0 + r1) / 2;
    const n = ring.length;
    const step = (Math.PI * 2) / n;
    segEls[r] = [];
    ring.forEach((item, i) => {
      const a0 = i * step - step / 2;
      const a1 = a0 + step;
      let fill = item.colour;
      if (item.tileUrl) {
        const pid = `rl-pat-${r}-${i}`;
        const pat = el('pattern', { id: pid, patternUnits: 'userSpaceOnUse', width: TILE_PX, height: TILE_PX }, defs);
        el('image', { href: item.tileUrl, width: TILE_PX, height: TILE_PX, preserveAspectRatio: 'none' }, pat);
        fill = `url(#${pid})`;
      }
      const isCur = item.id === current.material && current.mode !== 'erase';
      const p = el('path', { d: sector(r0, r1, a0, a1), fill, class: `seg${isCur ? ' cur' : ''}` }, segGroup);
      if (item.solid) {
        el('path', { d: sector(r0, r0 + 4, a0 + 0.02, a1 - 0.02), class: 'solid-arc' }, lblGroup);
      }
      const midA = i * step;
      const lx = Math.sin(midA) * rm;
      const ly = -Math.cos(midA) * rm;
      const text = item.short.length > 9 ? item.short.slice(0, 8) + '.' : item.short;
      const pw = Math.max(26, text.length * 6.4 + 6);
      const pill = el('rect', { x: (lx - pw / 2).toFixed(1), y: (ly - 7).toFixed(1), width: pw.toFixed(1), height: 14, class: 'pill' }, lblGroup);
      const lbl = el('text', { x: lx.toFixed(1), y: ly.toFixed(1), class: 'lbl' }, lblGroup);
      lbl.textContent = text;
      segEls[r].push({ p, lbl, pill, item });
    });
  });

  // Center hole readout.
  el('circle', { r: holeR, class: 'hole-bg' }, g);
  const holeName = el('text', { x: 0, y: -7, class: 'hole-name' }, g);
  const holeSub = el('text', { x: 0, y: 9, class: 'hole-sub' }, g);

  // Tool bar right below the wheel.
  const bar = document.createElement('div');
  bar.className = 'rl-tools';
  const toolBtns = tools.map((t) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.textContent = t.label;
    b.style.setProperty('--c', t.colour);
    b.dataset.mode = t.mode;
    b.classList.toggle('on', t.mode === current.mode);
    b.onclick = (e) => { e.stopPropagation(); onPickTool(t.mode); closeLayeredRadial(); };
    bar.append(b);
    return b;
  });
  root.append(bar);
  document.body.append(root);

  // Center the tool bar beneath the circle.
  const bw = bar.offsetWidth;
  bar.style.left = `${Math.max(8, Math.min(innerWidth - bw - 8, Math.round(cx - bw / 2)))}px`;
  bar.style.top = `${Math.min(innerHeight - toolBarH, Math.round(cy + outerR + 8))}px`;

  let hot = null;

  const paint = () => {
    for (let r = 0; r < segEls.length; r++) {
      for (let i = 0; i < segEls[r].length; i++) {
        const isHot = hot?.kind === 'item' && hot.r === r && hot.i === i;
        segEls[r][i].p.classList.toggle('hot', isHot);
        segEls[r][i].lbl.classList.toggle('hot', isHot);
        if (isHot) segGroup.append(segEls[r][i].p);
      }
    }
    for (const b of toolBtns) b.classList.toggle('hot', hot?.kind === 'tool' && hot.mode === b.dataset.mode);
    if (hot?.kind === 'item') {
      const it = rings[hot.r][hot.i];
      holeName.textContent = it.short;
      holeSub.textContent = current.mode === 'fall' ? 'fall' : it.solid ? 'fixed' : 'hose';
    } else if (hot?.kind === 'tool') {
      holeName.textContent = hot.label;
      holeSub.textContent = 'tool';
    } else {
      holeName.textContent = current.mode === 'erase' ? 'erase' : 'pick';
      holeSub.textContent = '3 rings';
    }
    lastState = {
      open: true,
      rings: rings.map((ring) => ring.map((it) => it.name)),
      hot: hot?.kind === 'item' ? { ring: hot.r, index: hot.i, name: rings[hot.r][hot.i].name } : hot,
    };
  };

  const hit = (px, py) => {
    const elUnder = document.elementFromPoint(px, py);
    const tb = elUnder?.closest?.('.rl-tools button');
    if (tb) return { kind: 'tool', mode: tb.dataset.mode, label: tb.textContent };
    const dx = px - cx, dy = py - cy, d = Math.hypot(dx, dy);
    if (d < holeR) return { kind: 'centre' };
    for (let r = 0; r < radii.length; r++) {
      const [r0, r1] = radii[r];
      if (d >= r0 - 2 && d <= r1 + 2) {
        const n = rings[r].length;
        const a = (Math.atan2(dx, -dy) + Math.PI * 2) % (Math.PI * 2);
        const i = Math.round((a / (Math.PI * 2)) * n) % n;
        return { kind: 'item', r, i };
      }
    }
    return { kind: 'out' };
  };

  const take = (h) => {
    if (h?.kind === 'item') { onPickMaterial(rings[h.r][h.i].id); closeLayeredRadial(); return true; }
    if (h?.kind === 'tool') { onPickTool(h.mode); closeLayeredRadial(); return true; }
    return false;
  };

  let far = false;
  root.onpointermove = (e) => {
    if (Math.hypot(e.clientX - x, e.clientY - y) > 12) far = true;
    const h = hit(e.clientX, e.clientY);
    if (JSON.stringify(h) !== JSON.stringify(hot)) { hot = h; paint(); }
  };
  root.onpointerup = (e) => {
    if (e.button !== 2 || !far) return;
    const h = hit(e.clientX, e.clientY);
    if (!take(h)) closeLayeredRadial();
  };
  root.onpointerdown = (e) => {
    if (e.button === 2) return;
    const h = hit(e.clientX, e.clientY);
    if (take(h)) return;
    closeLayeredRadial();
  };
  root.oncontextmenu = (e) => e.preventDefault();
  addEventListener('keydown', onKey, true);
  paint();
}

function onKey(e) {
  if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); closeLayeredRadial(); }
}

export function closeLayeredRadial() {
  if (!root) return;
  root.remove();
  root = null;
  removeEventListener('keydown', onKey, true);
  lastState = { open: false, rings: [], hot: null };
}

export const layeredRadialState = () => lastState;
