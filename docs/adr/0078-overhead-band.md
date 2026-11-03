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

Viewer, hose straight up at the pressure step 0.74 (9 to 11 m/s), 3 s: master 1,768 particles, then 0 once the pour
stops; the branch 11,280, all back down in a pool at 15 s. At 0.87 (16 m/s) the apex clears the ceiling and the jet
is gone, as the contract says.

Frame cost, on a busy machine (load 6 to 10, other agents on the GPU), so per-phase readings, not a verdict:

| measure | master | branch |
|---|---|---|
| `jp budget`, the band empty: dispatches per workload | 1308 / 1764 / 1382 / 1838 / 1426-1472 / 1338 / 1978 | the same |
| the same, worst frame per workload, ms | 4.47 / 6.58 / 4.63 / 7.37 / 4.61 / 4.14 / 15.66 | 4.09 / 7.04 / 5.71 / 8.07 / 4.41 / 4.40 / 16.82 |
| 24k particles in the grid, the band empty, ms a frame | | 2.42 (steady to 0.01) |
| the same 24k and 38,144 in the band (`jp budget fountain`, 2 s) | | 3.78 to 3.86 |
| the same 62k, all in the grid (5 s) | | 4.13 to 4.43 |

The workload times move by 10 to 20 % between runs under that load, in both directions; no phase moves the same way
on every workload. A particle in the band costs about 37 ns a frame on the M5 against about 48 in the grid: every
per-particle kernel still launches its thread and loads its struct before the early return. So a few thousand in the
band cost about 0.1 ms (4 % of that light 2.4 ms frame, 2 to 3 % of a typical 4 ms one), and a whole second of
hose, 38k, costs 1.4 ms.

## Consequences

- What lands from above lands with the speed it fell at. A water block falling 3 m onto the floor splashes back to
  near its height (a sheet jet; master's CPU did the same inside its stretched grid).
- The band has no pressure, so a jet in it does not stay a jet: its particles separate and fall as a spray. That is
  the reduction Robin offered; a thrown blob comes back as rain.
- Drag in the band and none in the grid: a particle crossing the edge sees a step in its deceleration, at most
  `k v^2`, 1.7 m/s2 at 8 m/s at the play pixel. Within the grid the liquid moves the air as before (none, or ADR
  0052's coarse air).
- A band particle is not free (above). Making it nearly free means keeping band particles out of the per-particle
  dispatches, a compaction to the tail with a count the CPU knows; not done, since the brief rules out indirect
  dispatches on the hot path.
- A fountain's landing throws a second sheet higher than the jet's own apex (6.9 m up, 10.4 m back); the band
  carries it as it is, and in the sandbox some goes over the walls, which end 3 cells under the edge, and leaves at
  the sides (1,190 of 38k in `jp budget fountain`). That is the sides' rule, unchanged; the overshoot is the grid's.
- `flats/hose-underwater` now fails its pack law (p99 5 against 4, at t 0.6 only; #69). It is not the re-entry. The
  flat's edge is at pixel row 227 (with `band_screens = 0` no particle stands higher) and the measure counts every
  particle under the flat's stride, row 256, so rows 227 to 255 are band. At t 0.6, 278 of 26,104 water pixels hold 5
  or more, over the 1 % that moves p99 to 5; 72 of them are in the band, the rising jet's front at rows 251 to 255
  (vy +10 to +15 m/s, 5 to 7 a pixel) packing in flight with no grid to push it apart. Under the edge the band run's
  share of such pixels is 0.30 to 1.00 % against 0.31 to 0.98 % without the band, sample by sample: what comes back
  lands no denser than what was already there. So `pack_p99` and `pack_max` count only matter under the band's top
  (`Sample::band_top_m`): the law measures how the grid's solve spreads packed matter, and matter in flight over the
  top is in no grid. The law is unchanged and the case passes.
- The probe's momentum budget (ADR 0033) counts the band's drag and the ceiling's removals as unaccounted.
- Flats: the band is over the stack's top, the farthest flat's top. Spray over the front flat's walls still lands on
  the next flat's floor as before.

## CPU backport

Both paths at once.

## Amendment, 2026-11-03 (pixel-game-4#90)

Robin, after the merge: "if I blast it off the top of the screen I want it to come back down again". A hose near full
pressure clears two world heights, so the ceiling took the whole jet. `band_screens` is now 20. Drag on a pixel-sized
particle holds even 50 m/s of water under about 40 m, and the band costs one flight step per particle at any height,
so the ceiling is now a backstop for blow-ups rather than a limit on play. A lid at the ceiling (stop the upward speed,
let it fall) was tried and dropped: it stacks everything onto one row, and re-entry crushes it into pressure, losing
13% on the CPU and 22% on the GPU. Robin: "careful about pressure, because pressure seems to make things crash".
`band/throw-past-ceiling` throws water up at 20 m/s and keeps it all, on both paths (73-80% lost at 2). In the viewer,
hose straight up for 3 s: 0.87 pressure keeps 90% and full pressure 93%, where both lost everything; the rest leaves
the world as it lands, where is not yet traced.
