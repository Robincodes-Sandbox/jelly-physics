// The public page's own controls (pixel-game-4#509): a shelf of materials, five actions, one size, and the scenes
// under the toy. The workbench (?full) and the older simple viewer (?classic) keep theirs; this layer drives the same
// tools through what viewer.js hands to setup(). The players, vehicles, weapons, machines and game modes stay in the
// code and out of sight here.

import * as twin from '../twinpeaks.js';
import { icon, fill as icons } from '../icons.js';
import { brush } from './brush.js';
import * as sized from './size.js';
import { hose as hoses } from './hose.js';
import { outline } from './outline.js';
import { shelf, NOTES, called, BURNS, WET, wontBurn } from './shelf.js';
import { undo } from './undo.js';
import { early as gpuEarly } from '../gpu.js';
import { EARLY, sheet } from './early.js';
import * as quality from './quality.js';

const asked = new URLSearchParams(location.search);
export const ON = !twin.ON && !['full', 'classic', 'replay'].some((k) => asked.has(k));
if (ON) document.body.classList.add('front', 'settling');

const $ = (id) => document.getElementById(id);
const FIRST_SCENE = '@rotors', FIRST_MATERIAL = 'water', FIRST_SOLID = 'wood', FIRST_JET = 'water';
// Scenes with a player in them.
const HIDDEN = ['@workshop'];
// Without WebGPU: the scenes that are only ground and loose matter, the first of them the one it opens on.
const PLAIN = ['@spillway', '@levels', '@pegs', '@platforms'];
// Ticks before the empty world has its walls and floor, which are the engine's first commands.
const BUILT = 2;
// The opening scene runs unseen for this long, so what was laid has landed. It is shown running, its wheels hanging
// loose, and their motors start at the first press in it.
const SETTLE = 60, SETTLE_MS = 2500, TICK_MS = 1000 / 60;
// A blob's diameter in play pixels for the three sizes (data/entities.toml: 8 px radius x sizes).
const BLOBS = [11, 16, 22];
// A pinch counts once the fingers have moved this far apart or together; a hand resting on the edge is no finger.
const PINCH_PX = 12, EDGE_PX = 24;
// The size shown in the world after the last change to it, ms.
const LINGER_MS = 900;
const NOTCH = 1.15, NOTCH_PX = 60;
// How long a press works at the least: a tap pours a handful, and anything else gets the frames it needs to be seen.
const TAP_MS = { pour: 350 }, LEAST_MS = 50;
// What the material in hand does, shown this long after it is picked.
const NOTE_MS = 5000;
// The hose's nozzle beside the size of the stream the same setting pours: half as wide, it runs all the time.
const NOZZLE = 0.5, NOZZLE_PX = [3, 24];
// It stops by itself once the box holds this share of what the engine can.
const FULL = 0.8;
// Water to gunpowder, by area under a spark, over which it is wet.
const DAMP = 0.2;
// The smallest thing Draw makes, play px.
const CHIP = 6;

let api, look, bar, steps, redraw;
// The tick the opening scene is shown at and the time by which it is whatever happens; its motors, held until a press,
// as [id, drive, strength]; and whether anything has been put in it yet.
let settled = 0, latest = 0, half = 0, held = [], begun = false;
let picked = false;         // something chosen by the visitor, which a start must not put back
let action = null;          // null, or 'erase', 'push', 'spark', 'hose'
let hand = null;            // the material item in hand, or 'blob'
let falls = true;           // a solid drops when let go
let items = [], tried = false, empty = null, scene = null, wantScene = null, asking = false;
let mouse = null, fingers = new Map(), pinch = null, pressed = null, shown = 0, sizing = false, far = false;
let tail = null, noted = 0, dud = null, said = null;
let jet, loose = null, firm = null, trace = null, last = null;

export const size = () => sized.get();
// The sky of the scene the page opens on, so no other is seen while it loads.
export const firstSky = (scenes) => (scenes.find((s) => s.id === asked.get('setup')) ?? scenes.find((s) => s.id === first()))?.sky;
export const touched = () => tried;
const nozzle = () => Math.round(Math.max(NOZZLE_PX[0], Math.min(NOZZLE_PX[1], size() * NOZZLE)) * api.pane().w / api.playWidth());
// A line over the toy for a few seconds, in place of what the tool does.
function tell(text) { said = text; noted = performance.now() + NOTE_MS; sync(); }
// The toy scrolled out of view: hold it, nobody is watching.
export const away = () => far;

// While the engine loads nothing says yet whether WebGPU will open; the browser having it is the best guess.
const gpu = () => api ? !!api.pane()?.view : !document.body.classList.contains('no-gpu');
const first = () => gpu() ? FIRST_SCENE : PLAIN[0];
const has = (id) => gpu() ? !HIDDEN.includes(id) : PLAIN.includes(id);
const cards = () => { for (const a of document.querySelectorAll('#more [data-scene]')) a.parentElement.hidden = !has(a.dataset.scene); };
// What Undo and Clear copy and put back: the GPU's engine, or the CPU's.
const world = () => api.pane()?.view ?? api.cpu();
const kind = () => action ?? (hand === 'blob' ? 'blob' : hand?.solid ? (falls && gpu() ? 'fall' : 'draw') : 'pour');
const blobStep = () => { const s = size(); return s < 13 ? 0 : s < 19 ? 1 : 2; };

// The name of what a spark at the pointer meets and cannot light, or null: nothing there, or something that burns.
// Gunpowder standing in water is damp and won't (data/materials.toml).
function unlit() {
  const v = api.pane().view, r = Math.max(2, Math.min(28, api.brushPx() / 2)), { x, y } = api.pointer;
  for (let id = 0, left = v.entity_count(); left && id < 1e5; id++) {
    const e = v.entity_pose_v1(id);
    if (!e.length) continue;
    left--;
    if (Math.hypot(e[0] - x, e[1] - y) <= r + e[4]) return null;
  }
  const names = api.names(), met = new Map(), step = Math.max(1, r / 8);
  for (let dy = -r; dy <= r; dy += step) for (let dx = -r; dx <= r; dx += step) {
    if (Math.hypot(dx, dy) > r) continue;
    const id = v.material_at(Math.round(x + dx), Math.round(y + dy)), name = id && names[id];
    if (BURNS.includes(name) && name !== 'gunpowder') return null;
    if (name && name !== 'sandbox boundary') met.set(name, (met.get(name) ?? 0) + 1);
  }
  const powder = met.get('gunpowder');
  if (powder) return (met.get('water') ?? 0) > DAMP * powder ? WET : null;
  return [...met].sort((a, b) => b[1] - a[1])[0]?.[0] ?? null;
}

function apply() {
  if (!api?.pane()) { if (bar) sync(); return; }
  finish();
  const k = kind();
  if (k === 'blob') { api.blob(blobStep()); api.setMode('blob'); }
  else if (k === 'spark') api.setMode('spark');
  else if (k === 'hose') api.choose('drop', hand.id);
  else if (hand && hand !== 'blob') api.choose(hand.solid ? k : 'drop', hand.id);
  sync();
}
function sync() {
  const hosing = action === 'hose', held = hosing && jet?.get();
  bar?.show(hand === 'blob' ? 'blob' : hand?.name, !!action && !hosing);
  for (const b of document.querySelectorAll('#front [data-act]')) {
    const a = b.dataset.act;
    if (a === 'undo') b.disabled = !steps?.count();
    else if (a !== 'clear') b.setAttribute('aria-pressed', String(a === (action ?? (hand !== 'blob' && hand?.solid ? 'draw' : 'pour'))));
    b.hidden = !gpu() && ['push', 'spark', 'hose'].includes(a);
  }
  const solid = !!hand?.solid && !action && gpu(), key = hand === 'blob' ? 'blob' : hand?.name;
  const spark = action === 'spark';
  $('settle').hidden = !said && !solid && !hosing && ((!!action && !spark) || performance.now() > noted);
  $('settle').classList.toggle('solid', solid && !said);
  $('settle').classList.toggle('hosing', !!held && !said);
  const word = spark ? 'Spark' : hosing ? `${called(key)} hose` : key ? called(key) : '';
  const note = spark ? (dud ? wontBurn(dud) : NOTES.spark) : hosing ? (held ? '' : NOTES.hose) : solid || (key === 'lava' && !gpu()) ? '' : NOTES[key] ?? '';
  $('settle-of').textContent = said || (spark && dud) ? '' : word;
  $('settle-of').hidden = !$('settle-of').textContent;
  $('settle-note').textContent = said ?? note;
  $('hose-run').textContent = held && !held.on ? 'Start' : 'Stop';
  for (const b of $('settle').querySelectorAll('[data-falls]')) b.setAttribute('aria-pressed', String((b.dataset.falls === '1') === falls));
  $('size-wedge').classList.toggle('idle', action === 'push');
  $('size-wedge').setAttribute('aria-disabled', String(action === 'push'));
  redraw?.();
  api?.dirty();
}
function pick(item) {
  picked = true;
  // A liquid or a grain goes through the hose while it is in hand; anything else is a tool of its own.
  if (action !== 'hose' || !item || item.solid) action = null;
  hand = item ?? 'blob';
  if (item?.solid) firm = item; else if (item) loose = item;
  if (action === 'hose') jet?.fill(item);
  said = null;
  noted = performance.now() + NOTE_MS;
  apply();
}
function act(a) {
  if (a === 'undo') { undoOne(); return; }
  if (a === 'clear') { clear(); return; }
  const named = (n) => items.find((i) => i.name === n);
  // A blob is put in with Pour too, so Pour keeps it in hand.
  if (a === 'pour') { action = null; pick(hand === 'blob' ? null : loose ?? named(FIRST_MATERIAL)); return; }
  if (a === 'draw') { pick(firm ?? named(FIRST_SOLID) ?? items.find((i) => i.solid)); return; }
  if (a === 'hose' && (hand === 'blob' || hand?.solid)) hand = loose ?? named(FIRST_JET);
  action = action === a ? null : a;
  // The hose already out takes what is in hand only when that is changed.
  if (action === 'hose' && jet?.get()) hand = jet.get().material;
  dud = said = null;
  if (action === 'spark') noted = performance.now() + NOTE_MS;
  apply();
}

// The world.
function bare() {
  if (!world() || !empty) return false;
  tail = null;
  api.pane().cancel();
  jet.remove();
  steps.load(empty);
  return true;
}
function clear() {
  if (!api) return;
  tried = true;
  begin();
  steps.mark();
  bare();
  scene = null;
  // What the tool does has been read by now.
  if (!said) noted = 0;
  task();
  sync();
}
function undoOne() {
  if (!api) return;
  tail = null;
  api.pane()?.cancel();
  steps.back();
}
// The scene and the thing to try in it, over the toy until the world is cleared.
function task() {
  const s = api.scenes.find((p) => p.id === scene), what = s && s.description[0].toLowerCase() + s.description.slice(1);
  $('task').textContent = !s ? '' : begun ? `${s.name}: ${what}` : `Press and hold to ${what}`;
}
function lay(id, calm) {
  scene = id;
  task();
  const s = api.scenes.find((p) => p.id === id);
  if (!s) return;
  api.backdrop(s.sky);
  api.lay(id, calm);
}
export function load(id) {
  if (!has(id) || !api.scenes.some((s) => s.id === id)) return;
  if (!empty) { wantScene = id; return; }
  begin();
  api.setPaused(false);
  steps.mark();
  bare();
  lay(id);
}

// viewer.js, at the end of every start: a fresh world, nothing laid yet.
export function started() {
  if (!ON) return;
  steps.clear();
  api.pane()?.view?.bodies_in_front?.(true);
  api.pane()?.view?.eraser_cuts_bodies?.(true);
  jet.back(null);
  tail = null;
  empty = null; asking = false; far = false;
  wantScene ??= scene ?? first();
  if (!has(wantScene)) wantScene = first();
  cards();
  tried = false;
  items = api.materials();
  bar.fill(items, api.blobs());
  // The scene's own material is in hand, so the first press does what the line over the toy says.
  const fits = api.scenes.find((s) => s.id === wantScene)?.material || FIRST_MATERIAL;
  if (!hand || !picked || (hand === 'blob' && !api.blobs())) hand = loose = items.find((i) => i.name === fits) ?? items[0];
  else if (hand !== 'blob') hand = items.find((i) => i.name === hand.name) ?? items[0];
  // What was chosen before the engine came has a name and no id yet.
  loose &&= items.find((i) => i.name === loose.name) ?? null;
  firm &&= items.find((i) => i.name === firm.name) ?? null;
  if (!gpu() && !['erase', null].includes(action)) action = null;
  document.body.classList.toggle('no-gpu', !gpu());
  held = []; begun = false;
  apply();
}
// The world is on show: the loading line goes.
function ready() { settled = 0; document.body.classList.remove('settling'); $('app-loading')?.remove(); }
// The scene the page opens on, its motors off: mounts() is 14 numbers each, the id first, the drive and strength 7th and 8th.
const MOUNT = 14;
function open(id) {
  const v = api.pane().view;
  lay(id, true);
  if (!v) { ready(); return; }
  const m = v.mounts();
  for (let i = 0; i < m.length; i += MOUNT) if (m[i + 6]) { held.push([m[i], m[i + 6], m[i + 7]]); v.set_drive(m[i], 0, m[i + 7], false); }
  settled = v.ticks() + SETTLE; half = 0;
  latest = performance.now() + SETTLE_MS;
}
// The first press in the world, or a scene picked: the motors start.
function begin() {
  if (settled) ready();
  for (const [id, drive, strength] of held) api.pane()?.view?.set_drive(id, drive, strength, false);
  held = [];
  begun = true;
}
function arrive() {
  const v = world();
  if (settled && v) {
    const now = performance.now(), left = settled - v.ticks();
    // The second half of the settling is timed: the first may still be building shaders.
    if (!half && left <= SETTLE / 2) half = now;
    if (document.hidden) half = NaN;
    if (left <= 0 || now > latest) {
      // Too slow for Full: made again as Light, still behind the loading picture.
      if (gpu() && !tried && !Number.isNaN(half) && quality.opened(half ? (SETTLE / 2 - Math.max(0, left)) * TICK_MS / (now - half) : 0)) { settled = 0; api.start(); return; }
      ready();
    }
  }
  if (!v || empty || asking || v.ticks() < BUILT) return;
  asking = true;
  // The scene waits for the copy of the empty world to land, a few frames.
  steps.grab((bytes) => { asking = false; empty = bytes; const id = wantScene; wantScene = null; if (id) open(id); else ready(); });
}

// The pointer over the world.
const spot = (e) => ({ clientX: e.clientX, clientY: e.clientY, pointerType: e.pointerType });
const erasing = (e) => action === 'erase' || e.shiftKey || e.button === 2 || e.button === 5 || (e.buttons & 32) !== 0;
export function down(e) {
  const p = api.pane();
  if (!p) return;
  finish();
  p.canvas.setPointerCapture(e.pointerId);
  if (e.pointerType === 'touch') {
    fingers.set(e.pointerId, spot(e));
    if (fingers.size > 1) { squeeze(); return; }
  } else if (e.button === 1 || pressed) return;
  tried = true;
  begin();
  task();
  const erase = erasing(e), push = !erase && (action === 'push' || e.altKey) && gpu(), k = erase ? 'erase' : push ? 'push' : kind();
  // Pushing and lighting only mean something in a world that moves; the rest is laid while it is paused.
  if (api.paused() && (k === 'push' || k === 'spark' || !gpu())) api.setPaused(false);
  steps.mark();
  dud = said = null;
  if (k === 'hose') { grip(e, p); return; }
  if (k === 'erase' && overHose(e, p)) { jet.remove(); sync(); }
  pressed = { id: e.pointerId, kind: k, at: performance.now(), touch: e.pointerType === 'touch' };
  mouse = { ...spot(e), dx: mouse?.dx ?? 1, dy: mouse?.dy ?? 0 };
  if (p.press(e, erase, push) === false) steps.forget();
  trace = k === 'draw' || k === 'fall' ? [[api.pointer.x, api.pointer.y]] : null;
  if (k === 'spark') { p.sparkPress = [api.pointer.cx, api.pointer.cy]; dud = unlit(); noted = performance.now() + NOTE_MS; sync(); }
}
export function move(e) {
  const p = api.pane();
  if (!p) return;
  if (fingers.has(e.pointerId)) fingers.set(e.pointerId, spot(e));
  if (pinch) { spread(); return; }
  if (pressed && pressed.id !== e.pointerId) return;
  const dx = e.clientX - (mouse?.clientX ?? e.clientX), dy = e.clientY - (mouse?.clientY ?? e.clientY), far2 = Math.hypot(dx, dy);
  mouse = { ...spot(e), dx: mouse?.dx ?? 1, dy: mouse?.dy ?? 0 };
  // The push's heading, smoothed over the last few moves.
  if (far2 > 0.5) { mouse.dx = 0.7 * mouse.dx + 0.3 * dx / far2; mouse.dy = 0.7 * mouse.dy + 0.3 * dy / far2; }
  if (pressed?.kind === 'hose') { jet.drag(e.clientX - pressed.x, e.clientY - pressed.y); return; }
  if (!tail) p.at(e);
  if (trace && pressed) trace.push([api.pointer.x, api.pointer.y]);
  api.dirty();
}
export function leave() { if (ON && !pressed) mouse = null; }
export function up(e, cancelled) {
  fingers.delete(e.pointerId);
  if (pinch) { if (!fingers.size) { pinch = null; shown = performance.now(); } return; }
  if (pressed?.id !== e.pointerId) return;
  if (pressed.kind === 'hose') { if (pressed.touch) mouse = null; pressed = null; sync(); return; }
  const least = pressed.at + (TAP_MS[pressed.kind] ?? LEAST_MS);
  if (cancelled) api.pane()?.cancel(); else if (performance.now() < least) tail = least; else api.pane()?.release();
  if (pressed.touch) mouse = null;
  pressed = null;
}
// The hose: a press on it takes hold of it, a press anywhere else sets it there, and the drag aims it.
function overHose(e, p) {
  const r = p.canvas.getBoundingClientRect(), z = r.width / p.w;
  return jet.near((e.clientX - r.left) / z, (e.clientY - r.top) / z, z);
}
// Into the wider side of the box, a little up.
const inward = (x, w) => (x < w / 2 ? 1 : -1) * 2;
// All of the nozzle stays in the box, css px from its sides and top: at the very edge half of it was out of sight.
const RIM = 30;
const inside = (x, y, p, z) => [Math.min(p.w - RIM / z, Math.max(RIM / z, x)), Math.max(RIM / z, y)];
function ghost(p, r, z) {
  const [x, y] = inside((mouse.clientX - r.left) / z, (mouse.clientY - r.top) / z, p, z), was = jet.get();
  return { x, y, aim: was?.aim ?? inward(x, p.w), level: was?.level ?? 0.5, px: nozzle(), material: hand, on: true };
}
function grip(e, p) {
  p.at(e);
  const r = p.canvas.getBoundingClientRect(), z = r.width / p.w, x = (e.clientX - r.left) / z, y = (e.clientY - r.top) / z;
  const held = overHose(e, p);
  if (!held) jet.put(...inside(x, y, p, z), { aim: inward(x, p.w), px: nozzle(), material: hand });
  mouse = { ...spot(e), dx: 1, dy: 0 };
  const at = jet.get();
  // The drag is measured from the hose, or from the press where that is what set it down.
  pressed = { id: e.pointerId, kind: 'hose', at: performance.now(), touch: e.pointerType === 'touch', x: held ? r.left + at.x * z : e.clientX, y: held ? r.top + at.y * z : e.clientY };
  sync();
}
// viewer.js, when a drawn solid is let go: the outline closed and filled, then dropped or fixed where it is.
export function drawn(stroke, material, fall, paint) {
  const v = api.pane().view, path = trace ?? [], unit = api.pane().w / api.playWidth();
  trace = null;
  const m = outline({ ...stroke, path }, { brush: api.brushPx(), least: Math.round(CHIP * unit) });
  last = m && { kind: m.kind, w: m.w, h: m.h, x0: m.x0, y0: m.y0, id: null };
  if (!m) return;
  if (!fall) {
    for (let y = 0; y < m.h; y++) for (let x = 0; x < m.w; x++) {
      if (!m.mask[y * m.w + x]) continue;
      const a = x;
      while (x < m.w && m.mask[y * m.w + x]) x++;
      paint(m.x0 + a, m.y0 + y, m.x0 + x, m.y0 + y + 1);
    }
    return;
  }
  const id = v.drawn_body(material, m.x0, m.y0, m.w, m.h, m.mask);
  if (id == null) { steps.forget(); tell('No room there. Draw it in the open.'); return; }
  last.id = id;
  if (api.paused()) v.tick_held();
}
// Ends a tap that is still pouring.
function finish() { if (tail) { tail = null; api.pane()?.release(); } }
// A second finger: whatever the first began stops, and the two set the size.
function squeeze() {
  if (pinch || fingers.size !== 2) return;
  const r = api.pane().canvas.getBoundingClientRect();
  const [a, b] = [...fingers.values()];
  if ([a, b].some((f) => f.clientX < r.left + EDGE_PX || f.clientX > r.right - EDGE_PX)) return;
  if (pressed) { api.pane().cancel(); if (performance.now() - pressed.at < 250) steps.forget(); pressed = null; }
  pinch = { from: Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY), size: size(), live: false };
}
function spread() {
  if (fingers.size < 2) return;
  const [a, b] = [...fingers.values()], d = Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
  if (!pinch.live && Math.abs(d - pinch.from) < PINCH_PX) return;
  if (!pinch.live) { pinch.live = true; pinch.from = d; }
  mouse = { clientX: (a.clientX + b.clientX) / 2, clientY: (a.clientY + b.clientY) / 2, pointerType: 'touch', dx: 1, dy: 0 };
  if (action !== 'push') sized.set(pinch.size * d / pinch.from);
}
export function wheel(e) {
  if (action === 'push') return;
  const n = e.deltaMode === 0 ? e.deltaY / NOTCH_PX : Math.sign(e.deltaY);
  sized.set(size() * NOTCH ** Math.max(-2, Math.min(2, -n)));
}
export function key(e) {
  if (e.target.closest?.('select, input, textarea, [role=slider]')) return false;
  const k = e.key.toLowerCase();
  if ((e.metaKey || e.ctrlKey) && k === 'z') { e.preventDefault(); undoOne(); return true; }
  if (e.metaKey || e.ctrlKey || e.altKey) return false;
  // A focused button takes its own space and Enter; a scrolled page keeps its keys.
  if (far || (e.target.closest?.('button, a') && (k === ' ' || k === 'enter'))) return false;
  const n = '1234567890'.indexOf(k);
  if (n >= 0) { const name = bar.names()[n]; if (name) pick(items.find((i) => i.name === name) ?? null); return true; }
  if (k === '[' || k === ']') { if (action !== 'push') sized.set(size() * (k === ']' ? NOTCH : 1 / NOTCH)); return true; }
  const a = { h: 'hose', d: 'draw', e: 'erase', p: 'push', s: 'spark', z: 'undo', delete: 'clear', backspace: 'clear' }[k];
  if (a) { if (gpu() || ['erase', 'clear', 'draw', 'undo'].includes(a)) act(a); return true; }
  if (k === ' ') { e.preventDefault(); api.setPaused(!api.paused()); return true; }
  return false;
}

// Each animation frame, after the engine's.
export function frame(now) {
  if (!api) return;
  if (tail && now > tail) finish();
  steps.poll();
  arrive();
  if (noted && now > noted) { noted = 0; said = null; sync(); }
  const p = api.pane();
  const paused = api.paused();
  if ($('front-pause').getAttribute('aria-pressed') !== String(paused)) {
    $('front-pause').setAttribute('aria-pressed', String(paused));
    $('front-pause').replaceChildren(icon(paused ? 'play' : 'pause', 18), paused ? 'Play' : 'Pause');
  }
  if (!p) { look.show(null); jet.show(null); return; }
  const r = p.canvas.getBoundingClientRect(), z = r.width / p.w, host = $('panes').getBoundingClientRect();
  const hosing = action === 'hose';
  if (jet.get()?.on && !paused && p.view.fullness() > FULL) { jet.run(false); tell('The hose stopped because the box is nearly full. Clear it or erase some.'); }
  const canvas = { x: r.left - host.left, y: r.top - host.top, z, w: r.width, h: r.height };
  const free = hosing && !pressed && mouse && mouse.pointerType !== 'touch' && !overHose(mouse, p);
  jet.show(canvas, hosing, free ? ghost(p, r, z) : null);
  const recent = sizing || pinch?.live || now - shown < LINGER_MS;
  const touch = !!pressed?.touch;
  if (!mouse && !recent) { look.show(null); return; }
  const at = mouse ?? { clientX: r.left + r.width / 2, clientY: r.top + r.height * 0.4, dx: 1, dy: 0 };
  const k = pressed?.kind ?? kind();
  if (k === 'hose') { look.show(null); return; }
  const play = p.w / api.playWidth();
  let px = api.brushPx();
  if (k === 'blob') px = BLOBS[blobStep()] * play;
  // The push's reach is the engine's own (crates/gpu live.rs push_radius_m), whatever the size.
  else if (k === 'push') px = 2 * Math.max(12, 0.03 * p.w);
  else if (k === 'spark') px = Math.max(4, Math.min(56, px));
  look.show({
    x: at.clientX - host.left, y: at.clientY - host.top, kind: k, px: Math.max(1, Math.round(px)), z, touch,
    below: at.clientY - r.top < 100, tile: hand?.tile, name: hand?.name ?? 'blob', dx: at.dx, dy: at.dy,
  }, now);
}

// These act on the box, so they wait for it.
const idle = () => [$('front-pause'), document.querySelector('#front [data-act=clear]')];
// The bar before the engine: every material, tool and size can be chosen as soon as the scripts are in, and what is
// chosen is in hand when the box arrives. early.js holds the shelf's pictures and names, made by tools/front/early.mjs.
function wait() {
  icons($('front'));
  cards();
  for (const b of idle()) b.disabled = true;
  bar = shelf($('shelf'), pick);
  redraw = sized.wedge($('size-wedge'), (on) => { sizing = on; shown = performance.now(); });
  for (const b of document.querySelectorAll('#front [data-act]')) b.onclick = () => act(b.dataset.act);
  for (const b of $('settle').querySelectorAll('[data-falls]')) b.onclick = () => { falls = b.dataset.falls === '1'; apply(); };
  const picture = new Image();
  picture.onload = () => {
    if (api) return;
    items = EARLY.map(([name, solid], i) => {
      const tile = document.createElement('canvas');
      tile.width = tile.height = picture.height;
      tile.getContext('2d').drawImage(picture, -i * picture.height, 0);
      return { name, solid: !!solid, tile };
    });
    bar.fill(items, gpu());
    hand ??= loose = items.find((i) => i.name === FIRST_MATERIAL);
    sync();
  };
  picture.src = sheet;
}
if (ON) { wait(); if (gpu()) gpuEarly().catch(() => {}); }

export function setup(a) {
  if (!ON) return;
  api = a;
  for (const b of idle()) b.disabled = false;
  look = brush($('panes'));
  jet = hoses($('panes'), () => api.pane()?.view, () => api.metre(), () => api.pane().canvas.width / api.pane().w);
  steps = undo(world, () => ({ scene, sky: api.sky(), hose: jet.keep() }), () => api.paused(), (back) => {
    // The hose that comes back brings its own material with it.
    if (back) { jet.back(back.hose); if (action === 'hose' && back.hose) hand = loose = back.hose.material; scene = back.scene; task(); api.pane()?.presentNow(); if (back.sky !== api.sky()) api.backdrop(back.sky); }
    sync();
  });
  sized.onChange(() => { shown = performance.now(); if (hand === 'blob' && !action) api.blob(blobStep()); if (action === 'hose') jet.width(nozzle()); api.dirty(); });
  // Safari zooms the page on a pinch whatever touch-action says; the pinch is the size here.
  for (const type of ['gesturestart', 'gesturechange']) $('app').addEventListener(type, (e) => e.preventDefault(), { passive: false });
  $('hose-run').onclick = () => { jet.run(!jet.get()?.on); sync(); };
  $('hose-off').onclick = () => { steps.mark(); jet.remove(); sync(); };
  $('front-pause').onclick = () => api.setPaused(!api.paused());
  const smooth = matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth';
  $('front-scenes').onclick = () => $('more').scrollIntoView({ behavior: smooth });
  $('back').onclick = () => scrollTo({ top: 0, behavior: smooth });
  $('more').addEventListener('click', (e) => {
    const link = e.target.closest('a[data-scene]');
    if (!link || e.metaKey || e.ctrlKey || e.shiftKey) return;
    e.preventDefault();
    load(link.dataset.scene);
    // The task's own material is put in hand, whatever was open before.
    const it = items.find((i) => i.name === link.dataset.with);
    if (it) pick(it);
    history.replaceState(null, '', link.href);
    scrollTo({ top: 0, behavior: smooth });
  });
  // A clicked button would keep the keyboard and take the next space or Enter.
  addEventListener('pointerup', () => setTimeout(() => { const f = document.activeElement; if (f?.closest?.('#front') && !f.matches(':focus-visible')) f.blur(); }));
  new IntersectionObserver(([e]) => { far = e.intersectionRatio < 0.1; }, { threshold: [0, 0.1, 0.2] }).observe($('panes'));
  const want = asked.get('setup');
  if (want && has(want) && api.scenes.some((s) => s.id === want)) wantScene = want;
  globalThis.jpFront = {
    path: () => jet.path(),
    state: () => ({ quality: quality.state(), world: api.pane() && [api.pane().w, api.pane().ht], action, hand: hand === 'blob' ? 'blob' : hand?.name, falls, kind: kind(), size: size(), scene, empty: empty?.length ?? 0, tried, pinch: !!pinch, pressed: pressed?.kind ?? null, cursor: look.state(), away: far, waits: !begun, shown: !document.body.classList.contains('settling') && !!empty, undo: steps.state(), hose: jet.get() && { ...jet.get(), material: jet.get().material.name, bars: jet.bars() }, drew: last, said }),
    size: sized.set, load, materials: () => items,
  };
}
