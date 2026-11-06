# Compaction (branch `compaction`, pixel-game-4#180)

The hand-over. Design and sources: ADR 0096. Fit script and fetched sources: `/tmp/compaction-work/ncl.py`,
`/tmp/compaction-src/` (scratch, not committed).

## Steps

1. [x] ADR 0096 and this plan.
2. [ ] materials: keys `void_ratio`, `compression_index`, `compression_stress_pa`, `dense_density_kg_m3` (granular
   may-list in `contract.rs`), `Material::compaction()` (J line) and `porosity()`; rows with sources.
3. [ ] CPU: per-particle volume in `classify` and `particle_to_grid`; `granular::compact` after friction; stop
   zeroing dilation in `elastoplastic.rs`.
4. [ ] GPU: `Part.r` dilation; p2g weight, excess and deficit (acc tail); grid occupancy; mix copy to cell plane 3
   and `rel_at`; friction `rho` by volume, `mats` 2 per id, `compact` entry; upload in `taken.rs`, readback.
5. [ ] Cases: 3 m snow and sand columns (density against depth, top drop, mass exact each tick); existing cases
   before and after, CPU and GPU; CPU against GPU.
6. [ ] gate, budget, build-web, wasm commit, branch-viewers, viewer-check, stills in ~/Movies/jelly-compaction/.

## Numbers

Expected (line integrated down a 3 m column): snow 300 drops 9.5 px, bottom 327 kg/m3; sand 0.5 px, bottom 1608.
Measured: none yet.

## Waits on Robin

- Snow spawns at 300 (settled), put on Abele & Gow's line at 7.1 kPa. Fresh snow at 210 would squish 45 px in 3 m
  instead of 9.5, but changes every snow case. It is one line in `materials.toml`.
- A pile of 1 to 2 m of snow does not reach 400 to 550 by its own weight, which takes 0.1 to 0.5 MPa. Deep-pack
  densities are creep and sintering over days.
