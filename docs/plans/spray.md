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

## Corrected baseline, 5 Nov evening

The inherited harness confused canvas coordinates with world metres: nozzle201.6screen px is not3.024m in this
viewport. Corrected through the same fitted look transform as Live::to_world. Nozzle is now(3.06,3.06)m, floor0.06m,
3m drop,8world-pixel/12cm nozzle,1.5cm pixels. Samples10Hz; waited every tick, original50m/s/substep/nonfinite guards.
No material/solver behaviour changed.5s runs, last2.5s summarized; ejecta means particles outside the12cm incident
column and below0.6m, moving up or sideways >0.5m/s. This counts moving parcels, not unique physical pebbles.

| row / pressure step | exit m/s | width std at1.05m cm | extent cm | outgoing/sample | median / max m/s | waited tick ms |
|---|---:|---:|---:|---:|---:|---:|
| gravel6 |0.736|1.759|10.043|0.32|0.530 /0.576|6.449|
| gravel23 |21.466|3.432|12.758|194.08|0.698 /1.562|16.203|
| sand6 |0.780|1.903|9.278|0.04|0.555 /0.555|6.248|
| sand23 |22.768|3.466|11.540|207.88|0.907 /5.072|16.814|
| soil6 |0.865|2.176|10.992|2.72|0.561 /1.994|5.887|
| soil23 |25.259|3.473|12.644|440.00|0.883 /5.341|16.679|

486.9Pa at6,414720Pa at23. High-pressure exit is already above calm before this feature; rebound/ejecta may not
raise that ceiling. Logs,10Hz CSVs and compressed PNGs: target/spray/before/. Before stills also in Movies/jelly-spray.
The earlier numerical notes above are superseded. CPU matter stays frozen; soil remains0Pa on this independent
branch until cohesion is integrated upstream. Do not copy its material strength without its solver.

Physical distinction: a free-falling hopper stream can narrow under gravity (Royer et al.2009 supplementary,
https://jfi.uchicago.edu/~jaeger/group/JaegerGroupPapers/granular/2009RoyerGranStreams_Supp.pdf , sectionI), so a fan
angle is not a universal measured property of granular streams. The pressure hose's agitation/spread closure will
be labelled a game model, scaled by d/D; natural contraction stays visible in the baseline. Collision sources:
Beladjine et al.2007 doi10.1103/PhysRevE.75.061305; Ammi et al.2009 doi10.1103/PhysRevE.79.021305 (near60deg mean
ejection from horizontal). No assertion that a generic loam has measured bead restitution.

## Nozzle implementation

`median_grain_m` is an optional granular-only pressure-hose profile, distinct from `grain_diameter_m` (the settling
law opt-in). Sand0.4mm, gravel8mm and soil1mm are MODEL profiles; soil's value represents an aggregate, not loam's
mineral median. USDA medium sand0.25–0.5mm: https://www.nrcs.usda.gov/sites/default/files/2022-09/The-Soil-Survey-Manual.pdf .
FHWA gravel/coarse and clean-fines classes: https://www.fhwa.dot.gov/engineering/geotech/pubs/05037/04c.cfm .
The pressure-hose RMS angle is0.8sqrt(d/D), capped at0.35rad RMS for a one-pixel nozzle (MODEL constants, no measured
hose curve). Uniform angle draws are paired with opposite signs from a separate counter stream. Each parcel's
speed/KE is unchanged; complete pairs have exactly cancelling lateral momentum. No particle count or mass changes.
Pure-law checks cover d/D scaling, measured angular RMS over5000pairs, pair momentum and KE, and zero opt-in.
MPM damps unresolved fluctuations after the nozzle: this step alone is not the deferred dense/dilute model.

Spread-only repeat (same fixture; std/extent at1.05m, outgoing and timings):

```
gravel-23: 1.05 1233 3.618 16.424; ejecta mean27.04/sample, speed median0.565 p900.707 max0.979m/s; waited tick15.048ms
gravel-6: 1.05 239 1.812 9.738; ejecta mean0.20/sample, speed median0.589 p900.622 max0.684m/s; waited tick6.275ms
sand-23: 1.05 1349 3.477 11.928; ejecta mean221.00/sample, speed median0.690 p901.643 max3.723m/s; waited tick17.432ms
sand-6: 1.05 226 1.782 9.264; ejecta mean0.16/sample, speed median0.544 p900.641 max0.796m/s; waited tick6.490ms
soil-23: 1.05 1365 3.520 12.384; ejecta mean428.76/sample, speed median0.842 p901.772 max6.062m/s; waited tick16.253ms
soil-6: 1.05 236 2.027 11.567; ejecta mean3.40/sample, speed median0.562 p900.622 max0.676m/s; waited tick5.935ms
```
Native/wasm clippy and the nozzle law test pass. These are waited timings, not quiet GPU-budget verdicts.

## Contact closure checkpoint

ADR0098 explains the cell model and its limits.32-parcel bounded bins are sorted before resolving one incident per
cell/substep. Restitution and the Froude-scaled splash function allocate actual bed parcels; the remaining bed takes
the reaction. Any energy/calm constraint scales velocities about COM, so linear momentum stays closed. The test
runs production WGSL for two grain sizes and three speeds and checks unchanged mass, momentum, KE, nominal
rebound/ejection speed and count, and calm. All GPU-crate tests, including loop ceilings, pass. The old rendering
shader spray.wgsl is preserved; contact is granular_contact.wgsl. The same six live fixtures are running to
`target/spray/splash/`; no claim about live ejecta until they finish. Counters distinguish collisions, outgoing
parcels and counted fallback cells. No guard or band changed. Dust comes next, from owned material fines.
