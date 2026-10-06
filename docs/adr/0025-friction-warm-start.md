# 0025 Friction warm started, quiet bands skipped

Status: accepted, 2026-10-06. Amends 0020 (frictional grains: the solve) and 0023 (the sweep count). PHYSICS_VERSION 3.

## Context

After 0023 the friction's 90 sweeps were 34 % of a substep on `cost/gravel-into-water`, the largest pass. The
research of `docs/research/2026-10-06-speed-2.md` put warm starting and convergence checks first (Catto's Solver2D,
Box2D's accumulated impulses; Wang, Servin and Berglund 2015 for granular PGS): a heap at rest needs nearly the same
stress every substep, and Gauss-Seidel from zero spends most of its sweeps finding it again.

## Findings

- A global early exit does not fire. On `cost/sand-pour`, checked every 10 sweeps at a tolerance of 1e-4 m/s, 264 of
  300 substeps ran all 90; at sweep 90 the median largest face change was 1.7e-2 m/s. Somewhere grains always flow.
  The checks cost more than they saved (91.4 G to 93.8 G instructions).
- Skipping bands instead, a band whose own last visit and both neighbours' moved no face by more than the
  tolerance: 90.7 G. Small, but free, and it grows as a scene comes to rest.
- With the warm start, the sweep count stops mattering much. At 30, 45 and 60 sweeps the granular cases keep their
  verdicts; sand repose wanders between 34.7 and 37.7 deg around the band's top (36) at every setting, base
  included, which reads as a chaotic heap rather than a trend. At 30 sweeps strata 0.1 m splashed 9 oil particles over
  its left wall after the grain drop and out of the world; at 45 and 60 it kept all 21552.

## Decision

- Each stress row starts from the impulse its place in the world held at the end of the last substep, scaled by the
  ratio of the substeps and clamped to its new bound (`granular::Warm`, keyed by world cell: the grid's origin moves).
  The kept impulses go onto the faces in one wavefront sweep before the solve, so each face's sum has the serial
  order. A substep with no grains clears it.
- This is the one physics state the matter solver carries between ticks outside the particles. Nothing restores a
  solver from a snapshot, so replays and hashes are unaffected; a world loaded mid-run would start the friction cold,
  as the first substep does now.
- A band sits a sweep out when it and both neighbours moved no face by more than `friction_tolerance_m_s` (1e-4) on
  their latest visits. In the wavefront, band b - 1 has done this sweep and b + 1 the last, as in the serial order,
  so the choice is the same on any thread count.
- `friction_iterations = 45`.

## Measured

Instructions retired, `RAYON_NUM_THREADS=1 jp cases cost/ --jobs 1`: 91.4 G to 80.3 G (30 sweeps would be 76.9 G).
The viewer's heavy pour in wasm under Node (tools/wasm-bench.mjs): 152 G to 126 G.

Cases: the same verdicts apart from the wall-clock speed bands. `jp report`: 18 WRONG against 19; sand-pour 0.05 m's
spire check now passes (aspect 0.756 against 0.786). Repose at 0.05, 0.1, 0.2 m: 39.5, 38.8, 39.3 deg against 39.6,
41.8, 37.5, all still WRONG above the band, as before.

Hashes agree on 1, 3 and 8 threads and between native and wasm (scenes 1 and 2 at 0.05 m for 900 ticks, strata at
0.03 m for 800).
