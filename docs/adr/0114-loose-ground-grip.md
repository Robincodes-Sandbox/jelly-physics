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
- **One budget with the paddle** (measured, below). The GPU pushes a wheel's turning pixels like a paddle, so part of
  its traction on sand is already in the matter's push. A wheel's footing carries that push along the hull's forward
  (`paddle_n`), and the grip on it is bounded so grip plus paddle stay within mu on its load, each way:
  `ahead = min(g n, mu n - max(p, 0))`, `back = min(g n, mu n + min(p, 0))`, floored at 0. A wheel the paddle already
  drives past mu gets no grip that way; neither mechanism is dropped. A track station's `paddle_n` is 0, so the
  bounds are `g n` as before and the tank's pins hold.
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

Paddle and grip (tools/paddle-probe.mjs, beach, full throttle, 3 s, each sample one tick's pushes as body_trace gives
them): the ground's forward force on the wheels, the GPU's net push plus the grip, over mu times the wheels' load.
- Train (paddle alone): mean -0.28, past mu N in 9 of 58 ticks; the GPU's net forward push is -160 N, the plowing
  outweighing the paddle.
- This branch before the budget was shared: mean 0.95, past mu N in 29 of 64 ticks; the grip (2.1 kN) plus each
  wheel's forward push past mu on that wheel in 61 of 64. It was counting twice.
- Shared: mean 0.47, past mu N in 7 of 61 ticks, mean grip 1.3 kN. In each of the 7 a wheel the paddle pushed back
  left room for grip on it, or the paddle alone was past mu (to 4.6 times); per wheel, the grip stayed within its
  room in 5 of 7, the other two by 2 % and 40 % on loads read a tick apart.
- The wheels' matter torque over r is no measure of the shear: it is 3.5 to 4.2 kN, past mu N even on train, as it
  carries the moment of the load's pressure ahead of the axle on a sinking wheel.
- Unit test `the_paddle_and_the_grip_share_one_coulomb_budget`: a paddle of 0.4 of the load, grip and paddle reach
  0.999 of Coulomb's and no more; a paddle of 0.8, past mu alone, gets no grip forward.

## Known limits

- The sand does not bear a vehicle (#240). The Loader sinks through the pit's 2.4 m of sand to the rock floor in
  about 3 s, as the tank does. The tankfield pit's floor therefore now ramps up its west end at 25% under the sand,
  so a machine that reaches the floor can drive out. Once #240 lands, the grip is what carries it on the sand itself.
- The grip at full slip pushes the grains under the tyre backward each tick, so a wheel spinning in place digs.
  Real wheelspin does dig, but how much it digs is not measured.
- The paddle itself is not bounded: the GPU's push on a wheel's pixels can pass mu on its load alone (seen to 4.6
  times in a tick); that is the matter solver's, not this law's. Tracks take no share of the budget from their
  stations' push, to keep the tank bit for bit.
- mu is sand's for sand, soil and snow alike: the GPU's push carries no material.
- Debris struck off a machine (damage.rs) keeps the group on purpose. It could part ways the same.
- The CPU path has no body coupling (ADR 0029), so no loose-ground grip there, for tracks or wheels.
