# Zoom levels and detail that follows the view (pixel-game-4#267, #268)

Branch `zoom` (from `arsenal`: toyscale + hits, then origin/arsenal 622eca5). Design: ADR 0108 (draft),
`docs/adr/0108-detail-follows-the-view.md`.

## Status

- Updated 7 Nov 2026 by the zoom agent.
- #267 done on the branch: the scale menu is x1 (test), x2.5 (game), x4, x10, x25 (1f8cc18). x100 and x1000 left the
  menu and stay reachable by `?scale=`; nothing depends on them being in it (tools/backdrop-sheet.mjs and the Rust
  `at_scale` tests use `?scale=` and the numbers directly). A saved scale not in the menu falls back to the game scale.
- #268 stage 1 built, flag off: `crates/world/src/zoom.rs` and `zoom_tests.rs`, six tests green (numbers in the ADR).
- **Blocking a clean tank-check, not this branch's change:** origin/arsenal 622eca5 (#262, hull colliders rebuilt
  from the pixels at spawn) makes Tank 1 crawl: "Tank 1 drives right" goes from dx 62.1 px to 12.4 px at x10 (band
  > 20), deterministic, and misses at every scale (12.3, 12.3, 12.4, 8.4 px at x2.5, x4, x10, x25). With the
  vehicle.rs hunk of 622eca5 reverted locally and rebuilt, tank-check passes at x10 (62.1 px); /b/toyscale/ gives 62.6.
  Tank 2, facing left, drives normally (67.6 px at x10). Belongs to whoever owns #262.
- mount-check is timing-sensitive under a shared GPU: one run missed every Tank 2 and turret shot at x2.5, x4 and x10,
  and three runs after (with and without the menu change) passed at x10. Treat a miss as contention until it repeats
  on a quiet GPU.
- Next: stage 2 (two levels on the GPU), below. Before it, Robin's call on #221 (the view becomes a recorded input).

## What changes per zoom level (#267)

Each level is a new world today (a new `?scale=`): the box is 400 by 220 px inside its walls at every level, so the
screen in metres grows with the pixel. b is the toy factor, min(k/10, 1) (ADR 0107); the rifle band is 1000 (k/10)^3.5
N s; the coax band 16-22 a second times 1/sqrt(b). Numbers in the last three columns from tank-check and mount-check on
the zoom viewer, 7 Nov.

| level | pixel | screen | b | tank | palette | main gun j (band) | coax rate (band) | Tank 2 drive |
|---|---|---|---|---|---|---|---|---|
| x1 (test) | 1.5 cm | 6.0 x 3.3 m | 0.1 | drawn at x10, physics b | all places | not run | not run | not run |
| x2.5 (game) | 3.75 cm | 15 x 8.3 m | 0.25 | as ADR 0107 | all places | 89.5 N s (> 7.8) | 39.7/s (32-44) | 97.2 px |
| x4 | 6 cm | 24 x 13 m | 0.4 | the same pixels as at x10, masses 0.064, speeds 0.63, rates 1.58 times | all places | 462 N s (> 40.5) | 31.2/s (25.3-34.8) | 93.3 px |
| x10 | 15 cm | 60 x 33 m | 1 | as drawn | baked beans leave | 11,503 N s (> 1000) | 20.4/s (16-22) | 67.6 px |
| x25 | 37.5 cm | 150 x 83 m | 1 | real size, about 19 px long against 47 px at x10 | baked beans leave (x100's drops and basalt do not apply) | 281,937 N s (> 24,705) | 20.3/s (16-22) | 30.5 px |

- x4 is new: the toy factor is 0.4, so it sits between the game scale and x10 with the tank the same pixels. #228 (oil
  under water never rises) passes at x2 and x3 and fails from x5; x4 is untested.
- x25 is new and replaces x100 in the menu: b is 1, so the tank is real-sized and small on screen, the turret and
  the gun rows go by k (the rifle's j is 2.5^3.5 = 24.7 times x10's). Oil under water freezes there (#228), sand heaps
  squash more under the softened stiffness (E = 2 MPa, docs/plans/scale.md), cohesion is weaker.

## Checks (7 Nov, https://pixel-game-4-zoom.projects.localhost/?scale=S&start=tankfield, after the 622eca5 rebuild)

| check | x2.5 | x4 | x10 | x25 |
|---|---|---|---|---|
| viewer-check | 0 | 0 | 0 | 0 |
| tank-check | 1 (Tank 1 drive, 622eca5) | 1 (same) | 1 (same) | 1 (same) |
| mount-check | 1 (contention, see Status) | 1 (same) | 0 on rerun, three times | 0 |

The branch viewer's final run (`/b/zoom/`) is in the hand-over below once it is published.

## #268 stages

The ADR has the options and the model. In short: B, clipmap levels with exact split and merge. Stage 1 is the exact
handover on the CPU (done). Stage 2: two levels on the GPU behind `?zoomdetail=1`, the CPU module as the oracle, seam
cases (a dam break and a sand column across the band against all fine), frame cost against 10 ms. Stage 3: rings and the
continuous view level, the menu a camera zoom. Stage 4: regional time stepping. Stage 5: #228 and the softened sand at
coarse levels.

For a restart on stage 2: the integer rule is `refine_from` (a block's parcels in turn, the remainder carried) and
`coarsen`; the GPU's scatter is already integer (FX = 2^20), so restricting four fine cells to one is a sum. The parts
to write are a second grid and box (`box_of` per level), the band's P2G and G2P on the level a parcel is on, and the
split and merge as a compute pass with a fixed ceiling (`MAX_PER_BLOCK`, `MAX_LEVEL`).

## Hand-over

- Commits: 1f8cc18 the menu and the wasm at 622eca5.
