// What the player's input drives (pixel-game-4#234): the cursor and its tools, or one of the machines in the world.
// Each machine is registered here with a label, the body it is, an input handler and a remove hook; the selector in
// the top bar lists "Cursor" then each machine, C on the keyboard and Y on the pad step through them. With a machine
// selected every key, click and stick goes to it and the tools take nothing; a small mark stands over it. When it
// goes from the world the control falls back to the cursor.
//   keys    left and right drive (toward that side of the screen), up and down lay the gun, space or F fires,
//           shift for a crawl, Escape back to the cursor
//   pad     left stick drives, right stick lays the gun, RT fires, Y next, X pause and Start the menu as before
import { dropdown } from './dropdown.js';

// Shift held: the throttle a crawl takes, as a share of the governed speed.
const CRAWL = 0.15;
// Seconds between a tank gun's rounds. ESTIMATE: a loader's 120 mm round, about 10 a minute (M1 Abrams, FAS).
const RELOAD_S = 6;
// Keys a machine takes whole while it is driven; the rest (restart, info, the maps) still reach the viewer.
const TAKEN = /^(arrow(up|down|left|right)|[wasdfqbexhg0-9 ])$/;

let things = [];
let chosen = null;
let made = 0;
let host = null;
let picker = null;
let mark = null;
const held = new Set();
let last = '';

// A machine for the selector: `label`, `body()` its hull's place ({ x, y } in world pixels, or null once gone),
// `input({ drive, lay })` each -1 to 1, `remove()`. Returns its entry.
export function register(thing) {
  const t = { key: ++made, ...thing };
  things.push(t);
  rebuild();
  return t;
}

// The vehicles of `view`, put down by a start: a main battle tank at world pixel x on the ground's top y.
export function tank(view, x, y, facing) {
  const id = view.tank(x, y, facing);
  if (id < 0) return null;
  const n = things.filter((t) => t.kind === 'tank').length + 1;
  const find = () => { try { return JSON.parse(view.vehicles()).find((v) => v.id === id) ?? null; } catch { return null; } };
  return register({
    kind: 'tank', label: `Tank ${n}`, view, id, facing,
    body: find,
    input({ drive, lay }) { view.drive(id, drive * facing, lay); },
    fire() { return view.tank_fire(id); },
    reload_s: RELOAD_S,
    remove() { view.remove_vehicle(id); },
  });
}

// The machine driven now, or null for the cursor.
export const driving = () => chosen;
// For the checks: the labels in order and which is chosen.
export const state = () => ({ list: ['Cursor', ...things.map((t) => t.label)], chosen: chosen?.label ?? 'Cursor', held: [...held] });

export function choose(key) {
  const next = things.find((t) => String(t.key) === String(key)) ?? null;
  if (chosen && chosen !== next) chosen.input({ drive: 0, lay: 0 });
  chosen = next;
  held.clear();
  last = '';
  picker?.show(chosen ? String(chosen.key) : 'cursor');
  if (mark) mark.hidden = !chosen;
}

// Fires the driven machine's gun, if it has one and has reloaded; the round's momentum, N s, or 0.
export function fire() {
  const t = chosen;
  const now = performance.now() / 1000;
  if (!t?.fire || now < (t.ready ?? 0)) return 0;
  t.ready = now + (t.reload_s ?? 0);
  t.shots = (t.shots ?? 0) + 1;
  return t.fire();
}

export function cycle() {
  const keys = ['cursor', ...things.map((t) => String(t.key))];
  choose(keys[(keys.indexOf(chosen ? String(chosen.key) : 'cursor') + 1) % keys.length]);
}

// Puts the selector in the top bar after `after`, and the mark in `marks`; `place(x, y)` turns world pixels into page
// pixels, `view()` is the live view (a new one drops the machines of the last).
export function mount(after, place, view) {
  host = { after, place, view };
  mark = document.createElement('div');
  mark.className = 'ctl-mark';
  mark.hidden = true;
  mark.style.cssText = 'position:fixed;width:0;height:0;border:5px solid transparent;border-top:7px solid #ffd23f;pointer-events:none;z-index:5;transform:translate(-50%,-100%);opacity:.85';
  document.body.append(mark);
  rebuild();
  const loop = () => { tick(); requestAnimationFrame(loop); };
  requestAnimationFrame(loop);
}

function rebuild() {
  if (!host) return;
  const names = [['cursor', 'Cursor', 'tools'], ...things.map((t) => [String(t.key), t.label, t.kind])];
  const sig = names.map((n) => n[0]).join(',');
  if (sig === picker?.sig) return;
  document.getElementById('ctl')?.remove();
  const root = document.createElement('div');
  root.className = 'drop';
  root.id = 'ctl';
  root.title = 'what the input drives: the cursor and its tools, or a machine (C or Y steps)';
  root.innerHTML = '<button class="drop-btn" aria-haspopup="listbox" aria-expanded="false" aria-label="control"><span class="now">Cursor</span><i class="caret"></i></button><div role="listbox" aria-label="control" hidden></div>';
  root.querySelector('[role=listbox]').innerHTML = names.map(([v, n, k]) => `<button role="option" data-value="${v}"><span class="nm">${n}</span><small>${k}</small></button>`).join('');
  root.hidden = things.length === 0;
  host.after.after(root);
  picker = dropdown(root, (v) => choose(v));
  picker.sig = sig;
  picker.show(chosen ? String(chosen.key) : 'cursor');
}

// Each frame: drop machines that are gone, follow the chosen one with the mark, and hand it the keys held.
export function tick() {
  const v = host?.view();
  const gone = things.filter((t) => t.view !== v || !t.body());
  if (gone.length) {
    things = things.filter((t) => !gone.includes(t));
    if (gone.includes(chosen)) choose('cursor');
    rebuild();
  }
  if (!chosen || !mark) return;
  const b = chosen.body();
  const p = b && host.place(b.x, b.y + 14);
  if (p) { mark.style.left = `${p[0]}px`; mark.style.top = `${p[1]}px`; }
  if (padDrive) return;
  const k = (a, b) => (held.has(a) || held.has(b) ? 1 : 0);
  const slow = held.has('shift') ? CRAWL : 1;
  const drive = (k('arrowright', 'd') - k('arrowleft', 'a')) * slow, lay = k('arrowup', 'w') - k('arrowdown', 's');
  const now = `${drive},${lay}`;
  if (now !== last) { chosen.input({ drive, lay }); last = now; }
}

// The pad, while a machine is driven (gamepad.js): the left stick's x drives, the right stick's y lays the gun.
let padDrive = false;
export function pad(ls, rs) {
  if (!chosen) return;
  padDrive = !!(ls.m || rs.m);
  const drive = Math.round(ls.x * 20) / 20, lay = Math.round(-rs.y * 20) / 20;
  const now = `${drive},${lay}`;
  if (padDrive && now !== last) { chosen.input({ drive, lay }); last = now; }
  if (!padDrive && last && held.size === 0) { chosen.input({ drive: 0, lay: 0 }); last = ''; }
}

const typing = (e) => e.target.closest?.('select, input, textarea');
addEventListener('keydown', (e) => {
  if (typing(e) || e.metaKey || e.ctrlKey) return;
  const k = e.key.toLowerCase();
  if (k === 'c' && !e.altKey && (things.length || chosen)) { cycle(); e.preventDefault(); e.stopImmediatePropagation(); return; }
  if (!chosen) return;
  if (k === 'escape') { choose('cursor'); return; }
  if (k === 'shift') held.add('shift');
  if ((k === ' ' || k === 'f') && !e.repeat) fire();
  if (TAKEN.test(k) || /^Digit/.test(e.code)) { held.add(k); e.preventDefault(); e.stopImmediatePropagation(); }
}, true);
addEventListener('keyup', (e) => { held.delete(e.key.toLowerCase()); }, true);
addEventListener('blur', () => held.clear());
// Clicks, presses and the wheel over the world reach no tool while a machine is driven.
for (const type of ['pointerdown', 'pointerup', 'wheel', 'contextmenu']) {
  addEventListener(type, (e) => {
    if (chosen && e.target.closest?.('.pane')) { e.stopPropagation(); if (type !== 'pointerup') e.preventDefault(); }
  }, { capture: true, passive: false });
}

// For the checks (tools/tank-check.mjs).
globalThis.jpControl = { state, choose, cycle, fire, keys: () => things.map((t) => ({ key: t.key, label: t.label, id: t.id, shots: t.shots ?? 0 })) };
