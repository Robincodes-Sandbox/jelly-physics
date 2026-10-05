# 0005 Scale spike: the pixel-size films and what the solver needed to make them

Status: films made, 2026-10-05. Settled by ADR 0015: a 1.5 cm play pixel.

## Question

Brief 5.1: the pixel size sets how fast everything looks. Which of 0.05, 0.1 and 0.2 m?

## What was run

Two scenes, geometry fixed in pixels, so only the physical size changes and tempo goes as 1 / sqrt(s):

- **Dam break**: a 96 x 96 px water column in a closed 480 x 120 px tank (4 px rock walls and lid). The column is
  4.8, 9.6 or 19.2 m tall. 10 s.
- **Sand pour**: 30 rows/s from an 8 px spout 66 px above a 400 px walled floor, for 8 s; 12 s run.

`jp report` films all six (30 fps, the three sizes stacked) and judges the bands into `public/report/`.

## Results

Dam break, at every size: mass exact; front speed 1.75 to 1.79 sqrt(gH) (Ritter 2, band 1.4 to 2.05); back wall
0.54 H at t* 1.57 (band at most 0.7). WRONG: gate depth 0.56 H over t* 0.6 to 1.6 (Ritter 4/9, band 0.38 to 0.50);
surface roughness at the end 0.07 to 0.12 H (band 0.05): the long tank is still sloshing at 10 s.

Sand pour: WRONG at every size. Grains splash on impact like a liquid and spread to the walls; no heap, no repose
angle, still moving at the end. The visual comparison of tempo still holds for the falling stream; the heap does not.

Native and wasm hashes agree for both scenes at all three sizes.

## What the solver needed (kept)

- Cells with any particle volume (fill 0.2 of rest) are matter. At 0.5, one-particle cells inside a deep pool were air
  at p = 0 and collapsed at ~7 m/s per tick.
- Overfill is relieved by a second solve on the projection matrix whose result moves positions only. As a velocity
  target it added energy (front 2.3 sqrt(gH)).
- Free-slip walls: faces inside a solid are left to extrapolation. Zeroing them made the kernel drag the fluid.
- Swept advection, half a pixel per step, so nothing passes a wall.
- Grains with no confining pressure or cohesion are never rigid; Coulomb friction at a particle's wall contact.

## Open, for the granular spike

The impact splash. The incompressible projection redirects the stream's momentum sideways and the explicit sliding
stress, capped at 0.2 of the rigid stress, cannot dissipate it; uncapped it goes unstable. Candidates: implicit
friction in the projection, or an inelastic impact treatment where grains enter a matter cell.
