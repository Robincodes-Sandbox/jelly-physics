# shapes (pixel-game-4#245)

Branch `shapes`, from origin/master with origin/platforms (#224, held ground) and origin/spawntemp (#198, the spawn
temperature) merged in. Design and reasons: docs/adr/0106-shapes.md. Viewer: https://pixel-game-4.projects.localhost/b/shapes/

## Done
- Sim (`crates/sim/src/shape.rs`): masks (circle, polygon, bytes), exact EDT depth, `Gradient` (linear, `Falloff` enum
  for a curve later), `plan` (more particles a pixel, error-diffused, dilation ln(rho_row/rho), temperature clamped to
  the heat tool range), `panel` (what the page shows for a row), `Command::Shape` / `Command::Cut`, `Sim::hang` (grains
  only, roots on each column's underside, hung payloads kept in `Sim.hung`), `Sim::detach` releasing them as particles.
- GPU (`crates/gpu/src/live/shape.rs`, pour.wgsl): `Live::place_shape(grains, material)`; grains marked by
  `cu.y == SHAPE_MARK` take their dilation, enthalpy (NaN = spawn temperature) and zero velocity; `POUR_MAX` 4096 to 65536.
- Bindings: webgpu `shape(...)` / `shape_info(id)` returning JSON; web `jp_shape` / `jp_shape_info` (mask via the inbox).
- Viewer: `public/viewer/shapes.js`, a panel under the temperature bar in draw mode; hooks in viewer.js; record.js logs
  and replays `shape` ops. While a shape kind is picked, draw mode keeps liquids and grains instead of handing them to the hose.
- Cases `data/cases/33-shapes.toml` (7); GPU test `crates/harness/tests/gpu_shapes.rs` (2); drive `tools/shapes-drive.mjs`.

## How to use it (draw mode, B)
- Pick a kind: pen (freehand as before), circle (press the centre, drag the radius), rect (corner to corner), polygon
  (click points; click the first again, double-click or Enter to close; Backspace takes a point back; Escape drops it),
  svg (paste a path d or a whole SVG, or load a file; size 12 to 256 px; move to preview, click to place).
- Drop or hang. Hang is disabled for liquids, with the reason. A solid hung is ground; dropped, one body.
- Packing: 0 to 100 % of the row's loose..dense range, kg/m3 beside it; disabled with a reason for rows that don't pack.
- Temperature (GPU only): "bar" uses the temperature bar's value; steps within the heat tool range plus the row's
  melt/boil marks; phase words when it changes phase on arrival.
- Centre/edge splits both packing and temperature into a centre and an edge value; the centre starts denser.
- The report line under the panel: what was made, particles, pixels, kg against the plan's.

## Checked
- Cases, CPU and GPU: 6 PASS, gradient-snow WRONG (774.67 against 778.42..783.68, 516.05 against 517.37..522.63). Cause:
  the matter density correction spreads a gradient's dense core; with the correction at 0 the profile holds. Ticketed.
- gpu_shapes: dense hot-core sand circle, 322 particles over 316 px, no pixel changes its count after a tick, heat total
  to 1e-5 (268741871.8 against 268741872.2), worst particle 0.0012 C, fastest 0.1635 m/s = g dt (no spike). Loose sand
  without a temperature: 316 particles at the row's 20 C, worst 0.0000 C.
- Drive (Playwright, Metal): dense sand circle 915 particles over 861 px, 4.941 kg against 4.940, count +915; snow rect
  hung, count unchanged, the cut released 2008; water polygon with hang refused, 602 particles; Escape/Enter; gravel
  svg star 1341 particles; hot-core sand t 400/20 at rho 1700/1650; snow at 20 C "melts on arrival (0 °C)"; concrete
  body and ground; pen with sand +300. Run again on the published build afa49bc: every step ok, the cut released
  2010 this time; JSON in /tmp/shapes-drive.json while it lasts.
- Gate green at afa49bc: 264 passed, 0 failed, 5 ignored. build-web left the committed wasm unchanged (no Rust change
  since 65ac902 but a test); `tools/branch-viewers.sh shapes` published afa49bc, the three wasm files cmp identical.
  viewer-check ok (webgpu, apple metal-3, keys ok); pad-check 85 ok, 0 FAIL.

## Merged with train (7 Nov)
- Train at 0d00e29c merged in (81674121); conflicts were unions (export lists, the solid contract's keys, GpuView's
  hold ledger beside train's artillery holds, the turret and layout start kinds, the temperature bar and shape panel
  beside train's weapon settings, pointermove without guns.point). Train's emit.rs takes BLOB_MAX (POUR_MAX / 2) and
  the stream ceiling from POUR_MAX, which this branch raised to 65536: BLOB_MAX becomes 32768, but a blob is blob_kg
  over a particle's mass (both k^3), 119 particles of water and 1185 of foam (the lightest row, 100 kg/m3) for 0.4 kg,
  under either cap, and the CFL term sets the ceiling for every stream up to 64 px.
- Gate green at d53884d0: 318 passed, 0 failed, 6 ignored. Viewer build aee18c66 published; the three wasm files cmp
  identical to /b/shapes/.
- On /b/shapes/: viewer-check ok; pad-check 87 ok three times; tank-check 19 ok; mount-check 23 ok at x10 and x2.5;
  artillery-check 28 ok; shapes-drive every step ok (dense sand circle 915 particles over 861 px, now at the 3.75 cm
  default so 77.20 kg against 77.19; the cut released 2010; snow at 20 C melts on arrival). `jp cases shapes` CPU and
  `--gpu`: 6 PASS, gradient-snow WRONG at the same numbers as before (774.67, 516.05; #250).

## Unsure / left
- Pen with a liquid or grain picked under a shape kind, then switched to pen, paints that material on the GPU path;
  before, draw mode handed non-solids to the hose. Probably what you want; say if not.
- A shape over 65536 particles is placed across ticks; the first part falls before the rest lands.
- Hung shapes on the GPU are ground until released: no heat of their own while held. Painting a hang over particles
  removes those particles (existing paint behaviour).
- The CPU path's panel has no temperature rows and its report says only "queued". The drive covers the GPU path only.
- gradient-snow WRONG: the density correction, not the spawn. Not banded.
- Robin: look at the panel; decide whether a curved falloff is wanted.
