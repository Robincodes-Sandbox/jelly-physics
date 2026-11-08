// What the player's input drives (pixel-game-4#234, #243): the cursor and its tools, or one of the hosts in the world, a
// tank or a placed turret. Each host is registered here with a label, the body it is, an input handler, its weapon
// mount (mount.js) and a remove hook; the selector in the top bar lists "Cursor" then each host, C on the keyboard and Y
// on the pad step through them. This file is the player's controller: it turns the input into the driven host's
// commands, drive and lay rates and the mount's aim, trigger and weapon, and nothing else reads the input for a host.
// Every host's mount runs every tick whether driven or not (`step`), so each keeps its own reload. With a host
// selected every key, click and stick goes to it and the tools take nothing; a small mark stands over it, a line runs
// from its muzzle to the aim point, and a panel lists its weapons. When it goes from the world the control falls back
// to the cursor.
//   pointer the aim point; click fires one, hold fires at the weapon's rate
//   keys    left and right drive (toward that side of the screen), up and down lay the gun by rate (dropping the aim
//           point until the pointer moves), space or F fire as the click, Q and E or 1 to 9 the weapon (a machine's
//           bucket: Q crowds it back, E tips it, pixel-game-4#301), shift for a crawl, - and = the power
//           (pixel-game-4#266) a tenth down and up, a hundredth with shift, [ and ] a stream's width a pixel
//           (pixel-game-4#191), 0 the tenth weapon, Escape back to the cursor
//   wheel   over the world, the power: up more, down less, a tenth a step (the brush size's wheel in the tools)
//   pad     left stick drives, right stick lays the gun, RT held fires, RB and LB the weapon, d-pad up and down the
//           power (the hose's pressure in the tools), left and right a stream's width, Y next host, X pause and Start the menu as before
// The player's drive, lay, aim and trigger go to the host through its controller, the game's Player (match.js): as they
// came, unless a match in turns holds them while it is another's turn.
// The sight carries the next shot's arc at the power set (mount.js `preview`, the engine's `aim_preview`), dotted to
// where it lands, and the panel its numbers: elevation, power, muzzle speed, time of flight and range.
import { dropdown } from './dropdown.js';
import { Mount } from './mount.js';
import { BLURB } from './guns.js';
import * as match from './match.js';
import * as sprayer from './sprayer.js';

// Shift held: the throttle a crawl takes, as a share of the governed speed.
const CRAWL = 0.15;
// Keys a machine takes whole while it is driven; the rest (restart, info, the maps) still reach the viewer.
const TAKEN = /^(arrow(up|down|left|right)|[wasdfqbexhg0-9 ])$/;
// The power's steps: a key or a wheel step, and with shift.
const POWER_STEP = 0.1;
const POWER_FINE = 0.01;
// A trackpad's travel summed to one wheel step, px (viewer.js's brush wheel).
const WHEEL_STEP_PX = 60;
// The arc is flown again when the aim, power or weapon changes, and at least this often for the ground changing, ms.
const ARC_MS = 150;

let things = [];
let chosen = null;
let made = 0;
let host = null;
let picker = null;
let mark = null;
const held = new Set();
let last = '';
// What holds the trigger now: 'pointer', 'key', 'pad'; the mount's trigger is on while any does.
const pulls = new Set();
// The hosts' rows from `GpuView::vehicles`, read once a frame.
let rows = [];

// A host for the selector: `label`, `body()` its row of `GpuView::vehicles` (null once gone), `input({ drive, lay })`
// each -1 to 1, `remove()`; and its mount, made from the engine's loadout for it unless it brings its own (`mount`, a
// figure's hand, characters.js). Returns its entry.
export function register(thing) {
  const t = { key: ++made, ...thing };
  t.mount = thing.mount ?? new Mount(t.view, t.id, JSON.parse(t.view.loadout(t.id)), host?.front?.(), () => host?.palette?.() ?? 0);
  things.push(t);
  rebuild();
  return t;
}

const row = (view, id) => { try { return JSON.parse(view.vehicles()).find((v) => v.id === id) ?? null; } catch { return null; } };
// Host `id`'s row this frame, or read now (a host registered from another file).
export const bodyOf = (view, id) => rows.find((v) => v.id === id) ?? row(view, id);

// A main battle tank at world pixel x on the ground's top y, put down by a start.
export function tank(view, x, y, facing) {
  const id = view.tank(x, y, facing);
  if (id < 0) return null;
  const n = things.filter((t) => t.kind === 'tank').length + 1;
  return register({
    kind: 'tank', label: `Tank ${n}`, view, id, facing,
    body: () => rows.find((v) => v.id === id) ?? row(view, id),
    input({ drive, lay }) { view.drive(id, drive * facing, lay); },
    remove() { view.remove_vehicle(id); },
  });
}

// A gun on its stand at world pixel column x, standing on what is at or below row y, put down by a start or the
// player's turret tool; `take`, the player drives it at once. `range` puts the test range's mount instead (data/mounts.toml,
// lay limits of its own row), which only the checks ask for.
export function turret(view, x, y, facing, take = false, range = false) {
  const id = range ? view.range_mount(x, y, facing) : view.turret(x, y, facing);
  if (id < 0) return null;
  const kind = range ? 'range' : 'turret';
  const n = things.filter((t) => t.kind === kind).length + 1;
  const t = register({
    kind, label: `${range ? 'Range' : 'Turret'} ${n}`, view, id, facing,
    body: () => rows.find((v) => v.id === id) ?? row(view, id),
    input({ lay }) { view.drive(id, 0, lay); },
    remove() { view.remove_vehicle(id); },
  });
  if (take) choose(t.key);
  return t;
}

// One engine tick of every host's mount, before the engine's tick runs; `dt` s.
export function step(dt) {
  match.step(dt);
  const front = host?.front?.();
  for (const t of things) { t.mount.front = front; t.mount.step(dt, rows.find((v) => v.id === t.id) ?? null); }
}

// A mount still has its trigger held or a reload running.
export const busy = () => match.active() || things.some((t) => t.mount.busy());

// The hosts registered, for the match (match.js); world pixels to page pixels.
export const hosts = () => things;
export const place = (x, y) => host?.place(x, y) ?? null;

// The driven host's weapon, for the page's laser and charge sliders: its loadout entry, or null.
export const weapon = () => chosen?.mount.weapon() ?? null;

// The machine driven now, or null for the cursor.
export const driving = () => chosen;
// For the checks: the labels in order and which is chosen.
export const state = () => ({ list: ['Cursor', ...things.map((t) => t.label)], chosen: chosen?.label ?? 'Cursor', held: [...held], pulls: [...pulls] });

export function choose(key) {
  const next = things.find((t) => String(t.key) === String(key)) ?? null;
  if (chosen && chosen !== next) { chosen.input({ drive: 0, lay: 0 }); chosen.mount.trigger(false); }
  chosen = next;
  held.clear();
  pulls.clear();
  host?.changed?.();
  last = '';
  picker?.show(chosen ? String(chosen.key) : 'cursor');
  if (mark) mark.hidden = !chosen;
}

// The player's trigger from `source` ('pointer', 'key', 'pad'), pressed or let go.
export function trigger(source, on) {
  const was = pulls.size > 0;
  if (on) pulls.add(source); else pulls.delete(source);
  const now = pulls.size > 0;
  if (chosen && now !== was) match.player(chosen, { trigger: now }, host?.paused?.());
}

// The player's weapon: the next (`d` 1) or last (-1), or `i` from 0.
export function pick({ d, i }) {
  if (!chosen) return;
  if (i != null) chosen.mount.select(i); else chosen.mount.cycle(d);
  host?.changed?.();
}

// The driven mount's power: stepped by `d` or set `to`, POWER_MIN to 1 (mount.js). Returns it, or null for the cursor.
export function power({ d, to } = {}) {
  if (!chosen) return null;
  arcSig = '';
  return chosen.mount.setPower(to ?? chosen.mount.power + (d ?? 0));
}

// The driven mount's stream width (pixel-game-4#191, sprayer.js): stepped by `d` px or set `to`. Returns it, or null
// for the cursor or a weapon that is not a stream.
export function width({ d, to } = {}) {
  if (!chosen) return null;
  arcSig = '';
  return sprayer.width(chosen.mount, { d, to });
}

export function cycle() {
  const keys = ['cursor', ...things.map((t) => String(t.key))];
  choose(keys[(keys.indexOf(chosen ? String(chosen.key) : 'cursor') + 1) % keys.length]);
}

// Puts the selector in the top bar after `after`; `place(x, y)` turns world pixels into page pixels, `world(cx, cy)`
// page pixels into world pixels, `view()` is the live view (a new one drops the hosts of the last), `front()` the
// weapons' front end (guns.js), `paused()` the page's pause, `changed()` called when the driven weapon may differ,
// `palette()` the page's material for a matter row that takes it.
export function mount(after, place, view, { world, front, paused, changed, palette } = {}) {
  host = { after, place, view, world, front, paused, changed, palette };
  mark = document.createElement('div');
  mark.className = 'ctl-mark';
  mark.hidden = true;
  mark.style.cssText = 'position:fixed;width:0;height:0;border:5px solid transparent;border-top:7px solid #ffd23f;pointer-events:none;z-index:5;transform:translate(-50%,-100%);opacity:.85';
  document.body.append(mark);
  const ns = 'http://www.w3.org/2000/svg';
  sight = document.createElementNS(ns, 'svg');
  sight.setAttribute('style', 'position:fixed;left:0;top:0;width:100vw;height:100vh;pointer-events:none;z-index:5;overflow:visible');
  sight.innerHTML = '<line class="bore" stroke="#ffd23f" stroke-opacity=".35" stroke-width="1" /><line class="want" stroke="#ff5c5c" stroke-opacity=".6" stroke-width="1" stroke-dasharray="3 3" /><circle class="tgt" r="5" fill="none" stroke="#ff5c5c" stroke-width="1.2" /><polyline class="arc" fill="none" stroke="#ffd23f" stroke-opacity=".75" stroke-width="1.2" stroke-dasharray="1 4" stroke-linecap="square" /><path class="land" fill="none" stroke="#ffd23f" stroke-width="1.2" />';
  sight.style.display = 'none';
  document.body.append(sight);
  hud = document.createElement('div');
  hud.className = 'ctl-hud';
  hud.style.cssText = 'position:fixed;left:12px;bottom:12px;pointer-events:none;z-index:5;font:11px/1.35 ui-monospace,monospace;color:#d8d8d8;background:rgba(14,16,22,.72);padding:3px 6px;white-space:nowrap';
  hud.hidden = true;
  document.body.append(hud);
  rebuild();
  const loop = () => { tick(); requestAnimationFrame(loop); };
  requestAnimationFrame(loop);
}
let sight = null;
let hud = null;
let lastHud = '';
// The driven mount's arc and what it was flown for.
let arc = null;
let arcSig = '';
let arcAt = 0;
let wheelSum = 0;

function rebuild() {
  if (!host) return;
  const names = [['cursor', 'Cursor', 'tools'], ...things.map((t) => [String(t.key), t.label, t.kind])];
  const sig = names.map((n) => n[0]).join(',');
  if (sig === picker?.sig) return;
  document.getElementById('ctl')?.remove();
  const root = document.createElement('div');
  root.className = 'drop';
  root.id = 'ctl';
  root.title = 'what the input drives: the cursor and its tools, or a host (C or Y steps)';
  root.innerHTML = '<button class="drop-btn" aria-haspopup="listbox" aria-expanded="false" aria-label="control"><span class="now">Cursor</span><i class="caret"></i></button><div role="listbox" aria-label="control" hidden></div>';
  root.querySelector('[role=listbox]').innerHTML = names.map(([v, n, k]) => `<button role="option" data-value="${v}"><span class="nm">${n}</span><small>${k}</small></button>`).join('');
  root.hidden = things.length === 0;
  host.after.after(root);
  picker = dropdown(root, (v) => choose(v));
  picker.sig = sig;
  picker.show(chosen ? String(chosen.key) : 'cursor');
}

// Each frame: read the hosts' rows, drop hosts that are gone, follow the driven one with the mark, the sight and the
// panel, and hand it the keys held.
export function tick() {
  const v = host?.view();
  try { rows = v ? JSON.parse(v.vehicles()) : []; } catch { rows = []; }
  const gone = things.filter((t) => t.view !== v || !t.body());
  if (gone.length) {
    things = things.filter((t) => !gone.includes(t));
    if (gone.includes(chosen)) choose('cursor');
    rebuild();
  }
  if (sight) sight.style.display = chosen ? '' : 'none';
  if (hud) hud.hidden = !chosen;
  if (!chosen || !mark) return;
  const b = chosen.body();
  const p = b && host.place(b.x, b.y + 14);
  if (p) { mark.style.left = `${p[0]}px`; mark.style.top = `${p[1]}px`; }
  flyArc(b);
  drawSight(b);
  drawHud(b);
  if (padDrive) return;
  const k = (a, b) => (held.has(a) || held.has(b) ? 1 : 0);
  const slow = held.has('shift') ? CRAWL : 1;
  const drive = (k('arrowright', 'd') - k('arrowleft', 'a')) * slow, lay = k('arrowup', 'w') - k('arrowdown', 's');
  const tilt = k('q', 'q') - k('e', 'e');
  const now = `${drive},${lay},${tilt}`;
  // The bucket's tilt (pixel-game-4#301) beside the controller's drive and lay, as they were applied.
  if (now !== last) { match.player(chosen, { drive, lay }); if (tilt) chosen.input({ ...chosen.applied, tilt }); last = now; if (lay) chosen.mount.target = null; }
}

// The sight: the bore from the muzzle out to the aim point's distance, and a dashed line to the aim point and its ring.
function drawSight(b) {
  if (!sight || !b?.muzzle) return;
  const [bore, want, tgt] = sight.children;
  const m = host.place(b.muzzle[0], b.muzzle[1]);
  const t = chosen.mount.target;
  const tp = t && host.place(t[0], t[1]);
  const set = (el, a) => { for (const [k, x] of Object.entries(a)) el.setAttribute(k, x); };
  const reach = t ? Math.hypot(t[0] - b.muzzle[0], t[1] - b.muzzle[1]) : 40;
  const a = b.bore * Math.PI / 180;
  const e = host.place(b.muzzle[0] + Math.cos(a) * reach, b.muzzle[1] + Math.sin(a) * reach);
  if (m && e) set(bore, { x1: m[0], y1: m[1], x2: e[0], y2: e[1] });
  want.style.display = tgt.style.display = tp ? '' : 'none';
  if (m && tp) { set(want, { x1: m[0], y1: m[1], x2: tp[0], y2: tp[1] }); set(tgt, { cx: tp[0], cy: tp[1] }); }
  drawArc();
}

// The next shot's arc, flown again when the aim, power or weapon has changed, or ARC_MS has passed.
function flyArc(b) {
  if (!b?.muzzle) { arc = null; return; }
  const m = chosen.mount;
  const sig = `${chosen.key},${m.sel},${m.power},${b.bore.toFixed(1)},${b.muzzle[0].toFixed(0)},${b.muzzle[1].toFixed(0)}`;
  const now = performance.now();
  if (sig === arcSig && now - arcAt < ARC_MS) return;
  arcSig = sig;
  arcAt = now;
  arc = m.preview();
}

// The arc dotted from the muzzle to where it ends: a cross where it lands, a ring where it bursts or leaves.
function drawArc() {
  const [, , , line, land] = sight.children;
  const pts = arc?.points.map(([x, y]) => host.place(x, y)).filter(Boolean) ?? [];
  line.style.display = land.style.display = pts.length > 1 ? '' : 'none';
  if (pts.length < 2) return;
  line.setAttribute('points', pts.map((p) => `${p[0].toFixed(1)},${p[1].toFixed(1)}`).join(' '));
  const e = host.place(arc.end[0], arc.end[1]);
  if (!e) return;
  const [x, y] = e;
  land.setAttribute('d', arc.hit ? `M${x - 4},${y - 4}L${x + 4},${y + 4}M${x - 4},${y + 4}L${x + 4},${y - 4}` : `M${x + 3},${y}A3,3 0 1 0 ${x - 3},${y}A3,3 0 1 0 ${x + 3},${y}`);
}

// The aim's numbers, for the picked weapon's line: elevation over the horizon toward the host's front, power, muzzle speed, and the arc's time and
// range; a blob's mass.
function aimLine(b) {
  const m = chosen.mount, w = m.weapon();
  if (!w || w.kind === 'laser') return '';
  const el = ((b.facing < 0 ? 180 - b.bore : b.bore) + 540) % 360 - 180;
  const parts = [`el ${el.toFixed(1)}&deg;`, `pow ${Math.round(m.power * 100)}%`];
  if (arc) {
    parts.push(`${arc.speed.toFixed(1)} m/s`);
    const range = Math.abs(arc.end[0] - b.muzzle[0]) * arc.pixelM;
    parts.push(arc.hit ? `${arc.t.toFixed(2)} s ${range.toFixed(range < 10 ? 1 : 0)} m` : 'no landing');
  }
  if (w.kind === 'stream') parts.push(...sprayer.readout(sprayer.rate(m)));
  if (w.kind === 'blob') parts.push(`${w.blob_kg.toFixed(w.blob_kg < 1 ? 2 : 0)} kg`);
  return ` <span style="color:#ffd23f">${parts.join('  ')}</span>`;
}

// The driven host's weapons under it: the one picked bright, each with its reload or rounds left, and the aim's
// numbers on its line.
function drawHud(b) {
  if (!hud || !b) return;
  const st = chosen.mount.state();
  const aim = aimLine(b);
  const text = (chosen.hud?.() ?? '') + st.weapons.map((w, i) => {
    const ready = w.wait > 0.05 ? (w.magazine > 0 && w.left === 0 ? `reload ${w.wait.toFixed(1)} s` : 'cycling') : 'ready';
    const mag = w.magazine > 1 ? ` ${w.left}/${w.magazine}` : '';
    return `<div style="opacity:${i === st.sel ? 1 : 0.55}">${i === st.sel ? '&gt;' : '&nbsp;'} ${i + 1} ${w.name}${mag} <span style="color:${ready === 'ready' ? '#9fd88f' : '#ffb05c'}">${ready}</span>${i === st.sel ? aim : ''}</div>`;
  }).join('');
  if (text !== lastHud) { hud.innerHTML = text; lastHud = text; hud.title = st.weapons.map((w) => BLURB[w.row] ?? w.name).join('; '); }
}

// The pad, while a host is driven (gamepad.js): the left stick's x drives, the right stick's y lays the gun.
let padDrive = false;
export function pad(ls, rs) {
  if (!chosen) return;
  padDrive = !!(ls.m || rs.m);
  const drive = Math.round(ls.x * 20) / 20, lay = Math.round(-rs.y * 20) / 20;
  const now = `${drive},${lay}`;
  if (padDrive && now !== last) { match.player(chosen, { drive, lay }); last = now; }
  if (!padDrive && last && held.size === 0) { match.player(chosen, { drive: 0, lay: 0 }); last = ''; }
}

const typing = (e) => e.target.closest?.('select, input, textarea');
addEventListener('keydown', (e) => {
  if (typing(e) || e.metaKey || e.ctrlKey) return;
  const k = e.key.toLowerCase();
  if (k === 'c' && !e.altKey && (things.length || chosen)) { cycle(); e.preventDefault(); e.stopImmediatePropagation(); return; }
  if (!chosen) return;
  if (k === 'escape') { choose('cursor'); return; }
  if (k === 'shift') held.add('shift');
  if ((k === ' ' || k === 'f') && !e.repeat) trigger('key', true);
  if ((k === 'q' || k === 'e') && !e.repeat) pick({ d: k === 'e' ? 1 : -1 });
  const up = e.code === 'Equal' || e.code === 'NumpadAdd', down = e.code === 'Minus' || e.code === 'NumpadSubtract';
  if (up || down) { power({ d: (up ? 1 : -1) * (e.shiftKey ? POWER_FINE : POWER_STEP) }); e.preventDefault(); e.stopImmediatePropagation(); return; }
  if (/^Digit[0-9]$/.test(e.code) && !e.repeat) pick({ i: (Number(e.code.slice(5)) + 9) % 10 });
  if ((e.code === 'BracketLeft' || e.code === 'BracketRight') && chosen.mount.weapon()?.kind === 'stream') {
    width({ d: (e.code === 'BracketRight' ? 1 : -1) * sprayer.WIDTH_STEP });
    e.preventDefault();
    e.stopImmediatePropagation();
    return;
  }
  if (TAKEN.test(k) || /^Digit/.test(e.code)) { held.add(k); e.preventDefault(); e.stopImmediatePropagation(); }
}, true);
addEventListener('keyup', (e) => {
  const k = e.key.toLowerCase();
  held.delete(k);
  if (k === ' ' || k === 'f') trigger('key', false);
}, true);
addEventListener('blur', () => { held.clear(); for (const s of [...pulls]) trigger(s, false); });
// Over the world, while a host is driven, the pointer is its aim point and its button the trigger; no tool takes them.
const over = (e) => chosen && e.target.closest?.('.pane');
addEventListener('pointermove', (e) => {
  if (!over(e) || !host?.world) return;
  const w = host.world(e.clientX, e.clientY);
  if (w) match.player(chosen, { aim: w });
}, { capture: true });
for (const type of ['pointerdown', 'pointerup', 'wheel', 'contextmenu']) {
  addEventListener(type, (e) => {
    if (type === 'pointerup' && pulls.has('pointer')) trigger('pointer', false);
    if (!over(e)) return;
    e.stopPropagation();
    if (type !== 'pointerup') e.preventDefault();
    if (type === 'wheel') {
      // Up more power, down less; shift turns a mouse's wheel sideways on a Mac, so either axis.
      const dy = e.deltaY || e.deltaX;
      wheelSum = e.deltaMode === 0 ? wheelSum + dy : Math.sign(dy) * WHEEL_STEP_PX;
      const n = Math.trunc(wheelSum / WHEEL_STEP_PX);
      if (n) { wheelSum -= n * WHEEL_STEP_PX; power({ d: -n * (e.shiftKey ? POWER_FINE : POWER_STEP) }); }
    }
    if (type === 'pointerdown' && e.button === 0) {
      const w = host?.world?.(e.clientX, e.clientY);
      if (w) match.player(chosen, { aim: w });
      trigger('pointer', true);
    }
  }, { capture: true, passive: false });
}

// For the checks (tools/mount-check.mjs, tank-check.mjs, pad-check.mjs): the hosts, their mounts' state, and the
// controller's commands as a machine would give them.
globalThis.jpControl = {
  state, choose, cycle, trigger, pick, power, width,
  rate: () => sprayer.rate(chosen?.mount),
  arc: () => arc,
  keys: () => things.map((t) => ({ key: t.key, label: t.label, kind: t.kind, id: t.id, shots: t.mount.weapons.reduce((a, w) => a + w.shots, 0) })),
  mounts: () => things.map((t) => ({ key: t.key, label: t.label, kind: t.kind, ...t.mount.state(), row: rows.find((v) => v.id === t.id) ?? null })),
  mount: (key) => things.find((t) => String(t.key) === String(key))?.mount ?? null,
  turret: (x, y, facing, take = false, range = false) => { const v = host?.view(); const t = v && turret(v, x, y, facing, take, range); return t ? t.key : -1; },
};
