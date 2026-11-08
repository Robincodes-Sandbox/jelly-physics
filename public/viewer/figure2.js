// Characters 2 in the page (pixel-game-4#300, docs/plans/figure2.md): the figures saved and loaded, and the figure
// and world readout for the checks. K keeps the figures (this tab's session), L puts them back where and as they
// were, replacing the ones there. The engine does the work (crates/webgpu/src/figure_world.rs).
import { adopt, current } from './characters.js';

const KEY = 'jelly-figures';
// `character_world`'s numbers, in order.
const WORLD = ['health', 'hitMS', 'knockX', 'knockY', 'pushX', 'pushY', 'heldX', 'heldY', 'contactX', 'contactY',
  'reactionX', 'reactionY', 'loose', 'layerKg', 'surroundPx', 'bodiesX', 'bodiesY', 'recoilX', 'recoilY',
  'hitX', 'hitY', 'hitDvX', 'hitDvY', 'hits', 'borneX', 'borneY',
  'spareX', 'spareY', 'hitRestX', 'hitRestY', 'bedX', 'bedY'];

function world(id) {
  const v = current();
  const a = v?.character_world?.(id);
  if (!a || a.length < WORLD.length) return null;
  return Object.fromEntries(WORLD.map((k, i) => [k, a[i]]));
}

function save() {
  const v = current();
  return v ? v.characters_save() : null;
}

// Puts saved figures back and hands each to the controller; their ids, empty when the bytes do not read here.
function load(bytes) {
  const v = current();
  if (!v || !bytes) return [];
  const ids = [...v.characters_load(bytes)];
  ids.forEach((id, i) => adopt(v, id, 1, i === 0));
  return ids;
}

const toText = (b) => btoa(String.fromCharCode(...b));
const fromText = (t) => Uint8Array.from(atob(t), (c) => c.charCodeAt(0));

addEventListener('keydown', (e) => {
  if (e.target.closest?.('select, input, textarea') || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey || e.repeat) return;
  const k = e.key.toLowerCase();
  if (k === 'k') {
    const b = save();
    if (b) sessionStorage.setItem(KEY, toText(b));
  } else if (k === 'l') {
    const t = sessionStorage.getItem(KEY);
    if (t) load(fromText(t));
  } else return;
  e.preventDefault();
});

globalThis.jpFigure2 = { world, save, load, WORLD };
