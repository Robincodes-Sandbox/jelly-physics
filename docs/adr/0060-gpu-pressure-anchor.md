# 0060 The GPU pressure solve anchors sealed pockets

Status: accepted, 2026-10-10. The GPU's form of ADR 0023's sealed pockets; closes the gap ADR 0032 listed ("the CPU
zero-means the pressure in water sealed from air; the GPU does not").

## Context

Bug 28 (inspection round 2, found while fixing bug 25): in about one run in seven of `flats/hose-down-wall`, the whole
domain was kicked once, between 0.5 and 1.2 s, to 92 m/s and more (258 once), and the case stopped. Each kick
followed a tick where the pressure solve's CG broke down (d.q or r.z at or below zero) or stepped by alpha up to 1e3
and beta up to 2e5. Breakdowns came in nearly every run; most were small enough to pass unseen.

At every breakdown a component of MATTER cells had no AIR neighbour and did not touch the grid's edge: 16 to 176
cells, often one sleep region (4 by 4 cells), in the back flats where the crossing brings water in at depth. GPU sleep
(ADR 0050 stage B) hands its cells to the grid as solid (`grid.wgsl` `classify`), so a region woken inside a sleeping
sea is a box with walls on every side. Its operator has only Neumann boundaries and is singular; the constant over the
pocket is a null mode. Neither right-hand side is compatible with it: b2 (the overfill correction) has no reason to sum
to zero over the pocket, and b1 (the divergence) does only up to rounding. Breakdowns came in both solves. The
multigrid preconditioner leaves the null mode in z, its d.q is zero to rounding, and the step along it, `alpha d`, is
taken by every cell in the domain, not only the pocket's.

Measured on `flats/hose-down-wall` at 60 Hz with `SOLVER=<file>` (`case/solver_log.rs`); every run's first impact
reaches 65 to 71 m/s before 0.2 s, which is not the kick:

| | runs with breakdowns | runs kicked past 80 m/s | peak from 1 s |
|---|---|---|---|
| as was (19 runs) | 18 | 3, 92 to 104 m/s | - |
| sleep off (6) | 0 | 0 | 36 to 46 m/s |
| `multigrid_correction` 1.0 (10) | 8 | 1, 258 m/s | - |
| anchor 1e-3, 1e-4, 1e-5, 1e-6 (6 each) | 0 | 0 | 36 to 48 m/s |

## Decision

Each face from a MATTER cell to a sleeping one (solid to the grid, `rest` in `sleep.wgsl`) adds `gpu.pressure_anchor`
(1e-6 of an open face's weight) to the cell's diagonal (`tiles.wgsl` `coefs`). Walls, terrain and bodies take none. The coarse levels sum the fine coefficients, so they carry it. The operator is then
positive definite everywhere; in a pocket the incompatible part of the right-hand side becomes a constant of order
1 / anchor over the pocket, which has no gradient, so it moves nothing. That is ADR 0023's contract (the pocket keeps
the compatible part; the rest, which it cannot take, is dropped) reached in the limit rather than by a flood fill.
Open water is anchored by its air and barely notices.

Why not the CPU's flood fill: labelling components on the GPU takes as many passes as the deepest cell is far from
air, a hundred and more in the island's sea, every substep, against a 10 ms frame. Why not changing sleep so no awake
region is ever sealed: an arrival at depth wakes a region inside a sleeping sea by design, and a pocket that lives one
tick is enough to break the solve; and water sealed in rock by the player is the same singularity without any sleep.

The size: 1e-6, about 2 ulps of a diagonal near 4. Below about 1e-7 it rounds away in f32 and is no anchor at all.
On sleeping faces only, `flats/hose-down-wall` broke down in 3 of 4 runs without it and in none of 10 at 1e-6. Larger
costs sleep: the shift draws water toward the sleeping cells, and the regions beside them stay stirred. In
`flats/gravel-on-sleeping-island` the back flat, which nothing touches, kept at least 0.39 of its water asleep at 1e-5
(0.41 at 3e-6, 0.45 at 1e-6 and 1e-4, 0.47 at 1e-7), against 0.46 to 0.49 without the anchor under one-ulp changes to
the face weights. The run is chaotic, so each figure is one trajectory, but every anchor sat at or under the
unanchored spread.

Why only at sleep: the shift pulls the pressure a little toward zero at every face it is on, a sink of volume in
proportion to the pressure there. First built on every solid face, it leaked at walls: the `still` twin (10 s of a
basin at rest) dropped 0.08 px (0.006 at 1e-6, 0.37 at 1e-3), and `thick/water-under-tar` failed, the water drawn
into the wall cells and pushed on by the overfill correction, which no viscosity resists, up both walls past the tar
in 6 s (its centre of mass from 3.0 to 7.2 px, its top to 15 of 16); `look/steam` failed with it. On sleeping faces
only, the still twin drops 0 px and both pass, and sleep was what made the pockets that broke the solve. The drop
twin's front speed moves by up to 50 % under any change at all, 1e-6 included, deterministically: that measure is
chaotic, not a reading of the anchor.

Left open: water the player seals in rock, with no sleep, is still singular. CG's guard (below) takes no step where
it breaks down, so it stalls the solve rather than kicking the domain; no case seals water in rock yet.

Also in this change: CG takes no step where d.q or r.z is at or below zero and restarts from z (`cg.wgsl`), counts
its breakdowns per solve (scal 4 for b1, 7 for b2) for the diagnosis, and the
`flats/hose-*` cases in `data/cases/21-flats-hose.toml` guard the hose against the wall jet and the kick.

## Consequences

- No CG breakdown in 24 runs of the case that had them in 18 of 19; no kick. With the anchor on sleeping faces only,
  none in 16 more, the peak from 1 s 38 to 48 m/s.
- Removing the breakdowns moves chaotic runs onto other trajectories: two flats bands that read one sample flipped
  and were reset (`docs/learnings/bands.md`).
- Pressures in a pocket carry a large constant. Nothing reads pressure as such; the warm start keeps it, and it moves
  only as the pocket's rounding does.
- A shift is added in every MATTER cell beside a sleeping one: the leak above, where awake water meets a sleeping
  sea.

## CPU backport

None needed: the CPU zero-means sealed pockets exactly (ADR 0023, `project.rs` `Pockets`), in f64, in cell order. The
two paths keep one contract by different means; the twins compare them.
