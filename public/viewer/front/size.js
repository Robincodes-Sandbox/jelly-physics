// The one size every tool shares, and the wedge that shows and sets it: thin at the left, thick at the right, white
// up to the size. A tap or a drag anywhere on it sets the size. `?size=pad` swaps in the
// relative pad it was measured against (tools/front/size-trial.mjs).

export const LEAST = 2, MOST = 64;
const SPAN = Math.log(MOST / LEAST);
const PAD = new URLSearchParams(location.search).get('size') === 'pad';
// The pad: pixels of drag that double the size, and the step a tap takes.
const DOUBLE_PX = 60, STEP = 1.5;
const EDGE = 10;

let size = 12;
const heard = [];
export const get = () => size;
export function set(v) {
  size = Math.max(LEAST, Math.min(MOST, v));
  for (const f of heard) f(size);
}
export const onChange = (f) => heard.push(f);
const share = () => Math.log(size / LEAST) / SPAN;

// el: the slider's box. held(on) says a drag began or ended.
export function wedge(el, held) {
  const c = document.createElement('canvas');
  const word = document.createElement('span');
  word.textContent = 'Size';
  el.append(c, word);
  el.setAttribute('aria-valuemin', LEAST);
  el.setAttribute('aria-valuemax', MOST);
  let grip = null;
  // Set while the action in hand has a reach of its own.
  const off = () => el.getAttribute('aria-disabled') === 'true';
  const draw = () => {
    el.setAttribute('aria-valuenow', Math.round(size));
    el.setAttribute('aria-valuetext', `${Math.round(size)} pixels wide`);
    const w = el.clientWidth, h = el.clientHeight, k = Math.min(3, devicePixelRatio || 1);
    if (!w || !h) return;
    if (c.width !== Math.round(w * k) || c.height !== Math.round(h * k)) { c.width = Math.round(w * k); c.height = Math.round(h * k); }
    const g = c.getContext('2d');
    g.setTransform(k, 0, 0, k, 0, 0);
    g.clearRect(0, 0, w, h);
    const base = h - 6, tall = h - 14, long = w - 2 * EDGE, x = EDGE + long * (PAD ? 1 : share());
    const rise = PAD ? share() : 1;
    // Stepped, as everything in the world is: columns of 4 px.
    const columns = (to) => { g.beginPath(); for (let a = EDGE; a < to; a += 4) { const t = Math.max(3, Math.round((a + 4 - EDGE) / long * tall * rise)); g.rect(a, base - t, Math.min(4, to - a), t); } };
    columns(w - EDGE); g.fillStyle = '#3a4150'; g.fill();
    columns(x); g.fillStyle = '#dfe2e8'; g.fill();
    // Shorter where it would cross the word.
    const top = x < word.offsetLeft + word.offsetWidth + 4 ? word.offsetTop + word.offsetHeight : 3;
    if (!PAD) { g.fillStyle = '#000'; g.fillRect(x - 4, top, 8, h - 3 - top); g.fillStyle = '#fff'; g.fillRect(x - 2, top + 1, 4, h - 5 - top); }
  };
  const place = (e) => { const r = el.getBoundingClientRect(); set(LEAST * Math.exp(SPAN * Math.max(0, Math.min(1, (e.clientX - r.left - EDGE) / (r.width - 2 * EDGE))))); };
  el.onpointerdown = (e) => {
    if (grip || off()) return;
    el.setPointerCapture(e.pointerId);
    grip = { id: e.pointerId, x: e.clientX, from: size, moved: false };
    held(true);
    if (!PAD) place(e);
  };
  el.onpointermove = (e) => {
    if (grip?.id !== e.pointerId) return;
    if (!PAD) { place(e); return; }
    const d = e.clientX - grip.x;
    if (Math.abs(d) > 6) grip.moved = true;
    if (grip.moved) set(grip.from * 2 ** (d / DOUBLE_PX));
  };
  el.onpointerup = el.onpointercancel = (e) => {
    if (grip?.id !== e.pointerId) return;
    if (PAD && !grip.moved && e.type === 'pointerup') set(size >= MOST ? LEAST : size * STEP);
    grip = null;
    held(false);
  };
  el.onkeydown = (e) => {
    if (off()) return;
    const f = { ArrowRight: 1.15, ArrowUp: 1.15, ArrowLeft: 1 / 1.15, ArrowDown: 1 / 1.15 }[e.key];
    if (f) set(size * f); else if (e.key === 'Home') set(LEAST); else if (e.key === 'End') set(MOST); else return;
    e.preventDefault(); e.stopPropagation();
    held(true); held(false);
  };
  onChange(draw);
  new ResizeObserver(draw).observe(el);
  return draw;
}
