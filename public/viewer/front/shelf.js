// The materials, all on one shelf that scrolls sideways, each with its name; and the actions beside them, each a word
// and a small picture. What is in hand is the one in white.

import { icon } from '../icons.js';

// Everyday things first, with the two that Spark is for; the rest follow, the oddest last.
const FIRST = [
  'sand', 'water', 'lava', 'wood', 'gunpowder', 'ice', 'oil', 'snow', 'honey', 'salt', 'soil', 'gravel', 'steel', 'concrete', 'glass', 'jelly',
  'orange juice', 'baked beans', 'foam', 'flour', 'liquid nitrogen', 'mercury', 'c4', 'nitroglycerin', 'thermite', 'molten glass', 'tar', 'brine',
  'crude', 'oobleck', 'turf', 'loam', 'packed soil', 'bromine', 'galinstan', 'clerici solution',
];
const NAMES = {
  'liquid nitrogen': 'nitrogen', 'clerici solution': 'heavy liquid', galinstan: 'liquid metal', crude: 'crude oil', brine: 'salt water',
  'molten glass': 'hot glass', 'packed soil': 'firm soil', loam: 'dark soil',
};
// What each does, in a few words, shown when it is picked.
export const NOTES = {
  sand: 'pours and heaps', water: 'runs and finds its level', blob: 'soft and bouncy, one a tap', lava: '1150 °C, crusts as it cools',
  wood: 'solid, floats', spark: 'lights oil, gunpowder and C4', hose: 'press and drag to aim, drag further to spray harder', gunpowder: 'burns along its length, light it with Spark', ice: 'melts into water', oil: 'floats on water, burns',
  snow: 'light, melts when warm', honey: 'thick and slow', salt: 'dissolves in water', soil: 'loose earth', gravel: 'coarse, heaps steeply',
  steel: 'solid, thermite melts it', concrete: 'solid', glass: 'grains, melt when very hot', jelly: 'thick, loosens when stirred',
  'orange juice': 'runs like water, leaves a stain', 'baked beans': 'beans in tomato sauce', foam: 'very light, piles up', flour: 'fine powder that clumps',
  'liquid nitrogen': '-196 °C, freezes and boils away', mercury: 'liquid metal, steel floats on it', c4: 'explosive putty, set it off with Spark',
  nitroglycerin: 'explodes when hit or heated', thermite: 'burns hot enough to melt steel, light it with Spark', 'molten glass': '1800 °C and very slow',
  tar: 'barely moves when cold', brine: 'sinks in fresh water', crude: 'dark and thick, floats on water, burns', oobleck: 'cornflour and water, stiffens when hit',
  turf: 'grass and roots, holds together', loam: 'rich earth, soaks slowly', 'packed soil': 'stays where it is put', bromine: 'dark red, three times as heavy as water',
  galinstan: 'galinstan, liquid when cold', 'clerici solution': 'Clerici solution, four times as heavy as water',
};
// Liquid metals are flat grey at rest and tar is flat black, so their tiles get a highlight.
const METAL = ['mercury', 'galinstan'], BLACK = ['tar', 'crude', 'crude oil'];
function shine(g, w, much) {
  for (let y = 0; y < w; y++) for (let x = 0; x < w; x++) {
    const d = (x + y) / (2 * w), a = d < 0.2 ? 0.55 : d > 0.42 && d < 0.5 ? 0.9 : d > 0.5 && d < 0.62 ? 0.35 : 0.12;
    g.fillStyle = `rgba(222,232,244,${a * much})`;
    g.fillRect(x, y, 1, 1);
  }
}
export const called = (name) => say(NAMES[name] ?? name);
// What a spark can set going, and the answer when it lands on something else.
export const BURNS = ['oil', 'crude', 'tar', 'gunpowder', 'c4', 'nitroglycerin', 'thermite'];
export const WET = 'wet gunpowder';
export const wontBurn = (name) => name === WET ? 'Wet gunpowder won\'t light. Pour some in a dry spot.' : `${called(name)} ${name.endsWith('beans') ? 'don\'t' : 'doesn\'t'} burn here. Try oil, gunpowder or C4.`;

// A mouse press that moves this far drags the row.
const DRAG_PX = 6;

const say = (s) => s[0].toUpperCase() + s.slice(1);

// pick(item) for a material, item null for the blob.
export function shelf(el, pick) {
  const cells = new Map();
  let dragged = false;
  const cell = (key, name, picture, item) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.dataset.pick = key;
    b.setAttribute('aria-pressed', 'false');
    const s = document.createElement('span');
    s.textContent = say(name);
    b.append(picture, s);
    b.onclick = () => { if (!dragged) pick(item); };
    cells.set(key, b);
    return b;
  };
  // The arrows, while there is more past them.
  const edge = () => {
    const last = el.scrollLeft + el.clientWidth > el.scrollWidth - 8 && el.scrollTop + el.clientHeight > el.scrollHeight - 8;
    more.hidden = last;
    less.hidden = el.scrollLeft < 8;
  };
  el.addEventListener('scroll', edge, { passive: true });
  const [less, more] = ['less', 'more-of'].map((id) => document.getElementById(`shelf-${id}`));
  const calm = matchMedia('(prefers-reduced-motion: reduce)');
  const along = (way) => el.scrollBy({ [wide() ? 'left' : 'top']: way * ((wide() ? el.clientWidth : el.clientHeight) - 90), behavior: calm.matches ? 'auto' : 'smooth' });
  less.onclick = () => along(-1);
  more.onclick = () => along(1);
  // A mouse has no swipe: the wheel and a drag move the row too. A finger, and a trackpad's sideways swipe, do already.
  const wide = () => el.scrollWidth > el.clientWidth + 1;
  el.addEventListener('wheel', (e) => {
    if (!wide() || e.ctrlKey || Math.abs(e.deltaX) >= Math.abs(e.deltaY)) return;
    e.preventDefault();
    el.scrollLeft += e.deltaMode === 0 ? e.deltaY : e.deltaY * 40;
  }, { passive: false });
  let drag = null;
  el.addEventListener('pointerdown', (e) => { if (e.pointerType === 'mouse' && e.button === 0 && wide()) drag = { x: e.clientX, from: el.scrollLeft, on: false }; });
  addEventListener('pointermove', (e) => {
    if (!drag || e.pointerType !== 'mouse') return;
    if (!drag.on && Math.abs(e.clientX - drag.x) > DRAG_PX) drag.on = true;
    if (drag.on) el.scrollLeft = drag.from - (e.clientX - drag.x);
  });
  // The click that ends a drag picks nothing.
  addEventListener('pointerup', () => { if (drag?.on) { dragged = true; setTimeout(() => { dragged = false; }); } drag = null; });
  addEventListener('pointercancel', () => { drag = null; });
  new ResizeObserver(edge).observe(el);
  return {
    // items: { id, name, tile }, `blob` whether there are any to drop in.
    fill(items, blob) {
      const rank = (n) => { const i = FIRST.indexOf(n); return i < 0 ? FIRST.length : i; };
      items.sort((a, b) => rank(a.name) - rank(b.name));
      cells.clear();
      const all = items.map((it) => {
        const c = document.createElement('canvas');
        c.width = c.height = it.tile?.width ?? 18;
        const g = c.getContext('2d');
        if (it.tile) g.drawImage(it.tile, 0, 0);
        if (METAL.includes(it.name)) shine(g, c.width, 1);
        else if (BLACK.includes(it.name)) shine(g, c.width, 0.3);
        return cell(it.name, NAMES[it.name] ?? it.name, c, it);
      });
      if (blob) all.splice(2, 0, cell('blob', 'blob', icon('blob', 36), null));
      el.replaceChildren(...all);
      edge();
    },
    // spare: an action has the hand, and this is what it goes back to.
    show(key, spare) {
      for (const [k, b] of cells) {
        const on = k === key && !spare;
        b.classList.toggle('spare', k === key && spare);
        if (on && b.getAttribute('aria-pressed') !== 'true') reveal(el, b);
        b.setAttribute('aria-pressed', String(on));
      }
    },
    names: () => [...cells.keys()],
  };
}
// Only the shelf moves; scrollIntoView would move the page as well. ARROW is what the arrow at the end covers.
const ARROW = 44;
function reveal(el, b) {
  const a = el.getBoundingClientRect(), r = b.getBoundingClientRect();
  if (r.left < a.left) el.scrollLeft += r.left - a.left - 24;
  else if (r.right > a.right - ARROW) el.scrollLeft += r.right - a.right + ARROW + 24;
  if (r.top < a.top) el.scrollTop += r.top - a.top - 24;
  else if (r.bottom > a.bottom - ARROW && el.scrollHeight > el.clientHeight + 1) el.scrollTop += r.bottom - a.bottom + ARROW + 24;
}
