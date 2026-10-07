// Starting setups for the sandbox, for trying things without pouring first: each is a list of fills and objects in
// pixels from the inside of the box's bottom left corner, applied through the same calls the pointer uses, so they
// hold on either path. The box is scenes.rs's sandbox: walls WALL thick, 400 by 220 inside.
const WALL = 4;

export const STARTS = {
  empty: [],
  pool: [['fill', 'water', 0, 0, 400, 110]],
  puddle: [['fill', 'water', 0, 0, 400, 4]],
  'plank in a pool': [['fill', 'water', 0, 0, 400, 110], ['body', 'wood', 150, 112, 100, 16]],
  'plank over a puddle': [['fill', 'water', 0, 0, 400, 4], ['body', 'wood', 150, 60, 100, 16]],
  'wood on wood': [['body', 'wood', 140, 0, 120, 16], ['body', 'wood', 170, 80, 60, 16]],
  'oil on water': [['fill', 'water', 0, 0, 400, 60], ['fill', 'oil', 0, 60, 400, 90]],
  beach: [['fill', 'sand', 0, 0, 160, 70], ['fill', 'water', 160, 0, 400, 50]],
  'sand under water': [['fill', 'sand', 0, 0, 400, 30], ['fill', 'water', 0, 30, 400, 120]],
};

// Applies start `name` to the scene: `id(name)` is a material's id, or 0 if the table has none; `fill` and `body` take
// world pixels, y up, ends exclusive. Unknown materials are skipped.
export function apply(name, id, fill, body) {
  for (const [kind, mat, x, y, a, b] of STARTS[name] ?? []) {
    const m = id(mat);
    if (!m) continue;
    if (kind === 'fill') fill(m, WALL + x, WALL + y, WALL + a, WALL + b);
    else body(m, WALL + x, WALL + y, a, b);
  }
}
