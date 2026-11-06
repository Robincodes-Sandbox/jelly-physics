# Compaction (branch `compaction`, pixel-game-4#180)

The hand-over. Design and sources: ADR 0096. Fit script and fetched sources: `/tmp/compaction-work/ncl.py`,
`/tmp/compaction-src/` (scratch, not committed).

## Steps

1. [x] ADR 0096 and this plan.
2. [x] materials: keys `void_ratio`, `compression_index`, `compression_stress_pa`, `dense_density_kg_m3` (granular
   may-list in `contract.rs`), `Material::compaction()` (J line) and `porosity()`; rows with sources.
3. [x] CPU: per-particle volume in `classify` and `particle_to_grid`; `granular::compact` after friction; stop
   zeroing dilation in `elastoplastic.rs`.
4. [x] GPU: `Part.r` dilation; p2g weight, excess and deficit (acc tail); grid occupancy; mix copy to cell plane 3
   and `rel_at`; friction `rho` by volume, `mats` 2 per id, `compact` entry; upload in `taken.rs`, readback.
5. [x] Cases: `data/cases/32-compaction.toml`, 3 m snow and sand columns (top drop, `mass_worst` every tick,
   `density_kg_m3` in 60 px bands, `line_kg_m3` the law's state), passing on both paths. Full suites before and
   after on both paths. Baselines: `/tmp/compaction-work/base-{cpu,gpu}.jsonl` from a build of the base commit;
   `cmp.py base new [filter]` compares (scratch, not committed).
6. [x] The line takes the overburden only (44aba98); loose particles keep the unchanged scatter (a7cacda). Both in
   ADR 0096.
7. [x] Gate green at 6486186 (192 tests), wasm rebuilt (ef22081), viewer at
   https://pixel-game-4.projects.localhost/b/compaction/ (viewer-check clean), stills in ~/Movies/jelly-compaction/
   (`tools/compaction-stills.mjs`, branch and master). In the stills the 3 m block slumps into a mound on both (snow's
   1 kPa cohesion does not hold a 3 m wall); the branch's mound stands a few px lower with fewer voids, so the squish
   barely shows by eye at this height. The cases measure it.

## Numbers

Expected (line integrated down a 3 m column): snow 300 drops 9.5 px, bottom 327 kg/m3; sand 0.5 px, bottom 1608.
Measured, mean from 3 s, against the line integrated down the column (kg/m3; top in px from the floor, 200 loose):

| | line | GPU | CPU |
|---|---|---|---|
| snow top | 190.0 | 190.10 | 190.45 |
| snow 0-60 px | 324.0 | 322.3 | 322.4 |
| snow 60-130 px | 315.5 | 316.6 | 316.6 |
| snow 130-185 px | 305.9 | 305.2 | 305.8 |
| snow law state, bottom 20 px | 326.4 | 327.3 | 327.3 |
| snow law state, 130-185 px | 305.9 | 306.3 | 306.3 |
| sand top | 199.0 | 199.61 | 199.52 |
| sand 0-60 px | 1606.7 | 1609.5 | 1609.6 |
| sand law state, bottom 20 px | 1608.0 | 1607.3 | 1607.3 |

`mass_worst` 0 every tick on both paths.

10 px bands scatter about 5 % in the column's density (rows of particles layer; the dilation itself is within 0.3 %
of the line in every band), so the cases judge 60 px bands. Profile script: `/tmp/compaction-work/profile.py`.

CPU settling: a compacted grain that settles becomes a whole loose pixel; the extra particles a full pixel cannot
take stay awake (640 of 12 000 in the snow column). The cases run with settling off; the GPU does not settle.

## Suites, base against this branch

GPU suite (`jp cases --gpu`): 110 of 188 pass at base, 109 of 188 plus the two new. 82 identical bit for bit, among
them every scene without a compacting grain (liquids, fire, bodies, heat). Into WRONG: `diag/bed-density-correction`
at 0.3 (flicker 0 to 0.016, a diagnostic), `flats/hose-down-wall` (substeps 7 to 8, a hose through a moved grain
realisation; it passed in the CPU suite's run), `flats/water-on-sleeping-island` settle=true (below). Into PASS:
`flats/front-sea-after-gravel`, `flats/hose-underwater`. Moved within bands: repose angles (sand 30.4 to 31.5, gravel
36.7 to 35.0, flour heap 55.0 to 49.7), `turf-heap-rests` asleep_soil 0.995 to 0.945 (band from 0.85).

CPU suite: 67 of 110 at base, 70 of 110 plus the two new. Into WRONG: `diag/heap-elastic-cfl` 1.0 and
`diag/heap-stiffness` 2e6 (flicker 0 to 0.0097, diagnostics), `rest/soil-heap` (flicker 0 to 0.0056: the last
particles settle about 0.4 s later). Into PASS: `granular/gravel-repose` (42.3 to 40.6), `settle/pour-on-sleeping`
off, `diag/heap-stiffness` 5e5, two `cost/` timings.

Sand moves little: the 3 m column drops 0.4 to 0.5 px; its heaps' repose and runout move by a realisation's scatter.

`flats/water-on-sleeping-island` settle=true: asleep_soil0 mean 2 to 4.9 s 0.813 at base, 0.569 here, band from 0.6.
With soil and loose soil set to Cc 1e-4 (so the compacted path runs with J about 1) it reads 0.665 and passes. So
part is the path itself: a full cell's occupancy just under 1, which the two-sided correction keeps drawing in. A
deadband on the deficit is the likely cure; not tried.

## Frame cost

`jp budget sand mix --kernels`, base and branch alternated, three runs each, every one on a busy GPU (other agents,
71 to 93 %), so not a verdict: friction phase median 2.85 ms (2.78 to 2.88) at base, 2.92 (2.86 to 3.12) here, of its
3.00 allocation; worst second's gpu ms/frame, sand 6.77 (6.51 to 6.94) against 7.34 (6.71 to 7.56), mix 6.88 (6.46 to
6.91) against 6.80 (6.69 to 7.06). The `compact` kernel is 0.015 ms a substep. Within the 10 ms frame.

## Waits on Robin

- Snow spawns at 300 (settled), put on Abele & Gow's line at 7.1 kPa. Fresh snow at 210 would squish 45 px in 3 m
  instead of 9.5, but changes every snow case. It is one line in `materials.toml`.
- A pile of 1 to 2 m of snow does not reach 400 to 550 by its own weight, which takes 0.1 to 0.5 MPa. Deep-pack
  densities are creep and sintering over days.
- The line takes the overburden only, so an impact compacts nothing beyond the weight of what lands, and a body on
  snow compacts nothing (a solid cell restarts the column's sum). Footprints in snow want a load term of their own.
- CPU settling cannot hold a compacted grain (a pixel is a whole loose pixel); the cases run with settling off.
- `Part.r` carries the dilation for non-bean particles; the objects branch may change the bean words.
- ADR 0096's number may collide with another branch's at merge.
- The density cases judge 60 px bands, chosen after seeing the 10 px layering scatter (about 5 %).
- The island sleep regression above, and `rest/soil-heap` settling about 0.4 s later.
- `snow/column` was WRONG at base and still is (top 21.41 to 21.15).
