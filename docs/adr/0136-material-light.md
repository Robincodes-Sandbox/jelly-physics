# 0136 Light through materials

Accepted 14 December 2026. Pixel-game-4 #378.

## Daylight

The diagonal segment scan still computes the direct path through solids, liquids, spray and grains. Average adjacent parallel rays at the receiver to soften the boundary. A cool sky fills shadows, a warmer key lights exposed faces and each 8 by 8 block sends the three colour channels of its sunlit matter back into nearby shadows. Five bilinear samples blend the blocks. The existing shimmer and HDR highlights use the softened direct term. The additional two floats per block cost about 101 KiB at 1225 by 672.

## Local light

The old blur carried heat colour through walls. Instead integrate sixteen directions from each tile centre over eight steps at most. The receiver gathers emission from a sample before reducing transmission by its optical depth. One fully solid tile transmits about 6% before distance falloff. Water transmits about 85%. The field is interpolated at pixel centres. Thin corners and partial tiles can leak light. The radii and colours are visual choices and do not feed energy back into the heat solver.

The first density scratch plane packs thermal emission, optical depth and the boiling flag. A second holds the gathered result. Fire and sparks accumulate in a third before transport. Sealed lava reads the fill's heat factor from the gelatin optical table. Loose lava uses the actual temperature. The draw and compute passes now share a single control layout. A cold scene with no hot chamber skips the transport passes, while diagnostic overlays retain their own paths. The light switch leaves the material's own colour visible, including incandescence.

## Checks

- `node tools/workshop-view-check.mjs URL /tmp/jelly` captures one paused scene with lighting on and off. In an 8-bit channel the mean red gain in air was 106 above the pool, 20 across concrete, 99 above a sealed lava cube and zero far away.
- Native GPU picture, fire, ground, friction and rigid tests check the unlit reference and physics paths. Run `jp budget mix` on an idle GPU to judge the view cost. The busy run reached 0.38 ms for the view against 0.27 allocated, with 6.25 ms total GPU time. Track the quiet run under #365. The phase targets are unchanged.

## CPU backport

Use the same per-tile emission and optical-depth records after drawing the ordinary image. Accumulate the gas list before the bounded ray gather. Store RGB instead of a scalar in the sun blocks. Apply both fields to the visible picture and leave the CPU oracle unlit for parity tests.
