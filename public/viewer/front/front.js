// The public page's own controls (pixel-game-4#509): a shelf of materials, five actions, one size, and the scenes
// under the toy. The workbench (?full) and the older simple viewer (?classic) keep theirs; this layer drives the same
// tools through what viewer.js hands to setup(). The players, vehicles, weapons, machines and game modes stay in the
// code and out of sight here.

import * as twin from '../twinpeaks.js';
import { icon } from '../icons.js';
import { brush } from './brush.js';
import { demo } from './demo.js';
import * as sized from './size.js';
import { shelf, NOTES, called, BURNS, wontBurn } from './shelf.js';
import { undo } from './undo.js';

const asked = new URLSearchParams(location.search);
export const ON = !twin.ON && !['full', 'classic', 'replay'].some((k) => asked.has(k));
if (ON) document.body.classList.add('front');

const $ = (id) => document.getElementById(id);
const FIRST_SCENE = '@rotors', FIRST_MATERIAL = 'sand';
// Scenes with a player in them.
const HIDDEN = ['@workshop'];
// Ticks before the empty world has its walls and floor, which are the engine's first commands.
const BUILT = 2;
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

let api, look, bar, steps, redraw, show;
let action = null;          // null, or 'erase', 'push', 'spark'
let hand = null;            // the material item in hand, or 'blob'
let falls = false;          // a solid drops when let go
let items = [], tried = false, empty = null, scene = null, wantScene = null, asking = false;
let mouse = null, fingers = new Map(), pinch = null, pressed = null, shown = 0, sizing = false, far = false;
let tail = null, noted = 0, dud = null;

export const size = () => sized.get();
// The sky of the scene the page opens on, so no other is seen while it loads.
export const firstSky = (scenes) => (scenes.find((s) => s.id === asked.get('setup')) ?? scenes.find((s) => s.id === FIRST_SCENE))?.sky;
export const touched = () => tried;
// The toy scrolled out of view: hold it, nobody is watching.
export const away = () => far;

const gpu = () => !!api?.pane()?.view;
const kind = () => action ?? (hand === 'blob' ? 'blob' : hand?.solid ? (falls ? 'fall' : 'draw') : 'pour');
const blobStep = () => { const s = size(); return s < 13 ? 0 : s < 19 ? 1 : 2; };

// The name of what a spark at the pointer meets and cannot light, or null: nothing there, or something that burns.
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
    if (BURNS.includes(name)) return null;
    if (name) met.set(name, (met.get(name) ?? 0) + 1);
  }
  return [...met].sort((a, b) => b[1] - a[1])[0]?.[0] ?? null;
}

function apply() {
  if (!api?.pane()) return;
  finish();
  const k = kind();
  if (k === 'blob') { api.blob(blobStep()); api.setMode('blob'); }
  else if (k === 'spark') api.setMode('spark');
  else if (hand && hand !== 'blob') api.choose(hand.solid ? (falls ? 'fall' : 'draw') : 'drop', hand.id);
  sync();
}
function sync() {
  bar?.show(hand === 'blob' ? 'blob' : hand?.name, !!action);
  for (const b of document.querySelectorAll('#front [data-act]')) {
    const a = b.dataset.act;
    if (a === 'undo') b.disabled = !steps?.count();
    else if (a !== 'clear') b.setAttribute('aria-pressed', String(a === action));
    b.hidden = !gpu() && ['push', 'spark', 'undo'].includes(a);
  }
  const solid = !!hand?.solid && !action, key = hand === 'blob' ? 'blob' : hand?.name;
  const spark = action === 'spark';
  $('settle').hidden = !solid && ((!!action && !spark) || performance.now() > noted);
  $('settle').classList.toggle('solid', solid);
  $('settle-of').textContent = spark ? (dud ? '' : 'Spark') : key ? called(key) : '';
  $('settle-note').textContent = spark ? (dud ? wontBurn(dud) : NOTES.spark) : solid ? '' : NOTES[key] ?? '';
  for (const b of $('settle').querySelectorAll('button')) b.setAttribute('aria-pressed', String((b.dataset.falls === '1') === falls));
  $('size-wedge').classList.toggle('idle', action === 'push');
  $('size-wedge').setAttribute('aria-disabled', String(action === 'push'));
  redraw?.();
  api.dirty();
}
function pick(item) { action = null; hand = item ?? 'blob'; noted = performance.now() + NOTE_MS; apply(); }
function act(a) {
  if (a === 'undo') { undoOne(); return; }
  if (a === 'clear') { clear(); return; }
  action = action === a ? null : a;
  dud = null;
  if (action === 'spark') noted = performance.now() + NOTE_MS;
  apply();
}

// The world.
function bare() {
  const v = api.pane()?.view;
  if (!v || !empty) return false;
  tail = null;
  api.pane().cancel();
  steps.load(empty);
  return true;
}
function clear() {
  if (!gpu()) { tried = true; api.start(null); return; }
  tried = true;
  steps.mark();
  bare();
  scene = null;
  task();
}
function undoOne() {
  tail = null;
  api.pane()?.cancel();
  steps.back();
}
// The scene and the thing to try in it, over the toy until the world is cleared.
function task() {
  const s = gpu() && api.scenes.find((p) => p.id === scene);
  $('task').textContent = s ? `${s.name}: ${s.description[0].toLowerCase()}${s.description.slice(1)}` : '';
}
function lay(id) {
  scene = id;
  task();
  const s = api.scenes.find((p) => p.id === id);
  if (!s || !gpu()) return;
  api.backdrop(s.sky);
  api.lay(id);
}
export function load(id) {
  if (HIDDEN.includes(id) || !api.scenes.some((s) => s.id === id)) return;
  if (!gpu() || !empty) { wantScene = id; return; }
  api.setPaused(false);
  steps.mark();
  bare();
  lay(id);
}

// viewer.js, at the end of every start: a fresh world, nothing laid yet.
export function started() {
  if (!ON) return;
  steps.clear();
  tail = null;
  empty = null; asking = false; far = false;
  wantScene ??= scene ?? FIRST_SCENE;
  tried = false;
  items = api.materials();
  bar.fill(items, api.blobs());
  if (!hand || (hand === 'blob' && !api.blobs())) hand = items.find((i) => i.name === FIRST_MATERIAL) ?? items[0];
  else if (hand !== 'blob') hand = items.find((i) => i.name === hand.name) ?? items[0];
  document.body.classList.toggle('no-gpu', !gpu());
  if (!gpu()) { wantScene = null; api.heap(); }
  $('app-loading')?.remove();
  apply();
}
function arrive() {
  const v = api.pane()?.view;
  if (!v || empty || asking || v.ticks() < BUILT) return;
  asking = true;
  // The scene waits for the copy of the empty world to land, a few frames.
  steps.grab((bytes) => { asking = false; empty = bytes; const id = wantScene; wantScene = null; if (id) lay(id); if (id === FIRST_SCENE) show.start(); });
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
  const erase = erasing(e), push = !erase && (action === 'push' || e.altKey) && gpu(), k = erase ? 'erase' : push ? 'push' : kind();
  // Pushing and lighting only mean something in a world that moves; the rest is laid while it is paused.
  if (api.paused() && (k === 'push' || k === 'spark' || !gpu())) api.setPaused(false);
  steps.mark();
  pressed = { id: e.pointerId, kind: k, at: performance.now(), touch: e.pointerType === 'touch' };
  mouse = { ...spot(e), dx: mouse?.dx ?? 1, dy: mouse?.dy ?? 0 };
  if (p.press(e, erase, push) === false) steps.forget();
  if (k === 'spark') { p.sparkPress = [api.pointer.cx, api.pointer.cy]; dud = unlit(); noted = performance.now() + NOTE_MS; sync(); }
}
export function move(e) {
  const p = api.pane();
  if (!p) return;
  show.end();
  if (fingers.has(e.pointerId)) fingers.set(e.pointerId, spot(e));
  if (pinch) { spread(); return; }
  if (pressed && pressed.id !== e.pointerId) return;
  const dx = e.clientX - (mouse?.clientX ?? e.clientX), dy = e.clientY - (mouse?.clientY ?? e.clientY), far2 = Math.hypot(dx, dy);
  mouse = { ...spot(e), dx: mouse?.dx ?? 1, dy: mouse?.dy ?? 0 };
  // The push's heading, smoothed over the last few moves.
  if (far2 > 0.5) { mouse.dx = 0.7 * mouse.dx + 0.3 * dx / far2; mouse.dy = 0.7 * mouse.dy + 0.3 * dy / far2; }
  if (!tail) p.at(e);
  api.dirty();
}
export function leave() { if (ON && !pressed) mouse = null; }
export function up(e, cancelled) {
  fingers.delete(e.pointerId);
  if (pinch) { if (!fingers.size) { pinch = null; shown = performance.now(); } return; }
  if (pressed?.id !== e.pointerId) return;
  const least = pressed.at + (TAP_MS[pressed.kind] ?? LEAST_MS);
  if (cancelled) api.pane()?.cancel(); else if (performance.now() < least) tail = least; else api.pane()?.release();
  if (pressed.touch) mouse = null;
  pressed = null;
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
  const a = { e: 'erase', p: 'push', s: 'spark', z: 'undo', delete: 'clear', backspace: 'clear' }[k];
  if (a) { if (gpu() || a === 'erase' || a === 'clear') act(a); return true; }
  if (k === ' ') { e.preventDefault(); api.setPaused(!api.paused()); return true; }
  return false;
}

// Each animation frame, after the engine's.
export function frame(now) {
  if (!api) return;
  if (tail && now > tail) finish();
  steps.poll();
  arrive();
  if (noted && now > noted) { noted = 0; sync(); }
  const p = api.pane();
  const paused = api.paused(), shows = paused ? null : show.frame(now);
  if ($('front-pause').getAttribute('aria-pressed') !== String(paused)) {
    $('front-pause').setAttribute('aria-pressed', String(paused));
    $('front-pause').replaceChildren(icon(paused ? 'play' : 'pause', 18), paused ? 'Play' : 'Pause');
  }
  if (!p) { look.show(null); return; }
  const r = p.canvas.getBoundingClientRect(), z = r.width / p.w, host = $('panes').getBoundingClientRect();
  const recent = sizing || pinch?.live || now - shown < LINGER_MS;
  const touch = !!pressed?.touch;
  if (!mouse && !recent && !shows) { look.show(null); return; }
  const at = shows ?? mouse ?? { clientX: r.left + r.width / 2, clientY: r.top + r.height * 0.4, dx: 1, dy: 0 };
  const k = pressed?.kind ?? kind(), play = p.w / api.playWidth();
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

export function setup(a) {
  if (!ON) return;
  api = a;
  look = brush($('panes'));
  bar = shelf($('shelf'), pick);
  steps = undo(() => api.pane()?.view, () => ({ scene, sky: api.sky() }), () => api.paused(), (back) => {
    if (back) { scene = back.scene; task(); api.pane()?.presentNow(); if (back.sky !== api.sky()) api.backdrop(back.sky); }
    sync();
  });
  show = demo(() => api.pane(), sized);
  redraw = sized.wedge($('size-wedge'), (on) => { sizing = on; shown = performance.now(); });
  sized.onChange(() => { shown = performance.now(); if (hand === 'blob' && !action) api.blob(blobStep()); api.dirty(); });
  for (const b of document.querySelectorAll('#front [data-act]')) b.onclick = () => act(b.dataset.act);
  // Safari zooms the page on a pinch whatever touch-action says; the pinch is the size here.
  for (const type of ['gesturestart', 'gesturechange']) $('app').addEventListener(type, (e) => e.preventDefault(), { passive: false });
  for (const b of $('settle').querySelectorAll('button')) b.onclick = () => { falls = b.dataset.falls === '1'; apply(); };
  $('front-pause').onclick = () => api.setPaused(!api.paused());
  const smooth = matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth';
  $('front-scenes').onclick = () => $('more').scrollIntoView({ behavior: smooth });
  $('back').onclick = () => scrollTo({ top: 0, behavior: smooth });
  $('more').addEventListener('click', (e) => {
    const link = e.target.closest('a[data-scene]');
    if (!link || e.metaKey || e.ctrlKey || e.shiftKey || !gpu()) return;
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
  if (want && !HIDDEN.includes(want) && api.scenes.some((s) => s.id === want)) wantScene = want;
  globalThis.jpFront = {
    state: () => ({ action, hand: hand === 'blob' ? 'blob' : hand?.name, falls, kind: kind(), size: size(), scene, empty: empty?.length ?? 0, tried, pinch: !!pinch, pressed: pressed?.kind ?? null, cursor: look.state(), away: far, demo: show.running(), shown: show.done(), undo: steps.state() }),
    size: sized.set, load,
  };
}
