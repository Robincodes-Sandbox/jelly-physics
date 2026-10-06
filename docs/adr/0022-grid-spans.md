# 0022 Grid passes visit the cells near matter, row by row

Status: accepted, 2026-10-06. Amends 0008 (performance: "grids per active region, extrapolation near matter only").

## Context

The grid is the bounding box of the awake particles, and every pass that is not over particles or matter cells ran
over the whole box. Robin, 2026-10-06: still very slow when dropping gravel into water. Gravel poured from the top
of the viewer onto a pool across its middle (case `cost/gravel-into-water`) stretches the box to 22,900 cells
while the pool and stream fill about 6,000.

## Decision

At each fit the grid records, per cell row, one span `[a, e)`: the leftmost and rightmost particle cells over the
rows within `REACH` = 6 either way, widened by 6. The u faces of a row are `a..=e`, the v faces between two rows the
hull of the two spans. Classification, the solid and free-face passes, extrapolation, the projection's face
densities, matrix, correction and gradient, and the friction's overburden and rows visit only the spans. Every
cell and face outside keeps its cleared value: air, zero, invalid.

Exact: a particle reads and writes faces within one cell of its own. A cell or face outside the spans can change
what a local pass computes one cell further in, and the extrapolation three, so with 6 cells every face a particle
touches has the value the whole box gives. The 44 cases' hashes and the reference scenes' hashes are unchanged.

One hull a row, not a list of runs: a stream over a pool is narrow above and wide below, which a hull follows. Two
pours side by side on the same rows (case `cost/mixed-pour`) gain nothing and lose 0.5 % to the bookkeeping.

## Measured

Instructions retired over the whole case, one thread (`/usr/bin/time -l`; wall clock on this machine swings 30 %
with the other sessions): gravel-into-water 69.7 G to 58.2 G, robin-floor 36.2 to 30.6, water-pour 23.3 to 22.1,
sand-pour 10.4 to 9.9, mixed-pour 29.7 to 29.9.

## Consequences

- A new grid pass loops over `span`, `uspan` or `vspan`, not `0..nx`; anything it reads from outside is air.
- Tried with it, not taken: `matter.cfl = 2` halves the substeps of a fast pour (gravel-into-water work 28,091 to
  15,650 particle-substeps a tick) but sand repose falls from 34.5 to 27.1 deg and gravel from 33.2 to 29.9, two
  new WRONGs. The grains need the substep the CFL gives them.
