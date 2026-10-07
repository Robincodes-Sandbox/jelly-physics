# 0044 Grain yield on the GPU: the Mohr-Coulomb disc and a traction-free surface

Status: accepted, 2026-10-07, GPU path only (ADR 0035). Stage 1 of ADR 0030, part one. Part one's goal, a snow
column that stands, is not met yet: the cause is below and the remaining fix is "Next".

## Context

`snow/column/gpu` (16 x 32 px, c = 1 kPa) slumps to 14.5 px; Mohr-Coulomb says it stands, H_c = (4c/(rho g))
tan(45 + phi/2) = 2.8 m against 0.48 m. On the GPU, sand and gravel heaps stood too steep (40.8 and 47.8 deg against
30 to 36 and 33 to 42). `docs/learnings/snow.md` blamed the corner shear rows reading air-only faces. Measured on
the GPU, three separate things:

1. **The yield was a box.** Each row clamped its own component, |s| <= b and |tau| <= b, so the deviatoric stress
   could reach sqrt 2 b. Mohr-Coulomb in 2D is a disc, sqrt(s^2 + tau^2) <= p sin(phi) + c cos(phi). The box is why
   the heaps stood steep.
2. **The free surface carried shear.** A corner row touching air read air-only faces, which hold leftover scatter
   velocity minus g dt and are never projected, and dragged the surface with them. A free surface is
   traction-free: tau = 0 there.
3. **The projection never sees the friction.** The friction runs after the projection, so the pressure is solved
   as if the grains were a liquid, and friction holds only what is left. On the GPU the column moves at 0.32 m/s by
   0.05 s (free fall gives 0.49) and its top sinks steadily, 30.9 px at 0.05 s to 27.9 at 0.35. On the CPU (a
   particle dump) the top is at -48 cm/s by 0.05 s for every density, friction on or off. Moving the warm start
   ahead of the projection takes the top from 21.9 to 31.3 px. This is why the column slumps, more than 1 and 2
   together.

## Decision

In `crates/gpu/src/shaders/friction.wgsl`:

- **Disc yield.** The sweep returns radially. Each row's trial impulse is taken with the other component at its
  point: for a cell row, the mean of its four corner rows; for a corner row, the mean of the matter cells' rows
  around it (`other`, four reads, a fixed loop). Where the pair is past the bound, the row's own component is
  scaled back onto the disc.
- **Traction-free surface, wall contacts kept.** A corner row touching an AIR cell has bound 0 (no row), unless it
  also touches SOLID. That is the grains' Coulomb contact with a wall or floor, and it stays. Without the
  exception, a lone grain on the floor slides forever (front 118 px).

Before the commit, moving the warm start's `begin` and `apply` ahead of the projection was tried, so that the
projection sees the kept impulses as a force (item 3). It is not in this commit; see "Next".

## Results

GPU, `jp cases snow granular rest --gpu`, settling off. Baseline at 93adc64.

| case | band | baseline | now |
|---|---|---|---|
| snow/column top px | 29 to 32 | 14.53 WRONG | 21.94 WRONG |
| granular/column-collapse runout px | 56 to 80 | 60.12 PASS | 58.45 PASS |
| granular/sand-repose deg (aspect) | 30 to 36 (<= 0.78) | 40.75 WRONG (0.76) | 31.75 PASS (0.60) |
| granular/gravel-repose deg | 33 to 42 | 47.8 WRONG | 40.09 PASS |
| rest/sand-heap repose deg | 28 to 38 | 35.3 | 29.32 |
| snow/pour, snow/on-water, rest/box-sleeps | | PASS | PASS |

`snow/pour` is unjudged. It now builds a steep cohesive heap (46 deg, aspect 1.2) where it spread flat (14 deg).
Unchanged WRONGs on every GPU rest case: flicker 0.05 to 0.09 against 0.001, us_pixel against 0.05, and
rest/sand-heap drift 0.33 (0.41 before). These are the settle step's job, which is off on the GPU.

The sweep costs 0.36 ms more a frame in the sand pour (2.43 to 2.79 ms; matter-only corner means are 0.1 of that).
`friction` takes 0.4 ms from the reserve: 3.0 ms, reserve 0.5.

## Next: the projection and the friction in one solve

The warm start applied before the projection makes `snow/column` stand: top 31.32 px, vmax 1e-6 m/s, no flicker.
But it shortens the collapse runout to 49.4 px and lowers rest/sand-heap to 27.2 deg. These were tried alongside it
and did not fix it:

- re-bounding the kept impulses from the new pressure after the projection: 50.0 px;
- 220 sweeps: 46.1 px;
- leaving out the W' floor in the bound: 118 px.

The previous substep's stress, pushed through the incompressibility, over-holds a flowing column. The physical fix
is one coupled solve: rows and pressure together, or alternating projection and sweeps. An extra pressure solve is
about 2.5 ms, so it needs the tiled sweeps (ADR 0038) first. To repeat the variant: `friction::ops` returns the
ops in two lists, (zero, gather, column, corners, faces, begin, apply) and (sweeps, keep). `GpuMatter::extras`
encodes the first at `body_faces_at`, before the `rhs` kernel. The bounds then come from the previous substep's
pressure.

## CPU backport

`granular.rs`: replace the per-row clamp in the sweep with the radial return against the other component's mean
(the same four-row means). In `corner_limit`, return 0 for a corner touching air unless it touches a solid. About
40 lines, no new state. The CPU heaps (sand-repose 38.0 deg, WRONG) should come into band the same way. Until
then, `tests/gpu_grains.rs` holds the GPU heap to the case's band, 30 to 36 deg, not to the CPU's angle.
