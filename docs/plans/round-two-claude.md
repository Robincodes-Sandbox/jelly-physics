# Round two for Claude agents: bubble shading, spray, cohesion, sand drainage (#188, #179, #183, #182), 5 Nov 2026

Robin, 5 Nov: Codex takes objects in the world (`docs/codex/2026-11-05-sol-objects.md`); Claude agents take the rest.
One worktree per job, cut from master. The Rules and merge recipe are those of the Codex brief, section "Rules"; read
it and the "Read first" list there (skip the job 1 items). Numbering kept from the combined brief.

## 2. Bubble shading under water (#188), worktree `~/Projects/pixel-game-4-shade`, branch `shade`

Small. Since blastperf an underwater blast opens a real gas bubble (about 0.46 m for 32 g). `crates/gpu/src/shaders/
view.wgsl:259` restarts a column's liquid depth at any gap, so every column below the bubble shades as surface water
down to the sand: a pale rectangle under a black void for the first 300 ms. Single drifting grains draw thin pale
streaks below them the same way. See `~/Movies/jelly-blastperf/after/barrage-b4-100ms.png`.

Carry the depth across a gap with liquid above it (or restart only below open air reaching the sky); a bubble should
read as a dark-edged cavity in deep water, deep water below it. Check a real surface, a floating sheet and a pool
under an overhang still shade as before. Stills before and after to `~/Movies/jelly-shade/`, then the merge recipe.

## 3. Granular streams and impacts (#179), worktree `~/Projects/pixel-game-4-spray`, branch `spray`

Robin, 5 Nov: gravel fired from the hose comes out as a single stream that looks like liquid; landing at force there
would be pebbles and rocks scattering as well as dust and debris clouds; dirt wouldn't impact cleanly and flow like a
perfect liquid. Cause: MPM treats grains as a dense continuum everywhere, while airborne and colliding grains are the
dilute, collisional regime. Read `docs/plans/material-state.md` (grain size, bonds) and how the hose pours
(`grep -rn "nozzle\|pour" crates/play public/viewer | head`).

Measure first, from recorded data: the stream's width against distance from the nozzle, and on landing the speed and
count of particles leaving the impact zone, for gravel, sand and soil at the hose's normal and pressure settings.
Then, in this order:

1. **Spread at the nozzle (granular temperature).** Each poured grain gets a velocity fluctuation about the stream's
   mean, scaled by grain size against the nozzle (source the spread angle; granular jets fan by several degrees).
2. **Bounce and splash on landing.** An incoming grain fast enough against the bed rebounds with the row's
   `restitution` and ejects grains by a measured splash function (Anderson & Haff 1988; Beladjine et al. 2007: ejected
   count grows with impact speed over sqrt(g d), ejecta at roughly 0.1 to 0.3 of the impact speed, broad angles).
   Ejecta stay under the calm speed or fly off the GPU as ballistic particles (blast-perf.md's step 2 sketches it).
3. **Dust from fines.** A `fines_fraction` per granular row (sourced). An impact above an energy threshold puts that
   share of the struck mass's fines into the air grid as dust, as impact smoke already goes (#176): carried by the air,
   blocked by walls, settling at its Stokes speed. Mass exact.
4. Write up, without building it: the dense/dilute switch (hybrid MPM-DEM, Yue et al. 2018), clods for soil from bonds
   and damage (#169, after job 4), per-particle grain size. In `docs/plans/spray.md` as the next stage.

Tests: law tests for the spread angle, the rebound and ejecta speeds against the splash function, dust plus grain mass
conserved. Frame time with the hose on gravel at a wall, before and after (`tools/guns-stills.mjs` prints the frame
interval; `HIGH=1` for high). layout-check as well as the usual checks; before/after stills and a short strip to
`~/Movies/jelly-spray/`. Then the merge recipe. Hand-over: `docs/plans/spray.md`.

## 4. Cohesion that settles (#183 stage 1), worktree `~/Projects/pixel-game-4-cohesion`, branch `cohesion`

Robin, 5 Nov (voice note 2026-11-05-082620): soil over a small hole flows straight out; fired at a wall it piles and
peels off, folding over itself like dry grains; it should be damp as a rule, clump, stick and layer. Fact: soil's
`cohesion_pa` is 0 on master since the stability merge (was 5000 Pa; GPU friction cohesion kept heaps creeping, #140),
so soil is dry sand in brown. Your own #163 note: cornflour's sourced 689 Pa settles without lowering it or touching
the sleep thresholds. Read `docs/plans/stability-140.md` and `docs/plans/flour.md`.

1. Measure why 5 kPa creeps and 689 Pa does not: the jitter tools (`tools/jitter.mjs`, `jitter-analyse.py`) on a soil
   heap at 0, 689, 2000 and 5000 Pa: share of pixels moving per second at +5, +15 and +30 s, repose angle, mean speed
   in the interior and on the slope.
2. Fix the cause in the friction step (220 dispatches a substep, #99; if the fix makes it cheaper, say so). Set soil's
   cohesion back to a sourced value for damp soil (apparent cohesion a few kPa; cite), sod and packed soil to match.
3. Cases: a soil heap at that cohesion settles as quietly as dry sand does now (no new WRONG in the jitter case); damp
   soil holds a 20 cm vertical cut; it bridges a 10 cm hole (#181's damp arch); fired at a wall from the hose it sticks
   and slumps in slabs.

Moisture per particle (#139, #160 stage 1) and clods (#169) come after; write what this unblocks in
`docs/plans/stability-140.md`. Stills of the cut, the hole and the wall to `~/Movies/jelly-cohesion/`, then the merge
recipe. Notes on #183, #140, #181.

## 5. Liquids through sand at Darcy's speed (#182), worktree `~/Projects/pixel-game-4-darcy`, branch `darcy`

Robin, 5 Nov (voice note 2026-11-05-082451): lava poured under a big sand pile spreads out through it; water poured
into the middle of a pile over a small hole runs straight through and out; "water and sand kept completely separate",
"assuming the sand is 100% dry". Expected: water through fine to medium sand at Darcy's speed, K about 1e-4 to 1e-3
m/s (a 1 m pile in minutes to hours); basaltic lava (1e2 to 1e3 Pa s) through sand pores at about k rho g / mu, around
1e-9 m/s, effectively none: it stays a blob and shoves the grains aside. Read `docs/plans/pockets.md` (the Darcy slip
that is in). Known: `g2p.wgsl` `slip()` caps only the vertical slip at k g rho / mu; horizontal flow through the pores,
through the shared grid velocity and the pressure projection, looks unlimited.

1. Measure first: liquid flux through a sand bed against Darcy for water and lava, downward and sideways, as a harness
   example writing a CSV per tick.
2. Limit the relative flow in every direction from the row's permeability and the liquid's viscosity; mass exact. If
   the pressure projection carries the liquid sideways, say how you separate the phases there.
3. Write up the wetting step (sand holding 5 to 15 % water by volume at field capacity, turning damp and cohesive,
   #160 stage 1), which needs job 4; don't build it.

Tests: flux against K for water at two heads, lava's flux under a bound, mass conserved. Stills of water on a pile
over a hole and lava under a pile, before and after, to `~/Movies/jelly-darcy/`, then the merge recipe. Hand-over: a
new section in `docs/plans/pockets.md`.

