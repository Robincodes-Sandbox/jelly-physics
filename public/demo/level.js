// The demo's level as rectangles of the engine's materials, painted bottom up. The ground is packed: it holds still
// as engine ground and breaks into its loose grains when struck (ADR 0064). Structures are a plaster skin over
// concrete over a steel core that nothing breaks.
// POTENTIAL: a generator for worlds many screens wide, caves carved and then proven walkable by a flood fill.

const STRIP = 3;

export function buildLevel(W, H, mats) {
  const id = (name) => mats[name].id;
  const rects = [];
  const put = (m, x0, y0, x1, y1) => { if (x1 > x0 && y1 > y0) rects.push([id(m), x0, y0, x1, y1]); };

  const pool = [Math.round(W * 0.56), Math.round(W * 0.72)];
  const base = H * 0.3;
  const top = (x) => {
    let h = base + Math.sin(x * 0.021) * H * 0.04 + Math.sin(x * 0.057 + 1.3) * H * 0.018;
    if (x > pool[0] && x < pool[1]) h -= H * 0.11 * Math.sin(Math.PI * (x - pool[0]) / (pool[1] - pool[0]));
    return Math.round(h);
  };

  for (let x = 0; x < W; x += STRIP) {
    const t = top(x + STRIP / 2), x1 = Math.min(W, x + STRIP);
    const lens = Math.round(H * 0.07 + Math.sin(x * 0.033) * H * 0.03);
    put('rock', x, 0, x1, Math.round(H * 0.06));
    put('packed gravel', x, Math.round(H * 0.06), x1, t - 22);
    put('packed sand', x, t - 22, x1, t - 22 + Math.max(0, lens - 8));
    put('packed soil', x, Math.max(t - 22 + lens - 8, t - 22), x1, t - 3);
    put(x > pool[0] - 4 && x < pool[1] + 4 ? 'packed sand' : 'sod', x, t - 3, x1, t);
  }

  // A bunker on the left: steel core, concrete walls, plaster outside, a slot to shoot through.
  const bx = Math.round(W * 0.14), bw = 58, bh = 34, by = top(bx + bw / 2) - 2;
  put('plaster', bx, by, bx + bw, by + bh);
  put('concrete', bx + 2, by, bx + bw - 2, by + bh - 2);
  put('steel', bx + 9, by, bx + bw - 9, by + bh - 9);
  rects.push([0, bx + 12, by, bx + bw - 12, by + bh - 12]);
  put('concrete', bx + 12, by, bx + bw - 12, by + 3);

  // Two platforms: a skinned beam to stand on, and a bare plaster ledge that comes down in a few rounds.
  const px = Math.round(W * 0.38), py = Math.round(H * 0.62);
  put('plaster', px, py, px + 70, py + 9);
  put('concrete', px + 1, py + 1, px + 69, py + 8);
  put('steel', px + 4, py + 3, px + 66, py + 6);
  put('plaster', Math.round(W * 0.78), Math.round(H * 0.55), Math.round(W * 0.78) + 44, Math.round(H * 0.55) + 6);

  // A brick wall and a timber post on the far side, for something in between.
  const wx = Math.round(W * 0.86);
  put('brick', wx, top(wx) - 2, wx + 10, top(wx) + 40);
  put('wood', wx - 24, top(wx - 24) - 2, wx - 20, top(wx - 24) + 30);

  // The pool's water fills the dip to just under its rim; the engine levels it.
  const rim = Math.min(top(pool[0]), top(pool[1])) - 2;
  for (let x = pool[0]; x < pool[1]; x += STRIP) put('water', x, top(x + STRIP / 2), Math.min(pool[1], x + STRIP), rim);

  // A loose heap of sand on the packed ground, the one pile that runs when hit.
  const sx = Math.round(W * 0.48);
  put('sand', sx, top(sx + 8), sx + 16, top(sx + 8) + 10);

  const spawn = [Math.round(W * 0.3), top(Math.round(W * 0.3)) + 2];
  return { rects, spawn, top, pool, bunker: [bx, by, bw, bh], wall: [wx, top(wx)] };
}
