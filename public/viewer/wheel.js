// The controller's material wheel (pixel-game-4#65): RB held opens two rings of arcs around the cursor, the palette's
// first ten places inside (the digit keys) and its shifted places outside. The right stick points at a slot, a nearly
// full push (past OUTER) reaches the outer ring, and letting go of RB takes the slot pointed at by clicking its palette button, so
// the palette's own rules apply. The d-pad steps between slots too. Each slot is an arc filled with the material's tile and nothing else;
// the hot slot's name shows in the hole.

// Stick lengths (0 to 1 past the dead zone): under NEAR points at nothing; past OUTER, a nearly full push, the outer
// ring, held until the stick falls back under OUTER_LET so the choice does not flicker at the edge.
const NEAR = 0.3;
const OUTER = 0.93;
const OUTER_LET = 0.85;
// Each ring an annulus [inner, outer) px, cut into one arc per slot over the full circle, filled with the material's
// tile at TILE_PX a repeat.
const RINGS_PX = [[46, 100], [104, 156]];
const TILE_PX = 24;
const SVG = 'http://www.w3.org/2000/svg';

let root = null, rings = [[], []], hot = null, shown = '';

const css = document.createElement('style');
css.textContent = `#wheel{position:fixed;inset:0;z-index:20;background:#0b0c0e80;pointer-events:none}
#wheel svg{position:absolute;overflow:visible}
#wheel path{stroke:#0b0c0e;stroke-width:2}
#wheel path.off{opacity:.3}
#wheel path.on{stroke:var(--dim)}
#wheel path.hot{stroke:var(--ink);stroke-width:3}
#wheel image{image-rendering:pixelated}
#wheel b{position:absolute;width:84px;margin-left:-42px;margin-top:-8px;text-align:center;font-weight:normal;color:var(--ink)}`;
document.head.append(css);

const el = (name, attrs) => {
  const e = document.createElementNS(SVG, name);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  return e;
};

// The arc of a ring from angle a0 to a1 (clockwise from the top), between radii r0 and r1, round (0, 0).
function arc(r0, r1, a0, a1) {
  const pt = (r, a) => `${(Math.sin(a) * r).toFixed(2)} ${(-Math.cos(a) * r).toFixed(2)}`;
  const big = a1 - a0 > Math.PI ? 1 : 0;
  if (a1 - a0 >= Math.PI * 2 - 1e-6) {
    // One slot: the whole annulus, as two half circles each way.
    return `M${pt(r1, 0)}A${r1} ${r1} 0 1 1 ${pt(r1, Math.PI)}A${r1} ${r1} 0 1 1 ${pt(r1, 0)}`
      + `M${pt(r0, 0)}A${r0} ${r0} 0 1 0 ${pt(r0, Math.PI)}A${r0} ${r0} 0 1 0 ${pt(r0, 0)}Z`;
  }
  return `M${pt(r1, a0)}A${r1} ${r1} 0 ${big} 1 ${pt(r1, a1)}L${pt(r0, a1)}A${r0} ${r0} 0 ${big} 0 ${pt(r0, a0)}Z`;
}

// Opens at client (x, y) from the palette's buttons; false when there is nothing to choose.
export function open(x, y, buttons) {
  close();
  rings = [[], []];
  for (const b of buttons) rings[b.dataset.slot >= 10 ? 1 : 0].push(b);
  if (!rings[0].length) { rings = [rings[1], []]; }
  if (!rings[0].length) return false;
  const margin = RINGS_PX[rings[1].length ? 1 : 0][1] + 4;
  x = Math.min(innerWidth - margin, Math.max(margin, x));
  y = Math.min(innerHeight - margin, Math.max(margin, y));
  root = document.createElement('div');
  root.id = 'wheel';
  const svg = el('svg', { width: 1, height: 1 });
  svg.style.cssText = `left:${x}px;top:${y}px`;
  const defs = el('defs', {});
  svg.append(defs, el('circle', { r: RINGS_PX[0][0] - 1, fill: '#121316', stroke: '#33363c' }));
  rings.forEach((ring, r) => ring.forEach((b, i) => {
    const n = ring.length, a = angleOf(r, i), half = Math.PI / n;
    const id = `wheel-${r}-${i}`;
    const url = /url\(["']?(.*?)["']?\)/.exec(b.style.getPropertyValue('--tile') ?? '')?.[1];
    let fill = b.querySelector('i')?.style.background || '#333';
    if (url) {
      const pat = el('pattern', { id, patternUnits: 'userSpaceOnUse', width: TILE_PX, height: TILE_PX });
      pat.append(el('image', { href: url, width: TILE_PX, height: TILE_PX, preserveAspectRatio: 'none' }));
      defs.append(pat);
      fill = `url(#${id})`;
    }
    const t = el('path', { d: arc(RINGS_PX[r][0], RINGS_PX[r][1], a - half, a + half), fill });
    t.classList.toggle('off', b.disabled);
    t.classList.toggle('on', b.classList.contains('on'));
    b.wheelTile = t;
    svg.append(t);
  }));
  root.append(svg);
  const name = document.createElement('b');
  name.style.cssText = `left:${x}px;top:${y}px`;
  root.append(name);
  document.body.append(root);
  hot = null;
  paint();
  return true;
}

// Slot i of ring r: clockwise from the top.
const angleOf = (r, i) => (i / rings[r].length) * Math.PI * 2;

// The right stick, rescaled (gamepad.js): the slot nearest its angle, on the ring its length reaches.
export function steer(dx, dy) {
  if (!root) return;
  const m = Math.hypot(dx, dy);
  if (m < NEAR) { hot = null; paint(); return; }
  const r = rings[1].length && (m > OUTER || (hot?.r === 1 && m > OUTER_LET)) ? 1 : 0;
  const a = (Math.atan2(dx, -dy) + Math.PI * 2) % (Math.PI * 2);
  hot = { r, i: Math.round((a / (Math.PI * 2)) * rings[r].length) % rings[r].length };
  paint();
}

// The d-pad: left and right along the ring, up to the outer ring and down to the inner.
export function nudge(along, out) {
  if (!root) return;
  if (!hot) { hot = { r: 0, i: 0 }; if (!along && !out) { paint(); return; } }
  if (out) {
    const r = out > 0 && rings[1].length ? 1 : 0;
    if (r !== hot.r) hot = { r, i: Math.round((hot.i / rings[hot.r].length) * rings[r].length) % rings[r].length };
  }
  if (along) hot.i = (hot.i + along + rings[hot.r].length) % rings[hot.r].length;
  paint();
}

function paint() {
  for (const ring of rings) for (const b of ring) b.wheelTile.classList.remove('hot');
  const b = hot && rings[hot.r][hot.i];
  if (b) { b.wheelTile.classList.add('hot'); b.wheelTile.parentNode.append(b.wheelTile); }
  shown = b ? b.textContent : '';
  root.querySelector('b').textContent = shown;
}

// Closes, clicking the hot slot's palette button when there is one that can be had; its name, or ''.
export function take() {
  const b = hot && rings[hot.r][hot.i];
  close();
  if (!b || b.disabled) return '';
  b.click();
  return b.textContent;
}

export function close() {
  root?.remove();
  root = null;
  hot = null;
  shown = '';
}

// For the checks: open or not, the slot pointed at and its name, and how many slots each ring holds.
export const state = () => ({ open: !!root, ring: hot?.r ?? -1, slot: hot?.i ?? -1, name: shown, sizes: rings.map((r) => r.length) });
