// The materials, all on one shelf that scrolls sideways, each with its name; and the actions beside them, each a word
// and a small picture. What is in hand is the one in white.

import { icon } from '../icons.js';

// The ones that show the most first; the rest follow in the viewer's own order.
const FIRST = ['sand', 'water', 'lava', 'wood', 'gunpowder', 'ice', 'oil', 'snow', 'honey', 'steel', 'liquid nitrogen', 'thermite', 'jelly', 'salt', 'mercury', 'c4'];
const NAMES = { 'liquid nitrogen': 'nitrogen', 'clerici solution': 'clerici' };

const say = (s) => s[0].toUpperCase() + s.slice(1);

// pick(item) for a material, item null for the blob.
export function shelf(el, pick) {
  const cells = new Map();
  const cell = (key, name, picture, item) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.dataset.pick = key;
    b.setAttribute('aria-pressed', 'false');
    const s = document.createElement('span');
    s.textContent = say(name);
    b.append(picture, s);
    b.onclick = () => pick(item);
    cells.set(key, b);
    return b;
  };
  // A faded edge while there is more past it.
  const edge = () => el.classList.toggle('last', el.scrollLeft + el.clientWidth > el.scrollWidth - 8 && el.scrollTop + el.clientHeight > el.scrollHeight - 8);
  el.addEventListener('scroll', edge, { passive: true });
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
        if (it.tile) c.getContext('2d').drawImage(it.tile, 0, 0);
        return cell(it.name, NAMES[it.name] ?? it.name, c, it);
      });
      if (blob) all.splice(4, 0, cell('blob', 'blob', icon('blob', 36), null));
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
// Only the shelf moves; scrollIntoView would move the page as well.
function reveal(el, b) {
  const a = el.getBoundingClientRect(), r = b.getBoundingClientRect();
  if (r.left < a.left) el.scrollLeft += r.left - a.left - 24;
  else if (r.right > a.right) el.scrollLeft += r.right - a.right + 24;
  if (r.top < a.top) el.scrollTop += r.top - a.top - 24;
  else if (r.bottom > a.bottom) el.scrollTop += r.bottom - a.bottom + 24;
}
