# Compaction (branch `compaction`, pixel-game-4#180)

The hand-over. Design and sources: ADR 0102. Fit script and fetched sources: `/tmp/compaction-work/ncl.py`,
`/tmp/compaction-src/` (scratch, not committed).

## Steps

1. [x] ADR 0102 and this plan.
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
   ADR 0102.
7. [x] Gate green at 6486186 (192 tests), wasm rebuilt (ef22081), viewer at
   https://pixel-game-4.projects.localhost/b/compaction/ (viewer-check clean), stills in ~/Movies/jelly-compaction/
   (`tools/compaction-stills.mjs`, branch and master). In the stills the 3 m block slumps into a mound on both (snow's
   1 kPa cohesion does not hold a 3 m wall); the branch's mound stands a few px lower with fewer voids, so the squish
   barely shows by eye at this height. The cases measure it.
8. [x] Snow at 210 (Robin, 6 Nov 2026), its cases re-derived from the line; the overburden as the mass above
   (`heft`), on both paths. `phase/snow-melts-under-tool` holds the tool 2.1 s, not 3: the same heat per kg, or
   the lighter heap boils off and the mass balance reads 0.25 against 0.08.
9. [x] The island sleep regression: a 5 % deadband on the correction's underfill, on both paths.
10. [x] The GPU WRONGs rechecked on a quiet GPU, base against branch, three runs each: run-to-run scatter, not real.
11. [ ] Gate, wasm, stills at 210, master merged in, gate again. Then the fast-forward waits on the coordinator.
    Two GPU tests now judge a median of realisations and a no-bite control (below).

## Numbers

Expected (line integrated down a 3 m column): snow 210 drops 44.8 px, bottom 296 kg/m3; sand 0.5 px, bottom 1608.
Measured, mean from 3 s, against the line integrated down the column (kg/m3; top in px from the floor, 199.5 loose):

| | line | GPU | CPU |
|---|---|---|---|
| snow top | 154.7 | 154.2 | 154.4 |
| snow 0-50 px | 290.6 | 290.8 | 291.0 |
| snow 50-100 px | 276.1 | 277.1 | 277.0 |
| snow 100-145 px | 253.0 | 252.8 | 252.1 |
| snow law state, bottom 20 px | 294.1 | 294.7 | 294.5 |
| snow law state, 100-145 px | 253.4 | 254.3 | 254.6 |
| sand top | 199.0 | 199.2 | 199.2 |
| sand 0-60 px | 1606.7 | 1610 | 1609 |
| sand law state, bottom 20 px | 1608.0 | 1607 | 1607 |

At 300 (the first build) snow read 190.1 against 190.0 and 322 / 317 / 305 against 324 / 315.5 / 305.9. At 210
before the weight fix (ADR 0102, the overburden is the mass above) both paths read 152.0 for the top and 302.4 for
the law's state at the bottom.

`mass_worst` 0 every tick on both paths.

10 px bands scatter about 5 % in the column's density (rows of particles layer; the dilation itself is within 0.3 %
of the line in every band), so the cases judge 60 px bands. Profile script: `/tmp/compaction-work/profile.py`.

CPU settling: a compacted grain that settles becomes a whole loose pixel; the extra particles a full pixel cannot
take stay awake (640 of 12 000 in the snow column). The cases run with settling off; the GPU does not settle.

## Suites, base against this branch

GPU suite (`jp cases --gpu`): 110 of 188 pass at base, 109 of 188 plus the two new. 82 identical bit for bit, among
them every scene without a compacting grain (liquids, fire, bodies, heat). Into WRONG: `diag/bed-density-correction`
at 0.3 (flicker 0 to 0.016, a diagnostic), `flats/hose-down-wall` (substeps 7 to 8, a hose through a moved grain
realisation; it passed in the CPU suite's run), `flats/water-on-sleeping-island` settle=true (below). Rechecked
alone, base and branch alternated, three runs each, nothing else on the GPU (the CPU still loaded, 4 to 24, by other
agents): neither is real. `hose-down-wall` is WRONG at base 2 of 3 (vmax max from 1 s 50.50, 51.27, 47.38, ceiling
50; substeps 8, 8, 7, ceiling 7) and passes here 3 of 3 (48.42, 39.52, 40.43; substeps 7, 6, 6).
`bed-density-correction` passes 6 of 6 on each, flicker max from 3 s 0 at 0.0 and at 0.3. Into PASS:
`flats/front-sea-after-gravel`, `flats/hose-underwater`. Moved within bands: repose angles (sand 30.4 to 31.5, gravel
36.7 to 35.0, flour heap 55.0 to 49.7), `turf-heap-rests` asleep_soil 0.995 to 0.945 (band from 0.85).

CPU suite: 67 of 110 at base, 70 of 110 plus the two new. Into WRONG: `diag/heap-elastic-cfl` 1.0 and
`diag/heap-stiffness` 2e6 (flicker 0 to 0.0097, diagnostics), `rest/soil-heap` (flicker 0 to 0.0056: the last
particles settle about 0.4 s later). Into PASS: `granular/gravel-repose` (42.3 to 40.6), `settle/pour-on-sleeping`
off, `diag/heap-stiffness` 5e5, two `cost/` timings.

Sand moves little: the 3 m column drops 0.4 to 0.5 px; its heaps' repose and runout move by a realisation's scatter.

`flats/water-on-sleeping-island` settle=true: asleep_soil0 mean 2 to 4.9 s 0.813 at base, 0.569 here, band from 0.6.
With soil and loose soil set to Cc 1e-4 (so the compacted path runs with J about 1) it reads 0.665 and passes. So
part is the path itself: a full cell's occupancy just under 1, which the two-sided correction keeps drawing in.
With the 5 % deadband on the underfill (the layering scatter above) it reads 0.695 and passes. The settle=false
variant is WRONG at base too (level_left 61, right span 13 at base; 61 and 12 here).

The gate at cc692c6 was red on two GPU tests (190 pass, 2 fail). Both now measure what they claim to (the
coordinator's call, 6 Nov; no band moved):

- `gpu_grains gpu_sand_heap_stands_in_band` judges the median of five realisations of `granular/sand-repose` (the
  row, phi 33.01 and 32.99, density 1600.5 and 1599.5), band still 30 to 36. Mean over the last second, settle off:
  base 30.78, 31.21, 31.81, 32.11, 30.97, median 31.21; here 29.70, 31.51, 31.62, 31.03, 31.80, median 31.51 (the
  base figures are `jp cases` runs of the same case and settings, which the test reproduces to the hundredth here).
  One heap read 29.70 alone: heft alone gives 30.11, sand Cc 1e-6 (no deficit) 30.90, Cc 0.005, 0.02, 0.2 read
  31.27, 30.91, 31.25. Over the realisations the heap sits about 0.4 deg lower than at base, within their scatter.
  The material editor found heaps cannot hold below about 25 deg (pixel-game-4#238), so this is far from that floor.
- `gpu_sleep an_edit_wakes_what_it_touches_and_no_more` judges the bite against a no-bite control from the same
  state: 193 asleep at 6 s, two ticks on 200 without the bite and 197 with it (without the deadband 192, 190, 187).
  The island is still falling asleep at 6 s, which the old `after < rest` took for the bite waking nothing.

## Frame cost

`jp budget sand mix --kernels`, base and branch alternated, three runs each, every one on a busy GPU (other agents,
71 to 93 %), so not a verdict: friction phase median 2.85 ms (2.78 to 2.88) at base, 2.92 (2.86 to 3.12) here, of its
3.00 allocation; worst second's gpu ms/frame, sand 6.77 (6.51 to 6.94) against 7.34 (6.71 to 7.56), mix 6.88 (6.46 to
6.91) against 6.80 (6.69 to 7.06). The `compact` kernel is 0.015 ms a substep. Within the 10 ms frame.

## Waits on Robin

- A pile of 1 to 2 m of snow does not reach 400 to 550 by its own weight, which takes 0.1 to 0.5 MPa. Deep-pack
  densities are creep and sintering over days.
- The line takes the overburden only, so an impact compacts nothing beyond the weight of what lands, and a body on
  snow compacts nothing (a solid cell restarts the column's sum). Footprints in snow want a load term of their own.
- CPU settling cannot hold a compacted grain (a pixel is a whole loose pixel); the cases run with settling off.
- `Part.r` carries the dilation for non-bean particles; the objects branch may change the bean words.
- Renumbered from ADR 0096 to 0102 at the master merge: master's 0096 is world objects, 0097-0101 were taken.
- The density cases judge 60 px bands, chosen after seeing the 10 px layering scatter (about 5 %).
- `rest/soil-heap` on the CPU: flicker max from 6 s 0.0042 with the deadband (0.0056 without, 0 at base, band to
  0.001). The case sits on a knife edge: eight tiny perturbations (soil phi 30, 30.01, 29.99; density 1299.5, 1300.1,
  1300.5; E 2.001e6, 1.999e6) read 0, 0.0046, 0.0009, 0, 0.0130, 0.0102, 0, 0 at base (5 of 8 pass) and 0.0042,
  0.0106, 0.0014, 0.0028, 0.0111, 0.0051, 0.0042, 0.0042 here (0 of 8). With soil Cc 1e-4 it is 1 of 8, so it is the
  compacting path, not the amount of compaction, that moves the last particles' settling later.
- `snow/column` was WRONG at base and still is (top 21.41 to 21.15).
