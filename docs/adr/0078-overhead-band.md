# 0078 The overhead band

Status: accepted on the branch `overhead-band`, 2026-11-03 (ticket pixel-game-4#60). Replaces the GPU's removal of
matter past the grid's top (ADR 0034's leavers) and the CPU's grid stretching after it, on both paths.

## Context

Matter thrown above the top of the world was cut off. On the GPU the live path's leavers (`pour.wgsl`'s `out`) took
anything past the clamp `grid_xy` applies, the top included; the plain step clamped it into the top cells, crushed.
On the CPU the grid fits the particles each substep, so it stretched upward after a jet with no edge at all. Robin,
2026-11-03: "lets not make particles going off the top of the screen cut off. we can massively reduce the complexity
of the sim above the top of the screen though but let's try and preserve as much as possible."

## Decision

1. One rule, in `jp-world`'s `Band`: the world's top edge is where the grid's stencil would clamp, 2.5 cells under
   the top of the box the GPU lays over the terrain (`top = oy + (ny - 2.5) h`). Above it is the band. The ceiling is
   `matter.band_screens` (2.0) heights of the world over the edge, the height being the box's from its origin to the
   edge. Both paths build it from the same box formula, so they share the edge and the ceiling.
2. In the band there is no grid. A particle scatters nothing, gathers nothing, is never counted by sleep nor put to
   sleep, and exchanges no heat (not gathered, not handed back, not warmed, not dissolved): it keeps its enthalpy.
3. Each substep it flies: `v.y -= g dt` at the top row's gravity, then Newton drag on a sphere a pixel across through
   still air, taken implicitly so it never reverses, `v /= 1 + k |v| dt` with `k = 3 cd rho_air / (4 rho s)`
   (`slip_drag_coefficient` 0.44, `air.density_kg_m3`), its affine terms zeroed. It moves by the same half-pixel sweep
   as the grid's matter, the blocked component cancelled, under the same WALK cap.
4. It comes back by falling through the edge: from there the grid has it, its velocity, material and heat as they
   were. Nothing else is needed: the scatter takes it the next substep.
5. Past the ceiling it stops at rest, still in the band, and the edge takes it as outflow: the live path's leavers,
   the plain step's `drop_gone` and the CPU's `leave_world`, each now `y < 0 || y > ceiling`. The sides and the foot
   are as before. Gas and smoke live in the air grid and leave at its edges as before.
6. GPU: `Params` gains `top`, `ceil`, `kd` (96 bytes); `common.wgsl`'s `in_band`; the early return in `p2g`, the
   friction and viscosity gathers, heat's `gather`, `hand_back`, `warm`, `dissolve` and the carrier it picks; `g2p`'s
   `fly` before the frozen check (clearing the asleep bit, so a launched particle never lands frozen); `sleep.wgsl`'s
   `still` skips the count and wakes what is under a fast falling particle only once it is within its reach of the
   edge. No new dispatches, no new buffers.
7. CPU: `Sim` derives the band from its terrain's rows (`terrain_rows`, as `box_of`), again whenever a command changes
   pixels or a save loads; it is derived, so not hashed. A world with no terrain has no band, and its grid fits as
   before. `MatterSolver` splits the band's particles out of the substep in order (`Particles::split`), runs the
   substep on the rest, flies the band (`band.rs`) against the world's pixels, and merges them back in place.
8. `Command::Throw { rect, v }` sets the velocity of the loose matter in a rect: a case's `fill` with `v` throws what
   it placed, on both paths. A tool, not physics.

## Results

| measure | CPU | GPU |
|---|---|---|
| `band/throw-up`: water thrown up at 8 m/s, 2 m over the edge, mass back | 100.000 % | 100.000 % |
| `band/throw-up`: sand, the same | 100.000 % | 100.000 % |
| highest water, px (edge at 93) | 234.6 | 232.4 |
| highest sand, px | 204.8 | 182.5 |

Frame cost: see the branch's section in `docs/branches.md` (the default `jp budget` with the band empty, and
`jp budget fountain`, a hose at 1.4e5 Pa straight up, with thousands in it).

## Consequences

- What lands from above lands with the speed it fell at. A water block falling 3 m onto the floor splashes back to
  near its height (a sheet jet; master's CPU did the same inside its stretched grid).
- The band has no pressure, so a jet in it does not stay a jet: its particles separate and fall as a spray. That is
  the reduction Robin offered; a thrown blob comes back as rain.
- Drag in the band and none in the grid: a particle crossing the edge sees a step in its deceleration, at most
  `k v^2`, 1.7 m/s2 at 8 m/s at the play pixel. Within the grid the liquid moves the air as before (none, or ADR
  0052's coarse air).
- The probe's momentum budget (ADR 0033) counts the band's drag and the ceiling's removals as unaccounted.
- Flats: the band is over the stack's top, the farthest flat's top. Spray over the front flat's walls still lands on
  the next flat's floor as before.

## CPU backport

Both paths at once.
