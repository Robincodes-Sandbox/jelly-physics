// The one mapping between the page and the world (pixel-game-4#231). The view is w x ht world cells drawn at k CSS
// pixels a cell, wherever the canvas sits on the page; its bottom-left cell is (x0, y0) and world y rises up the
// screen. The pointer, a controller's cursor, the brush, the hose, the heat tool and the guns' aim all come through
// `toWorld`; `toClient` goes the other way, for a check that clicks a known cell.
// POTENTIAL: pan and zoom (pixel-game-4#221) move x0 and y0 and scale k here, and nothing else needs to know.

export function screen(canvas, w, ht, x0, y0) {
  const clamp = (v, hi) => Math.max(0, Math.min(hi, v));
  return {
    w, ht, x0, y0,
    // CSS pixels a world cell, as laid out now.
    k: () => canvas.getBoundingClientRect().width / w,
    // The world cell under client (cx, cy), held to the view, and the same point in the canvas's own pixels.
    toWorld(cx, cy) {
      const r = canvas.getBoundingClientRect();
      const k = r.width / w;
      return {
        x: x0 + clamp(Math.floor((cx - r.left) / k), w - 1),
        y: y0 + ht - 1 - clamp(Math.floor((cy - r.top) / k), ht - 1),
        cx: (cx - r.left) * canvas.width / r.width,
        cy: (cy - r.top) * canvas.height / r.height,
      };
    },
    // The client point at the middle of world cell (x, y).
    toClient(x, y) {
      const r = canvas.getBoundingClientRect();
      const k = r.width / w;
      return { x: r.left + (x - x0 + 0.5) * k, y: r.top + (ht - 1 - (y - y0) + 0.5) * k };
    },
  };
}
