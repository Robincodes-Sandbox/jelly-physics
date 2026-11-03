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

## Bug 1 solved: slip sorted grains with no liquid (2026-11-03, ADR 0075)

- The overturn was ADR 0037's slip, not friction: a cell of soil and gravel counted as mixed, so the gravel drifted
  down through the packing by density. Slip now needs a liquid in the cell, on both paths. `granular/gravel-*-on-soil`
  pass on the GPU and on the CPU with settling off; `flats/gravel-summit` and `gravel-on-sleeping-island` stand on
  the soil (re-banded to 52 px); a turf-over-soil heap in the viewer sleeps from about 12 s (#58).
- The creep is still there, a separate cause: `flats/gravel-on-dry-soil`'s heap spreads 0.2 to 0.4 px/s with the soil
  steady under it (59 px at 4 s, 51.8 at 16 s), and the flats gravel heaps stand at 24 to 27 degrees against phi 30.
  The options above (warm start, disc coupling, a converged stress solve) are for that now, not for the overturn.
- Soil on snow (`granular/soil-poured-on-snow`) still sinks, half as far as before: 23 px against 14, 0.7 px/s at
  10 s. Snow is a grain, so it is the creep letting a five-to-one density pair turn over, not slip.

## #10, blast debris that never settles: two causes (2026-10-26)

- **The blow-ups were the pressure solve.** A crater in packed ground or the bunker's face leaves one- or two-cell
  pockets of debris walled by terrain with no air: a singular operator. CG walked the null mode and the potential
  reached 3e7; grains beside a pocket jumped from rest to 36 m/s in a tick and the cascade lost two thirds of the
  particles. ADR 0060's revision anchors every solid face. It also clears #31 (`mass`, 105 m/s) and #39 (`blast-wall`
  seed 3, 232 m/s).
- **The late jiggle was the rows' bound, then a limit cycle at a cell boundary** (ADR 0070). After the last grenade,
  sparse turf and salt slid down the bunker's foot at a steady 0.05 to 0.1 m/s (3 to 6 px/s, over `still_px_s` 2)
  for 2 to 8 s, so their regions never slept. `PLAN=settle BX=<px> CREEP=<s,...>` in
  `crates/harness/examples/debris.rs` dumps each awake grain with its rows. At BX=4 they were one- and two-cell
  columns against a vertical terrain face with air on the open side, held and released by turns: every row bounded
  its shear by `sin(phi) max(p - u, W)`, the weight above as the normal stress. On a floor that is sigma_yy; on a wall
  the normal stress is sigma_xx = p - s, about nothing for a free column, which with W could stand at any phi over 30
  degrees. The bound now comes from the stress the rows hold at the point, and on a wall from Coulomb on the wall's
  own plane. Sweep, six offsets: 3 of 6 pass on master, 5 of 6 after; the game's `settle_s` median 6.58 to 3.70 s.
- **What is left is not friction.** At BX=-4 and 12 a surface grain over a cell the classifier calls AIR takes a
  substep of gravity (v_y about -0.07 m/s), crosses into the cell below, and the overfill correction lifts it back
  (+0.06 to +0.2 m/s). It moves under 0.1 px, but `p.v` reads 3 to 5 px/s and sleep judges `p.v`. Either sleep judges a
  region's net displacement over its window, or the classifier keeps a cell MATTER while grains rest on its boundary.
- **So Bug 1 was, at least in part, the bound.** The overturn through a soil bed above and the creep share the row's
  normal stress: W stood in for it on every plane. The global-convergence point above may still hold for deep beds;
  measure the soil cases again before building on it.
- **Jam is not the fit after all.** Built as an inelastic contact in g2p (velocity against the position correction
  removed, up to the correction's speed): 11 of 12 offsets, but `granular/column-collapse` runout 57.5 to 41 (band
  56 to 80). It damps every dense flow. Static friction 3 degrees over kinetic: no gain, and `flats/pour-stream-look`
  WRONG.
