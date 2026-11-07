// A shared harness for the gun checks (pixel-game-4#243, ADR 0104): the cursor tool they once drove (`jpGuns.pick`,
// `press`, `shoot`) is gone, so a check now puts a placed turret where the old muzzle was, lays it, and fires its
// mount through the controller's commands (`jpControl.turret/pick/trigger/mount().aim`), as the player or a machine would.
//
//   const m = await mountAt(page, { x, y, deg, gun });  // a turret whose muzzle is at world pixel (x, y), bore deg
//   await fire(page, m, { shots: 1 });                  // trigger presses, each after the weapon's own wait
//   await hold(page, m, ms);                            // trigger held
//
// World pixels, y up, deg from +x anticlockwise (the old pad `aim` less 90). The game turret lays down to 10 degrees below
// its horizon (turret.rs; its limits are not changed). A shot steeper than that (the old tool fired at any angle) is
// taken by the test range's mount, the same stand with the lay limits of its own data/mounts.toml row, down to straight
// down; the checks that need it say so in their output (a `Range` host, not `Turret`).
// The stand is placed on a slab of concrete painted under it (the engine stands a turret on ground), a muzzle in open air
// having none; the slab is cleared again once it stands, since the stand is a fixed body and a bore laid steeply
// down would otherwise run into it.

// The turret's drawing (turret.rs, metres at x1; the world pixel is 1.5 cm times the scale, so in pixels it is the same
// at every scale): the trunnion 0.46 m above the stand's foot, the barrel 0.75 m along the bore from it.
export const TRUNNION_PX = 0.46 / 0.015;
export const BARREL_PX = 0.75 / 0.015;
export const ELEV_MIN = -10;
export const ELEV_MAX = 170;
export const RANGE_MIN = -90;

// The viewer senses the loose matter (the particle copy, `view.copy()`) only while a host is driven, a mount is busy or
// something flies. A check that reads the pile before it has a turret turns the sensing on as the viewer does each
// frame (`view.sense()`); once a turret is driven the viewer's own calls take over.
export function senseOn(page) {
  return page.evaluate(() => { globalThis.__sense ??= setInterval(() => globalThis.jpGuns.view.sense(), 16); });
}

// Places a turret with its muzzle at (x, y) bearing `deg`, picks `gun`, lays it and waits for the bore. Returns
// { key, x, y, deg, muzzle, bore, err } where `muzzle` is where the engine says it is and `err` its distance from (x, y).
//
// `aimAt: [tx, ty]` for a muzzle the stand cannot reach (it stands its own 30 px or so above the ground, so a muzzle
// close to the floor is out of reach): the muzzle is the nearest the stand can have to (x, y), and the bore is laid on
// (tx, ty), the point the old line struck, so the shot still goes where the check meant it to. `deg` is ignored.
export async function mountAt(page, { x, y, deg, gun = 'rifle', tol = 0.3, slab = true, aimAt = null }) {
  const want = { x, y };
  if (aimAt) {
    if (![x, y, ...aimAt].every(Number.isFinite)) throw new Error(`no muzzle to place: x ${x} y ${y} aimAt ${aimAt}`);
    const lay = await page.evaluate(({ x, y, aimAt, TRUNNION_PX, BARREL_PX }) => {
      const v = globalThis.jpGuns.view, W = globalThis.jpGuns.w, H = globalThis.jpGuns.ht, [tx, ty] = aimAt;
      const occ = v.occupancy();
      const solid = (cx, cy) => cy >= 0 && cy < H && occ[cy * W + cx] > 0 && occ[cy * W + cx] < 3;
      let a = Math.atan2(ty - y, tx - x);
      const bx = Math.max(28, Math.min(W - 28, Math.round(x - BARREL_PX * Math.cos(a))));
      // The foot the engine will stand it on: where the muzzle wants it, or on the top of the ground there.
      let foot = Math.max(0, Math.round(y - BARREL_PX * Math.sin(a) - TRUNNION_PX));
      while (solid(bx, foot) && foot < H - 1) foot++;
      const tr = [bx, foot + TRUNNION_PX];
      let m = [x, y];
      for (let i = 0; i < 8; i++) {
        m = [tr[0] + BARREL_PX * Math.cos(a), tr[1] + BARREL_PX * Math.sin(a)];
        a = Math.atan2(ty - m[1], tx - m[0]);
      }
      return { x: tr[0] + BARREL_PX * Math.cos(a), y: tr[1] + BARREL_PX * Math.sin(a), deg: (a * 180) / Math.PI };
    }, { x, y, aimAt, TRUNNION_PX, BARREL_PX });
    ({ x, y, deg } = lay);
  }
  if (![x, y, deg].every(Number.isFinite)) throw new Error(`no muzzle to place: x ${x} y ${y} deg ${deg}`);
  // A bore pointing left is a turret facing left; either lays down to ELEV_MIN below its own horizontal.
  deg = ((((deg + 180) % 360) + 360) % 360) - 180;
  const facing = Math.cos((deg * Math.PI) / 180) >= 0 ? 1 : -1;
  const elev = (Math.atan2(Math.sin((deg * Math.PI) / 180), Math.abs(Math.cos((deg * Math.PI) / 180))) * 180) / Math.PI;
  // Steeper than the game turret lays: the test range's mount (its stand, the lay limits of its own mounts.toml row).
  const range = elev < ELEV_MIN;
  if (elev < RANGE_MIN) throw new Error(`the range mount lays ${-RANGE_MIN} degrees below level at most; ${deg} is out of reach`);
  const placed = await page.evaluate(({ x, y, deg, facing, range, slab, TRUNNION_PX, BARREL_PX }) => {
    const a = (deg * Math.PI) / 180;
    // The base's column and the foot row that put the muzzle at (x, y).
    // Held 28 px in from the world's edges so the slab fits; the muzzle is then that much off (reported as `err`).
    const W = globalThis.jpGuns.w;
    const bx = Math.max(28, Math.min(W - 28, Math.round(x - BARREL_PX * Math.cos(a))));
    const foot = Math.round(y - BARREL_PX * Math.sin(a) - TRUNNION_PX);
    // The slab is there for the placing (the engine stands a turret on ground); the stand is a fixed body, so the slab
    // is taken away again, only where it was empty before, because the bore may lie through it (straight down).
    const v = globalThis.jpGuns.view, W2 = globalThis.jpGuns.w, cells = [];
    if (slab) {
      const occ = v.occupancy(), id = JSON.parse(v.materials()).find((m) => m.name === 'concrete').id;
      for (let cx = bx - 24; cx < bx + 24; cx++) for (let cy = foot - 8; cy < foot; cy++) if (cx >= 0 && cx < W2 && cy >= 0 && occ[cy * W2 + cx] === 0) cells.push([cx, cy]);
      v.paint(id, bx - 24, foot - 8, bx + 24, foot);
    }
    const key = globalThis.jpControl.turret(bx, foot, facing, true, range);
    for (const [cx, cy] of cells) v.erase(cx, cy, cx + 1, cy + 1);
    return { key, bx, foot, cleared: cells.length };
  }, { x, y, deg, facing, range, slab, TRUNNION_PX, BARREL_PX });
  if (placed.key < 0) throw new Error(`no turret at column ${placed.bx} foot ${placed.foot}`);
  const sel = await page.evaluate(({ key, gun }) => {
    const m = globalThis.jpControl.mount(key);
    const i = m.weapons.findIndex((w) => w.row === gun || w.name === gun);
    if (i < 0) return -1;
    globalThis.jpControl.pick({ i });
    return i;
  }, { key: placed.key, gun });
  if (sel < 0) throw new Error(`the turret carries no ${gun}`);
  // Lay: the aim point is far along the bore from the trunnion so the parallax is nil.
  const lay = await page.evaluate(async ({ key, deg, x, y, tol, BARREL_PX }) => {
    const m = globalThis.jpControl.mount(key);
    const row = () => globalThis.jpControl.mounts().find((r) => String(r.key) === String(key))?.row ?? null;
    // The row is read once a frame: it is null until the frame after the turret is placed.
    for (let g = 0; g < 200 && !row(); g++) await new Promise((res) => setTimeout(res, 30));
    const r0 = row();
    if (!r0) return { gone: true, keys: globalThis.jpControl.keys(), vehicles: globalThis.jpGuns.view.vehicles().slice(0, 300) };
    const tx = r0.muzzle[0] - BARREL_PX * Math.cos((r0.bore * Math.PI) / 180), ty = r0.muzzle[1] - BARREL_PX * Math.sin((r0.bore * Math.PI) / 180);
    // The gun hangs on its motor and sags a few degrees under its own weight, so the bore is not the elevation ordered:
    // a gunner's correction, the ordered angle moved by what the bore is off by until the bore itself is within `tol` and
    // has stopped moving.
    const off = (b) => (((b - deg + 540) % 360) + 360) % 360 - 180;
    let order = deg;
    const lay = (o) => m.aim(tx + 4000 * Math.cos((o * Math.PI) / 180), ty + 4000 * Math.sin((o * Math.PI) / 180));
    lay(order);
    const t0 = performance.now();
    let r = row(), settled = 0, last = r.bore, since = t0;
    while (performance.now() - t0 < 12000) {
      await new Promise((res) => setTimeout(res, 30));
      r = row();
      const still = Math.abs(r.bore - last) < 0.01;
      last = r.bore;
      if (Math.abs(off(r.bore)) < tol) { if (++settled >= 6 && still) break; continue; }
      settled = 0;
      if (still && performance.now() - since > 200) { order -= off(r.bore); lay(order); since = performance.now(); }
    }
    return { bore: r.bore, muzzle: r.muzzle, err: Math.hypot(r.muzzle[0] - x, r.muzzle[1] - y), waited: performance.now() - t0 };
  }, { key: placed.key, deg, x, y, tol, BARREL_PX });
  if (lay.gone) throw new Error(`the turret is gone before it was laid: ${JSON.stringify(lay)}`);
  if (Math.abs((((lay.bore - deg + 540) % 360) + 360) % 360 - 180) >= tol) throw new Error(`bore ${lay.bore} did not reach ${deg}`);
  return { key: placed.key, x, y, deg, gun, range, ...lay, off: Math.hypot(x - want.x, y - want.y) };
}

// `shots` presses, one at a time, each once the weapon's own reload or rate allows it (never patched), at least `gapMs`
// apart. Returns the shots the mount counted and how long it waited in all.
export async function fire(page, m, { shots = 1, gapMs = 0 } = {}) {
  return page.evaluate(async ({ key, shots, gapMs }) => {
    const mt = globalThis.jpControl.mount(key), w = () => mt.weapon();
    const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
    const before = w().shots;
    let waited = 0, last = -1e9;
    for (let i = 0; i < shots; i++) {
      for (let g = 0; g < 4000 && (mt.wait() > 0 || performance.now() - last < gapMs); g++) { await sleep(10); waited += 10; }
      globalThis.jpControl.trigger('key', true);
      await sleep(40);
      globalThis.jpControl.trigger('key', false);
      last = performance.now();
      // The press lands on the next engine tick.
      for (let g = 0; g < 200 && w().shots === before + i; g++) await sleep(10);
    }
    return { fired: w().shots - before, waitedMs: waited };
  }, { key: m.key, shots, gapMs });
}

// The trigger held `ms` (it fires at the weapon's rate once past the hold delay), then let go. Returns the shot count.
export async function hold(page, m, ms) {
  return page.evaluate(async ({ key, ms }) => {
    const mt = globalThis.jpControl.mount(key), before = mt.weapon().shots;
    globalThis.jpControl.trigger('key', true);
    await new Promise((r) => setTimeout(r, ms));
    globalThis.jpControl.trigger('key', false);
    return { fired: mt.weapon().shots - before };
  }, { key: m.key, ms });
}

// Shots the mounts have fired in all (what `jpGuns.fired` counted).
export const fired = (page) => page.evaluate(() => globalThis.jpControl.mounts().reduce((a, m) => a + m.weapons.reduce((b, w) => b + w.shots, 0), 0));
