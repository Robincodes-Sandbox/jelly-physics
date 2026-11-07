# Weapons hit vehicles (pixel-game-4#248)

Branch `hits`, from master d6ce89c (mounts merged). Robin, 6 Nov: *"let weapons shoot other vehicles too please"*.

## What happens today (from the code, GPU measurement pending)

- A round is marched by `impact::strike_wet` through `Matter::at`. The GPU shell's `World::at`
  (crates/webgpu/src/strike.rs) answers from the ground record and the loose-matter copy only; rigid bodies
  (tank hull, turret, wheels, the placed turret) are not in either. So a round's path through a hull meets
  `Kind::Empty` and the round flies straight through: no momentum to the body, no damage. The same holds for the
  blast rays (`blast::rays`, also `Matter::at`) and the laser march (laser.rs).
- The only round-to-body momentum today is the firing host's recoil (`Bodies::recoil_ns`, mounts.rs), exact.
- To confirm on the GPU: tank-check style run, Tank 1 fires the main gun at Tank 2 parked 40 px away; record Tank 2's
  hull velocity before and after. Expected today: zero change (beyond ground noise).

## Design

One law, no per-weapon cases (Robin, 6 Nov, one physical system).

1. **Rounds meet bodies** (new `crates/play/src/hits.rs`, called from `Flight::step` before `strike_wet`): march the
   round's segment for the tick in half-pixel steps against `Bodies::body_at`. On the first body pixel the round is
   in steel (the slice's material from its mask), decelerated by the same force law as in ground (ADR 0066:
   `sigma = R_t + B v + 1/2 C rho v^2` from the material's props), for each step it is inside. The momentum it loses,
   `dp`, is applied to that body at that point as an impulse (`Bodies::impulse_at`, new, beside `add_force`;
   rapier `apply_impulse_at_point`). Sum over the body equals the round's loss, exact up to f32.
2. **Penetration**: armour along the shot line is the run of mask pixels times the pixel size. An over-match (the
   round still has speed after the run) leaves the far face and carries on with that speed; otherwise it stops in
   the slice and its remaining momentum goes to the body. Cross-check against Lanz-Odermatt (long rods) and a
   DeMarre-type law (bullets) in tests, the cited law as the band, not as a tuning knob.
3. **Damage**: the existing mask edit (`Bodies::edit`, ADR 0096, exact mass units, connected pieces come off as
   debris). A penetrating round removes the cells it bored; a slice cut into two pieces splits as edit already does.
   No hit points.
4. **Self-hit guard**: a round fired by `host_fire` carries its host's body ids (hull, gun, stations). It ignores
   those bodies until its march has once been outside all of them, then they are ordinary targets (an exclusion
   until clear of the hull, not a permanent pass-through).
5. **Blast**: `blast::rays` stops a ray at a body pixel; the ray's share of the blast impulse (the same per-ray
   momentum the ground gets) goes to the body at that point.
6. **Laser**: where the beam meets a body pixel it stops and its energy goes to the body's heat, through the thermal
   exchange the objects already use, if the body has one; otherwise recorded as a follow-up.

## What will be measured

- Unit test (jp-play + jp-bodies, CPU, no GPU): a round of the rifle row at a parked MBT hull at rest, no gravity;
  hull momentum change against the round's momentum change, tolerance 1e-3 relative.
- Unit test: a blast beside a hull; hull impulse against the sum of the rays' momentum that stopped on it.
- Unit test: the firing host is not hit at the muzzle; the same round turned back at its host is.
- GPU: mount-check gains "Tank 1 shoots Tank 2" (Tank 2's hull speed rises).

## Status

- Step 1 (this file): written. Nothing built yet.
- Usage cap (22% weekly) was at 21% when this started; the work may stop at any step. Restart from this file.
