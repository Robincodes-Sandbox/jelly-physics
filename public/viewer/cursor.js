// The badge beside the pointer: what the tool will do, drawn small. The hose a drop in its material's colour, draw a
// swatch, erase a slashed square, heat a ring that spins while held, orange clockwise to warm, blue anticlockwise to
// cool, faster the longer it is held. The heat tool's power ramps the same way (`power`).

// Drawn on a 22-unit square, shown SIZE pixels a side on a dark tile edged in the tool's colour.
const UNIT = 22;
const SIZE = 32;
const OFFSET = 16;
const TOOL = { drop: '#5cc8ff', draw: '#ffd23f', fall: '#7be382', erase: '#ff7fa8', heat: '#ff8a3d', gun: '#ff5c5c' };
// The heat tool's ramp: a press starts at FLOOR of the tool's rate and reaches all of it after RAMP_S held.
const FLOOR = 0.15;
const RAMP_S = 4;
// Spin, radians a second, at the ramp's start and end.
const SPIN = [2, 22];
const WARM = '#e0702a', COOL = '#3a6ee8', EDGE = '#e6e7ea';

const badge = document.createElement('canvas');
badge.width = badge.height = SIZE * devicePixelRatio;
badge.style.cssText = `position:fixed;left:0;top:0;width:${SIZE}px;height:${SIZE}px;pointer-events:none;z-index:15;display:none`;
document.body.append(badge);
// Under the badge, with flats (ADR 0050): the depth the tools act on.
const depth = document.createElement('span');
depth.style.cssText = 'position:fixed;left:0;top:0;pointer-events:none;z-index:15;display:none;font-size:10px;line-height:12px;color:#c9cbd0;background:#121316cc;padding:0 3px';
document.body.append(depth);
let cx = 0, cy = 0, since = null, angle = 0, last = performance.now();

// The depth's name to show under the badge, empty for none.
export function setDepth(name) {
  depth.textContent = name;
}
document.addEventListener('pointermove', (e) => { cx = e.clientX; cy = e.clientY; }, { passive: true });
// A controller's cursor, at client (x, y).
export function moveTo(x, y) { cx = x; cy = y; }

// The share of the heat tool's rate to apply now, called while it is held: FLOOR at the press, rising to 1 at RAMP_S.
export function power() {
  if (since === null) since = performance.now();
  const f = Math.min(1, (performance.now() - since) / 1000 / RAMP_S);
  return FLOOR + (1 - FLOOR) * f * f;
}

// Each frame: the tool `mode`, the material's colour as 0xRRGGBB, whether the pointer is over the box, pressed,
// erasing, and the heat tool's direction.
export function draw(mode, rgb, inside, down, erase, sign) {
  const now = performance.now();
  const dt = Math.min(0.1, (now - last) / 1000);
  last = now;
  const heating = mode === 'heat' && down && !erase;
  if (heating && since === null) since = now;
  if (!heating) since = null;
  if (heating) angle += sign * (SPIN[0] + (SPIN[1] - SPIN[0]) * power()) * dt;
  badge.style.display = inside ? 'block' : 'none';
  depth.style.display = inside && depth.textContent ? 'block' : 'none';
  if (!inside) return;
  badge.style.transform = `translate(${cx + OFFSET}px, ${cy + OFFSET}px)`;
  depth.style.transform = `translate(${cx + OFFSET}px, ${cy + OFFSET + SIZE + 1}px)`;
  const g = badge.getContext('2d');
  const k = devicePixelRatio;
  g.setTransform(k, 0, 0, k, 0, 0);
  g.clearRect(0, 0, SIZE, SIZE);
  g.fillStyle = '#0d0f14e0';
  g.fillRect(0, 0, SIZE, SIZE);
  g.strokeStyle = TOOL[erase ? 'erase' : mode] ?? EDGE;
  g.lineWidth = 2;
  g.strokeRect(1, 1, SIZE - 2, SIZE - 2);
  g.setTransform(k * SIZE / UNIT, 0, 0, k * SIZE / UNIT, 0, 0);
  g.lineWidth = 1.5;
  const fill = `#${rgb.toString(16).padStart(6, '0')}`;
  const m = UNIT / 2;
  if (erase || mode === 'erase') {
    g.strokeStyle = EDGE;
    g.strokeRect(4.5, 4.5, UNIT - 9, UNIT - 9);
    g.beginPath(); g.moveTo(5, UNIT - 5); g.lineTo(UNIT - 5, 5); g.stroke();
  } else if (mode === 'heat') {
    const c = sign > 0 ? WARM : COOL;
    g.fillStyle = c;
    g.beginPath(); g.arc(m, m, 3.5, 0, 2 * Math.PI); g.fill();
    g.strokeStyle = c;
    g.lineWidth = 2;
    // Three arcs, each with a tail in the direction it turns from, so the spin reads at a glance.
    for (let i = 0; i < 3; i++) {
      const a = angle + i * 2 * Math.PI / 3;
      g.beginPath(); g.arc(m, m, 8, a, a + sign * 1.3, sign < 0); g.stroke();
    }
  } else if (mode === 'gun') {
    // A crosshair: a ring with four ticks and a dot, the muzzle's place.
    g.strokeStyle = TOOL.gun; g.lineWidth = 1.5;
    g.beginPath(); g.arc(m, m, 5, 0, 2 * Math.PI); g.stroke();
    for (const [dx, dy] of [[0, -1], [0, 1], [-1, 0], [1, 0]]) { g.beginPath(); g.moveTo(m + dx * 3, m + dy * 3); g.lineTo(m + dx * 9, m + dy * 9); g.stroke(); }
    g.fillStyle = EDGE; g.fillRect(m - 0.75, m - 0.75, 1.5, 1.5);
  } else if (mode === 'drop') {
    g.fillStyle = fill; g.strokeStyle = EDGE; g.lineWidth = 1;
    g.beginPath(); g.moveTo(m, 3); g.lineTo(m + 6, m + 2); g.arc(m, m + 3, 6, -0.17, Math.PI + 0.17); g.closePath();
    g.fill(); g.stroke();
  } else if (mode === 'fall') {
    g.fillStyle = fill; g.strokeStyle = EDGE; g.lineWidth = 1;
    g.fillRect(6, 3.5, UNIT - 12, 8); g.strokeRect(5.5, 3, UNIT - 11, 8.5);
    g.strokeStyle = TOOL.fall; g.lineWidth = 1.6;
    g.beginPath(); g.moveTo(m, 13); g.lineTo(m, 18.5); g.moveTo(m - 3, 15.5); g.lineTo(m, 18.5); g.lineTo(m + 3, 15.5); g.stroke();
  } else {
    g.fillStyle = fill; g.strokeStyle = EDGE; g.lineWidth = 1;
    g.fillRect(5, 5, UNIT - 10, UNIT - 10); g.strokeRect(4.5, 4.5, UNIT - 9, UNIT - 9);
  }
}
