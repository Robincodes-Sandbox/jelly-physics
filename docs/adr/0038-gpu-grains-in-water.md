# 0038 Grains on the GPU, and grains in water

Status: proposed, 2026-10-07. ADR 0032 step 3, under ADR 0035: the GPU path first. Robin: "I want to see e.g.
gravel, sand falling into water", then "yes continue with the rest".

## Context

The GPU solver takes the thin liquids (ADR 0037) and refuses grains. The CPU has frictional grains (ADR 0020, rows
swept red-black 55 times, ADR 0028, warm started, ADR 0025). The pieces that move a grain through water are already
on the GPU: the density-weighted projection, so gravel displaces water, and the slip through mixed cells.

Reading `granular.rs` against the scene Robin wants shows two faults on the CPU that matter most in water:

- **Total stress, not effective stress.** The friction bound is `sin(phi) max(p, W)`, with `p` the projection's
  pressure and `W` the weight of every matter cell above, water included. Under a metre of water a gravel heap is
  held by the water's weight, and the deeper the stiffer. It is why `settle/sand-on-water` is WRONG: the layer bridges
  the tank on the water's pressure. Soil follows Terzaghi: friction comes from the stress the grains carry, the total
  less the pore water's pressure.
- **The slip of sand.** `slip.rs` sinks a pixel as a blob one pixel across, at the Newton drag speed. That is right
  for gravel, whose stones are about a pixel, and about 0.9 m/s at 1.5 cm. A pixel of sand is a cloud of grains a
  third of a millimetre across, which settle at about 4 cm/s. Sand would drop through water as fast as gravel.

## Decision

**Grains join the particle set.** `liquids.rs` becomes the GPU's list of the materials it takes: the thin liquids
and the granular family. A grain particle carries its material, its density (`d` from its bulk density) and its
colour seed, packed above the material in `m` (`m & 0xffff` the material, `m >> 16` the seed, as `jp_render` seeds
it). The scatter adds three cell sums in fixed point: grain mass, grain mass times `sin(phi)`, grain mass times
cohesion. A cell is granular when its grain mass is over half its mass, as `grid.rs` decides.

**Friction rows, coloured.** The rows are the CPU's: `s` at cell centres over four faces, `tau` at corners over
four, each impulse bounded by the Mohr-Coulomb radius, a held face on terrain or touching no matter. On the GPU:

- four colours, in which no two rows share a face: cell rows with `i + j` even, then odd; corner rows the same;
- tiles of 16 by 16 cells in workgroup memory, each loading its faces and a halo, sweeping the four colours many
  times with a barrier between colours, and writing its own faces back;
- tiles coloured two by two, so neighbours never run at once: block Gauss-Seidel with no atomics. An outer pass is
  four dispatches;
- the sweep counts (inner and outer) are settings, chosen by the bands, not by matching the CPU's 55;
- the impulses stay on the GPU between substeps as the warm start (ADR 0025), one buffer for `s` and one for `tau`;
- the velocity change per unit impulse uses the heavier cell's density on each face, as `granular.rs` `face_rho`.

**Effective stress.** The bound becomes `sin(phi) max(p - u, W') + c cos(phi)`:

- `u` is the pore pressure: the reference liquid's hydrostatic pressure, `rho_l g z`, with `z` the depth below the top
  of the wet run in the column (liquid cells and grain cells under liquid);
- `W'` is the grains' own weight above: a dry grain cell adds `rho g h`, a wet one its buoyant weight
  `(rho - rho_l) g h`, a liquid cell nothing.

A dry heap reads exactly as before (`u` = 0, `W'` = `W`). Both `u` and `W'` come from one scan down each column, one
thread a column, one dispatch.

**Slip of grains by the grain's size.** `materials.toml` gains `grain_diameter_m` and `particle_density_kg_m3` for the
granular family, with sources. A grain particle in a mixed cell slips at the Ferguson and Church (2004) settling
speed, `w = R g D^2 / (C1 nu + sqrt(0.75 C2 R g D^3))`, with `R` the submerged specific gravity of the particle
density, `D` the smaller of the grain diameter and the pixel, `nu` the liquid's kinematic viscosity, `C1` 18 and `C2`
1 for natural grains. For sand of 0.3 mm that is 4 cm/s; for gravel of 10 mm, 0.46 m/s. Liquids keep `slip.rs`'s law.
One law per family.

**Picture.** Grains are drawn one pixel each in their seeded colour, as `jp_render`: a grain pass after the drops,
last particle wins by the tag rule of ADR 0037. `gpu_picture.rs` holds it to 0 pixels on a start with grains.

**Palette.** On the GPU path the drop mode offers sand, gravel, soil and snow once their cases pass.

## Order

1. Grains in the particle set and the picture, friction off: grains behave as a heavy liquid. Picture test.
2. The friction rows, coloured tiles. Judged by the dry bands against the CPU: `granular/column-collapse` runout
   (56 to 80 px), sand repose (30 to 36 deg), gravel repose (33 to 42), `rest/sand-heap` drift.
3. Effective stress. New cases, as laws:
   - `water/submerged-repose`: a heap poured under water rests within 4 deg of its dry angle;
   - `water/sand-on-water`: a sand layer on water sinks and fingers, no bridge (the existing case's band changes, and
     the GPU and CPU differ there on purpose);
   - `water/gravel-into-water`: gravel poured into a pool ends on the floor as a heap, the water level up by the
     gravel's pixels (its bulk volume; see Later).
4. Slip by grain size. Case `water/settling-speed`: a sand cloud and a gravel blob released in still water, each
   settling speed within 25 % of Ferguson and Church.
5. A filmstrip for Robin of sand and gravel poured into water, then the palette.

## Progress

- Step 1, 2026-10-07. `liquids.rs` is `taken.rs`. Particles spawned on the GPU path draw their seed from a spawn count
  by the CPU's colour purpose; the readback returns material and seed. The view skips grains in the liquid splat and
  the drops, tags the last grain in a pixel in a third section, and paints it after the drops from a table of 256
  colours a material (`jp_render::pixel_rgb`), terrain over it. `gpu_picture.rs`: sand and gravel poured into still
  water, 720 grains each, 0 pixels differ from `jp_render`; the seven liquid starts still 0. In the viewer behind
  `?grains`: they sink through water and spread flat, no friction yet.
- Step 2, 2026-10-07. `friction.wgsl` and `friction.rs`: the CPU's rows (`granular.rs`), cell rows then corner
  rows, each in two colours by (i + j) parity, one global dispatch a colour, `friction_iterations` sweeps; no tiles in
  workgroup memory yet (a cost step, later). The bound carries the effective stress from the start: a scan down each
  column sums the buoyant overburden (dry grain cells by their density, wet ones by density less the liquid's, liquid
  cells nothing) and the pore pressure from the top of each wet run, and the row's limit is sin(phi) max(p - u, W') +
  c cos(phi). The ops are recorded apart and encoded only once a grain is in the box, so a box of liquid pays nothing.
  Grains take the grid's velocity in g2p (no FLIP), as on the CPU. `jp cases --gpu` runs any case with the matter on
  the GPU (settling off; `GpuMatter::upload` takes what a command poured). Settling off on both paths, mean over the
  last second: column collapse front 65.5 px GPU, 65.6 CPU (band 56 to 80); sand heap 42.2 deg GPU, 40.3 CPU; gravel
  45.3, 43.0; the reading swings 1.2 to 1.5 deg a sample. The awake CPU heap is already steeper than the 30 to 36 band
  the settled one is judged by; the GPU's is 2 deg steeper again, a fixed sweep count in a different order.
  `tests/gpu_grains.rs` holds the front to its band and the heap to within 4 deg of the CPU's. In the viewer: a dry
  heap stands, sand and gravel poured into water heap on the floor.

## CPU backport (ADR 0035)

- Effective stress: the same two terms in `granular.rs` `overburden` and `limit`; a scan down each column is what
  `overburden` already does. Small.
- Slip by grain size: `slip.rs` `terminal` takes the grain's diameter and the family's law. Small.
- The friction itself: none, the CPU has it.

`docs/backport.md` gets a row for each.

## Later

- Saturated density. Dry sand is 1600 kg/m3 by bulk. Under water its pores fill and it weighs about 2000, and the
  water level rises by the grains' solid volume, not the bulk. Today a pixel of sand displaces a pixel of water. It
  belongs to moisture (ADR 0030).
- Seepage through a heap (Darcy), and a dam of sand that leaks.
