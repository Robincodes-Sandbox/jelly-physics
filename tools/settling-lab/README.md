# WebGPU sandbox settling · #499 / #500

Run from the branch root. The capture uses this worktree's public/viewer/gpu binaries in local Playwright Chromium, with Metal on macOS. No viewer server or gameplay modules are needed.

- `node tools/settling-lab/check.mjs` validates the stored data, paired hashes, metric calculations and 795 referenced PNGs. Add `--strict` to fail on any physical miss.
- `SETTLING_OUT=target/replay node tools/settling-lab/run.mjs` records a new matrix. Omit the variable to replace the lab data. Append one or more case names to capture only those cases. This exits nonzero on any physical miss, after writing the evidence.
- `SETTLING_OUT=target/replay node tools/settling-lab/check.mjs --strict` checks that fresh full matrix.

## Measured on 17 December

**WRONG** on three of five scenarios. All 795 sampled particle hashes agree between recording and an independent fresh sandbox with no presentation. This checks one device, at matched ticks, with the public hash of position, velocity, material and seed. No equivalence claim for heat, across adapters, or across intervening ticks.

| Scenario | Disturbance | End count | Peak KE (J) | Last second peak KE (J) | Settle (s) | End asleep | Findings |
|---|---|---:|---:|---:|---:|---:|---|
| sand | Tap 8 px × 3 s | 679 | 216.596 | 0 | 1.00 | 100% | 225 left via depth. 22.37° #501 |
| water | Tap 16 px × 3 s | 913 | 670.506 | .0006425 | 6.00 | 100% | 895 left via depth. Spread 1.94 px |
| lava | 1,152 in pool, 90 admissions and 90 intake requests over 3 s | 1,166 | 9.056 | .069390 | No sustained hold | 30.53% | 3.09 px spread and 1.41 px local drift #504 |
| collapse | Remove the rock shelf at tick 60 | 701 | 833.586 | 0 | .80 | 100% | Tick 59 had 704, zero inside erase, three gone at 60 #503. 23.68° #501 |
| explosion | Fire launcher into sand at 60, burst at 204 | 2,432 | .451 | 0 | .13 | 100% | 38 grains thrown. Only the sandbox field is captured |

## Method

- Seed 499, authored 160 × 124 px tank including 4 px walls, 37.5 mm/px, capacity 12,000, 60 fixed steps/s. The engine clamps interiors to at least 120 px. Only lava enables region controls, for metered ports at stride one. Stop on a failed map, stale tick, substep cap, 40 m/s or 1.5 s feedback timeout. Every fourth tick records the actual transparent WebGPU canvas. Time and dt are the 15 Hz film schedule. wallMs includes diagnostic copies, encoding and shader startup. It is unsuitable as gameplay performance evidence.
- Await the completion fence for each copy. Match the tagged motion sample with the consumed particle copy. Join the tally and depth counters collected at the start of the following step. Sleeping slots can retain raw velocity. Cross-check bit 31 in the same-tick JPS1 snapshot against take_motion and zero those velocities for statistics only. Flow is the mean particle velocity in each occupied 8 px bin in image px/s, y down. Stationary bins omit their arrows. No inference of motion from colour changes.
- Each particle contributes its table density times pixel size cubed. Energy covers translational KE and gravitational potential above the tank floor in loose matter. The residual chart divides KE by peak KE. It excludes heat, damage, affine energy, gas and the projectile. For closed pours count all emitted tap rows against remaining stock plus measured depth exports under ADR 0140. For lava rotate the intake among 60 bottom pixels to avoid repeatedly asking at a drained point. There are 76 net departures while open. The API only reports drain requests, so conservation is tested independently after shutdown. No assumption that one request removes one particle.
- Settle time runs from tap or valve closure, shelf removal or the actual burst to the first sample below 0.025 m/s RMS sustained for the remainder with at least one second of evidence. This is one third of the 2 px/s still speed at 37.5 mm. Allow seven seconds for the 4.5 s regional window (ADR 0116) plus late impacts and redistribution. Require the same energy floor throughout the final second and at least half asleep by the end. The latter is a lab target. ADR 0116 also allows awake quiet regions in the viewer's settled indicator.
- Fit both dry heap flanks by least squares between 15% and 85% of the peak after excluding speeds ≥0.05 m/s, following crates/harness/src/measures.rs. Use the existing 28–38° sand band. Omit the angle until both slopes can be fitted. The liquid profile records the highest particle in every 4 px strip across the basin including empty strips. Spray is included. Require ≤2 px final-second spread and ≤0.5 px change per strip across the final second.
- Centroid drift is a one-second displacement, ≤0.05 px from the rest/sand-heap drift target. It cannot detect opposing flows on its own. Also record half the summed absolute occupancy changes divided by count and the pixels with any RGBA byte changing by ≥8. Final-second grain targets are at most one changed occupancy in a thousand and zero visibly changing pixels. Drawn liquid lapping and glow are intentional, so assess liquid motion from the solver.
