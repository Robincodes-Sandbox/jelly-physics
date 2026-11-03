// The controller's material wheel (pixel-game-4#65): RB held opens two rings of tiles around the cursor, the palette's
// first ten places inside (the digit keys) and its shifted places outside. The right stick points at a slot, a push
// past OUTER reaches the outer ring, and letting go of RB takes the slot pointed at by clicking its palette button, so
// the palette's own rules apply. The d-pad steps between slots too. Each slot is the material's tile and nothing else;
// the hot slot's name shows in the hole.

// Stick lengths (0 to 1 past the dead zone): under NEAR points at nothing, past OUTER the outer ring.
const NEAR = 0.3;
const OUTER = 0.85;
const RING_PX = [72, 128];
const TILE_PX = 38;

let root = null, rings = [[], []], hot = null, shown = '';

const css = document.createElement('style');
css.textContent = `#wheel{position:fixed;inset:0;z-index:20;background:#0b0c0e80;pointer-events:none}
#wheel i{position:absolute;width:${TILE_PX}px;height:${TILE_PX}px;margin:${-TILE_PX / 2}px 0 0 ${-TILE_PX / 2}px;box-sizing:border-box;
border:1px solid #0b0c0e;background-size:cover;image-rendering:pixelated;box-shadow:2px 2px 0 #000}
#wheel i.off{opacity:.3}
#wheel i.on{outline:1px solid var(--dim)}
#wheel i.hot{outline:2px solid var(--ink);z-index:1;transform:scale(1.15)}
#wheel b{position:absolute;width:96px;margin-left:-48px;margin-top:-8px;text-align:center;font-weight:normal;color:var(--ink)}
#wheel s{position:absolute;border:1px solid #33363c;border-radius:50%;background:#121316}`;
document.head.append(css);

// Opens at client (x, y) from the palette's buttons; false when there is nothing to choose.
export function open(x, y, buttons) {
  close();
  rings = [[], []];
  for (const b of buttons) rings[b.dataset.slot >= 10 ? 1 : 0].push(b);
  if (!rings[0].length) { rings = [rings[1], []]; }
  if (!rings[0].length) return false;
  const margin = RING_PX[rings[1].length ? 1 : 0] + TILE_PX;
  x = Math.min(innerWidth - margin, Math.max(margin, x));
  y = Math.min(innerHeight - margin, Math.max(margin, y));
  root = document.createElement('div');
  root.id = 'wheel';
  const hole = document.createElement('s');
  const hr = RING_PX[0] - TILE_PX * 0.75;
  hole.style.cssText = `left:${x - hr}px;top:${y - hr}px;width:${hr * 2}px;height:${hr * 2}px`;
  root.append(hole);
  rings.forEach((ring, r) => ring.forEach((b, i) => {
    const t = document.createElement('i');
    const a = angleOf(r, i);
    t.style.left = `${x + Math.sin(a) * RING_PX[r]}px`;
    t.style.top = `${y - Math.cos(a) * RING_PX[r]}px`;
    const swatch = b.querySelector('i');
    t.style.background = b.style.backgroundImage ? `${b.style.backgroundImage} center/cover` : swatch?.style.background ?? '#333';
    t.classList.toggle('off', b.disabled);
    t.classList.toggle('on', b.classList.contains('on'));
    b.wheelTile = t;
    root.append(t);
  }));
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
  const r = m > OUTER && rings[1].length ? 1 : 0;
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
  if (b) b.wheelTile.classList.add('hot');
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
