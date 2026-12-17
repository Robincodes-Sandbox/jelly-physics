# WebGPU sandbox settling · #499 / #500

Run from the branch root. The capture uses this worktree's public/viewer/gpu binaries in local Playwright Chromium, with Metal on macOS. No viewer server or gameplay modules are needed.

- `node tools/settling-lab/check.mjs` validates the stored data, paired hashes, metric calculations and 1,095 referenced PNGs, including 300 archived frames. Add `--strict` to fail on any physical miss.
- `SETTLING_OUT=target/replay node tools/settling-lab/run.mjs` records a new matrix. Omit the variable to replace the lab data. Append one or more case names to capture only those cases. This exits nonzero on any physical miss, after writing the evidence.
- `SETTLING_OUT=target/replay node tools/settling-lab/check.mjs --strict` checks that fresh full matrix.

## Measured on 17 December

**Pass** on all five current scenarios. All 795 current and 300 archived sampled particle hashes agree between recording and an independent fresh sandbox with no presentation. This checks one device, at matched ticks, with the public hash of position, velocity, material and seed. No equivalence claim for heat, across adapters, or across intervening ticks.

| Scenario | Disturbance | End count | Peak KE (J) | Last second peak KE (J) | Settle (s) | End asleep | Findings |
|---|---|---:|---:|---:|---:|---:|---|
| sand | Tap 8 px × 3 s | 679 | 216.596 | 0 | 1.00 | 100% | 225 left via depth. 32.83° #501 |
| water | Tap 16 px × 3 s | 913 | 670.506 | .0006425 | 6.00 | 100% | 895 left via depth. Spread 1.94 px |
| lava | 1,152 in pool, 90 admissions and 90 intake requests over 3 s | 1,158 | 9.105 | .006880 | 3.00 | 91.02% | 1.74 px spread and 0.19 px local drift #504 |
| collapse | Remove the rock shelf at tick 60 | 704 | 830.459 | 0 | .73 | 100% | All 704 retained at the cut #503. 28.52° #501 |
| explosion | Fire launcher into sand at 60, burst at 204 | 2,432 | .451 | 0 | .13 | 100% | 38 grains thrown. Only the sandbox field is captured |

## Cooling lava · ADR 0177 · #504

[Compare the thermal controls](http://127.0.0.1:8796/b/feat-game-engine/lab/settling/thermal.html) or scrub the [original](http://127.0.0.1:8796/b/feat-game-engine/lab/#lava-before.json) and [new](http://127.0.0.1:8796/b/feat-game-engine/lab/#lava.json) replays. The maximum surface range fell from 3.086 to 1.735 px, the largest one-second strip change from 1.414 to 0.191 px, and the centroid displacement from 0.110 to 0.032 px. Peak RMS speed during the final second fell from 0.02891 to 0.00914 m/s. Both runs retain their entire stock from tick 180 through 660.

Run `cargo test --release -p jp-harness --test gpu_lava_rest -- --include-ignored --nocapture --test-threads=1` on Metal to include the diagnostic controls. The original rows in `thermal.json` were recorded before the shader edit, the updated rows afterwards. Temperatures are the minimum particle temperature, including cooled basalt. The density word count compares adjacent buffer slots, which can be reordered during a drain. After closure the outlet never edits the pool. The test continues by feeding one particle per tick for a second. The first 36 ticks woke 325 submerged particles. By 60 ticks 707 were awake below the old surface, exceeding one third of the pool. The fastest submerged particle reached 0.475 m/s.

## Dry heap measurement · ADR 0176 · #501

[Compare the slope fits](http://127.0.0.1:8796/b/feat-game-engine/lab/settling/repose.html). The short tap had an uneven crown. Its original peak split measured 22.37°, including points from inside that crown. The exterior flanks average 32.83°. The shelf averages 28.52° after the cut. All 300 paired frame signatures and original measurements are unchanged. No physics or threshold changed.

Run `node tools/settling-lab/repose-check.mjs` for analytic heaps, ten measured profiles and eight subpixel origins. Add `--strict` to fail on the separate low-rate feed (#507). That spout reads 24.67° even on the exterior fits. The gravel tap is shown for reference.

To reproduce the controls in a fresh 160 × 124 sandbox, seed 499, set the simulation and play pixel sizes to .0375 m. Run 60 ticks/s. Call `v.step(80,y,t<=end,false,tap,id,0,0)` at ticks 1 to end + 480 using the tap widths, canvas y and end values in `repose.json`. Disable depth with `v.set_pour_depth(false)` only for the flat control. For the direct feed use `v.frame_rows(1,76,46,8,30,t<=180,sand)` instead, in world coordinates. The shelf uses the capture script's collapse setup. The recorded profiles use all grains once asleep.

## Shelf cut · ADR 0175 · #503

The [original](http://127.0.0.1:8796/b/feat-game-engine/lab/#collapse-before.json) and [corrected cut](http://127.0.0.1:8796/b/feat-game-engine/lab/#collapse.json) use the same 32 × 22 sand block. At tick 59 the selection contains zero particles, at tick 60 the old solver loses three as they enter, and the new one keeps all 704 through tick 540. Each recording includes its own WASM SHA-256. Rebuild the viewer in a private directory and use `SETTLING_GPU=target/erase-bindings node tools/settling-lab/run.mjs collapse`. The archived series is excluded from the current verdict.

Run `cargo test --release -p jp-harness --test gpu_erase --test gpu_ground --test gpu_impulses --test gpu_sleep -- --test-threads=1 --nocapture` with an actual GPU. The Metal precursor lost four entering grains on the cut. It also retained 56 out of 56 moving grains after selecting exactly 28, twice in overlapping rectangles. The new solver retains 704 including four entering grains, and leaves 28 in the moving-row test. The ground test checks the **pre-step selection count** exactly. Water can enter the rim during the step, so it checks the empty interior 2 px in from the edges. The round brush left zero in the disc core and the final comparison with the CPU picture found zero mismatched pixels.

### Erase cost

The ignored native `brush_cost` test uses 9,728 grains, 90 warm-up ticks then 240 waited simulation ticks. Alternate 16-tick blocks of ordinary steps and steps continuously erasing a clear 80 × 7 px strip above the load. This isolates the cost of operating the brush without changing the load. It does not time compaction of a large selection. Run the two binaries sequentially with `--ignored --test-threads=1 --nocapture`. Heat is off. The fixed binary also includes the concurrent heat changes. There is no presentation.

All four alternating blocks are below in microseconds, median/p95 per 128 unedited and 112 brush frames. A is the original, B is the fix. Each pair of columns is one process, in the indicated order.

| Order | A plain | A brush | B plain | B brush |
|---|---:|---:|---:|---:|
| AB | 4470/5989 | 4642/6429 | 4005/5057 | 3951/5095 |
| BA | 6135/15902 | 5922/11785 | 6970/31166 | 7191/22073 |
| AB | 17071/30948 | 17195/26113 | 15377/50746 | 16380/38177 |
| BA | 17457/55309 | 16987/38264 | 15959/41511 | 15993/39850 |
| AB | 8122/17501 | 8264/13499 | 9290/105790 | 10529/27859 |
| BA | 5805/9989 | 5878/8960 | 6980/11812 | 6945/13609 |
| BA | 4440/8250 | 4507/9029 | 6102/18668 | 6117/13833 |
| AB | 3839/8809 | 3735/8886 | 3564/5019 | 3641/5236 |

Within each process take the median brush time minus the plain median. The median across eight processes per build is +70 µs before, +55.5 µs after. The relative cost is +0.99% and +1.20% respectively. Concurrent builds and another GPU benchmark moved unedited p95 between 5 and 106 ms, so the absolute frame-time change is inconclusive. No claim of a speedup.

## Method

- Seed 499, authored 160 × 124 px tank including 4 px walls, 37.5 mm/px, capacity 12,000, 60 fixed steps/s. The engine clamps interiors to at least 120 px. Only lava enables region controls, for metered ports at stride one. Stop on a failed map, stale tick, substep cap, 40 m/s or 1.5 s feedback timeout. Every fourth tick records the actual transparent WebGPU canvas. Time and dt are the 15 Hz film schedule. wallMs includes diagnostic copies, encoding and shader startup. It is unsuitable as gameplay performance evidence.
- Await the completion fence for each copy. Match the tagged motion sample with the consumed particle copy. Join the tally and depth counters collected at the start of the following step. Sleeping slots can retain raw velocity. Cross-check bit 31 in the same-tick JPS1 snapshot against take_motion and zero those velocities for statistics only. Flow is the mean particle velocity in each occupied 8 px bin in image px/s, y down. Stationary bins omit their arrows. No inference of motion from colour changes.
- Each particle contributes its table density times pixel size cubed. Energy covers translational KE and gravitational potential above the tank floor in loose matter. The residual chart divides KE by peak KE. It excludes heat, damage, affine energy, gas and the projectile. For closed pours count all emitted tap rows against remaining stock plus measured depth exports under ADR 0140. For lava rotate the intake among 60 bottom pixels to avoid repeatedly asking at a drained point. There are 84 net departures while open, versus 76 in the archive. The API only reports drain requests, so conservation is tested independently after shutdown. No assumption that one request removes one particle.
- Settle time runs from tap or valve closure, shelf removal or the actual burst to the first sample below 0.025 m/s RMS sustained for the remainder with at least one second of evidence. This is one third of the 2 px/s still speed at 37.5 mm. Allow seven seconds for the 4.5 s regional window (ADR 0116) plus late impacts and redistribution. Require the same energy floor throughout the final second and at least half asleep by the end. The latter is a lab target. ADR 0116 also allows awake quiet regions in the viewer's settled indicator.
- Fit both dry heap flanks by least squares between 15% and 85% of the peak after excluding speeds ≥0.05 m/s, following crates/harness/src/measures.rs except that each fit stops at the first column above 85% from its own side (ADR 0176). Use the existing 28–38° sand band. Omit the angle until both slopes can be fitted. The liquid profile records the highest particle in every 4 px strip across the basin including empty strips. Spray is included. Require ≤2 px final-second spread and ≤0.5 px change per strip across the final second.
- Centroid drift is a one-second displacement, ≤0.05 px from the rest/sand-heap drift target. It cannot detect opposing flows on its own. Also record half the summed absolute occupancy changes divided by count and the pixels with any RGBA byte changing by ≥8. Final-second grain targets are at most one changed occupancy in a thousand and zero visibly changing pixels. Drawn liquid lapping and glow are intentional, so assess liquid motion from the solver.
