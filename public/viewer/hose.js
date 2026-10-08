// The hose (ADR 0051): the pour on the webgpu path, aimed and pressed. Left and right turn the nozzle AIM_STEP from
// straight down either way; up and down step the pressure through STEPS steps, even in its logarithm, between the
// slowest jet and the fastest the solver carries through this nozzle (`hose_range`). The gauge beside the size shows
// the range, the pressure and the exit speed of the material picked; the overlay draws the aim as an arrow.

const AIM_STEP = Math.PI / 12;
const STEPS = 24;
// The step nearest the old tap's 0.9 m/s of water at 1.5 cm.
const TAP_STEP = 6;

const $ = (id) => document.getElementById(id);
let aim = 0, step = TAP_STEP, shown = '';

export function init(saved) {
  if (Number.isInteger(saved?.step) && saved.step >= 0 && saved.step < STEPS) step = saved.step;
  if (Number.isInteger(saved?.aim)) aim = wrap(saved.aim);
}

// What prefs keeps: the aim in steps and the pressure step.
export const prefs = () => ({ aim, step });

function wrap(k) {
  const n = Math.round(Math.PI / AIM_STEP);
  return ((((k + n) % (2 * n)) + 2 * n) % (2 * n)) - n;
}

// An arrow key turns or presses the hose; true when it was one.
export function key(e) {
  const turn = { ArrowLeft: -1, ArrowRight: 1 }[e.key], press = { ArrowDown: -1, ArrowUp: 1 }[e.key];
  if (turn) aim = wrap(aim + turn);
  else if (press) step = Math.min(STEPS - 1, Math.max(0, step + press));
  else return false;
  e.preventDefault();
  return true;
}

export const aimRad = () => aim * AIM_STEP;
// The share of the range the pressure stands at, 0 to 1.
export const level = () => step / (STEPS - 1);

// The pressure, Pa, through a nozzle `width` world pixels wide; 0 without the GPU path, which is the tap.
export function pressure(view, width) {
  if (!view) return 0;
  const [lo, hi] = view.hose_range(width);
  return lo * (hi / lo) ** level();
}

const pa = (p) => (p < 1000 ? `${Math.round(p)} Pa` : p < 1e6 ? `${(p / 1000).toPrecision(3)} kPa` : `${(p / 1e6).toPrecision(3)} MPa`);

// The gauge, redrawn when what it shows changed; hidden off the GPU path and outside the hose.
export function gauge(view, on, width, material) {
  const g = $('gauge');
  g.hidden = !(view && on);
  if (g.hidden) return;
  const [lo, hi] = view.hose_range(width);
  const p = lo * (hi / lo) ** level();
  const v = view.hose_speed(p, material, width);
  const text = `${pa(hi)}|${pa(lo)}|${pa(p)}\n${v.toFixed(1)} m/s\naim ${Math.round((aimRad() * 180) / Math.PI)}°`;
  if (text === shown) return;
  shown = text;
  const [max, min, now] = text.split('|');
  $('g-max').textContent = max;
  $('g-min').textContent = min;
  $('g-now').textContent = now;
  $('g-fill').style.height = `${(100 * level()).toFixed(1)}%`;
}

// The arrow on the cursor, as world pixels (y up) from the centre of a nozzle `r` wide: longer with the pressure.
export function arrow(at, r) {
  const a = aimRad(), dx = Math.sin(a), dy = -Math.cos(a);
  const len = r / 2 + 5 + 14 * level();
  const out = new Set();
  const line = (x0, y0, x1, y1) => {
    const n = Math.ceil(Math.hypot(x1 - x0, y1 - y0) * 2);
    for (let i = 0; i <= n; i++) out.add(`${Math.round(x0 + ((x1 - x0) * i) / n)},${Math.round(y0 + ((y1 - y0) * i) / n)}`);
  };
  const [x, y] = at, tx = x + dx * len, ty = y + dy * len;
  line(x, y, tx, ty);
  for (const side of [-1, 1]) {
    const b = a + Math.PI + side * 0.5;
    line(tx, ty, tx + Math.sin(b) * 4, ty - Math.cos(b) * 4);
  }
  return [...out].map((k) => k.split(',').map(Number));
}
