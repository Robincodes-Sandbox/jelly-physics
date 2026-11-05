# Granular streams and impacts (#179), branch `spray`, worktree `~/Projects/pixel-game-4-spray`

Hand-over. Stopped at the weekly usage cap (95%) before any behaviour change; nothing here is merged and no
measurement has completed yet. Brief: `docs/plans/round-two-claude.md` section 3.

## Done

- Worktree and branch `spray` from master c797a15, pushed. Ticket pixel-game-4#179 started (no notes yet).
- `crates/harness/examples/spraymeasure.rs`: `spraymeasure <material> <step> <ticks>` puts the hose straight down
  (aim 0, 8 px nozzle) 3 m over the sandbox floor on the live GPU path (nozzle y 3.02 m, floor y 0). `step` is the
  viewer's pressure step 0..23 (default 6, top 23), as hose.js `pressure`. Over the second half it prints the stream's
  width against distance from the nozzle (flying particles only, 10 cm bins: std and extent of x) and the particles
  leaving the impact zone (speed above 0.5 m/s up or sideways, outside the stream): count a sample and speeds.
- `tools/spray-sweep.sh <out dir>`: gravel, sand and soil at step 6 and 23, one file each.
  Build: `cargo build --release -p jp-harness --features gpu --example spraymeasure`. Source /tmp/bb-wait.sh and
  `gpuwait` before running (another agent's inspect-darcy was holding the GPU, so no sweep finished).

## First numbers (the first example version, a looser ejecta definition; rerun the sweep for the record)

Gravel, step 4000 Pa, exit 2.11 m/s, 3 m drop, impact about 7.9 m/s:
width std 3.35 cm at the nozzle falling to 1.9 cm at 1.9 m (extent 10.5 cm to 8.5 cm): the stream only narrows
(continuity as it speeds up), it has no spread of its own. Particles leaving the zone: median 0.55 m/s, max 1.4 m/s
(0.18 of impact speed at most), about 100 a sample, which includes heap creep; nothing flies. Gravel at step 6
(487 Pa, 0.74 m/s): stream extent 10.4 cm to 8.8 cm over the first metre, no particles above 0.5 m/s leaving.

## Next, in the brief's order

1. Measure: run the sweep, put the table here and in `tix note pixel-game-4#179`.
2. Material columns (an edit to `data/materials.toml`, `crates/materials/src/lib.rs`, `contract.rs`, was written but
   the cap stopped it before it applied): optional granular `median_grain_m` (sand 0.4 mm, gravel 8 mm, soil 1 mm),
   `fines_fraction` (sand 0.01, gravel 0.005, soil 0.05, game choices inside the cited ranges), and `restitution`
   allowed on granular rows (sand 0.3, gravel 0.4, soil 0.1; Beladjine et al. 2007 range 0.3 to 0.6, from memory).
   Do not use `grain_diameter_m`: it switches on the Ferguson and Church settling law in liquids.
3. Spread at the nozzle: in `crates/gpu/src/live/pour.rs` `jet()`, give each granular particle a velocity fluctuation
   across the aim, sigma_theta = K sqrt(d / D) with d the row's median grain and D the nozzle width in metres, K about
   0.8 (3 degrees for sand at a 12 cm nozzle, 12 for gravel; a game choice anchored on "granular jets fan by a few
   degrees"), drawn from the existing `taken::seed` style hash so it stays deterministic. A pure function in
   jp-gpu with a law test (angle against d/D, zero for a row without the column, mass untouched).
4. Bounce and splash: in `g2p.wgsl`'s grain branch, the particle's velocity before it takes the grid's `vg` is the
   incoming one. When it is fast (above about 20 sqrt(g d)), moving down, and the grid has stopped most of it, rebound
   it with the row's restitution and, with probability from the splash function (ejected count about 0.03 v / sqrt(g d)
   per impacting grain, Beladjine 2007 and Kok and Renno 2009, from memory), throw it at 0.1 to 0.3 of the impact speed
   at a broad angle about the surface normal (the direction of the velocity change). Cap at the calm speed
   (`Matter::calm_m_s`) so the substeps do not rise; no particle is created, so mass is exact. Needs the row data in
   the GPU: g2p is at its ten-buffer limit, so widen `settling` (lib.rs:421) to two vec4 a material (d, restitution,
   fines, spare) rather than add a binding. Law tests: rebound and ejecta speeds against the Rust copy of the splash
   function.
5. Dust: the air takes puffs through `heat.puff` (heat.rs:419, at most 8 a tick) fed by jp-play's `impact/puff.rs`
   (soot standing in for dust, settling not modelled in the air). From the GPU, log impacts above an energy threshold
   into a small event buffer read back with the tally, cluster them to at most 8 puffs a tick, and keep mass exact by
   deleting a whole particle when a per-material fines accumulator crosses a particle's mass (the deleted particle's
   mass is the dust released). Stokes settling of the fines is not in the air grid: say so, or add a settle term to
   the air's soot.
6. The next-stage write-up below.
7. Then: tests, gate, web build, `tools/branch-viewers.sh spray`, viewer-check, pad-check, layout-check, game-check
   (known WRONG: walk, fire-recoil, blast-ground, pool), frame times with `HIGH=1 node tools/guns-stills.mjs` or a
   hose strip on gravel at a wall before and after, stills to `~/Movies/jelly-spray/`, `tix review`.

## Overlap with other branches

Cohesion (#183) and Darcy (#182) both touch the friction and g2p kernels; step 4 edits `g2p.wgsl`'s grain branch and
the `settling` table in `lib.rs`, the likeliest conflict (the wasm files conflict on every merge: take either side and
rebuild).

## Next stage (to write up in full, not built)

The dense/dilute switch (hybrid MPM-DEM, Yue et al. 2018: particles whose neighbour count falls below a threshold
leave the grid and fly as discrete grains, re-entering the grid on contact); clods for soil from bonds and damage
(#169, after the cohesion job); per-particle grain size from the pour's distribution (material-state.md).
