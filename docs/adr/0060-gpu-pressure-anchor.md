# 0060 The GPU pressure solve anchors sealed pockets

Status: accepted, 2026-10-10; revised 2026-10-26 (every solid face, below). The GPU's form of ADR 0023's sealed
pockets; closes the gap ADR 0032 listed ("the CPU zero-means the pressure in water sealed from air; the GPU does
not").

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

## Revision, 2026-10-26: every solid face, at half the share

Robin (pixel-game-4#10): "pixels currently do not settle, remain active and jiggling after movement e.g. blasting from
a wall". The "left open" above came true without anyone sealing water: a round's crater in packed ground or the
bunker's face (ADR 0064, 0066) leaves pockets of one or two grid cells of debris walled by terrain with no AIR, and
they are singular. `crates/harness/examples/debris.rs` (the blast demo's level and its breaks on the live GPU path,
rifle into the bunker at 1 s and the ground at 3.2 s, a grenade at 4.5 s) measured it:

- From about 1.0 s CG broke down every tick; alpha reached 3.2e8 and later 3.8e14, and the warm-started potential
  grew from 0.4 to 3.1e7 in about 20 ticks. Every breakdown had pockets at the crater, px x 106 to 116, y 62 to 104.
- Beside one, x 112 to 114, y 82 to 84, four salt grains went from rest to 11 to 36.5 m/s in one tick; the cascade
  took sand to 46 m/s, water to 82, the substeps to 15, and lost about 800 of 1237 particles.
- `ANCHOR=0`: 418.7 m/s, 646 lost. Master's anchor (sleeping faces only): 439.8 m/s, 790 lost. Every solid face at
  5e-7: fastest 1.07 m/s, none lost, all asleep by 7 s.

The CG guard stalls the step where it breaks down, but the null mode still grows through the steps that do not break
down; the guard was never enough.

**Decision.** Each face from a MATTER cell to any solid cell (sleep, terrain, a body) adds `gpu.pressure_anchor` to its
diagonal, now 5e-7: `tiles.wgsl` `coefs` no longer reads `rest`, and the binding is gone. A pocket is then
positive definite whatever closes it. The share is halved because every solid face is many more faces than the
sleeping ones, and the leak this ADR found on walls scales with both:

| on every solid face | `look/steam` fog settle (band 5 s) | `thick/water-under-tar` | `still` twin, 10 s |
|---|---|---|---|
| 1e-6 | 7.45 s, WRONG | PASS | |
| 2e-6, 4e-6 | 6.45 s, 6.6 s, WRONG | | |
| 5e-7 | PASS | PASS | level -8.7e-4 px (CPU 0), 99th percentile speed 1.6e-5 m/s (5e-6 before) |

5e-7 is about one ulp of a diagonal near 4 and two of a grain cell's (about 2.4), so it still registers; a cell walled
in on all four sides holds only anchors and takes it whole. With it, the 33 verdicts of `jp cases granular rest settle
look/steam --gpu` match master's one for one, and `thick/*` matches. In a full run `flats/water-level` and
`flats/lava-look-columns` flipped on one sample each without the bands moving: chaotic, as before.

The game harness (`node tools/game-check.mjs`, seeds 1 to 3, guard taken per seed), master then this:

| | master | revised |
|---|---|---|
| `mass` (#31), speed peak | 105.6 m/s (aborted), 1.23, 55.3 (aborted) | 0.87, 1.73, 4.41 m/s, all ok |
| `blast-wall` (#39), speed peak | 4.50, 4.66, 138 to 232 m/s (aborted) | 4.38, 4.68, 2.28 m/s, all ok |
| `settle`, still_s | 1.62, 2.15, 3.55 s | never, never, 5.23 s |
| `pool` | unchanged: splash, surface and late change WRONG on both (#36, #40) | |

`settle` reads worse, but its late motion is not the anchor's. The native form of the plan (`PLAN=settle` in the debris
example, the bunker shifted 1 to 6 px for six trajectories) leaves sparse turf and salt sliding down the bunker's
foot at 0.05 to 0.1 m/s, three to six times the still speed, for 2 to 8 s after the last grenade, under master's
solver as much as this one, at any anchor from 2e-7 to 1e-5: the last second with debris awake was 4, 3, 11, 11, 11,
11 s on master's and 6, 5, 8, 8, 4, 10 s on this. Which seeds land on such a slide is chaos. That creep is the rest
of #10, in the grains' contact with terrain, not in the pressure solve.

Consequences, revised:

- A pocket closed by terrain or a body carries the large constant too. The friction bound reads it (`friction.wgsl`
  `pressure`), so grains in a sealed pocket are held hard, which is what a sealed pocket of grains is; a body's
  pressure force (`bodies.wgsl`) reads it as well, and a pocket between a body and terrain could push the body. No
  case has one yet.
- Water the player seals in rock is no longer singular, the case this ADR left open.

## CPU backport

None needed: the CPU zero-means sealed pockets exactly (ADR 0023, `project.rs` `Pockets`), in f64, in cell order. The
two paths keep one contract by different means; the twins compare them.
