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
  // A layout in metres (data/layouts/platforms.toml, pixel-game-4#224): ground and floating platforms that drop
  // what a cut leaves without a hold.
  platforms: [['layout', 'platforms']],
};

// jp_scene::layout::LAYOUTS in order, for the CPU path's jp_layout, which takes an index.
export const LAYOUTS = ['platforms'];

// Applies start `name` to the scene: `id(name)` is a material's id, or 0 if the table has none; `fill` and `body` take
// world pixels, y up, ends exclusive. At density d the box is d pixels for each of these, walls included (scenes.rs
// sandbox_density). Unknown materials are skipped. `layout(name)` lays a layout, which fits itself to the box.
export function apply(name, id, fill, body, d = 1, layout = () => {}) {
  for (const [kind, mat, ...at] of STARTS[name] ?? []) {
    if (kind === 'layout') { layout(mat); continue; }
    const m = id(mat);
    if (!m) continue;
    const [x, y, a, b] = at.map((v) => v * d), w = WALL * d;
    if (kind === 'fill') fill(m, w + x, w + y, w + a, w + b);
    else body(m, w + x, w + y, a, b);
  }
}
