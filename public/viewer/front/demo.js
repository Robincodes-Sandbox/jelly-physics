// The first few seconds: sand poured on to a paddle by nobody, the size thumb moving with the stream, so where to
// press and what Size does are seen before they are needed. Any touch, key, wheel or mouse over the world ends it.

const WAIT_MS = 500, POUR_MS = 2600;
// Shares of the canvas: over the left wheel, clear of the heading.
const X = 0.3, Y = 0.24, SWAY = 0.03;
const SMALL = 8, LARGE = 26;

export function demo(pane, sized) {
  let from = null, on = false, over = false, was = 0;
  const spot = (t) => {
    const r = pane().canvas.getBoundingClientRect();
    return { clientX: r.left + r.width * (X + SWAY * Math.sin(t * 6)), clientY: r.top + r.height * Y, pointerType: 'mouse', dx: 1, dy: 0 };
  };
  const end = () => {
    if (over) return;
    over = true;
    if (on) { on = false; pane()?.cancel(); sized.set(was); }
  };
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) over = true;
  for (const type of ['pointerdown', 'wheel', 'keydown']) addEventListener(type, end, { capture: true, passive: true });
  return {
    end,
    start() { if (!over) from = performance.now() + WAIT_MS; },
    running: () => on,
    done: () => over,
    // Where the stream is now, or null.
    frame(now) {
      if (over || from === null || now < from || !pane()) return null;
      const t = (now - from) / POUR_MS;
      if (t >= 1) { end(); return null; }
      const e = spot(t);
      if (!on) { on = true; was = sized.get(); pane().press(e, false, false); } else pane().at(e);
      sized.set(SMALL + (LARGE - SMALL) * Math.sin(Math.PI * t) ** 2);
      return e;
    },
  };
}
