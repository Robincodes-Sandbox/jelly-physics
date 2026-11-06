# Debris landing and rest (pixel-game-4#144), branch `debris`

Hand-over. JS only (`public/viewer/debris.js`, `tools/debris-check.mjs`); no wasm rebuild.

## Changes
- 24bcd5d trace hook (`globalThis.jpDebrisTrace = {rec:[], occs:[]}`).
- 4082ce8 unbury seeds along their direction of travel (then straight up, else drop), 1 px substeps, land and rest 3 s then fade 1 s, flight capped at 4 s.
- 7e3d9b7 a piece on an open pixel is `out` at once. Before this, an unburied seed whose first step went into solid kept `out=false` and flew through matter unchecked until the flight cap: that was the whole "ended inside matter" remainder (58 sand, 25 soil, 81 snow).

## Results (rifle 10 deg below level, one run each, 900 pieces = FRAG_MAX; baseline counted 1600)
| | Sand before | Sand after | Soil before | Soil after | Snow after |
|---|---|---|---|---|---|
| Landed | 1398/1600 | 900/900 | 1398/1600 | 900/900 | 900/900 |
| Seeded inside matter | 1165 | 643 | 1136 | 654 | 699 |
| Landed on open pixel | 1334 (soil) | 890 | 1334 | 888 | 898 |
| Open pixel, solid directly below | 1148 | 732 | 1123 | 728 | 776 |
| Open pixel, solid in any of 4 neighbours | - | 899 | 1364 | 897 | 900 |
| Ended inside matter | 888 | 0 | 844 | 0 | 0 |
| Crossed 1-2 px of matter | 140 | 4 | 158 | 10 | 10 |
| Never landed | 202 | 0 | 202 | 0 | 0 |
| Rest median / max | 0.70 / - | 4.0 / 5.46 s | 0.68 / 0.87 | 4.0 / 5.66 s | 4.0 / 4.01 s |
| Released again after landing | - | 100 | - | 201 | 0 |

Snow before: the baseline run produced no number (its output file has soil only). Laser into snow: the laser throws no debris (0 pieces), so there is nothing to land.

Rest of 4.0 s is REST_S 3 + FADE_S 1, measured to the last record. Max 5.5-5.7 s is pieces released by a slumping pile and landing again.

## Remainder
- Open pixel, solid directly below is 81-86% rather than ~100%: the rest land beside a wall or diagonal (any of 4 neighbours: 99.9-100%). Hits resolve against the vertical first, else the wall.
- Crossed 1-2 px: 4-10 of 900. The check interpolates a straight line between two tick records, so a bounce inside the tick looks like a crossing; not confirmed as a real tunnel. 0 was not reached.
- Pieces never expire: none. Landing resets `f.t`, and re-release only happens when the 8 neighbours are empty; max rest 5.7 s, no loops.

## Frame cost (burst, sand, rifle, 2 s hold; branch vs master viewer, 3 runs alternating, other agents on the GPU)
Frame 33.3 ms on both (30 fps vsync-bound) every run, max 35.3-37.4.
- debrisStep mean ms: branch 0.058 / 0.108 / 0.102 (median 0.102), master 0.062 / 0.048 / 0.037 (median 0.048). Max 0.8-1.5 ms on both.
- debrisDraw mean ms: branch 0.293 / 0.467 / 0.422, master 0.277 / 0.229 / 0.211 (pieces live longer). Occupancy reads 0.47-0.83 vs 0.52-0.84 ms.
Roughly +0.05 ms step and +0.2 ms draw per frame: no change to the frame interval.

## Checks
viewer-check.mjs against https://pixel-game-4.projects.localhost/b/debris/: passes (992 particles after 3 s).
Stills: ~/Movies/jelly-debris/after2-{sand,soil,snow}[-after].png against before-*.png.
