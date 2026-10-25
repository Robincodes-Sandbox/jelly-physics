# Grains

## Bug 1, soil carries no load: the frictional model, not the GPU port (2026-10-25)

Cases `granular/gravel-layer-on-soil`, `gravel-block-on-soil` and `gravel-poured-on-soil` (`data/cases/3-granular.toml`)
reproduce it without flats or water. The bed is 40 px of soil; the table gives the gravel's centre of mass at 10 s.

| run | gravel com, px (bed top 40) |
|---|---|
| layer wall to wall, CPU and GPU | 50, holds: lateral confinement hides it |
| block, CPU, settling on (the default) | 40.1, holds |
| block, GPU (settling off, as every `--gpu` case) | 5.7, the heap turns over through the bed |
| block, CPU, `settle.enabled=false` | 3.8, the same overturn |
| block, CPU, settling off, `matter.friction_iterations` 200 or 800 | 3.8 to 4.1: not convergence of the sweeps |
| block, CPU, settling off, `soil.cohesion_pa=500000` | 12.3, and the soil's com rises 31 px: the friction step adds energy |
| block, CPU, settling off, warm start off (scale 0, a local hack), 55 sweeps | 32.7, sinking slowly |
| block, CPU, settling off, warm start off, 400 sweeps | 38.9, passes but still creeping |
| block, CPU, settling off, warm start off, cohesion 500 kPa | 8.4 |
| block, CPU, settling off, `matter.granular_model=elastoplastic` | 47.9, holds; the soil does not move |

What follows:

- The GPU friction (`friction.wgsl`) is a faithful port, and it fails the same way the CPU's does with settling off.
  On the CPU, settling freezes a placed block before it starts to move, which is the only reason the CPU passes.
- The rows are local Gauss-Seidel. Holding a bed under a load needs stress carried across the whole bed, a global
  problem like the pressure solve, which local sweeps do not converge. The leftover shear, together with the projection
  that runs every substep, becomes a creep, and the creep drives a Rayleigh-Taylor overturn (denser over lighter).
- The warm start (ADR 0025) makes it worse, not better, which points to a defect there: the kept impulses are applied
  before the sweeps on a velocity the projection has already changed.
- With huge bounds the step adds energy. A dissipative step can't do that, so the disc coupling (`other()`, ADR 0044)
  or the warm start is not a projection onto the yield set.
- The elastoplastic model (ADR 0009, CPU only, explicit stress) holds. It lost to the frictional model on speed (ADR
  0020, 5x), and the creep was already WRONG there: "heap surfaces creep at 1 to 2 px/s".

Ways forward, cheapest first:

1. **Jam:** grains under their yield and slow are held. That is GPU sleep entered at once for placed and landed
   grains, and woken by load or impact. It's what CPU settling does, and it's enough for the game, where rubble only
   has to rest.
2. Find and fix the warm-start and disc defects, so the step is dissipative, then measure the creep again.
3. A converged stress solve: friction rows inside a multigrid, or alternating the projection and the friction within a
   substep until both hold.
4. Elastoplastic grains on the GPU: explicit stress, more substeps, ADR 0009's numbers.
