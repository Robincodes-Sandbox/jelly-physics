// Starting setups for the sandbox, for trying things without pouring first: each is a list of fills and objects in
// pixels from the inside of the box's bottom left corner, applied through the same calls the pointer uses, so they
// hold on either path. The box is scenes.rs's sandbox: walls WALL thick, 400 by 220 inside.
const WALL = 4;

// Rock under a height profile, pixels: one fill per run of columns of equal height from y0 up to h(x), x0..x1.
function ground(x0, x1, y0, h) {
  const out = [];
  for (let a = x0, x = x0 + 1; x <= x1; x++) {
    if (x === x1 || h(x) !== h(a)) { out.push(['fill', 'rock', a, y0, x, h(a)]); a = x; }
  }
  return out;
}

// The tank course (pixel-game-4#223), for the x10 world (15 cm pixels: the box is 60 by 33 m): a step of 0.9 m, a 30%
// grade, a ditch 2.7 m wide, a sand pit 2.4 m deep, two tanks facing each other. 'tank' rows are the middle of the
// tracks and the ground's top, and the facing. The pit's rock floor comes up its west end at 25%, under the sand, as a
// working pit's does: the sand does not yet bear a vehicle (#240), so one that sinks to the floor drives out up it.
const PIT_FLOOR = (x) => Math.max(18, 34 - Math.round((x - 250) * 0.25));
const TANKFIELD = [
  ...ground(0, 400, 0, (x) => (x < 70 ? 10 : x < 110 ? 16 : x < 170 ? 16 + Math.round((x - 110) * 0.3) : x >= 200 && x < 218 ? 16 : x >= 250 && x < 330 ? PIT_FLOOR(x) : 34)),
  ...ground(250, 330, 0, PIT_FLOOR).map(([, , a, , b, h]) => ['fill', 'sand', a, h, b, 34]),
  ['tank', null, 35, 10, 1],
  ['tank', null, 363, 34, -1],
  // The placed gun stands bolted on the flat top between the grade and the ditch (x 169 to 199, 34 high), centred, not on
  // the ditch or the grade it would straddle (Robin, 6 Nov).
  ['turret', null, 184, 34, -1],
  // A machine of data/machines.toml (pixel-game-4#272): the Loader on the flat between the ditch and the sand pit, facing
  // the pit (#285: tools/traction-check.mjs drives it in, scoops and backs out), its back at the ditch's edge and its
  // bucket over the sand, clear of where the far tank stops in tools/tank-check.mjs.
  ['machine', 'Loader', 232, 34, 1],
];

// The machine yard (pixel-game-4#272), for the x10 world: 24 m of flat, then a 25% grade 3 m high, then flat, and the
// Loader at the start of the flat facing the grade. tools/machine-check.mjs drives it here.
const MACHINEYARD = [
  ...ground(0, 400, 0, (x) => (x < 190 ? 10 : x < 270 ? 10 + Math.round((x - 190) * 0.25) : 30)),
  ['machine', 'Loader', 30, 10, 1],
];

// The tank course for a tank-against-tank match (pixel-game-4#274): without the placed gun, which stands across every
// line the tanks' 20 degree lay can take at each other, and with rock where the sand pit was, which a CPU tank drove
// into and sank below the rim of, hidden and stuck.
const DUEL = [
  ...ground(0, 400, 0, (x) => (x < 70 ? 10 : x < 110 ? 16 : x < 170 ? 16 + Math.round((x - 110) * 0.3) : x >= 200 && x < 218 ? 16 : 34)),
  ...TANKFIELD.filter(([kind]) => kind === 'tank'),
];

// The sand bed (pixel-game-4#258, ADR 0119): a rock pad 70 px long, then 330 px of sand 20 px deep level with it, and
// the tank on the pad facing the sand. tools/footing-check.mjs drives it off the pad, parks it, and drives on.
const SANDBED = [
  ...ground(0, 400, 0, (x) => (x < 70 ? 30 : 10)),
  ['fill', 'sand', 70, 10, 400, 30],
  ['tank', null, 30, 30, 1],
];

export const STARTS = {
  empty: [],
  turret: [['fill', 'sand', 0, 0, 400, 20], ['turret', null, 60, 20, 1]],
  pool: [['fill', 'water', 0, 0, 400, 110]],
  puddle: [['fill', 'water', 0, 0, 400, 4]],
  'plank in a pool': [['fill', 'water', 0, 0, 400, 110], ['body', 'wood', 150, 112, 100, 16]],
  'plank over a puddle': [['fill', 'water', 0, 0, 400, 4], ['body', 'wood', 150, 60, 100, 16]],
  'wood on wood': [['body', 'wood', 140, 0, 120, 16], ['body', 'wood', 170, 80, 60, 16]],
  'oil on water': [['fill', 'water', 0, 0, 400, 60], ['fill', 'oil', 0, 60, 400, 90]],
  beach: [['fill', 'sand', 0, 0, 160, 70], ['fill', 'water', 160, 0, 400, 50]],
  'sand under water': [['fill', 'sand', 0, 0, 400, 30], ['fill', 'water', 0, 30, 400, 120]],
  tankfield: TANKFIELD,
  duel: DUEL,
  // A layout in metres (data/layouts/platforms.toml, pixel-game-4#224): ground and floating platforms that drop
  // what a cut leaves without a hold.
  platforms: [['layout', 'platforms']],
  machineyard: MACHINEYARD,
  sandbed: SANDBED,
};

// jp_scene::layout::LAYOUTS in order, for the CPU path's jp_layout, which takes an index.
export const LAYOUTS = ['platforms'];

// Applies start `name` to the scene: `id(name)` is a material's id, or 0 if the table has none; `fill` and `body` take
// world pixels, y up, ends exclusive. At density d the box is d pixels for each of these, walls included (scenes.rs
// sandbox_density). Unknown materials are skipped. `tank(x, y, facing)`, where given, puts a vehicle down.
// `layout(name)` lays a layout, which fits itself to the box.
export function apply(name, id, fill, body, d = 1, tank = null, paddle = null, layout = () => {}) {
  for (const [kind, mat, ...at] of STARTS[name] ?? []) {
    // ['paddle', material, x, y, w, h, stroke, period_s]: a driven body, the GPU path's only; the period is seconds.
    if (kind === 'paddle') { const m = id(mat); if (m && paddle) paddle(m, WALL * d + at[0] * d, WALL * d + at[1] * d, at[2] * d, at[3] * d, at[4] * d, at[5]); continue; }
    if (kind === 'tank' || kind === 'turret' || kind === 'machine') { if (tank) tank(WALL * d + at[0] * d, WALL * d + at[1] * d, at[2], kind, mat); continue; }
    if (kind === 'layout') { layout(mat); continue; }
    const m = id(mat);
    if (!m) continue;
    const [x, y, a, b] = at.map((v) => v * d), w = WALL * d;
    if (kind === 'fill') fill(m, w + x, w + y, w + a, w + b);
    else body(m, w + x, w + y, a, b);
  }
}
