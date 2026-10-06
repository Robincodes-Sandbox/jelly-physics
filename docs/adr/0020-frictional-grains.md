# 0020 Frictional grains (candidate A) for speed

2026-10-06. Accepted: Robin saw the filmstrip (report/grains) and said yes; the default for every granular material. Amends 0009. Brief 5.4.

## Context

Robin, voice note 2026-10-06 09:02: the sandbox struggles with a little sand on screen; he wants it five times
faster. The cost is the elastoplastic model's (0009) elastic wave: the substep is global, and one awake grain puts
the whole world on 13 substeps where water needs 2 to 4 (`cost/water-pour-one-grain`). Robin's order is speed, then
look, then accuracy, and the fix must apply to every simulation.

## Decision

Grains are friction on the incompressible solver, not an elastic continuum (brief 5.4 candidate A). They run at the
liquid's substep.

- **Stress rows.** After the projection the deviatoric stress is whatever stops the grains' shear this substep, up
  to the Mohr-Coulomb limit: s = (sigma_xx - sigma_yy) / 2 at cell centres, tau at corners, each a row over four
  faces with its impulse bounded by sin(phi) p + c cos(phi) (the circle's radius, taken per component). Projected
  Gauss-Seidel, `friction_iterations` sweeps in index order (30: 50 and 100 are no closer to the bands and cost up
  to 1 ms a tick more on the sand pour).
- **Terrain is a held face.** Friction against a floor or wall is the same row as friction inside the heap. The
  rigid groups, wall friction and slide cap of the first A are gone.
- **Normal stress.** p is the projection's pressure or the weight of the matter above, whichever is larger. At a
  corner it is taken at the corner's height (the cell centre is half a cell higher) and averaged over its two
  columns. With the projection's pressure alone, a surface step with air on two sides had a quarter of the normal
  stress it carries, and heaps crept flat.
- **Free faces.** Faces with no matter and no terrain on either side carry no velocity of their own: they are
  invalidated before extrapolation. Under A they carried gravity into surface grains (`granular/column-collapse` ran
  to 90 px without it). The elastoplastic model's bands were measured with that leak, so it keeps it until it
  retires.

## Measured

`jp cases --jobs 1`, ms a tick, elastoplastic against frictional: robin-floor 15.44 / 2.51 (6.2x), sand-pour
4.96 / 1.42, mixed-pour 10.84 / 3.27, water-pour-one-grain 5.78 / 1.47, water-pour 1.39 / 1.40.

Laws under A: column collapse runout 61.5 (56 to 80), sand repose 35.2 deg (30 to 36), gravel 36.5 (33 to 42), the
liquid cases unchanged.

WRONG under A, with numbers:

- **Heaps do not come fully to rest.** rest/sand-heap flicker 0.023 (0.001), drift 0.14 px/s (0.05); settle/heap
  has 27 percent of grains still awake at 5 s. A few surface grains keep sliding at 1 to 2 px/s, and grains blocked
  against matter below read a grid velocity of about 2 px/s while their position does not change. Either keeps a
  whole tile awake. The density correction feeds the slide: off, the heap is perfectly still but compacts to
  several grains a pixel (peak 6.5 px against 20).
- **Heaps a little low.** settle/heap peak 19.0 asleep (19.4 to 23.4), 15.0 awake: the awake heap compacts.
- **Sand on water stays on top** (`settle/sand-on-water`: 9.9 against -12 to -4). The layer bridges the tank on wall
  friction with the water's pressure under it; real sand would let water through and finger down.

The report (`jp report`, default switched), against the elastoplastic run of the same commit:

- sand-pour repose, asleep: 0.05 m 28.2 to 35.5 deg (now PASS), 0.1 m 35.9 to 40.8 (now WRONG), 0.2 m 33.1 to
  41.6 (now WRONG). Awake (settling off) the same pours read 31.0, 29.7 and 23.6: the creep again, and a parity gap
  that grows with the pixel. Gravity is 49 px/s^2 at 0.2 m against 196 at 0.05, so the 2 px/s still threshold
  catches a coarse heap mid-slump and freezes it steep. Stopping the creep closes both.
- sand-pour stream gap at 0.2 m 1.95 to 2.5 px (WRONG): the spout's rows fall apart further without the elastic
  wave holding them.
- strata: no grains lost through the floor any more at any size (was 4 to 50); liquid layers out of order before the
  drop at 0.1 m 1 to 2 pairs (free faces now carry no gravity for liquids too).
- `diag/heap-elastic-cfl` and `diag/heap-stiffness` sweep knobs of the elastic model and are pinned to it.

## Consequences

Grains cost about what water costs. The bands above stay WRONG until fixed; candidates are a still test on
displacement rather than sampled velocity (ADR 0019's "still" is about the look), and grain-water exchange through
the slip mechanism for a bridged layer.
