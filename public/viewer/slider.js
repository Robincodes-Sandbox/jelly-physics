// A slider drawn in hard pixels for the brush size: one square step a size, each a little taller than the last, the
// steps up to the size filled, the size itself a white square thumb. It stands in for an <input type=range>: `value`
// and `max` read and write as strings or numbers and a change fires 'input'. Arrows, Page Up and Down, Home and End
// step it when focused (and go no further, so the hose keeps the arrows otherwise); a pointer or a finger drags it.

export function slider(el) {
  let value = 0, max = 0, marks = [];
  el.setAttribute('role', 'slider');
  el.tabIndex = 0;
  el.setAttribute('aria-valuemin', '0');
  const steps = [];
  const draw = () => {
    while (steps.length < max + 1) {
      const s = document.createElement('i');
      el.append(s);
      steps.push(s);
    }
    steps.forEach((s, i) => {
      s.hidden = i > max;
      s.className = (i === value ? 'thumb' : i < value ? 'lit' : '') + (marks.includes(i) ? ' mark' : '');
      s.style.height = `${6 + Math.round((i / Math.max(1, steps.length - 1)) * 10)}px`;
    });
    el.setAttribute('aria-valuemax', String(max));
    el.setAttribute('aria-valuenow', String(value));
  };
  const set = (v, fire) => {
    const n = Math.max(0, Math.min(max, Math.round(Number(v) || 0)));
    if (n === value) return;
    value = n;
    draw();
    if (fire) el.dispatchEvent(new Event('input'));
  };
  Object.defineProperty(el, 'value', { get: () => String(value), set: (v) => set(v, false) });
  Object.defineProperty(el, 'max', { get: () => String(max), set: (v) => { max = Math.max(0, Number(v) || 0); value = Math.min(value, max); draw(); } });

  // Steps drawn with an accent underline, by index.
  Object.defineProperty(el, 'marks', { get: () => marks, set: (v) => { marks = v; draw(); } });

  // The step under x: the nearest shown step's centre.
  const at = (x) => {
    let best = 0, d = Infinity;
    for (let i = 0; i <= max; i++) {
      const r = steps[i].getBoundingClientRect();
      const e = Math.abs(x - (r.left + r.width / 2));
      if (e < d) { d = e; best = i; }
    }
    return best;
  };
  el.addEventListener('pointerdown', (e) => {
    el.setPointerCapture(e.pointerId);
    el.focus();
    set(at(e.clientX), true);
    e.preventDefault();
  });
  el.addEventListener('pointermove', (e) => { if (el.hasPointerCapture(e.pointerId)) set(at(e.clientX), true); });
  el.addEventListener('keydown', (e) => {
    const big = Math.max(1, Math.round(max / 4));
    const to = { ArrowLeft: value - 1, ArrowDown: value - 1, ArrowRight: value + 1, ArrowUp: value + 1, PageDown: value - big, PageUp: value + big, Home: 0, End: max }[e.key];
    if (to === undefined) return;
    set(to, true);
    e.preventDefault();
    e.stopPropagation();
  });
  draw();
  return el;
}
