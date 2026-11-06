# Granular streams and impacts (#179), branch `spray`, worktree `~/Projects/pixel-game-4-spray`

Hand-over. Stopped at the weekly usage cap (95%) before any behaviour change; nothing here is merged and no
measurement has completed yet. Brief: `docs/plans/round-two-claude.md` section 3.

Current handover: “Rebound trace and wrap-up, 6 Nov” at the end (after “Performance pass, 6 Nov”). The earlier checkpoints
below are historical.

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

Contact live repeat complete (202759d binary; small CSV/PNG captures):

```
gravel-23: ejecta mean246.76/sample, speed median0.761 p901.313 max7.349m/s; waited tick15.546ms; max collision/eject/fallback counts [228, 37, 95]
gravel-6: ejecta mean1.40/sample, speed median0.645 p900.784 max0.999m/s; waited tick6.121ms; max collision/eject/fallback counts [13, 3, 2]
sand-23: ejecta mean1067.64/sample, speed median0.803 p901.771 max13.775m/s; waited tick17.215ms; max collision/eject/fallback counts [280, 161, 100]
sand-6: ejecta mean1.72/sample, speed median0.572 p900.650 max0.755m/s; waited tick6.527ms; max collision/eject/fallback counts [22, 16, 1]
soil-23: ejecta mean1307.80/sample, speed median0.816 p902.241 max12.256m/s; waited tick16.851ms; max collision/eject/fallback counts [310, 104, 126]
soil-6: ejecta mean3.24/sample, speed median0.574 p900.637 max1.729m/s; waited tick6.080ms; max collision/eject/fallback counts [15, 9, 1]
```
All runs stayed within the original guards. Fallback includes a full contact cell or a COM above calm; both retain ordinary MPM.

## Dust contract (implementation in flight)

A granular row's optional `fines_fraction` allocates whole source parcels with a deterministic1/65536-parcel
quota, not a per-pixel probability. Sand1%, gravel0.5%, soil5% are MODEL aerosolizable shares. FHWA's clean
sand/gravel classes have<5%passingNo200; that is a range anchor, not a measured airborne fraction. Soil5%is a
model subset of its silt/clay. Only an energetic contact releases a selected parcel. Until accepted into the air
inbox it remains owned matter; a full/closed destination counts a refusal and leaves that matter intact.

Mineral dust has its own carried quantity, not soot. Its unit is rho_reference*s^3/2^20kg, the scatter's fixed-point
mass unit. Whole-parcel removal and inbox addition transfer the same integer units. Conservative donor-cell fluxes
carry it with the air; each face also limits donor mass and receiver capacity. A solid below receives a deposited
dust account; covered dust deposits locally, never drains through a wall. Deposits and injected/outflow tallies
use low/high32-bit words. An energetic parcel's enthalpy follows its mass into the air. Phase changes clear its
old nozzle profile before a liquid can be emitted as mineral dust.

Representative mineral fines are5um diameter (MODEL), density2650kg/m3 (quartz, USGS SIR2008-5219
https://pubs.usgs.gov/sir/2008/5219/pdf/SIR08-5219_508.pdf). Stokes settling uses g(rho_p-rho_air)d^2/(18mu),
mu1.81e-5Pa s at293K, LLNL-TR-654366 section3.2.2:
https://narac.llnl.gov/sites/narac/files/2024-02/LLNL-TR-654366.pdf . One mineral tint is a look choice;
this is not a per-mineral optical spectrum. The production law test checks exact dust+grain mass, Stokes centroid
fall and wall blocking. A blocked-face test caught double counting and is being rerun after correcting that face.

## Next stage, explicitly not built here

- **Dense/dilute coupling**: Yue et al., *Hybrid Grains*, TOG37(6),283,2018:
  https://www.cg.it.aoyama.ac.jp/yonghao/siga18/abstsiga18.html . MPM handles the packed interior; discrete contact
  handles the free surface and dilute flight. Use occupancy/packing hysteresis to avoid switching every substep,
  stable parcel IDs, and one motion/mass owner through enrichment/homogenization. Bound pair lists and log overflow;
  fast grains remain off the pressure solve until their full rim speed is calm. Tests: transition mass/momentum,
  drag/terminal speed in air, angle/count/speed distributions, repose and no new creep. This branch's bounded hose
  contact cell is a closure inside MPM, not that general density-based switch.
- **Soil clods**: depend on cohesive equilibrium (#183), moisture (#160/#139) and material-state bonds/damage (#169).
  Add history-dependent bond strength and a fracture-work account, then let impact energy break a bonded region into
  clods and fines. Per material-state.md use a damage field rather than an unbounded pair-bond graph. Verify clod
  mass, fracture energy, residual motion and damp wall slabs. Do not imitate slabs with random particle deletion.
- **Per-particle grain size**: draw a bounded size distribution at the source, record the seed/size with the parcel,
  and use it consistently in nozzle agitation, splash, air drag, permeability, settling and look. Size segregation
  needs its own law/case. Version any extended particle/save record; Part.r is typed flags/seed only when Part.b==0; beans keep their packed rest coordinate.
  Existing `grain_diameter_m` stays the liquid-settling opt-in until a deliberate unified contract replaces it.


### Latest verification work

Dust's exact integer ledger passes every tick in all six5s hose runs (target/spray/after). The production GPU suite
passes mass, momentum, KE, Stokes fall, wall blocking, full-inbox ownership, bean-state exclusion and shader loops.
Native/wasm clippy pass; all three web builds completed before the following refinement, so rebuild them again.
Review of weak normal-pressure rebounds exposed contact loss across one grid-cell boundary. Candidate now uses
two fixed shifted2x2-cell contact patches (same32-parcel ceiling), with separate non-overlapping writers in each
pass. Resolved velocities feed the second pass and gravity is applied once. Dust drag KE is transferred to heat.
The updated law suite is running at target/spray/laws-final.txt; build/pilot/live comparisons still pending.
No guard, case band or mass has changed. Do not claim this refinement reviewed until it has run.

A browser fixture tools/spray-stills.mjs captures the same12cm gravel hose against the right wall on high before
and after, at2Hz PNG /10Hz stats, with frame intervals reduced online. It also makes an8-frame strip. The native
before captures are retained in Movies/jelly-spray/before. Recheck disk before captures (last15GiB free).

### Explicit ejecta flight candidate (latest resume point)

Single-cell/shifted-patch impulses were damped again by the next PIC gather: normal-pressure outgoing speed stayed
about1m/s despite correct instantaneous laws. Ejected parcels now have explicit flight ownership in Part.r (only
when b==0). p2g/friction/sleep exclude that flight from dense matter; g2p reuses the bounded gravity/drag walk until
it leaves the source bed and touches coupled matter again. Solid rebounds use row restitution and subpixel hops
return to dense contact. This is an explicit launch state on the GPU, not an automatic density-based MPM/DEM switch.
Mass stays in the same parcel. Flight speeds have a separate50m/s/nonfinite/walk guard, are still exposed to the
viewer guard, and do not size pressure CFL while airborne. Re-entry publishes its speed for ordinary CFL sizing.
The unchanged WALK ceiling also bounds the flight. No guard is loosened.

Latest checks pending: target/spray/laws-flight.txt (GPU laws, now includes pressure-grid exclusion and ballistic
motion), build-flight.txt, clippy-wasm-flight.txt, build-web-flight.txt. Source is not yet committed after202759d.
Next: inspect those logs, run a gravel pilot, then final six-run capture; gate, budget, commit/push rebuilt web,
central branch viewer, viewer/pad/layout/game checks. tools/guns-stills.mjs --hose routes to spray-stills.mjs so
other worktrees' gpuwait sees the capture. Baseline high wall capture completed in target/spray/web-before:
mean20.47ms/max108.4ms (includes screenshot disturbance), before sourcec9d9f50;8compressed frames plus strip.
A temporary baseline viewer at pixel-game-4/public/capture-spray-baseline-20261105 must be trashed after copying
its captures to Movies. Last free disk15GiB. Keep STATE.md untouched. Then objects1b/1c; Darcy untouched.

### Gate-green source checkpoint

Full gate now passes196/0/3; all three web builds are rebuilt. The loose-flight law verifies ballistic velocity,
position and pressure-grid exclusion, while separate guard counters still cover its speed/finite/walk state.
A3s normal-pressure gravel pilot now gives8.07outgoing parcels/sample, max2.445m/s (the5s baseline0.32/0.576;
this pilot is not the final matched comparison). Dust ledger closes every tick. target/spray/flight-pilot/ holds
small CSV/PNG evidence. Dry friction now uses the same verified packed-lane layout as cohesion, retaining its own
law and0Pa soil; production odd/even coverage passes. Final matched six-run capture, regressions and budget are
running in /tmp/spray-final-validation.sh; logs target/spray/{gate,cases,budget}.txt and final/. Browser checks and
final handover remain pending. No case band, allocation, substep cap, loop ceiling or runaway guard changed.

### Matched five-second result, 7f16869

Same nozzle, drop, six seeded300-tick runs as baselinec9d9f50. Rows are normal/high pressure; outgoing means
parcels per10Hz sample outside the stream, maxima m/s. Baseline -> final:

| material | outgoing count normal/high | outgoing maximum normal/high | waited tick ms normal/high |
|---|---|---|---|
| gravel | 0.32/194.08 -> 6.48/515.00 | 0.576/1.562 -> 2.688/11.615 | 6.449/16.203 -> 11.210/22.930 |
| sand | 0.04/207.88 -> 27.48/1816.40 | 0.555/5.072 -> 2.105/11.631 | 6.248/16.814 -> 10.884/24.217 |
| soil | 2.72/440.00 -> 22.08/1291.48 | 1.994/5.341 -> 1.688/12.174 | 5.887/16.679 -> 11.105/25.940 |

Dust ledger closes exactly every tick, with total injected normal/high units gravel7,549,748/88,709,539,
sand20,132,664/382,520,616 and soil89,967,834/941,935,959; no outflow. Those units are the existing particle fixed
mass quantum, not a gas concentration. Stream spread is intentionally modest: gravel's high-pressure extent at
1.05m is12.758 ->13.336cm. Normal low-speed gravity contraction remains; a universal widening fan is not claimed.
These waited ticks include the feature's real overhead and are not a quiet-device baseline. No acceptance band
was changed. Final fixed budget and browser verification are recorded below when complete.

Fixed budget at7f16869: sand/mix worst total7.03/6.21ms of10, friction2.73/1.69ms of3. Existing air0.47/0.15,
heat0.16/0.12 and view0.31/0.27 remain OVER; load7/GPU70% marks the run BUSY, not a quiet verdict. Neither the
allocations nor limits changed.28 targeted cases ran; among the23 shared with the retained pre-cohesion master
baseline, no PASS becomes WRONG. Existing rest look/speed, flour/water, soil-on-snow and snow/column WRONGs remain.
The last two are solved on cohesion and deliberately not copied as material constants into this independent branch.
Baseline evidence: cohesion/target/cohesion/before-regression.log; current target/spray/cases.txt. Generated history
is restored after runs. Viewer, pad and all five layout sizes pass at the committed central viewer.

### Final handover, 5 Nov 22:11

Source7f16869 is pushed, rebuilt and served at https://pixel-game-4.projects.localhost/b/spray/. Gate196/0/3;
viewer/pad/layout pass; game-check exits0 with exactly known WRONG walk, fire-recoil, blast-ground and pool.
High wall-hose before/after uses the same fixture,8compressed frames at2Hz with10Hz stats: mean frame interval
20.47 ->50.49ms, max108.4 ->249.56ms, p95 histogram bucket<51 -><167ms. Screenshot disturbance is included in both.
The final sample remains at2substeps and6.98m/s vmax, with no guard or page errors. This is visibly slower under
heavy sustained spray; the cost is not hidden by wider bands or a larger frame allocation. Native fixed-budget
results and matched hose cost are above. Performance remains an optimization seam in this feature.

Evidence is in ~/Movies/jelly-spray/{before,after,web-before,web-after}/ (native PNGs/CSV and browser strips/stats).
The temporary baseline public viewer was trashed. No big raw capture was created; disk stayed16GiB free. STATE.md
was left alone. This slice includes nozzle spread, conservative rebound/splash, explicit ejecta flight and fines
in air. It does not implement automatic density-triggered DEM, clod fracture or wetness suppression; the contracts
and deferred dependencies are described above. No merge to master. Next job is objects1b/1c, after merging master
into objects. Darcy#182 remains unchanged waiting on#160.

### Performance pass, 6 Nov (spray-perf-agent)

Ticket #179 said the branch adds about 5 ms per tick at normal pressure. Measured, the closure's GPU cost was about
0.3 ms per tick and the dust's heat/air pass 0.55 ms; most of the 5 ms in the matched table above is the shared
machine (four other agents, load 5-30), since water, with identical kernels on every build, swings 3.5-14 ms.

`crates/harness/examples/sprayperf.rs scene`: scene spray (gravel hose 487 Pa, 3 m, measured while pouring), high
(the same at step 23), heap (5 s of the hose then 5 s at rest, measured with no jet) or water. Prints the waited tick
and one substep plus the heat pass timed on the GPU by kernel. It uses only master's API, so the same file builds on
master. Runs here interleave master, e01d6b7 and the new build, the order rotating per rep.

Changes (09911fe, bd6e39d), five dispatches per substep instead of six:
- Occupancy is cleared once a substep and counted once, by the second partition. It leaves loose parcels out and the
  first partition's resolve sets some loose, so the second partition's count is the one g2p always read; counting it
  in the first (09911fe) changed landings and the resting heap, which bd6e39d put back.
- spray_bins ORs an incident bit into the bin's count word; spray_resolve reads one word and returns for a resting
  cell without loading a parcel, and clears its own bin. resolve dispatches over its partition's 2x2 cells only.
- The closure is encoded only when a granular jet poured this tick (`Spray::jet`) or the last readback's stat word 7
  saw a loose parcel or a jet parcel above a quarter of its incident speed (`Spray::pending`, set in g2p). The
  approximation: a parcel kicked from rest straight past sqrt(400 g d) by something other than the hose could miss
  its splash for the 1-3 ticks of readback lag. While the hose runs it is always on, so the matched runs are the
  same code path.

GPU ms, spray kernels per substep (2 substeps; high 3), medians of 3 v3 runs, e01d6b7 -> now:

| scene | spray kernels per substep | heat+air per tick | GPU per tick master / e01d6b7 / now |
|---|---|---|---|
| spray | 0.150 -> 0.105 | 0.55 -> 0.56 | 4.90 / 5.33 / 5.75 |
| high | 0.430 -> 0.404 | 0.76 -> 0.89 | 21.19 / 13.69 / 14.91 |
| heap | 0.093 -> 0.032 | 0.57 -> 0.58 | 5.57 / 4.07 / 4.08 |
| water | 0 -> 0 | 0 -> 0 | 3.65 / 3.26 / 2.64 |

Whole-tick GPU sums move with contention (water's identical kernels give 2.6-3.7), so read the first two columns.
Master's high hose takes 4 substeps to the branch's 3, so the branch is cheaper there. Waited tick medians and spread
are in the ticket; pooled over all runs they are spray master 6.2, e01d6b7 7.0, now 8.2-8.9; heap 5.0 / 4.6 / 5.9;
water 3.8 / 3.5 / 4.1, every one with a tail to 10-18 ms under load. Raw: target/perf/{before,after,v2,v3}.

What is left, and why it stays:
- Heat and air, 0.55 ms a tick, is the dust. pour.rs turns heat on for the fines; Stokes settling at about 2 mm/s
  keeps 3 m of dust aloft for some 25 minutes, and heat never turns off once on. Air carries 9 quantities now (6 on
  master); carry is 0.37 ms of it. A later optimisation could skip carrying an all-zero dust quantity.
- spray_resolve is the remaining closure cost in a live hose: real incidents, up to 32 parcels sorted per cell.
- In the resting heap three loose gravel parcels skate along the floor at 0.5 m/s for good and keep the closure
  encoded (0.03 ms a substep): loose_move lands a parcel on a wall hit only when its whole speed is under sqrt(g s).
  Logged as pixel-game-4#211, not changed (behaviour).

Behaviour, matched sweep (tools/spray-sweep.sh's six runs, alternating the two builds, target/spray/perf-after):
gravel and sand at step 6 reproduce 7f16869 to every digit on both builds, dust units included (7,549,748 and
20,132,664). The rest are not deterministic run to run on e01d6b7 itself (high rows: gravel 515.00/534.20, sand
1816.40/1488.80, soil 1291.48/1494.60 outgoing a sample), and the new build lands inside that: gravel 485.68, sand
1445.92, soil 1599.24. Soil at step 6, ten runs each (target/spray/perf-soil): the runs fall on a handful of exact
outcomes, five of them (22.76/2.237, 21.60/5.116, 21.96/5.116, 22.08/1.688, 22.32/1.978 outgoing/max m/s) on both
builds; 21.72/8.744 came up 3 times in 11 on the new build and not in 11 on e01d6b7 (not significant, p about 0.2).
GPU laws pass, with new checks for the pending flag and the emptied bin.

### Rebound trace and wrap-up, 6 Nov (spray-perf-agent)

Robin on /b/spray/: no visible change at the impact, "gravel still looks like liquid", "a few little puffs of sand
dust but it's not enough". Then: draw the fine details to a close. The trace below was run; nothing in the physics
changed after it. The three fixes are tickets #225, #226, #227 (related to #179), not built.

`crates/harness/examples/spraytrace.rs material step [warm 150] [traced 25] [drop 3]`: same hose and canvas as
spraymeasure. `GpuMatter::trace` (lib.rs, tick.rs) submits each substep alone and keeps every particle after it; the
dispatches are unchanged and gravel at step 6 reproduces to the digit. A parcel whose IMPACT flag is newly set (the
closure picked it, as incident or ejecta) is followed for ten ticks. Nominal is e times the incoming speed for an
incident, 0.2 times the paired incident's speed for ejecta (SPRAY_EJECT_SPEED). The default viewer step is 6
(hose.js TAP_STEP), so the six fixtures cover it. Raw: target/spray/trace-before/*.txt.

Speeds are medians, m/s; rise is the highest point reached above the tag point within ten ticks, px (1.5 cm).

| fixture | arrivals picked | never loose | nominal | 1 substep | 1 tick | 5 ticks | rise med / p90 px |
|---|---|---|---|---|---|---|---|
| gravel 6 | 81 of 98 (83%) | 47 of 64 (73%) | 2.68 | 3.71 | 1.10 | 0.05 | 0 / 6.0 |
| gravel 23 | 2542 of 7377 (34%) | 1776 of 1840 (97%) | 4.67 | 10.33 | 3.87 | 0.80 | 0 / 0 |
| sand 6 | 183 of 300 (61%) | 121 of 155 (78%) | 1.71 | 1.83 | 0.49 | 0.07 | 0.2 / 2.4 |
| sand 23 | 5379 of 25176 (21%) | 3956 of 4003 (99%) | 2.23 | 5.12 | 1.54 | 0.70 | 0.4 / 11.2 |
| soil 6 | 190 of 373 (51%) | 127 of 140 (91%) | 0.64 | 2.28 | 0.91 | 0.10 | 0 / 2.9 |
| soil 23 | 4350 of 22409 (19%) | 3342 of 3381 (99%) | 1.00 | 7.94 | 1.87 | 0.78 | 0.8 / 10.8 |

The parcels that do go loose (gravel 6: 17 of 64; gravel 23: 64 of 1840) fly: gravel 6's land in matter after a
median of 7 substeps with a median rise of 6 px (9 cm); gravel 23's p90 is 24 px (36 cm). Rise histograms, px,
bins [0,1) [1,2) [2,4) [4,8) [8,16) [16,32) [32,64) 64+:
- gravel 6: 51 3 2 3 4 1 0 0; gravel 23: 1778 17 9 16 12 3 5 0
- sand 6: 105 24 21 5 0 0 0 0; sand 23: 2115 197 344 576 737 34 0 0
- soil 6: 100 19 15 6 0 0 0 0; soil 23: 1728 169 333 550 513 88 0 0

Loss by cause, largest first:
1. The rebound stays in the stream (73-99% of picked parcels). Their speed one substep after the closure is above
   nominal (gravel 23: 10.4 against 4.7), so the closure did not slow them: it sent them on downward, dot(cu, normal)
   <= 0, so they never go loose and MPM takes them to under 1 m/s within five ticks. From the code, not instrumented
   separately: spray_resolve reflects about `bed`, the mass-mean velocity of the other parcels in the 2x2 contact
   cells (granular_contact.wgsl:125-137), and in a stream most of those are the incoming stream, so the relative
   speed is small and the outgoing velocity is the stream's. Every unpicked parcel in the cells is also set to one
   shared `receiving` velocity (line 152), itself an averaging.
2. Arrivals never picked (17-81%): one incident per 2x2 cell per substep; at step 23 four in five incident-grade
   arrivals go straight into MPM. Fallback cells (full bin or COM above calm) are in this count too, since they set
   no flag.
3. Loose parcels landing in matter after 6-16 substeps: the occupancy test lands a loose parcel in any occupied cell
   once it has been clear, which near a stream is the stream.
- Not causes: the calm and energy rescale (1-substep speeds are at or above nominal; calm is 14.4 m/s at 1.5 cm,
  lib.rs calm_speed: 2 substeps x cfl 4 x h 3 cm x 60 Hz); idle skip and readback lag (the hose sets Spray::jet every
  tick it pours); placement inside matter was not separated from cause 3.

Proposed fixes (tickets, not built):
- #225 gravel as discrete stones. A dense/dilute switch keyed on median_grain_m against pixel_size_m (gravel 8 mm is
  half a 1.5 cm pixel; at x10 world scale it is continuum again, #218), not on the material name. A gravel parcel in a
  dilute neighbourhood (the stream, an ejected stone) flies on the loose path (7f16869), collides with restitution
  and Coulomb friction against matter and grains in flight, and rejoins MPM only at rest on or packed into a dense
  region. Loose parcels are already out of the bins, so a discrete stream would also fix cause 1 for gravel: the
  closure's `bed` would be the bed. For sand and soil (continuum) cause 1 needs the bed frame taken from the
  parcels that are not arriving (not JET, or below the incident speed); that change is small and is the next thing
  to try under #179 itself.
- #226 dust drawn by Beer-Lambert: transmittance exp(-k rho L), k for few-micron mineral dust (about 0.6 m2/g, to
  source), L the cloud's faux-3D depth (about its width, capped at world depth, #215 rule in robin-feedback.md),
  instead of a tint at an arbitrary opacity. No mass or physics cost; measure first whether the current draw is
  fainter than the law.
- #227 soil puffs harder than washed sand: shares now sand 1%, soil 5%, gravel 0.5% (materials.toml
  fines_fraction, FHWA-sourced range); check the released mass against impact energy and move within the range only.

Commits: 490289a (trace). No wasm published after ad5e249; the published viewer is the perf pass.

