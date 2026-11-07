# One weapons system with mounts (pixel-game-4#243)

Branch `mounts`. Robin: *"this needs to use a systemwide weapons system but which can be tailored to e.g. fire from each
tank independently"*; then *"ultimately will have lots of independent systems, enemies etc ... for 'cursor aiming' -
let's remove that entirely. instead it'll always be one of the vehicles or e.g. a gun placed somewhere on a turret"*.

https://pixel-game-4.projects.localhost/b/mounts/?scale=10&start=tankfield

## Design

- **Host**: a body with a gun station (jp-bodies `Vehicle`): the tank (vehicle.rs) and the placed turret (turret.rs).
  Each has a `Lay`: elevation limits, slew rate, where the bore runs on the gun body, and an aim point. The same law
  lays both (`elevation_to`, then a slew of at most rate x dt toward it, `drive_vehicles`).
- **Loadout**: data/mounts.toml, per host kind, rows of data/guns.toml (or "laser"), each with a magazine and reload.
- **Shot**: `Play::host_fire(bodies, s, host, row)` (jp-play mounts.rs) flies the row from the host's muzzle along its
  bore and gives the host's gun back the vector sum of m v of every round and grenade that left (`recoil_ns`).
- **Mount** (public/viewer/mount.js): per host, per weapon, the trigger (click one, hold at the row's rate),
  reload and magazine timers and the selected row. Takes commands only: aim(x, y), lay(rate), trigger(on), select(i).
- **Controller**: the player is one (control.js): pointer is the driven host's aim point, click/hold fires, Q/E or
  digits select, up/down lay, pad RT fires, RB/LB cycle, right stick lays. Nothing in a mount reads input.
- **Front end**: guns.js keeps the effects (flight drawing, tiles, laser beam); the cursor-as-muzzle tool goes.

## Status

- Done (f1a5b2f): the Rust side. Lay, `elevation_to`, turret.rs, mounts.toml, `host_fire`, the coax row (`unscaled`),
  GpuView `turret(x, y, facing)`, `aim_at(id, x, y)` (NaN clears), `vehicle_fire(id, row)`, `loadout(id)`;
  `vehicles()` lists muzzle, bore, wanted, limits, target, hull velocity. `tank_fire` removed.
- Done (bdbec6e, 8f3c2cc): mount.js; control.js as hosts plus the player controller (sight, weapon panel,
  `jpControl.mounts/mount/turret/trigger/pick`); guns.js front end only; viewer.js gun tool is the turret tool, mounts
  step in gpuFrame; gamepad.js RT held, RB/LB; starts.js `turret` rows (tankfield 209, x1 `turret` start).
- Done (d902cf4): built wasm. (0e81003): tools/mount-check.mjs, pad-check and tank-check ported.
- ADR 0104 written.
- Verified (b6cefe1 and the tank-check fix after): gate green (242 passed, 0 failed, 5 ignored); published to
  /b/mounts/, wasm cmp same; mount-check 23/23 PASS, tank-check 19/19, pad-check 87 ok 0 MISS, viewer-check rc 0 at
  /b/mounts/ and ?scale=10&start=tankfield. Stills: /tmp/mounts-stills/ (tank1-aimed, tank1-fired, turret1-driven).
- Seen in the stills, not fixed: the tankfield turret's stand leans about 20 degrees (it lands on the grade's edge at
  x 209); the hose cursor's drop icon still draws over the aim ring while driving; the weapon panel sits under the
  host.
- Not ported (fail at `jpGuns.pick`): guns-r6, guns-probe, guns-pile, guns-mass, guns-speed, guns-stills, strip,
  debris-check, objects-record. ADR 0104 says how.

## Loadout and sources

data/mounts.toml carries the sources. Tank: main gun = rifle row (120 mm APFSDS at x10), magazine 1, reload 3 s;
coax MG = new `coax` row, 7.62x51 M80 9.5 g at 840 m/s, 20 Hz, fed. Turret: rifle, pistol, shotgun, laser, launcher,
rpg, fed (every row the cursor tool fired). Turret body: TURRET in turret.rs, all ESTIMATE or game choice, labelled.

## Follow-ups after review (6 Nov, Robin's approval to merge once done)

1. Done: master merged (wasm conflicts only, taken from mounts, rebuilt at step 7).
2. Done: main-gun reload 3 s, game choice in data/mounts.toml; mount-check expects 3 s.
3. Done: turret stand is a fixed body (turret.rs), recoil goes through the joint into the world; tankfield turret at x 184 on the flat top (34 high).
4. Done: rpg and launcher `unscaled` in guns.toml, labels/at rows dropped, sources checked (Wikipedia 40x46 mm and RPG-7), unit tests.
5. Done, signed off at f68454f (gate 244 passed; mount-check, tank-check three in a row; pad-check three in a row at the default start; viewer-check). Nine checks now fire through tools/mounted.mjs (`mountAt`, `fire`, `hold`, `senseOn`): a turret is placed with its muzzle where the old cursor's was, picked, laid and triggered through `jpControl`. What the harness had to do that the plan did not foresee:
   - Steeper than -10 degrees (guns-r6 water and sand wall, guns-probe default 30 below, debris-check, guns-stills): the test range's mount, `range` host in data/mounts.toml (-90 to 170), `jpControl.turret(x, y, facing, take, true)`; the game turret's limits are untouched.
   - The barrel is a body that meets ground, so straight down needs no slab under it: the slab the engine needs to place the stand is cleared again (only the cells that were empty), the stand being fixed.
   - The gun sags under its own weight, 1.82 degrees at level times the cosine of the elevation (pixel-game-4#257, a motor stiffness that cannot hold the barrel; the game is unchanged), so the bore is laid closed-loop until it is within 0.3 degrees and still.
   - The loose-matter copy (`view.copy()`) is only sensed while a host is driven, so checks that read the pile first call `senseOn`.
   - The stand puts a muzzle at least about 30 px above the floor and 78 px in from the left edge; guns-mass and guns-pile aim from the lowest the stand goes at the point the level line struck (`aimAt`).
   Results against master (baseline in /tmp/mounts-baseline, branch in /tmp/mounts-branch):
   - guns-probe: same crater and splash within noise. guns-mass: identical (30 rounds, 0 broke, 0 struck, count unchanged). guns-stills, strip, debris-check: run.
   - objects-record: was timing out in `healthy()` before any mount code. Cause: the viewer ticks the weapons (`guns.tick`, which calls `fly`) only while a host is driven, a mount busy or something in flight, so the quiet frames the rig counts never arrived with no turret placed. Fixed in the harness (quiet frames counted with the turret placed). Now 360 rows, cost in line with master (quiet fly 0.020 ms against 0.019, active 0.036 against 0.040).
   - guns-speed: not a mount effect. Master fired from the same muzzle point (x 78: the original tool with the cursor at 0.1912 of the canvas) gives px per tick 329 / 326.5 / 326.5 / 79.39 / 133.96, identical to the branch's. The fall from 387 was the muzzle starting 58 px further in.
   - guns-pile: noise on the pile, not the line or the mount. Master with the branch's line (muzzle 59 px left of the flank and 5.3 px up, aimed 3 degrees down at the flank): 0.9 / 1.2 / 0.1 percent on its usual pile (10,336 particles) and 0.6 / 0.5 / 0.0 on the other it produces (10,312). Master with the old level line, rerun twice: 1.4 / 1.4 on the 10,336 pile and 0.2 / 0.4 on the 10,312 pile. The branch gave 0.2 to 1.3 percent over four runs. The share depends on which of two pile layouts the pour settles into.
   - guns-r6: the geometry, not the mount. The branch's muzzle sits at (264, 74.67), the cursor's was (264, 75). Master fired from y 75 gives rifle 22 bubbles however long it waits (1.3 s and 6 s tried); master from y 74.67 gives 41; the branch's own view.fire from y 74.67 gives 30, from y 75 or 74.5 gives 22. A third of a pixel in the start height moves the count; its conditions (no refusals, bubbles in the water, no runaway) pass.
   - Not changed: no band, ceiling or mass.
6. Done: the hose cursor's drop icon is hidden while driving a host; the weapon panel sits at a fixed bottom-left corner.
7. Done: gate green (243 passed, 0 failed, 5 ignored), build-web, wasm committed and published (`tools/branch-viewers.sh mounts`, cmp identical); viewer-check, pad-check (87 ok), mount-check pass at /b/mounts/.

Sign-off note: pad-check is 87 ok three runs in three at the default start of /b/mounts/. At `?scale=10&start=tankfield` it is 86 ok and one MISS, 'RT pours with the circle on the floor' (3 of 3): that start's floor is solid to about 34 px, so a pour at y 0 lands inside ground and adds no particles. The check is for a flat start; not a mount effect.

Found at step 7: tank-check failed about one run in two on the branch (master: 19 ok three runs in three) with a wasm "unreachable". The GPU build had no panic hook, so it now logs `rust panic: ...` to the console (`CONSOLE=1 node tools/tank-check.mjs <url>` prints it). The panic was rapier2d 0.35.3 `dynamics/ccd/sweeps.rs:601` "No element at index": the CCD solver's cached list of fixed colliders held a removed handle. Rapier rebuilds that list only in a step where a fast body is active, so ground colliders removed (a round carving the terrain) while none was leaves dead handles for the next fast body. `Bodies::step` now replaces the `CCDSolver` whenever the collider count or the ground revision changed (crates/bodies/src/lib.rs). A unit test did not reproduce it (a new body marks the scene changed), so it is verified in the browser only.
