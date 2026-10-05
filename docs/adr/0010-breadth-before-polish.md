# 0010 Breadth before polish: ten materials, slip, and grains in the projection

2026-10-05. Accepted.

## Robin's override

Robin, 2026-10-05: "stop focusing purely on sand and water, actually build out larger mechanics, make this all
perform well on a much larger world scale. doesn't matter if water and sand isn't perfectly realistic yet, we come
back to that later. try our 10 materials first, how they all layer and interact." This overrides the brief's "no
material breadth before M1's exit". The realism bands stay and stay WRONG where they fail; they no longer block
breadth.

## The ten

Rock (fixed); water, brine, oil, crude, lava (liquids); sand, gravel, soil, snow (grains). Values and sources are in
`data/materials.toml`. Lava is a fixed-viscosity liquid until heat exists.

## Mechanisms added

- **Implicit viscosity** (`viscosity.rs`): backward Euler per velocity component, Jacobi PCG, for liquids at or above
  `viscosity_min_pa_s` (crude, lava). Walls no-slip, free surfaces stress-free. It runs **before gravity**: diffusing
  the gravity step against no-slip walls leaves a shear the projection cannot remove, and a still pool of lava spun up
  to 0.3 m/s. `tests/rest.rs` holds a stack of all five liquids still.
- **Cohesion** for soil and snow: c cos(phi) of shear held with no pressure on it.
- **Slip** (`slip.rs`): the grid has one velocity per cell, so liquids mixed finer than a cell rode it together for
  ever (crude specks stayed in the water 30 s on). Each pixel is a blob one pixel across that settles or rises through
  its cell's mixture at its terminal speed, Newton drag capped by Stokes drag. Positions only, never velocity, so it
  carries no momentum and cannot add energy. Only cells holding more than one density slip, so single-material scenes
  are bit-identical (the dam break hash is unchanged).
- **Grains in the projection** (ADR 0009, next step 1, taken): grain cells were AIR to the pressure solve, so a block
  of grains landed on liquid as a raft whose weight never reached it; liquid jetted up its edges and over the walls.
  Now volume belongs to the geometry (grain cells are matter with their own density, packed by the overfill
  correction) and shear to F, made traceless every step. Strength is Mohr-Coulomb against the projection's pressure.
  A grain in a liquid-held cell is suspended and forgets its strain. The dilation bank is retired (the field stays,
  always 0, until the particle format next changes).

## Measured (strata, 0.1 m, 21,552 particles)

Liquids sort to oil, crude, water, brine, lava within 6 s; the grains drop at 6 s, snow floats, sand, gravel and soil
sink through to rest on the lava. Layer order holds at the end at 0.05 and 0.1 m; at 0.2 m it is still sorting at the
drop (1 inversion) and sorted by the end. The splash decays to a third of its speed by 20 s (a 30 m tank). 18 ms per
tick native at 0.1 m.

Sand pour against ADR 0009's B: repose 18.6 to 25.5 deg (band 30 to 36), packing 1.27 to 0.61 (band 0.9 to 1.05),
creep 0.027 to 0.086 m/s. A grain-only fill threshold for the projection trades angle for packing and never gets
both (0.2: 25.5 deg, 0.61; 0.6: 14.9 deg, 0.89; 0.8 and up: flat), so grains use the liquid's threshold.

## Left for later

Effective stress (the pressure includes the pore liquid's, so submerged grains are too strong); unilateral pressure
for grains; percolation of liquid through a grain bed; the out-of-world rule (particles that leave over a wall fall for
ever and grow the grid).
