# 0023 Longer substeps, friction run to convergence, sealed pockets solvable

Status: accepted, 2026-10-06. Amends 0007 (tick order: the substep length) and 0020 (frictional grains: the sweep
count). PHYSICS_VERSION 2.

## Context

Robin, 2026-10-06, after 0021 and 0022: still very slow when dropping gravel into water. A profile of
`cost/gravel-into-water` at one thread put project at 29 %, particle-to-grid 19 %, friction 13 %, grid-to-particle
13 %, advection 8 %. No pass dominates: each costs about 250 ns a particle a substep, natively and in wasm alike,
and the substep count, 3 to 5 while gravel falls at cfl 1, multiplies all of them. Fewer substeps is the lever.

Advection already sweeps each particle in half-pixel steps against solid pixels (grid.rs), so a particle that
crosses three cells in a substep cannot tunnel through a wall. What a longer substep does change is how far the
friction's Gauss-Seidel has to carry momentum through a heap in one solve.

## Findings

- At cfl 2 with 30 sweeps the sand-pour heap stood at 27.1 deg and gravel at 29.9: both WRONG, below the band.
- That was convergence, not dt. With 60 or more sweeps sand stands at 34 to 37.5 deg and gravel at 36 to 39 at any
  cfl from 1 to 3. 30 sweeps had been just enough at cfl 1.
- With 90 sweeps, strata at 0.1 m ran 16 ticks after t = 19 s at the pressure solve's cap of 400 iterations. The
  cause: a matter component of 16 to 18 cells with no air beside it, liquid shut in by settled tiles, which count
  as solid. Its system has only Neumann boundaries, so the pressure is fixed only up to a constant and a solution
  exists only for a right-hand side of zero sum; the divergence over a closed region sums to zero only up to
  rounding (about 1e-7 here), so conjugate gradients stalled.

## Decision

- `cfl = 3.0`, `friction_iterations = 90` (data/settings.toml).
- project.rs finds the connected components of matter cells (a flood fill, in cell order) and, for each with no
  air neighbour, subtracts the mean of its right-hand side, summed in f64 in cell order, before the pressure solve
  and before the density correction's. Nothing changes when no pocket is sealed. That is the standard treatment of
  a singular Neumann system (Bridson 2015, 5.4): the pressure gets the compatible part, the incompatible part,
  which the pocket cannot take anyway, is dropped.
- The check: `project::tests::a_sealed_pocket_converges`, a rock box filled with nearly still water and a small
  inflow on one wall face. 5 iterations with the mean removed; without, 400 and a residual of 0.88. Two case worlds
  (a lidded box of water, water under sand to the lid) did not reproduce the stall, so the law is a unit test.
- PHYSICS_VERSION 2. The scatter-order change of 0021 altered hashes without a bump; this one covers both.

## Measured

Instructions retired, `RAYON_NUM_THREADS=1 jp cases cost/ --jobs 1`: 144.9 G to 91.2 G (cfl 2 with 60 sweeps was
104.7 G). Per case, work a tick: water-pour -65 % and now PASS its speed band, sand-pour -49 %, mixed-pour -68 %,
robin-floor -75 %; gravel-into-water 7.84 to 4.63 ms a tick. The viewer's heavy pour replayed in wasm under Node
(tools/wasm-bench.mjs): 330 G instructions for the committed viewer before, 152 G after, with 0024's simd128.

Cases at one job: the same verdicts, except water-pour and water-pour-one-grain now PASS; heap flicker is lower.

`jp report`, 19 WRONG and 29 PASS against 20 and 28:

- Now PASS: dam-break 0.1 back-wall height; strata 0.05 and 0.1 particle counts; strata 0.1 layers at the end.
- Now WRONG: sand-pour 0.05 repose 35.0 to 39.6 deg and aspect 0.65 to 0.786 (band to 0.779), steeper with the
  friction converged; strata 0.2 particles 21,552 to 21,522, the loss of 0009 moving between sizes.
- Still WRONG and changed: sand-pour 0.1 repose 43.4 to 41.8 deg. Repose in this scene moves about 3 deg run to run.
- dam-break 5.8 to 2.4 to 2.8 ms a tick; strata max pcg 14, 13, 14 at the three sizes.

## Consequences

- The steep heaps are now a convergence-honest WRONG, not one hidden by an unconverged solve: the next friction work
  starts from them.
- 90 sweeps is a fixed count, not a tolerance. A residual-based stop would spend fewer on quiet heaps; it must stay
  thread-count independent (a residual summed in band order, as `par::sum_f64`).
