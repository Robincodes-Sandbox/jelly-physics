# 0131 Crowded matter and contact stability

2026-12-14, feat/mixed-matter-performance, #362 and #363.

## Decision

When several masks meet, a fluid cell can have four distinct body neighbours. The old projection accounted for two but the force pass pushed all of them. Keep all four in the projection. The second owner gathers the remaining terms after the body reductions so one lane writes the shared cell. Redraw intersecting stationary masks when a neighbour moves and merge old and new dirty rows for bounded uploads. Cache the other rigid poses during each chamber sweep, refreshing between chambers.

A pressure impulse can arrive several ticks late or after a fracture. Bound a single GPU kick by one cell of rim travel per substep and 6 m/s. Copy the accepted force into both history and readback. The rigid solver accepts at most four pixels of velocity change per tick, capped at 6 m/s, with two pixels of late pose correction swept against terrain and other bodies. The live rigid step limits combined linear and angular rim speed to 18 m/s after contacts, below the 30 m/s viewer guard. These guards dissipate excess energy. A force exceeding them no longer transfers its full impulse.

With moving masks, bound new particle speed by the greater of incoming speed and the speed available from the fastest current inlet or rim plus a fall through the full grid height, summed as kinetic and potential energy. This is a scene-wide numerical safeguard for sealed pockets. Discard the blocked affine component at a wall and both components when a moving mask relocates a particle. The membrane still tears and spills under the criteria in ADR 0130.

## Free streams, #382

With little gravitational head, the inlet speed alone clipped ordinary pressure exchange across the entire grid. A slower stream changed the momentum of water already in flight. Give the pressure guard a minimum allowance of one cell per base substep, capped at half the viewer speed limit. The base interval is independent of the adaptive step count. Keep the existing higher bound for driven or incoming motion. On Metal, the zero-gravity blob and stream check retained all 316 particles and reduced relative momentum error from 0.00400 to 0.000484 against the unchanged 0.001 limit.

## Frame cost

Liquid travel on the live path follows the play pixel up to 2× refinement. At 2× this permits eight fine cells per substep instead of four. Collision walks still test each half pixel. Larger travel can change fine splash trajectories. The minimum substep frequency, grain travel, inlet travel, rim travel and solver iteration counts are retained. Keep the actual peak for the runaway guard. Reduce particle and grain maxima within each workgroup before writing device statistics.

Assemble the four lists of active friction rows once per substep. Only positive-bound rows with positive stiffness participate. Their stiffness is invariant and rows of the same colour share no writable face. The warm start and all 55 sweeps retain their order. Publish counts once from the atomics before the sweeps. Repeated device atomic reads at every lane erased most of the gain on Metal.

## Checks

Run `node tools/mixed-check.mjs URL mixed mixed-2x crowded-short crowded crowded-2x rings cubes jets` on an otherwise idle GPU. Compare the same scenes and resolution. Each long scene warms for 20 ticks and measures 90 presented ticks including a final queue drain. The short case covers the interval before the old build could run away. The 24 arcs are detached quarter rings. The separate `tools/live-stress-check.mjs` pressure-fracture case checks live breakage.

Fail on non-finite pose, an eight-pixel centre jump, runaway body or matter speed, excessive substeps, device loss or a validation error. The jet case applies full pressure for 95 ticks, then checks 35 more for each of water, sand, honey, lava, gravel and mercury. Check complete mass release in `tools/gelatin-check.mjs` and settling and water containment in the live stress checks.

## Measurements

On 14 December 2026, Chromium with Metal, six alternating runs per build against 06415db7. The 2× mix used a 768 × 448 canvas with 0.75 cm simulation pixels and 1.5 cm play pixels. Each received the same paint and nozzle commands. Median end counts were 227,383 and 227,908 particles. Median substeps per tick fell from 3.83 to 2.23. Across all six runs the median FPS rose from 13.36 to 24.63. GPU load varied during the runs, so treat this as a workload measurement. The smaller 1× mix reached about 112 FPS on both builds.

| Build | FPS in run order | Median of run p95 frame times |
|---|---|---|
| 06415db7 | 16.25, 11.96, 11.41, 10.36, 14.76, 15.99 | 95.4 ms |
| Candidate | 23.39, 16.72, 26.42, 25.68, 23.59, 25.67 | 56.75 ms |

The 24-arc and three-cube short case fell from 6,848 buffer writes per frame to 19. Both densities completed the long crowded case. On the previous build the 1× case tripped the speed guard at measured tick 21. The six full-pressure tests reached 29.73, 22.81, 25.26, 19.01, 21.48 and 10.74 m/s respectively, with no centre move larger than 2.92 px.

## CPU backport

The CPU reference keeps its original particle travel and solver. The late collision sweep belongs to the shared rigid library. A CPU live backport would need the same contact impulse budget, pressure head check and separate grain speed measurement. The queue and row packing are WebGPU implementation details.
