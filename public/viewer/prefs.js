// Settings and hotkeys, kept in localStorage under one versioned key. The viewer hands over a snapshot of what Robin
// can choose; a changed snapshot is written at most every SAVE_MS. A value that is missing, corrupt or from another
// version is ignored. Digits 0-9 are hotkeys: over a left-hand item or a radial one a digit binds to it, anywhere
// else it picks the bound item as a click would. A target is 'mode:<mode>' or 'item:<mode>:<name>'. Once the viewer
// fixes the keys (`fix`), every item has its own and the digits are the viewer's: binding stops, the stored
// bindings are kept but unused.

const VERSION = 1, SAVE_MS = 300;
let KEY = 'jp.prefs';
const MODES = ['drop', 'draw', 'fall', 'erase', 'heat', 'gun', 'blob'];

let keys = {};
let snapshot = null, last = '';
let fixed = null;

export const target = (mode, name) => (name === undefined ? `mode:${mode}` : `item:${mode}:${name}`);
export const keyOf = (t) => (fixed ? fixed(t) ?? '' : Object.keys(keys).find((d) => keys[d] === t) ?? '');
// `keyFor(target)` gives each item its key label from here on.
export function fix(keyFor) {
  fixed = keyFor;
  mark();
}

// A session of its own (twinpeaks.js) keeps its settings under its own key, before `load`, so the normal game's are
// never overwritten.
export function scope(name) {
  KEY = `jp.prefs.${name}`;
}

// What is stored, checked field by field; {} when there is nothing usable.
export function load() {
  let o;
  try { o = JSON.parse(localStorage.getItem(KEY)); } catch { return {}; }
  if (!o || o.v !== VERSION || typeof o !== 'object') return {};
  const out = {};
  if (MODES.includes(o.mode)) out.mode = o.mode;
  if (o.heat === 1 || o.heat === -1) out.heat = o.heat;
  for (const k of ['scene', 'start', 'path', 'brush', 'density', 'quality', 'scale', 'backdrop']) if (typeof o[k] === 'string') out[k] = o[k];
  for (const k of ['temp', 'pressure', 'inplace', 'folded', 'hdr']) if (typeof o[k] === 'boolean') out[k] = o[k];
  if (o.hose && typeof o.hose === 'object') out.hose = o.hose;
  if ([0, 1, 2].includes(o.blob?.size) && typeof o.blob?.random === 'boolean') out.blob = {
    size: o.blob.size,
    pressure: Number.isFinite(o.blob.pressure) ? o.blob.pressure : 250,
    random: o.blob.random,
    shape: [0, 1, 2, 3].includes(o.blob.shape) ? o.blob.shape : 0,
    kind: ['blob', 'crate', 'barrel', 'gelatin', 'player', 'drone', 'walker', 'platform', 'pin', 'pivot', 'release', 'motor', 'hammer', 'catapult'].includes(o.blob.kind) ? o.blob.kind : 'blob',
    fill: typeof o.blob.fill === 'string' ? o.blob.fill : 'jelly',
    gelatinSize: [0, 1, 2].includes(o.blob.gelatinSize) ? o.blob.gelatinSize : 0,
  };
  out.picked = {};
  for (const m of MODES) if (typeof o.picked?.[m] === 'string') out.picked[m] = o.picked[m];
  out.sizes = {};
  for (const m of MODES) if (typeof o.sizes?.[m] === 'string') out.sizes[m] = o.sizes[m];
  for (const [d, t] of Object.entries(o.keys ?? {})) if (/^[0-9]$/.test(d) && typeof t === 'string') keys[d] = t;
  return out;
}

function save() {
  const s = snapshot?.();
  if (!s) return;
  const json = JSON.stringify({ v: VERSION, ...s, keys });
  if (json === last) return;
  last = json;
  try { localStorage.setItem(KEY, json); } catch { /* storage off or full */ }
}

// Marks each left-hand item with its key (drawn by the stylesheet from data-key); other buttons keep their own.
function mark() {
  for (const b of document.querySelectorAll('#tools button')) {
    const t = targetOf(b);
    if (!t) continue;
    const d = keyOf(t);
    if (d) b.dataset.key = d; else delete b.dataset.key;
  }
}

let currentMode = () => 'drop';
function targetOf(b) {
  if (b.id.startsWith('m-')) return target(b.id.slice(2));
  if (b.parentElement?.id === 'palette') return target(currentMode(), b.textContent);
  return null;
}

// A digit to an item, or off it with `d` null; a digit has one item and an item one digit.
export function bind(t, d) {
  if (fixed) return;
  for (const k of Object.keys(keys)) if (keys[k] === t || k === d) delete keys[k];
  if (d !== null) keys[d] = t;
  mark();
  save();
}

// Called once: `snap()` is the settings to store (null while there is nothing to store), `activate(t)` takes a
// target as a click would, `mode()` is the current mode.
export function init(snap, activate, mode, watch = true) {
  snapshot = snap;
  currentMode = mode;
  new MutationObserver(mark).observe(document.getElementById('palette'), { childList: true });
  mark();
  if (watch) setInterval(save, SAVE_MS);
  addEventListener('keydown', (e) => {
    if (e.target.closest?.('select, input, textarea') || e.metaKey || e.ctrlKey || e.altKey) return;
    const over = document.querySelector('#tools button:hover');
    const t = over && targetOf(over);
    if (fixed) return;
    if (/^[0-9]$/.test(e.key)) {
      if (t) bind(t, e.key);
      else if (keys[e.key]) activate(keys[e.key]);
    } else if ((e.key === 'Backspace' || e.key === 'Delete') && t) bind(t, null);
  });
}
