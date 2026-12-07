// The sandbox's backdrop (pixel-game-4#50, #177) behind the engine's canvas, which draws its air clear
// (`view.clear_air`, as the demo's #13 backdrop). A choice of four, each a module in backdrops/: the underground hall
// (the default), a snowy mountain range under a churning sky with monoliths afloat, a forest dropping leaves, and a
// red room of curtains, a zigzag floor and still figures (lodge, #203).
// Every layer is built once from a fixed seed, a pixel a play pixel, value-dithered on a 4x4 Bayer grid (kit.js), and
// is its own element the compositor moves: the pointer over the page slides each layer a few play pixels by its
// depth, eased; a haze drifts, a monolith bobs. Static layers draw nothing a frame; the few animated ones (a sky, the
// snow, the leaves) redraw one small canvas each. Off on the CPU path, in the hinterland (?flats), under ?backdrop=0,
// and still under prefers-reduced-motion or a coarse pointer (animated layers drawn once). `?backdrop=<name>` picks
// one for a load; the top bar and Start's settings pick and keep one (`use`).
// Each follows the world scale (#235): `attach` takes the metres a play pixel, and the backdrop is built as the same
// place seen at that scale, through one camera (kit.js), so a forest at x1000 is seen from the air and a hall goes on
// for kilometres. `zoom(m)` rebuilds it at any other scale, the hook for the big-world camera (#221); the static layers
// are made once a scale, the animated ones redraw a frame as before.

import { MARGIN, clamp } from './backdrops/kit.js';
import * as hall from './backdrops/hall.js';
import * as mountain from './backdrops/mountain.js';
import * as forest from './backdrops/forest.js';
import * as lodge from './backdrops/lodge.js';
import * as lodgeiso from './backdrops/lodgeiso.js';
import * as purplesea from './backdrops/purplesea.js';

const KINDS = { hall, mountain, forest, lodge, lodgeiso, purplesea };
export const NAMES = Object.keys(KINDS);
// The eased offset's time constant, seconds.
const EASE_S = 0.45;
// The air the engine drew before (look.background): the stepper's kept frames and the stills are filled with it.
export const AIR = '#141518';
const SERIES = 1800;

const q = new URLSearchParams(location.search);
const WANTED = q.get('backdrop') !== '0' && (Number(q.get('flats')) || 1) <= 1;
const reduced = matchMedia('(prefers-reduced-motion: reduce)'), coarse = matchMedia('(pointer: coarse)');
const motion = () => !reduced.matches && (document.body.classList.contains('simple') || !coarse.matches);
let chosen = NAMES.includes(q.get('backdrop')) ? q.get('backdrop') : 'hall';
const forced = NAMES.includes(q.get('backdrop'));
let remembered = 'hall';

// The state of the one backdrop on the page, and what it was attached with, for `use`.
let st = null, args = null;
// Metres a play pixel at x1, the floor of the scale the backdrops are drawn for.
const PLAY_M = 0.015;
const target = { x: 0, y: 0 };
const pos = { x: 0, y: 0 };
globalThis.jpBackdrop = { on: false, name: chosen, series: [], pos, target, m: PLAY_M, at: (m) => zoom(m) };

addEventListener('pointermove', (e) => {
  if (!st) return;
  const r = st.view.getBoundingClientRect();
  target.x = clamp((e.clientX - (r.left + r.width / 2)) / (r.width / 2), -1, 1);
  target.y = clamp((e.clientY - (r.top + r.height / 2)) / (r.height / 2), -1, 1);
  wake();
});
// The pointer gone from the window: back to rest.
addEventListener('pointerout', (e) => { if (!e.relatedTarget) { target.x = 0; target.y = 0; wake(); } });
addEventListener('blur', () => { target.x = 0; target.y = 0; wake(); });

let running = false, lastT = 0;
function wake() {
  if (running || !st || !st.motion) return;
  running = true; lastT = performance.now();
  requestAnimationFrame(tick);
}
function tick(now) {
  if (!st || !st.motion || !st.box.isConnected) { running = false; return; }
  const c0 = performance.now();
  const dt = Math.min(0.1, (now - lastT) / 1000);
  lastT = now;
  const k = 1 - Math.exp(-dt / EASE_S);
  pos.x += (target.x - pos.x) * k; pos.y += (target.y - pos.y) * k;
  if (Math.abs(target.x - pos.x) < 1e-4 && Math.abs(target.y - pos.y) < 1e-4) { pos.x = target.x; pos.y = target.y; }
  const t = now / 1000;
  for (const l of st.layers) if (l.anim) l.anim(t, dt, pos);
  place(t);
  const s = globalThis.jpBackdrop.series;
  s.push([+now.toFixed(1), +target.x.toFixed(4), +target.y.toFixed(4), +pos.x.toFixed(4), +pos.y.toFixed(4), st.shift.map(([x]) => x), +(performance.now() - c0).toFixed(3)]);
  if (s.length > SERIES) s.splice(0, s.length - SERIES);
  // Drift, bobbing and animated layers go on for good; without them the loop sleeps once the offset has settled.
  running = st.live || pos.x !== target.x || pos.y !== target.y;
  if (running) requestAnimationFrame(tick);
}

// Each layer's transform for the eased pointer, the drift and the bob, snapped to device pixels; set only when it
// moved. `shift` keeps it in screen px for `under`.
function place(t) {
  const { k, layers, els, dpr } = st;
  layers.forEach((l, i) => {
    let x = -pos.x * l.par * k, y = -pos.y * l.par * k * 0.6;
    if (st.motion) {
      if (l.drift) x -= ((t * l.drift) % ((l.c.width * (l.s ?? 1)) / 2)) * k;
      if (l.bob) y += l.bob[0] * Math.sin((2 * Math.PI * t) / l.bob[1] + l.bob[2]) * k;
    }
    x = Math.round(x * dpr) / dpr; y = Math.round(y * dpr) / dpr;
    const key = `${x},${y}`;
    st.shift[i] = [x, y];
    if (els[i].dataset.at === key) return;
    els[i].dataset.at = key;
    els[i].style.transform = `translate(${x}px, ${y}px)`;
  });
}

// The element for a layer: a div with a still canvas as its background image, or for an animated one a div holding
// the canvas in a shadow root, so the pane's only canvases stay the engine's and its overlay (the tools find the view
// as the pane's canvas). Closed roots also keep Playwright's piercing CSS selectors on that contract.
function element(l) {
  const e = document.createElement('div');
  e.style.cssText = 'position:absolute;left:0;top:0;image-rendering:pixelated;will-change:transform';
  if (!l.anim) { e.style.background = `url(${l.c.toDataURL()}) 0 0 / 100% 100%`; return e; }
  l.c.style.cssText = 'display:block;width:100%;height:100%;image-rendering:pixelated';
  e.attachShadow({ mode: 'closed' }).append(l.c);
  return e;
}

// Lays the backdrop under `canvas` for a GPU `view` of W x H play pixels of `pxM` metres, or takes it away (no view,
// or not wanted). Returns whether it is on.
export function attach(canvas, view, W, H, pxM = PLAY_M) {
  st?.box.remove();
  st?.ro.disconnect();
  st = null;
  args = [canvas, view, W, H, pxM];
  globalThis.jpBackdrop.on = false;
  if (!view || !WANTED || !view.clear_air(true)) return false;
  const holder = canvas.parentElement;
  holder.style.isolation = 'isolate';
  const box = document.createElement('div');
  box.className = 'backdrop';
  box.style.cssText = 'position:absolute;overflow:hidden;z-index:-1;pointer-events:none';
  const t0 = performance.now();
  W = Math.round(W); H = Math.round(H);
  const layers = KINDS[chosen].build(W, H, pxM);
  const m = motion();
  // The first frame of the animated layers, the only one under reduced motion.
  for (const l of layers) l.anim?.(m ? performance.now() / 1000 : 0, 0, pos);
  const els = layers.map((l) => { const e = element(l); box.append(e); return e; });
  holder.prepend(box);
  st = { box, view: canvas, layers, els, W, H, k: 1, dpr: 1, shift: layers.map(() => [0, 0]), motion: m, live: m && layers.some((l) => l.drift || l.bob || l.anim) };
  st.ms = performance.now() - t0;
  const fit = () => {
    if (!st || st.box !== box) return;
    st.k = canvas.clientWidth / W;
    st.dpr = devicePixelRatio || 1;
    box.style.left = `${canvas.offsetLeft + canvas.clientLeft}px`; box.style.top = `${canvas.offsetTop + canvas.clientTop}px`;
    box.style.width = `${canvas.clientWidth}px`; box.style.height = `${canvas.clientHeight}px`;
    els.forEach((e, i) => {
      const l = layers[i], s = l.s ?? 1;
      e.style.width = `${l.c.width * s * st.k}px`; e.style.height = `${l.c.height * s * st.k}px`;
      e.style.left = `${(l.x ?? -MARGIN) * st.k}px`; e.style.top = `${(l.y ?? -MARGIN) * st.k}px`;
      delete e.dataset.at;
    });
    place(performance.now() / 1000);
  };
  st.ro = new ResizeObserver(fit);
  st.ro.observe(canvas);
  fit();
  Object.assign(globalThis.jpBackdrop, { on: true, name: chosen, buildMs: st.ms, m: pxM, layers: layers.length, animated: layers.filter((l) => l.anim).length });
  wake();
  return true;
}

export const on = () => !!st;
// The picture's exposure in stops (pixel-game-4#195) on the backdrop too, so the sky dims with the scene: a CSS
// brightness on the encoded colour, 2^ev in linear light being about 2^(ev / 2.2) on sRGB.
export function expose(ev) {
  if (!st || Math.abs((st.ev ?? 0) - ev) < 0.02) return;
  st.ev = ev;
  st.box.style.filter = ev ? `brightness(${(2 ** (ev / 2.2)).toFixed(3)})` : '';
}
// The same backdrop rebuilt for `m` metres a play pixel, the sim untouched (#221's zoom; jpBackdrop.at in a console).
export function zoom(m) { if (args && m > 0 && m !== args[4]) { args[4] = m; attach(...args); } }
export const current = () => chosen;
// The stored choice, taken at load unless the address picked one.
export function choose(name) { if (NAMES.includes(name)) { remembered = name; if (!forced) chosen = name; } }
export const stored = () => remembered;
// Another backdrop in place of this one, the sim untouched.
export function use(name) {
  if (!NAMES.includes(name)) return;
  remembered = name;
  if (name === chosen) return;
  chosen = name;
  if (args) attach(...args);
}

// Paints the backdrop as it stands into `g`, w x h over the view, for a still that shows what was on screen; the
// old air colour when there is none.
export function under(g, w, h) {
  if (!st) return;
  const s = w / st.W, k = st.k || 1;
  g.save();
  g.imageSmoothingEnabled = false;
  st.layers.forEach((l, i) => {
    const ls = l.s ?? 1;
    g.drawImage(l.c, (st.shift[i][0] / k + (l.x ?? -MARGIN)) * s, (st.shift[i][1] / k + (l.y ?? -MARGIN)) * s, l.c.width * ls * s, l.c.height * ls * s);
  });
  g.restore();
}

// Preference changes apply immediately, including stopping an already running weather loop.
for (const media of [reduced, coarse]) media.addEventListener('change', () => { if (args) attach(...args); });
