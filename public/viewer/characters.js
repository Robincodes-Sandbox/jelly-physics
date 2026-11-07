// Figures in the viewer (pixel-game-4#271, docs/plans/characters.md): a person put down in the world, walking,
// jumping, knocked over by rounds and blasts, getting up. The engine owns the figure (crates/webgpu/src/character.rs);
// this page module puts them down and hands each to the controller (control.js) as a host like a tank, so the selector
// lists it, C steps to it and its keys are the tank's:
//   left and right (A, D) walk, shift for a slow walk; up (W) jumps, held a little higher; down (S) crouches
//   the pointer is the aim: the figure faces it and points its arm; click or space fires the gun in its hand
//   Q and E or 1 and 2 the gun; Escape back to the cursor
// N puts a figure at the pointer and takes it. `?figure=1` puts one on the field at the start.
// The figure's intent (move, run, crouch, jump, aim, fire) is the engine's `character_intent`, which the CPU player
// (#273) fills the same way; nothing here reads keys for it but the spawn key.
import { register, choose, driving } from './control.js';
import { Mount } from './mount.js';

// The guns a figure carries, by `GpuView::guns` name: the first is in its hand at the start.
const CARRIED = ['pistol', 'rifle'];
// Where `?figure=1` puts one, as shares of the box: across from the left, on the step past the left tank; and the
// height it is dropped from, under the box's top wall.
const START_AT = [0.18, 0.9];
// How long after the start a figure is still tried for, ms.
const START_TRY_MS = 5000;
// The controller's mark stands this far above a host's row y, px (control.js `tick`); a figure's row y is set so the
// mark sits just over its head.
const MARK_PX = 14;
const HEAD_GAP_PX = 2;
// The states as `character_state` numbers them.
export const STATES = ['stand', 'walk', 'air', 'fall', 'down', 'get-up'];

const FIGURE_AT_START = new URLSearchParams(location.search).get('figure') === '1';

let host = null;
let made = 0;
let startPending = false;
let startedAt = 0;
let lastPointer = null;
let panel = null;
let lastPanel = '';

// A figure's hand as a weapon mount: the tank's trigger, rate and selection (mount.js), its shot the engine's
// `character_fire` from the hand along the figure's own aim. The aim and trigger go into the figure's intent.
class Hand extends Mount {
  constructor(view, id, weapons, send, row) {
    super(view, id, weapons, null);
    Object.assign(this, { send, row, aimAt: null });
  }

  // The controller clears `target` while the gun is laid by keys; the figure keeps its aim point (`aimAt`) until the
  // pointer moves, so a jump does not drop the arm.
  aim(x, y) {
    this.target = x == null ? null : [x, y];
    this.aimAt = this.target;
    this.send();
  }

  trigger(on, paused = false) {
    super.trigger(on, paused);
    this.send();
  }

  preview() { return null; }

  step(dt) { super.step(dt, this.row()); }

  shoot(w, row, held) {
    if (this.t < w.ready - 1e-9) return false;
    const r = this.view.character_fire(this.id, w.index);
    if (!r || r.length < 4) return false;
    this.front?.shot(r[0], r[1], r[2], w.row, w.pellets, r[3] > 0);
    w.last = { t: this.t, j: r[3], bore: r[2] * 180 / Math.PI, muzzle: [r[0], r[1]], power: 1 };
    w.shots++;
    if (r[3] > 0) w.launched++;
    const gap = 1 / (w.rate || 1);
    w.ready = (held && w.ready > this.t - gap ? w.ready : this.t) + gap;
    return true;
  }
}

// The carried guns as mount weapons, from the engine's table.
function weapons(view) {
  let rows = [];
  try { rows = JSON.parse(view.guns()); } catch { rows = []; }
  return CARRIED.map((name) => [name, rows.findIndex((g) => g.name === name)])
    .filter(([, i]) => i >= 0)
    .map(([name, index]) => ({ name, row: name, kind: 'gun', index, rate: rows[index].rate, pellets: rows[index].pellets, magazine: 0, reload_s: 0, label: rows[index].label ?? name }));
}

// Figure `id`'s state as a host row: feet, the hand as the muzzle, the aim as the bore in degrees from +x.
function state(view, id) {
  const s = view.character_state(id);
  if (!s || s.length < 16) return null;
  const [fx, fy, vx, vy, code, facing, grounded, hx, hy, aim, fire, theta, falls, kg, heightM, heightPx] = s;
  const bore = (facing < 0 ? Math.PI - aim : aim) * 180 / Math.PI;
  return {
    id, x: fx, y: fy + heightPx + HEAD_GAP_PX - MARK_PX, feet: [fx, fy], v: [vx, vy], state: STATES[code] ?? String(code),
    facing, grounded: grounded > 0, muzzle: [hx, hy], bore, aim, fire: fire > 0, theta, falls, kg, heightM, heightPx,
  };
}

// A figure at world pixel column x, on the first ground at or below row y, facing +x for a positive `facing`;
// `take`, the player drives it at once. Returns its controller entry, or null when there is no room.
export function figure(view, x, y, facing = 1, take = true) {
  const id = view.character_spawn(x, y, facing);
  if (id < 0) return null;
  const want = { move: 0, run: false, crouch: false, jump: false };
  let hand = null;
  const send = () => {
    const a = hand?.aimAt;
    view.character_intent(id, want.move, want.run, want.crouch, want.jump, a ? a[0] : NaN, a ? a[1] : NaN, !!hand?.on);
  };
  const row = () => state(view, id);
  hand = new Hand(view, id, weapons(view), send, row);
  const t = register({
    kind: 'figure', label: `Figure ${++made}`, view, id, facing, mount: hand, body: row,
    input({ drive, lay }) {
      Object.assign(want, { move: drive, jump: lay > 0, crouch: lay < 0 });
      send();
    },
    remove() { view.character_remove(id); },
  });
  if (take) choose(t.key);
  return t;
}

// Hooks the page: `view()` the live view, `world(cx, cy)` page pixels to world pixels, `frame()` the box as
// [x0, y0, w, ht] world pixels.
export function mount(view, world, frame) {
  host = { view, world, frame };
  panel = document.createElement('div');
  panel.className = 'fig-panel';
  panel.style.cssText = 'position:fixed;left:12px;bottom:52px;pointer-events:none;z-index:5;font:11px/1.35 ui-monospace,monospace;color:#d8d8d8;background:rgba(14,16,22,.72);padding:3px 6px;white-space:nowrap';
  panel.hidden = true;
  document.body.append(panel);
  const loop = () => { tick(); requestAnimationFrame(loop); };
  requestAnimationFrame(loop);
}

// A new start: `?figure=1` puts one down once the engine has run a tick.
export function started() { startPending = FIGURE_AT_START; startedAt = performance.now(); }

function tick() {
  const v = host?.view();
  // The engine's copy of the matter comes back from the GPU a few frames after the start; until then it has no room.
  if (startPending && v && v.ticks() > 0) {
    const f = host.frame();
    if (f && figure(v, f[0] + f[2] * START_AT[0], f[1] + f[3] * START_AT[1], 1, true)) startPending = false;
    else if (performance.now() - startedAt > START_TRY_MS) startPending = false;
  }
  const d = driving();
  const r = d?.kind === 'figure' ? d.body() : null;
  if (panel) panel.hidden = !r;
  if (!r) return;
  const text = `${d.label}  ${r.state}  ${Math.abs(r.v[0]).toFixed(2)} m/s  ${r.grounded ? 'ground' : 'air'}  falls ${r.falls}  ${r.heightM.toFixed(2)} m ${r.kg.toFixed(2)} kg`;
  if (text !== lastPanel) { panel.textContent = text; lastPanel = text; }
}

addEventListener('pointermove', (e) => { lastPointer = [e.clientX, e.clientY]; }, { capture: true, passive: true });
addEventListener('keydown', (e) => {
  if (e.target.closest?.('select, input, textarea') || e.metaKey || e.ctrlKey || e.altKey || e.repeat) return;
  if (e.key.toLowerCase() !== 'n' || !lastPointer) return;
  const v = host?.view();
  const w = v && host.world(lastPointer[0], lastPointer[1]);
  if (!w) return;
  const f = host.frame();
  figure(v, w[0], w[1], f && w[0] > f[0] + f[2] / 2 ? -1 : 1, true);
  e.preventDefault();
});

// For the checks (tools/characters-check.mjs) and the CPU player: put one down, the figures' rows.
globalThis.jpCharacters = {
  spawn: (x, y, facing = 1, take = false) => { const v = host?.view(); const t = v && figure(v, x, y, facing, take); return t ? t.id : -1; },
  rows: () => { const v = host?.view(); return v ? [...v.characters()].map((id) => state(v, id)).filter(Boolean) : []; },
  state: (id) => { const v = host?.view(); return v ? state(v, id) : null; },
  frame: () => host?.frame() ?? null,
  pending: () => startPending,
  STATES,
};
