# 0114 Loose-ground grip: one law for tracks and wheels; a broken-off part leaves its machine's group

2026-11-07, traction, pixel-game-4#285 and #284 (plan `docs/plans/traction.md`). Builds on ADR 0109 (machines) and
the tank's loose-ground traction (#223, docs/plans/tank.md).

The ticket: machines with wheels got no loose-ground traction, though tracks did, so the Loader could not work the
tankfield's sand pit. Give wheels the same physical grip on sand, soil and snow through the same mechanism,
generalised rather than copied. And (#284) a broken-off part stayed in its machine's collision group, so a sheared
bucket passed through the Loader that lost it.

## Decision

- **One law** (crates/bodies/src/loose.rs). The GPU matter's push on a body (ADR 0041/0042) has no shear, so on loose
  ground a running surface's grip is computed on the CPU. A footing is a part the matter pushes up on with no rapier
  contact. Its surface runs forward over the ground faster than the part by `ahead_m_s`. The grip is the force that
  takes that slip out of the slice this tick (deadbeat), over the loose share of the load, shared among the footings
  by load. Each footing's grip is capped by Coulomb (mu = tan 33 deg, ESTIMATE) and by what its drive passes on. The
  reaction goes into the grains under the footing as a velocity change that carries the same momentum. The function
  is `grip(mass, dt, rock_n, mu, feet)`, used by both kinds of footing.
- **A track station's footing** is what it was: the belt at the drive law's target, its cap the drive law's, the patch
  under the shoe, the force on the station only. The tank and turret pins (`machine_tests.rs` TANK, TURRET) hold, and
  a new pin, `loose_tests.rs` LOOSE_TANK, records the tracks' loose-ground reactions and poses over a scripted run on
  the old code. It holds bit for bit on the new code.
- **A wheel's footing**: its rim runs at the axle motor's target turn plus the chassis's own turn, times r. The
  motor's torque cap over r over the load is its cap. The patch is the tyre's chord on a two-pixel sinkage,
  `2 sqrt(2 r z)` wide. The grip acts at the rim, so the wheel gets the force at its axle and the torque `r x F`
  against the motor (`pending` now carries a torque). The wheel motor counts the loose load with the rock load when it
  shares the pull.
- **Why the target, not the measured spin.** Taking the rim from the wheel's measured spin made a tick-rate two-cycle
  (hull 5.550/5.565 m/s, a steady 940 N phantom grip at governed speed): the reaction torque moved the very rim the
  next tick's slip was measured from. The motor holds the rim at its target while the grip stays within its torque
  cap, which the grip's own cap ensures, so the target is the rim's speed. This mirrors the belt, whose target is the
  conveyor's.
- **Only wheels grip.** A machine's other parts (the bucket, the frame) take the matter's push as a load and no grip.
- **Parting** (crates/bodies/src/parting.rs, #284). `break_weld` puts the freed part in `Machine::parting`. Each tick
  `part_ways` tests its colliders against the machine's with parry's `intersection_test`. Once none overlaps, they take
  `InteractionGroups::all()`, a free body's groups. Waiting until the part is clear stops the solver from throwing a
  part freed inside its machine out of it. `machines()` lists the freed parts' body ids.

## Measured

Unit tests (`loose_tests.rs`, `parting.rs`, native, x10). The machine is a wheeled cart of the Loader's class, held up
by a spring-damper bed of loose matter with no rapier contact:
- it reaches 5.549 m/s at 8 s against 5.556 governed, and the brakes take it to 0.000 m/s in 3 s;
- the grip never exceeds Coulomb on the wheels' loads, the grains take back exactly the grip's momentum, and the
  grip's torque on the wheels always opposes the drive;
- it drives the same facing either way (-4.717 m/s forward facing -x, and in reverse facing +x);
- a welded plate pushed as hard as a wheel gets no grip;
- the plate, broken off and moved, stays in the cart's group while it touches the frame and leaves it a tick after.

In the viewer (tools/traction-check.mjs, x10): on the beach's deep sand the Loader at full throttle moves 7.7 to 10.6 px
in 3 s (two runs) with a mean grip of about 1.9 kN on 3 kN of loose load, against 8.0 to 9.1 px on train: the same
within run-to-run noise. Train's wheels already move on
sand because the GPU pushes their turning pixel discs (a paddle), and the sand does not bear the machine (#240), so
sinking and plowing, not grip, set how far it goes. In the tankfield pit it drives in, digs and backs out; numbers in
docs/branches.md `traction`.

## Known limits

- The sand does not bear a vehicle (#240). The Loader sinks through the pit's 2.4 m of sand to the rock floor in
  about 3 s, as the tank does. The tankfield pit's floor therefore now ramps up its west end at 25% under the sand,
  so a machine that reaches the floor can drive out. Once #240 lands, the grip is what carries it on the sand itself.
- The grip at full slip pushes the grains under the tyre backward each tick, so a wheel spinning in place digs.
  Real wheelspin does dig, but how much it digs is not measured.
- The paddle and this grip both act on a wheel in sand. At full slip they may count the same shear twice; the GPU's
  tangential push on the wheel is not measured.
- mu is sand's for sand, soil and snow alike: the GPU's push carries no material.
- Debris struck off a machine (damage.rs) keeps the group on purpose. It could part ways the same.
- The CPU path has no body coupling (ADR 0029), so no loose-ground grip there, for tracks or wheels.
