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
// The stand stands on a slab of concrete painted under it, so a muzzle in open air still has ground to be bolted to.

// The turret's drawing (turret.rs, metres at x1; the world pixel is 1.5 cm times the scale, so in pixels it is the same
// at every scale): the trunnion 0.46 m above the stand's foot, the barrel 0.75 m along the bore from it.
export const TRUNNION_PX = 0.46 / 0.015;
export const BARREL_PX = 0.75 / 0.015;
export const ELEV_MIN = -10;
export const ELEV_MAX = 170;
export const RANGE_MIN = -90;

// Places a turret with its muzzle at (x, y) bearing `deg`, picks `gun`, lays it and waits for the bore. Returns
// { key, x, y, deg, muzzle, bore, err } where `muzzle` is where the engine says it is and `err` its distance from (x, y).
export async function mountAt(page, { x, y, deg, gun = 'rifle', tol = 0.3, slab = true }) {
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
    if (slab) {
      const v = globalThis.jpGuns.view, id = JSON.parse(v.materials()).find((m) => m.name === 'concrete').id;
      v.paint(id, bx - 24, foot - 8, bx + 24, foot);
    }
    const key = globalThis.jpControl.turret(bx, foot, facing, true, range);
    return { key, bx, foot };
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
    const a = (deg * Math.PI) / 180, m = globalThis.jpControl.mount(key);
    const row = () => globalThis.jpControl.mounts().find((r) => String(r.key) === String(key)).row;
    const r0 = row();
    const tx = r0.muzzle[0] - BARREL_PX * Math.cos((r0.bore * Math.PI) / 180), ty = r0.muzzle[1] - BARREL_PX * Math.sin((r0.bore * Math.PI) / 180);
    m.aim(tx + 4000 * Math.cos(a), ty + 4000 * Math.sin(a));
    const t0 = performance.now();
    let r = row();
    while (performance.now() - t0 < 6000) {
      r = row();
      if (Math.abs((((r.bore - deg + 540) % 360) + 360) % 360 - 180) < tol) break;
      await new Promise((res) => setTimeout(res, 30));
    }
    return { bore: r.bore, muzzle: r.muzzle, err: Math.hypot(r.muzzle[0] - x, r.muzzle[1] - y), waited: performance.now() - t0 };
  }, { key: placed.key, deg, x, y, tol, BARREL_PX });
  if (Math.abs((((lay.bore - deg + 540) % 360) + 360) % 360 - 180) >= tol) throw new Error(`bore ${lay.bore} did not reach ${deg}`);
  return { key: placed.key, x, y, deg, gun, range, ...lay };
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
