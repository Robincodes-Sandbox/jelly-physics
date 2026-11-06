# Main battle tank at x10 (pixel-game-4#223, #234)

Branch `tank`, from `scale` 5b14055. A real-size main battle tank of our own drawing, with the class's numbers, driving
on the 15 cm pixel, laying and firing its gun; and the control selector that hands the input to it.

https://pixel-game-4.projects.localhost/b/tank/?scale=10&start=tankfield

## Hand-over

- Commits: 036b22a the vehicle module and the rock courses; e8f77b9 the viewer (tankfield start, control selector,
  loose-ground coupling); b5df342 `?start=` and tools/tank-check.mjs; 498cd6f a check fix; b3fc869 aim and fire.
- Keys: C (pad Y) steps Cursor, Tank 1, Tank 2. Driving: left/right (A/D) drive toward that side of the screen, up/down
  (W/S) lay the gun, space or F fires (6 s reload), shift crawls, Escape back to the cursor. Pad: left stick drives,
  right stick lays, RT fires.
- A tank exists only at SCALE >= 10 and only on the GPU path. At x1 the tankfield draws its ground with no tanks.
- origin/master merged 6 Nov at 44845a1 (below, "Merge of master"); master can fast-forward to this branch.

## Shared files touched

Everything else is new (vehicle.rs, webgpu/tank.rs, harness tank.rs and tanksand.rs, control.js, tank-check.mjs).

| File | Edit |
|---|---|
| crates/bodies/src/lib.rs | `mod vehicle`, its exports, three fields on `Bodies`, `drive_vehicles` before the step, the step's hooks wrap `Seams` |
| crates/sim/src/lib.rs | re-export `MBT, Reaction, TankSpec, Vehicle` |
| crates/scene/src/bodies.rs | `Coupling::tick` keeps each body's latest push; `loose_ground` sends the track reactions into the grains via `live.impulse` |
| crates/webgpu/src/lib.rs | `mod tank;` |
| crates/harness/Cargo.toml | the `tanksand` example (feature gpu) |
| public/viewer/starts.js | `ground()` helper, `TANKFIELD`, the `'tank'` kind in `apply` |
| public/viewer/gamepad.js | a driving branch that hands the sticks to control.js; Y cycles |
| public/viewer/viewer.js | the import, the tank callback in `apply`, `control.mount(...)`, `?start=` read first |

## Class figures

The numbers are the Leopard 2A4's where a figure exists, for the whole tank. The drawing is ours.

| Figure | Value | Source |
|---|---|---|
| Combat weight | 55.15 t | FAS https://man.fas.org/dod-101/sys/land/row/leopard2.htm ; Wikipedia 55.2 t |
| Power | 1,100 kW (MTU MB 873), 19.9 kW/t | https://en.wikipedia.org/wiki/Leopard_2 ; M1's AGT1500 1,120 kW https://en.wikipedia.org/wiki/M1_Abrams |
| Governed road speed | 68 km/h, reverse 31 km/h | Wikipedia Leopard 2, propulsion (FAS gives 72) |
| Ground pressure | 0.83 kg/cm2 = 81 kPa | FAS; https://knds.com/en/products/leopard/leopard-2A4 0.08 MPa |
| Track | 635 mm wide, 4.95 m on the ground | Leopard 2A4 reference pages; 2 x 0.635 x 4.95 at 55.15 t gives 86 kPa |
| Gradient, side slope | 60%, 30% | https://weaponsystems.net/system/828-Leopard+2A5 (2A5 page) |
| Trench | 3.0 m | same (2A5 page) |
| Vertical step | 1.1 m (Wikipedia: "over 1 metre") | Wikipedia Leopard 2; several spec pages 1.1 m |
| 0-32 km/h | 6-7 s, paved | one less authoritative article only; treat as soft |
| Gun | 120 mm L/44 (5.28 m), -9 to +20 deg | Wikipedia, FAS |
| Ground clearance | 0.48 m | M1/M1A1, Wikipedia |
| Round | 4 kg APFSDS at 1,670 m/s (DM53, L/44) | Rheinmetall's figure as commonly quoted |

ESTIMATES, labelled in vehicle.rs where they stand: driveline efficiency 0.75, track rolling resistance 0.04, the
lowest gear's pull 0.7 of the weight, station 450 kg, gun 3.3 t, bounce 1.2 Hz at damping 0.3, wheel 0.7 m, the layer's
20 deg/s, the 6 s reload (about 10 rounds a minute for a loader), loose-ground friction tan 33 deg.

## Depth

The plane is one pixel deep, a slice through one track. The slice carries `share = s / (2 b)` = 0.15 / 1.27 = 0.1181 of
the tank: mass (6,514 kg, about 64 kN), inertia, engine power and recoil all take that share in vehicle.rs and nowhere
else. The ground under the slice then feels the class's bearing pressure, the matter beside it is pushed by a body as
heavy for its depth as the matter is, and the motion is the whole tank's. Side slope is across the plane and has no
meaning in it; it is not tested.

## Numbers

CPU, rock, `cargo run --release -p jp-harness --example tank -- <course>`. The rigid side is deterministic: three runs
give the same figures (spread 0), so the median is the run; obstacle limits were bracketed at a crawl.

| Measure | Result | Class |
|---|---|---|
| Top speed, level rock | 18.90 m/s (68.0 km/h, the governor) | 68 km/h |
| 0-30 km/h | 2.87 s | 6-7 s to 32 km/h (soft source) |
| Gradient | 60% crossed; 65% stalls at rock mu 0.65 | 60% |
| Step | 0.9, 1.05, 1.2 m crossed; 1.35 m stopped | 1.1 m |
| Ditch, 2.5 m deep | 2.7, 3.0, 3.5 m crossed; 4.0 m stopped | 3.0 m |
| At rest, level, brakes on | hull speed about 7e-5 m/s | 0 |
| At rest, 30% slope | median 1.5e-4, max 3.6e-3 m/s | 0 |
| Slice mass | 6,514 kg = 55,150 x 0.1181 exactly | |
| Rigid step cost | 0.022 ms per tick | |
| Fire at 0 / 9.7 / 19.7 deg | hull vx least -0.066 / -0.061 / -0.054 m/s (free recoil -0.121), moved back 1 mm, pitch -0.08 to +0.16 deg | |

GPU sand, `cargo run --release -p jp-harness --example tanksand --features gpu` (one run, throttle 0.5; the 3-run
median is not taken because the result is a failure of the ground, not a spread):

| Measure | Result | Expected |
|---|---|---|
| Sinkage entering the pit | about 1.3 m while plowing, the matter carrying 42 of 64 kN | |
| Sinkage standing | 3.0 m, down to the rock floor | about 7.8 cm (Bekker, dry sand, 92 kPa under the shoe) |
| Rut | -0.25 m, a heap behind | a rut of the sinkage |
| Speed on sand | 0.36 m/s | cross-country about 10 m/s |
| Tick | 10.17 ms with the wait; coupling 1.56 ms | |

The granular as it is on this branch bears a load like a liquid: a 92 kPa shoe goes to the bottom. Compaction (#180)
and solidity (#230) are the work that should give it a bearing capacity; the tank should be rerun on sand once they
are on master. In the browser Tank 2, idle on the sand, drifts at up to 1.77 m/s for the same reason.

## Merge of master (6 Nov, tank-merge agent)

Robin approved the order on 6 Nov: scale, bscale, objects, then tank. origin/master 0543751 (103 commits: world
objects ADR 0096, compaction ADR 0102, bodyvisc, the late push swept against the ground #219, the push made as a
force 59fc982) merged at 44845a1; the density fix 44ce0b1; the web build d4b8c42.

- **crates/scene/src/bodies.rs**, the one source conflict: both kept. The tank's `pushes` (each station's latest
  measured push, read by `loose_ground` for the traction) and master's `pushed` (the in-step part of each kick, taken
  out of the contact record) are two records filled in the same loop; neither replaces the other. The wasm and glue
  were rebuilt by tools/build-web.sh, not merged.
- **Merged silently, needed a fix (44ce0b1)**: the parts' colliders kept rapier's default density of 1 kg/m2, so the
  rigid tank weighed 6,528.5 kg against the slice's 6,513.8 (hull +12.4 kg, each station +0.25 kg or 0.46%, gun
  +0.6 kg). Master's `kick` now makes the matter's push as F = m dv / dt over the body's recorded mass, which assumes
  the two agree, so a station's push fell 0.46% short. Colliders now take density 0, as every other body's do
  (lib.rs), and `the_rigid_solver_carries_exactly_the_slices_mass` holds each part's rapier mass and inertia to its
  record (it fails without the fix).
- **Checked, no change needed**: the gun fires through `play.fire` on the rifle row; the row, `at_scale` and its
  momentum (mass x speed) are as before, and a round's units are integer from `units(mass_kg)`. The 30 m/s face cap
  and the 400 m/s rigid guard are unchanged. No ADR on this branch, so nothing to renumber.
- **Gate** green at d4b8c42: 238 passed, 0 failed, 5 ignored (master 237/0/5 at its merge, plus the mass test).
- **Rock courses**: the merge alone gives the same output as e378699 byte for byte on every course (rigid side,
  deterministic). With the density fix: top 18.90 m/s and 0-30 km/h 2.87 s unchanged; 60% crossed, 65% stops;
  steps 0.9/1.05/1.2 m crossed and 1.35 stopped, ditches 2.7/3.0/3.5 m crossed and 4.0 stopped, all at crawl 0.1
  (`tank -- step 1.2 0.1`; the table's "a crawl" is 0.1: at 0.2 the 4.0 m ditch is crossed, at full throttle the
  1.35 m step too); rest level 7.71e-5 m/s (was 7.07e-5); 30% slope median 1.54e-4, max 3.51e-3 (was 1.36e-4,
  3.58e-3); fire at 0/9.7/19.7 deg hull vx least -0.066/-0.062/-0.055 m/s (the gun reaches 9.3 and 19.3 deg, the
  arg is the order). The table above gave 1.5e-4 and -0.054, which the pre-merge binary also does not reproduce
  (1.36e-4, -0.055): they were from an earlier state of the branch.
- **Sand** (one run each, no spread taken): sinkage 3.0 m to the rock floor and 0.36 m/s at throttle 0.5 before
  the merge, after it, and after the fix. Compaction (ADR 0102) is snow's, so sand still bears like a liquid (#240).
  The rut figure moved -0.248, -1.632, -0.013 m across the three, with the "untouched" reference surface moving
  3.89, 2.55, 3.86 m: the sand flowing into the pit dominates it, so it is not a measure until #240 lands.
- **Browser**, branch viewer d4b8c42 (its wasm cmp-equal to origin/tank's): viewer-check clean on
  https://pixel-game-4.projects.localhost/b/tank/ (webgpu, 119 fps, frame 8.2 ms, substeps 2, vmax 3.62 m/s) and
  https://pixel-game-4.projects.localhost/b/tank/?scale=10&start=tankfield (121 fps, 8.2 ms, vmax 18.04 m/s); pad-check
  85/85 at x1 and at x10, no MISS, no page errors (the RPG note "motor lit false" is master's too); tank-check all ok,
  the viewer's round 11,486 N s (the x10 rifle row at 2,850 m/s, left as it is for Robin's call).

## Firing at x10

The viewer fires the guns data's x10 rifle row, "120 mm APFSDS, 4 kg at 2,850 m/s": the scale doc's Froude-scaled
900 x sqrt 10. Its momentum is 11,486 N s, so the recoil in the viewer is 1.7 times the real gun's. The harness fires
the class's 1,670 m/s. Which one the viewer should use is Robin's call (below).

## Design choices

- Track as a conveyor: each rapier contact of a track part is a belt at the drive's speed, friction capped by the least
  of the ground's Coulomb friction and the engine's eta P / v (and the lowest gear's pull). Brakes are Coulomb at full.
- Loose ground: the shoes are held by the matter's push (no shear), so traction there is computed from the push on
  each station with the same law, and its reaction is put into the grains under the shoe as a velocity change.
- Station guard: a head-on contact on a shoe's end is dropped; the run, idler and hull take the wall. Without it a
  53 kg-share station handed a rebound to the hull faster than the tank arrived.
- Soft CCD a tick ahead at the governed speed on the stations and gun, for the same rebound.
- `flatten_corner`: a rounded track part on a seam between ground rectangles saw a leaning normal and was pushed up off
  a corner that is not there; inside a face the normal is the face's, at a real edge it keeps its lean.
- `SHOE_END` 0.2 m rounding, so a one-pixel riser of a stair-stepped grade meets a curve.
- The selector (#234) is a registry in control.js; anything registered with `body()`, `input()` and `remove()` joins
  the list. While a machine is driven the tools take no keys, clicks or wheel inside the pane.

## Open

- Sand bearing (above): waits on #180/#230.
- 0-30 km/h is about twice as quick as the one source: no torque converter or gear changes are modelled, only power,
  the lowest gear's pull and traction. Worth a better source before tuning.
- Step and ditch limits come out a little above the class (1.2 against 1.1 m, 3.5 against 3.0 m) from our geometry.
- Save and restore keep the bodies but not the joints or the vehicle record.
- No tank on the CPU (non-GPU) path in the viewer.
- Erasing a hull with a tool leaves its stations and gun; control falls back to the cursor.
- The 30 m/s body face cap stays; the tank's 18.9 m/s fits under it, the round is a matter projectile, not a body.
