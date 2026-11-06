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
5. [ ] Cases: `data/cases/32-compaction.toml`, 3 m snow and sand columns (top drop, `mass_worst` every tick,
   `density_kg_m3` in 60 px bands, `line_kg_m3` the law's state) done and passing on the CPU; the full suites before
   and after on both paths, and CPU against GPU, running. Baselines: `/tmp/compaction-work/base-{cpu,gpu}.jsonl`
   from a build of the base commit; `cmp.py base new [filter]` compares.
6. [ ] gate, budget, build-web, wasm commit, branch-viewers, viewer-check, stills in ~/Movies/jelly-compaction/.

## Numbers

Expected (line integrated down a 3 m column): snow 300 drops 9.5 px, bottom 327 kg/m3; sand 0.5 px, bottom 1608.
Measured, CPU, snow 3 m, mean from 3 s: top particle 190.1 (line 190.0); column density 0-60 px 323 (line 324),
60-130 316 (315.5), 130-185 306 (305.9); the law's state 327.5 at the bottom 20 px (326.4), 306.4 at the top (305.9).
Sand: top 199.2 to 199.7 creeping up over 6 s (line 199.0); 0-60 px 1609.5 (1606.7); law's state 1607.4 (1608.0).
Mass moved by 0 every tick on both.

10 px bands scatter about 5 % in the column's density (rows of particles layer; the dilation itself is within 0.3 %
of the line in every band), so the cases judge 60 px bands. Profile script: `/tmp/compaction-work/profile.py`.

CPU settling: a compacted grain that settles becomes a whole loose pixel; the extra particles a full pixel cannot
take stay awake (640 of 12 000 in the snow column). The cases run with settling off; the GPU does not settle.

## Waits on Robin

- Snow spawns at 300 (settled), put on Abele & Gow's line at 7.1 kPa. Fresh snow at 210 would squish 45 px in 3 m
  instead of 9.5, but changes every snow case. It is one line in `materials.toml`.
- A pile of 1 to 2 m of snow does not reach 400 to 550 by its own weight, which takes 0.1 to 0.5 MPa. Deep-pack
  densities are creep and sintering over days.
