# 0104 Weapon mounts: hosts, loadouts and controllers; the cursor gun retired

2026-11-06, mounts, pixel-game-4#243. Replaces the cursor-as-muzzle weapons tool (#110) and the tank's own fire
(#223 `tank_fire`).

Robin: "aiming with cursor isn't working and it's like it only fires one bullet. Remember this needs to use a
systemwide weapons system but which can be tailored to e.g. fire from each tank independently, not just a fudge that
sort of overlays on the tank." Then: "ultimately will have lots of independent systems, enemies etc eventually
probably so need an independent e.g. firing, aiming system etc. also for 'cursor aiming' - let's remove that
entirely. instead it'll always be one of the vehicles or e.g. a gun placed somewhere on a turret etc".

## Decision

Four parts, each knowing nothing of the one above it.

- **Host** (jp-bodies): a body with a gun station, a `Vehicle` with a `Lay`: elevation limits, slew rate, the bore's
  place on the gun body, an aim point. Two kinds: the tank (vehicle.rs, MBT) and the placed turret (turret.rs,
  TURRET: a stand and a gun on a revolute motor, mass exact from the slices, scaled by k: lengths k, masses k^3, rate
  1/sqrt(k)). One law lays both: `elevation_to` (the angle to the point in the hull's frame, wrapped, clamped to the
  nearer limit), then at most rate x dt a tick toward it, `drive_vehicles`. A nonzero manual lay rate drops the aim
  point.
- **Shot** (jp-play mounts.rs): `Play::host_fire(bodies, s, host, row)` flies a gun row from the host's muzzle along
  its bore as any shot, and the host's gun takes back the vector sum of m v of every round and grenade that left
  (`Bodies::recoil_ns`, the share of the slice the gun carries). Tested: per row, each host's momentum changes by
  -share x shot to 1e-4, the other host's exactly not at all, units exact, the total held over ten steps to 1e-3.
- **Loadout** (data/mounts.toml): per host kind, rows of data/guns.toml (or "laser") with magazine and reload,
  sourced. Tank: main gun = rifle row (120 mm APFSDS at x10), magazine 1, 3 s; coax MG = new `coax` row, 7.62x51
  M80, `unscaled` (it keeps its real numbers at every world scale). Turret: every row the old tool fired, fed.
- **Mount** (public/viewer/mount.js): per host, per weapon, the trigger (a press fires one, held past 0.25 s at the
  row's rate, the next due a period after the last was due so a slow frame banks no burst), reload, magazine and the
  selected weapon. It takes commands only: `aim(x, y)`, `trigger(on)`, `select(i)`, `cycle(d)`; it reads no input.
  Every host's mount steps every engine tick, driven or not.
- **Controller** (public/viewer/control.js): the player is one. Driven, the pointer is the host's aim point, click
  and hold the trigger, space or F as the click, Q and E or digits the weapon, up and down lay by rate, pad RT held
  fires, RB and LB pick, right stick lays, C or pad Y the next host. A sight (bore line, dashed line to the aim
  point, ring) and a panel of the host's weapons with their reload follow the host. A machine controller (an enemy)
  would call the same four commands.

The weapons tool's mode id `gun` stays (prefs, cursor, pad mode lists) but is now the turret tool: a click puts a
turret on what is under the pointer, facing the box's middle, and the player takes it. guns.js is the front end only:
rounds in flight, flashes and sparks, the laser beam.

## Retired, and why

- The cursor as a muzzle, its palette of six guns, its arrow and its hose-direction aim: Robin's call above.
- `GpuView::tank_fire`: `vehicle_fire(id, row)` fires any row from any host.
- Checks that drove the old tool through `jpGuns.press/pick/point/aim` and the palette: guns-r6, guns-probe,
  guns-pile, guns-mass, guns-speed, guns-stills, strip, debris-check, objects-record. All nine are ported to
  tools/mounted.mjs (`mountAt` places a turret with its muzzle where the cursor's was and lays it, closed-loop on the
  bore; `fire` triggers through the mount; `senseOn` keeps the particle copy fresh). Each placed turret is the game
  turret (`jpControl.turret(x, y, facing, true)`), except where a check fired steeper than -10 degrees: those take the
  test-only `range` host, whose lay limits are -90 to 170 (data/mounts.toml). The engine laws they measured (mass,
  speed, piles, debris) are unchanged by this branch: `fire` is the same call underneath. Where a number moved it is
  the muzzle, not the law: the stand holds a muzzle at least about 30 px above the floor and 78 px in from the left
  edge, so the shot starts higher and later than the cursor's did (guns-speed, guns-pile, guns-r6 note this in
  docs/plans/mounts.md step 5). objects-record counts its quiet frames with the turret placed, because the viewer
  ticks the weapons only while a host is driven, a mount busy or something in flight.
- Ported: pad-check (turret: RT held, RB/LB, right stick, laser, launcher, RPG), tank-check (space fires through the
  mount). New: tools/mount-check.mjs.

## Known limits

- All mounts share one laser beam (guns.js holds one `Laser`); two hosts beaming at once would fight over it.
- The beam carries no recoil (it launches no mass).
- Rounds do not inherit the muzzle's velocity (a tank at 10 m/s against a 2,850 m/s round, under 1%).
- The 3 s main-gun reload is a game choice (Robin: "3s is fine for sim"); the real 120 mm loader is about 3 to 4 s, from memory.
- Trigger, reload and magazine live in the page; a case harness or server-side enemy needs them in Rust
  (mounts.rs POTENTIAL).
- The turret's gun sags under its own weight on its elevation motor: 1.8 degrees at level, falling with the cosine of the
  elevation, so the bore is below the ordered elevation (pixel-game-4#257). The check harness lays the bore closed-loop.
