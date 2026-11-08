# 0120 A bucket carries what it digs: the push keeps a load on its side of a thin plate; the bucket tilts

2026-11-08, scoop, pixel-game-4#301 (plan `docs/plans/scoop.md`). Builds on ADR 0041/0042 (bodies in the matter),
ADR 0109 (machines) and ADR 0114 (loose-ground grip).

The ticket: the Loader's bucket dug into the tankfield's sand pit but held no sand when raised, measured from the
GPU's grain copy. Find why grains above the bucket's floor don't ride with it, through the existing body-to-matter
coupling, with no "carried grains" container unless the physics cannot do it; let the bucket tip its load out; keep
the load's mass exact and have the motors feel it.

## Decision

- **The cause: the push's tie-break.** A body is stamped into the pixel grid each tick and the `push` kernel
  (`crates/gpu/src/shaders/bodies.wgsl`) moves a particle it finds inside a body pixel to the nearest open pixel
  within REACH. At x10 the bucket's plates are one pixel (0.15 m). A grain resting on a floor that rises under it is
  overtaken by the floor's pixel, and the two nearest open pixels, above and below the plate, are equally near. The
  scan took dy = -r first, so the grain went out below: the floor passed up through its load. When the open pixel the
  scan finds has an open twin on the opposite face, the grain is inside a plate, and the push now takes the face it
  came in from (`dot(d, v_body - v_particle)` positive). Other ties keep the scan's order: allowing every tie to go
  the way it came made a track's leading corner send grains ahead instead of under, and Tank 1 topped out 4 % slow
  (5.1 against 5.31 m/s). Native A/B, the Loader curled to its stop and raised: 15 grains (81 kg) in the bucket
  without the rule, 26 (140 kg) with it; uncurled, none without it.
- **No container.** With the tie-break and the curl the existing coupling carries the load: grains rest on the
  bucket's faces (the `faces` kernel holds the body's velocity there), press on them (`force`, into the rigid step), and are pushed
  back out on the side they were on when the bucket moves into them. Their mass stays theirs, in the matter; the
  bucket's own mass is unchanged.
- **The bucket tilts** (`JointKind::Tilt`, `crates/bodies/src/machine_tilt.rs`). It was welded to the boom, so it
  could not be crowded back to carry or tipped to dump. A tilt is an arm's position servo on an axle at the boom's
  end (limits, rate, gains from the inertia it carries) whose record is among the machine's welds: its pins shear past
  `strength_n` as a weld does, and a sheared bucket parts as before (#284). The intent gains `tilt` (a rate, -1 to 1)
  and `tilt_to` (an angle); positive crowds back. `data/machines.toml` `tilt = {...}` on the boom-to-bucket joint:
  -100 to +70 degrees on the boom at 40 deg/s. With the boom at its lowest the drawn floor lies level at +25, so the
  stop rolls the bucket back 45 degrees from level, as a loader's does; at 30 the floor stayed within ten degrees of
  level through the lift and spilled three quarters of a full bucket.
- **The motors feel the load.** `MachineState::arm_nm` and `tilt_nm` are the servos' torque by their law,
  `k (target - angle) - c (turn - target turn)` within the cap: what the hydraulics hold. Rapier keeps a motor's
  impulse internally, so it is computed from the law rather than read back. A load pressing on the bucket raises both
  by its moment (unit test: 150 kg on the floor, the boom +4.4 kN m against a 4.1 kN m moment, the tilt +1.15 against
  1.12).
- **Controls.** The viewer's Q and E, which pick a weapon for a tank, crowd and tip a machine's bucket.
- **The grain copy works.** `GpuView::request_pore` asked for the particles without their heat states, which
  `take_pore` needs, so every copy was taken and dropped; it now asks for them (`Live::request_pore`).

## Rejected

- **A carried-grains container** (lift the grains out of the matter onto the bucket while it is raised). Not needed:
  the matter carries the load once the push keeps it on its side, and a container would have to decide when grains
  join and leave it, which the matter already does.
- **Thicker plates in the drawing.** Two-pixel plates would avoid the tie, but the bucket would be drawn at twice its
  real steel and lose a third of its room, and any thin body (a blade, a lid) would still lose what it lifts.

## Consequences

- Any body that lifts matter on a one-pixel face now keeps it: a lid, a plank, a platform's deck.
- A grain thrown at a thin plate comes back out on the face it struck, as it should; where a plate moves into resting
  grains, they stay ahead of it. A bucket dug in uncurled ploughs harder for it (its pins sheared once raising
  uncurled in the native run), which is why it is curled to its stop before the lift.
- GPU test `crates/harness/tests/gpu_scoop.rs`: dug, curled and raised, the bucket's box holds at least a third of its
  open pixels in grains (33 of 47), the sand's count unchanged.

## Measured

`tools/scoop-check.mjs` on the tankfield at x10 (grains from the GPU's copy, in the bucket's box; one sand grain is
5.4 kg of the slice; the box's 47 open pixels 254 kg; the slice is 0.185 of the Loader, so 100 kg here is 0.54 t):
- dug in 218 to 344 kg; raised 190 to 216 kg (0.75 to 0.85 of the box), boom 17 to 18 degrees, bucket at its 70 stop;
- backed out of the pit and on 6.0 to 7.8 m: 122 to 160 kg brought out of the pit, 0 to 9 % of that lost on the flat;
  about a third of the raised load spills climbing the pit's ramp, the floor passing near level as the machine pitches;
- raised to dump with the curl eased, 103 to 122 kg; tipped to -90 (floor -39 to -71), 0 left 2 s past repose in
  three runs of five, 11 of 103 and 25 of 113 kg in the others; 67 to 108 kg landed as a heap on the flat;
- the copy's grains constant (768) throughout; no errors.

**The boom feels a share of the load, not all of it.** Its servo torque rises with the load (119 kg raised: 3171
against 2476 N m emptied in the same pose; 103 kg: 2346 against 1623), but at a lever of 0.6 to 1.7 m run to run
against the 2.2 m the load sits at. Applied as a force (the unit test) the full moment arrives. The matter's force on a body is only the projection's
pressure (`force`); grains that `faces` holds at the body's velocity or `push` puts back out of it change momentum
with no reaction on the body, so that part of their weight never reaches it (pixel-game-4#311). The check keeps the
band (0.5 to 2 times the reach) and misses it.

The order is a loader operator's: dig with the floor level, curl to the stop, raise, back out with the boom low,
raise with the curl eased, tip. Backing up the pit's ramp with the boom raised, the loaded machine noses over onto
its bucket (#308); low, the bucket catches the nod.
