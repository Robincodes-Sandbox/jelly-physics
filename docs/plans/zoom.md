# Zoom levels and detail that follows the view (pixel-game-4#267, #268)

Branch `zoom` (from `arsenal`: toyscale + hits, then origin/arsenal 622eca5). Design: ADR 0108 (draft),
`docs/adr/0108-detail-follows-the-view.md`.

## Status

- Updated 7 Nov 2026 by the zoom agent.
- #267 done on the branch: the scale menu is x1 (test), x2.5 (game), x4, x10, x25 (1f8cc18). x100 and x1000 left the
  menu and stay reachable by `?scale=`; nothing depends on them being in it (tools/backdrop-sheet.mjs and the Rust
  `at_scale` tests use `?scale=` and the numbers directly). A saved scale not in the menu falls back to the game scale.
- #268 stage 1 built, flag off: `crates/world/src/zoom.rs` and `zoom_tests.rs`, six tests green (numbers in the ADR).
- Merged origin/arsenal 4c96853 (a4e471c), which backs out 622eca5's build-time hull reshape. That reshape had made
  Tank 1 crawl ("Tank 1 drives right" dx 12.4 px at x10 against > 20; 62.1 px with the hunk reverted); after the merge
  it is 62.7 px at x10. Gate green at a4e471c: 267 passed, 0 failed, 6 ignored.
- **Still open, not this branch's change: the runaway guard below x10.** At x2.5 (and x4), Tank 1's main gun and a
  coax burst on tankfield pause the sim with "runaway, 255 m/s" (494 m/s on a second run), so every later shot in
  mount-check misses (Tank 2's main gun, all six turret rows) and pad-check misses "X resumes" and the menu steps after
  it. The same probe with the viewer.js and index.html of 622eca5 (the menu change taken out, same wasm) trips it too
  (255 and 494 m/s); /b/toyscale/ does not (vmax 0.01 m/s). It comes with the hits work in arsenal. x10 and x25 pass
  mount-check.
- **x25 tank-check, a scene in pixels:** "Tank 1 drives right" misses at x25 (dx 8.4 px). The probe shows the tank
  reaching 6.3 m/s and bouncing back at x 57 px, twice: tankfield's ground steps from 10 to 16 px at x 70 (starts.js),
  6 px, which is 2.25 m at x25 and 0.9 m at x10, and the tank at x25 is real-sized. A real tank does not climb a 2.25 m
  wall, so the physics is right and the check's 20 px band and the scene are written for x10. Left as it is (bands are
  not widened); a tankfield laid out in metres, or a band per scale, is the fix if x25 should drive there.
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

## Checks (7 Nov, final, https://pixel-game-4.projects.localhost/b/zoom/?scale=S&start=tankfield at 08b05fe)

Exit codes. `tools/branch-viewers.sh zoom` published 08b05fe; the three wasm files cmp identical with origin/zoom.

| check | x2.5 | x4 | x10 | x25 |
|---|---|---|---|---|
| viewer-check | 0 | 0 | 0 | 0 |
| tank-check | 0 | 0 | 0 | 1 (the 2.25 m step, above) |
| mount-check | 1 (runaway, above) | 1 (runaway) | 0 | 0 |

pad-check (default scale, x2.5): 1, "X resumes" after the RPG blast and the four menu steps that follow it (runaway).
/b/toyscale/ passes pad-check.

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

- Commits: 1f8cc18 the menu and the wasm at 622eca5; c2d266f ADR 0108 and stage 1; 74dc0a1 rustfmt of an inherited
  test; a4e471c merge of origin/arsenal 4c96853; 08b05fe the wasm at a4e471c.
