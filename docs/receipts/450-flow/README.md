# #450 · Water across the Lava cube tank

15 December 2026 · controls · [381a8170](https://github.com/Robincodes-Sandbox/jelly-physics/commit/381a8170) · [Frame explorer](http://127.0.0.1:8796/b/controls/flow/) · [Play locally](http://127.0.0.1:8796/b/controls/?setup=@chamber) · [ADR 0148](../../adr/0148-chamber-boundary.md)

The old check dropped water above the tops of the cubes. Robin fired a horizontal jet across a shallow pool. The return path was through the narrow depth passages. The pressure guard and drag there stopped the return flow while the ends were still at different heights. Four independent pressure responses and motion on the fixed interior passages were driving a second displacement. The new solver moves particles at actual swept contacts and projects against the resulting solid footprint. The mesh receives the pressure and torque. No particle test depends on distance to a chamber.

## The return wave

Signed left minus right bank height in play pixels. The first pulse can be **larger** with the artificial losses removed. Watch the return between frames 240 and 380. Erasure starts at 390. The open-water jet starts at 591.

| Run | 90 | 180 | 240 | 300 | 380 | 450 | 600 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Live HIGH | −0.25 | 53.13 | 21 | 20 | 18.88 | 8.38 | 4.88 |
| Base HIGH | −0.13 | 45.63 | 20.75 | 19.75 | 19.88 | 9.38 | 4.13 |
| Fixed HIGH | −0.50 | 96.88 | 25 | 6.25 | 2 | −5.63 | −5.63 |
| Live LOW | 0.75 | 73.25 | 16.13 | 15.50 | 15.25 | 7.50 | 2.13 |
| Base LOW | 0.75 | 32 | 13.63 | 13.25 | 13 | 5.13 | 1.63 |
| Fixed LOW | 1 | 78.75 | 24.50 | −4 | 2 | −4.63 | −1.88 |

Mean speeds in m/s over the eight observations from frames 310–380. Centre is signed horizontal flow through the central 12 px below y=46. Other columns use speed magnitude. The far band can include returning spray.

| Run | Honey | Lava | Water | Far | Centre | Particles at 380 |
|---|---:|---:|---:|---:|---:|---:|
| Live HIGH | 0.083 | 0.050 | 0.024 | 0.326 | 0.045 | 74,305 |
| Base HIGH | 0.085 | 0.056 | 0.015 | 0.315 | 0.055 | 74,298 |
| Fixed HIGH | 1.331 | 1.064 | 1.013 | 1.142 | 0.816 | 72,789 |
| Live LOW | 0.032 | 0.068 | 0.015 | 0.070 | 0.071 | 18,316 |
| Base LOW | 0.034 | 0.072 | 0.024 | 0.199 | 0.064 | 18,320 |
| Fixed LOW | 1.198 | 1.223 | 1.076 | 1.031 | 0.777 | 17,627 |

## Leave all three cubes in place

Separate runs omit the eraser and both later jets. At frame 900 the end difference fell from **16 to 0.25 px HIGH** and **14.75 to 1.25 px LOW**. The full profiles, including strips across the silhouettes, span 46–49 and 41–48 px. Counts held at 73,597 and 17,930 from frame 480 to 900, with no spray over the centre. Total particles differ between runs because the open top permits loss during the initial blast. Erasing a rectangle also removes water.

LOW still had a 0.051 m/s mean beside the lava cube at 15 s. A separate 25 s replay measured less than 0.001 m/s in each band at the end. The old slope persisted at 13.75 px. The new end difference was 0.75 px.

At frame 90 before any jet, HIGH had 31 particles above y=90 over the lava chamber and now has zero. The highest fell from 109.3 to 44.5 px. LOW had zero in both. The two gameplay strips use live at left for the first three pairs and local baseline for the final pair.

![HIGH gameplay comparison](high.png)
![LOW gameplay comparison](low.png)

## Repeat

Run `node tools/chamber-flow-check.mjs http://127.0.0.1:8796/ target/flow`. Set `HOLD=1` to keep the cubes, also `LONG=1` for the extended run. Use `RECORD=1` to collect a failing baseline. The archived live page was [solarise.dev](https://solarise.dev/apps/jelly-physics/?setup=@chamber). Its viewer and local 5e61e2f had identical WASM (63f82d3d…). The final build is 61757fde… by SHA-256.

All 25 reference frames were reviewed locally. Inputs were reconstructed from the visible reload, toolbar and pointer positions. Exact press durations between stills are estimates. Replay loads the real preset and advances the WebGPU viewer at 60 ticks/s. Twilight City, 496×184 play pixels, 0.0375 m/px, 12 px water at maximum 414.72 kPa, leftward on frames 91–136. Erase lava, honey and water at 390, 410 and 470. Fire again at 591–622 and 871–878. HIGH doubles both simulation dimensions. Atomic ordering and readback timing vary across runs.

The explorer includes every tenth frame and the actual particle readback tick, usually two ticks earlier. A profile uses the upper edge of two consecutive half-filled rows in each of 61 strips, 8 px wide. Each bank averages eight strips. Near is within 48 px of a tracked centre. Far is at least 72 px from all centres in view. Each band includes sample count, mean and maximum speed. The normal replay ends just after a fresh jet, so only the retained-cube runs measure rest.

## Verification

The serial gate passed formatting, both Clippy targets and 490 native tests with 7 ignored. The archived original builds fail the new assertions at both qualities. The final open-water peaks were 43.02 and 40.85 m/s. See the ADR for the distinction between the 45 m/s chamber diagnostic and the viewer guard after erasure.

The original deep release kept 38,400 particles with and without cubes. The final spreads were 6 and 7 px. All six repeated sand impacts kept 2,990 particles. The full gelatin check, 51 upload assertions, viewer smoke test, 28 Workshop cases and nine additional boundary cases passed.

The separate dry runner bank in `tools/around-check.mjs:45` failed on both unchanged 5e61e2f and the candidate with the same 4,191 particles and zero entering its centre strip. Tracked separately as #454. No change to that test or to dry runner mechanics.
