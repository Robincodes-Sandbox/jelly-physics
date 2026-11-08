# traction (pixel-game-4#285, #284)

Branch `traction`, from origin/train. Design and reasons: docs/adr/0114-loose-ground-grip.md. Viewer:
https://pixel-game-4.projects.localhost/b/traction/?scale=10&start=tankfield

## Design
- One loose-ground grip law for every running surface (`crates/bodies/src/loose.rs`, `grip()`): the deadbeat force
  that takes a footing's slip out of the slice this tick, over the loose share of the load, shared by load, capped by
  Coulomb (tan 33 deg) and by what the drive passes on; the reaction goes into the grains under the footing.
- A track station is a footing as before (bit for bit: TANK, TURRET and the new LOOSE_TANK pins hold).
- A wheel is a footing: rim at the axle motor's target plus the chassis's turn, cap the motor's torque over r over
  the load, patch the tyre's chord on a two-pixel sinkage; the grip goes on the wheel at the axle with its torque
  `r x F` against the motor (`pending` carries a torque now). Other parts (bucket, frame) take no grip.
- #284 (`crates/bodies/src/parting.rs`): a part whose weld breaks goes on `Machine::parting`; once none of its
  colliders overlaps the machine's, it takes a free body's collision groups. `machines()` lists `freed` body ids and
  now `grip_n`, the wheels' loose-ground grip last tick.
- The tankfield pit's rock floor ramps up its west end at 25 % under the sand (`public/viewer/starts.js`
  `PIT_FLOOR`), so a machine that sinks to the floor (#240) can drive back out.

## Status
- Unit tests: `loose_tests.rs` (tracks bit for bit; the cart to governed speed and braked; either facing; a plate
  takes no grip) and `parting.rs` (the part leaves the group a tick after it clears the frame).
- `tools/traction-check.mjs`: beach grip and A/B against train, the pit (in, dig, out), the yard (sheared bucket
  struck and pushed). Results in docs/branches.md `traction`; stills and series in ~/Movies/jelly-traction/.
- Finding: on train the wheels already move on sand because the GPU pushes their turning pixel discs (a paddle).
  With the sand not bearing a vehicle (#240), the Loader's travel is limited by sinking and plowing, so the grip
  adds no measurable distance in the viewer yet (beach, 3 s: 7.7 to 10.6 px here against 8.0 to 9.1 px on train).
- Paddle and grip now share one Coulomb budget per wheel (ADR 0114, Measured). On the beach the ground's forward
  force on the wheels over mu N went from mean 0.95 (past it in 29 of 64 ticks) to 0.47 (7 of 61); train, the paddle
  alone, is -0.28 (9 of 58). `tools/paddle-probe.mjs <base>` reproduces it.
- The bucket digs (the sand's resistance on its weld, about 2.1 kN against 0.7 kN empty) but holds nothing when
  lifted: #301.

## Next
- #240 (bearing): once sand carries a vehicle, the grip is what moves it on the sand; re-measure then.
- The tracks could take the same share of their stations' push; that re-pins LOOSE_TANK, TANK and TURRET.
- mu per material from the patch (one friction for sand, soil and snow now).
- Debris struck off a machine (damage.rs) could part ways the same.
