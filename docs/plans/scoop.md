# scoop (pixel-game-4#301)

Branch `scoop`, from origin/traction (53eaecc3). Design and reasons: docs/adr/0120-bucket-carries-its-load.md.
Viewer: https://pixel-game-4.projects.localhost/b/scoop/?scale=10&start=tankfield

## Design
- The cause of an empty bucket: the `push` kernel (`crates/gpu/src/shaders/bodies.wgsl`) put a grain overtaken by a
  one-pixel plate out on whichever side its scan met first (below), so a rising floor passed up through its load. A
  grain inside a plate (open as near on both faces) now goes out the face it came in from; other ties keep the scan's
  order (every tie made tracks plough, Tank 1 4 % slow).
- The bucket tilts on the boom's end (`JointKind::Tilt`, `crates/bodies/src/machine_tilt.rs`): an axle with a position
  servo, limits and a rate, on pins recorded among the machine's welds (they shear and part as a weld does). Intent
  `tilt` (rate) and `tilt_to` (angle); `data/machines.toml` `tilt = {...}`: -100 to +70 degrees on the boom, 40 deg/s.
  With the boom at its lowest the floor is level at +25, so the stop is a 45 degree rollback from level.
- The servos' torque by their law (`servo_torque`): `machines()` reports `arm_nm`, `tilt_nm`, `tilt` and the bucket's
  pose and box (`bucket`), so a check counts the GPU's grains in the bucket's own frame.
- Viewer: Q crowds and E tips a chosen machine's bucket; its panel shows the bucket's angle and the boom's torque.
- `GpuView::request_pore` now asks for the heat states `take_pore` reads (it asked without them and every copy was
  dropped).

## Status
- GPU test `crates/harness/tests/gpu_scoop.rs`: dug, curled and raised, 33 grains in the box's 47 open pixels.
- Unit tests (`crates/play/src/machines_tilt_tests.rs`): the bucket reaches an ordered angle at its rate and stops at
  its limits, either facing; 150 kg pressed on its floor raises the boom's torque by its moment (+4.4 kN m against
  4.1) and the tilt's (+1.15 against 1.12).
- `tools/scoop-check.mjs`: dig, curl, raise, back out low and on, raise, tip; carried, held, dumped and the heap ok;
  the boom's torque rise misses its band (lever 0.6 to 1.7 m against 2.2; #311). Numbers in ADR 0120 `Measured`.
  Stills (and `-close` crops) and series in ~/Movies/jelly-scoop/.
- Native diagnostic: `crates/harness/examples/tanksand_scoop.rs` (args tip crowd dig level back travel high;
  `SCOOP_SNAP=t,...` prints the grains on the bucket's mask).
- Found: the loaded Loader noses over backing up the pit's ramp with the boom raised (#308). The check backs out
  with the boom low, as an operator would; the bucket catches the nod.

## Next
- #311: `push` (and `faces`) give the body the momentum they take from the matter, so a bucket's load weighs all
  of itself on the boom.
- #310: traction-check's yard case misses on origin/traction too (the sheared bucket lands out of reach).
- #308: the rear tyres should lose drive as they unload; then back out with the boom at carry height.
- A third of the raised load spills climbing out of the pit (the floor passes near level as the machine pitches
  on the ramp). Holding the bucket's floor angle from level (the servo correcting for the chassis's pitch, as a
  loader's self-levelling linkage does) would keep it.
- Soil and snow: the same push carries them; not yet measured in a check.
