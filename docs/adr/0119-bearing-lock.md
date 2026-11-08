# 0119 The bearing lock: sand under a footing holds as ground while its capacity does

2026-11-08, footing, pixel-game-4#240, #258 (plan `docs/plans/footing.md`). Builds on ADR 0038 (grain friction), ADR
0042 (the coupled pressure solve) and ADR 0107 (the toy scale).

A tank parked on sand sank through it: the projection holds a body on grains with pressure alone, so a heavy body on a
granular bed behaves as on a liquid. Real sand under a footing carries it while the load stays within Terzaghi's
bearing capacity.

## Decision

- **`matter.bearing_lock`** (off by default) and **`matter.body_load`**. ground.rs writes each cell's body mass per
  area; friction.wgsl `column` carries a body's weight down through the cells it stands on. lock.wgsl marks the
  footing's columns, gates each by Terzaghi's strip capacity against that load, locks its slow cells (faces at most
  FREE = 0.5 m/s before the projection) and holds the faces between locked and unlocked cells. Held faces read as
  solid with the pressure anchor in the projection and are skipped by the gradient.
- **The tank stands on a footprint** (footprint.rs): the track's bottom run drawn into the hull's mask along the shoe
  line, with no collider. The matter sees the hull as the whole tank (`Bodies::matter_mass`), and its push moves every
  part alike (`parts_push`). The tank's pose hash is unchanged by the strip (machine_tests.rs `TANK_POSE_HASH`).
- **Under the lock the earth takes the tracks' shear.** `loose_ground` in crates/scene/src/bodies.rs no longer puts the
  traction's reaction into held sand. Before this, the reaction kicked the held layer past FREE, the tank dug itself
  in, and at x10 it dashed off at 5 m/s on entry.
- **Tried and dropped:** splitting each footing's locked block into two sealed pockets. It made no difference to the
  rocking.

## Status

The lock stays off by default. A body on grains has no moment resistance (pixel-game-4#313: friction.wgsl `faces`
gives faces at a body mobility 0, so the grains' shear never reaches it). An eccentric load turns a plate about
420 mrad in 8 s with or without the lock, and the parked tank pitches up and creeps 1.5 mm/s at x2.5. The default flip
waits on #313.

## Numbers (tanksand_footing, throttle 0.5)

| | parked 20 s | driving 10 s, before | driving 10 s, after |
|---|---|---|---|
| x2.5 | 3.1 cm, 1.5 mm/s | 17 cm, 0.21 m/s | 1.0-2.8 cm, 0.1-0.75 m/s |
| x10 | 2.4 cm, 1.9 mm/s | 26 cm, 0.32 m/s, 5 m/s dash | 3.8 cm, 7.6 m/s |
