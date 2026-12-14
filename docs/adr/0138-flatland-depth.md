# 0138 Implied depth on one plane

14 December 2026, #385–387. The tagged Workshop build is `good-2026-12-14` at 6279b8e3.
The one-plane sandbox opts in through `Settings::sandbox_depth`. All coordinates, collisions, pressure cells
and particle counts remain two-dimensional. The CPU reference, comparison scenes and stacked flats keep their settings.

## A liquid in front of a silhouette

The two passes in `immersion.wgsl` run after material light and before the air. They read the existing liquid edge
and material flags. Each horizontal interval belongs to the liquid pixel on its left, and needs the same liquid on
its right. Fixed ground ends a search. The endpoints supply the lit colour and emission. A narrow open depression
can borrow that colour where the pool continues below. Long air gaps and holes behind fixed walls stay open.
Moving silhouettes and interleaved grains can receive liquid across a span of up to 96 play pixels. A wide continuous
grain bed can also receive it from a pool immediately overhead, up to 64 play pixels down. A descending stream casts
a thinner, moving sheet along the struck body up to 40 play pixels. These distances are bounded visual choices.
The overlay can suggest flow around the front of a sprite. The actual stream still splits at its collision mask.
The apparent extra liquid has no simulation mass, pressure, heat or collision response.

Beer–Lambert transmission uses the material table's extinction over a nominal 0.65 m path. Above 94% extinction
the player disappears except for a broken edge, tagged separately from other bodies. A grain with a seed above
185 retains part of its colour through an opaque liquid. The sample follows the particle and never affects motion.
The separate hand artwork uses the last contact sample on each side of each sprite row. The pressure, temperature
and settling views stay diagnostic. Gelatin uses a scratch word after the light pass to apply the foreground over
the translucent membrane at final draw.

## A local impact

The earlier experiment on `flatworld` (#215) was absent from this branch. Its wave model now runs on the live
sandbox grid once per tick. If a wavefront spreads around a circle, energy per unit circumference is proportional
to 1/r. The slice's target share is r0/r outside a disturbance of radius r0 until the wave reaches half the implied
depth. That depth is shared with the air model and defaults to the height of the matter box.

The solver estimates sources from local speed peaks under pressure on 8-pixel blocks, tracks neighbouring
disturbance distance and age, and reduces the vertical velocity and vertical affine component near the surface.
The decay factor is exp(−2 c_g Δt / r), with group speed c_g estimated from the source width. This models energy
leaving the slice. It is an approximation for travelling gravity waves. It does not project all kinetic energy onto
a 3D grid. It leaves the source core, nearby body flow, unpressurised jets, airborne spray, deep currents, horizontal
velocity, grains and sleepers alone. Real displacement still raises the level. Viscosity still sets the contrast
between lava and water. The detector resets on a scene reset or load. Its speed threshold scales with the square
root of length relative to the 1.5 cm reference.

## Ground under a load

Use the existing weight columns and strip bearing capacity (ADR 0119) together with the contact shear reaction
(ADR 0121). Only a continuous, supported column without free liquid in the loaded cell can hold. The release speed
uses dynamic pressure against cohesion projected onto the shear plane, bounded between 0.5 and 2 m/s. This lets
a hard strike move grains before they carry the resting load. The runner samples backed sole contacts. Their
cohesive capacity uses the lower bound Nc = π + 2. A bed able to carry the weight has zero prescribed sink speed.
Removing support still releases the player. Loose material and an unsupported fall keep their existing rules.

## Checks

- `cargo test --release -p jp-harness --test gpu_flatland -- --nocapture` compares one centred 400-grain drop
  with the wave term off and on. At three-tick intervals for three seconds, the 400 grains and 22,400 pixels of
  free and absorbed water balance exactly. In the second half, sum of squared water speeds beyond 45 pixels
  falls from 32,420 to 24,186 on the left and 33,177 to 24,694 on the right. At fixed particle mass and sample
  interval this measures the change in time-integrated kinetic energy in those regions. The highest sampled water
  falls from 39.53 to 33.35 px above the starting level. The rendered mask test checks a dry wall, the waterline,
  wet tint, opaque cover and dashed edge. At the test row 20 of 20 grains show in water and 7 in lava.
- `node tools/depth-check.mjs URL` checks the actual browser build. A 32 × 12 steel plate dropped 54 px on a
  48 px bed at 3.75 cm/px penetrated 0.7 px into soil and 2.2 into sand after three seconds (19.4 and 14.9 on the
  tag). Doubling the plate thickness at the same drop height increased the soil dent to 1.9 px.
  The soles settled within half a pixel of the surface. At double density, removing a 48 px bed released the player
  to the floor 48.11 px below the initial surface. The browser's sand drop raised spray 31.42 px in
  water and 4.27 px in lava. Browser samples use asynchronous copies, so compare matched runs within one harness.
  Set `FRAMES` to a file prefix for the water, lava and falling sheet comparison.
- The overfill gradient initializes its own displacement faces, removing a full grid dispatch per substep.
  Its allocation shares 0.08 ms with wave spreading and 0.06 ms with immersion. See #365 for the busy GPU runs.

## CPU backport

Share the existing settings and sole rule. Port supported bearing and the friction reaction before enabling them
in the CPU sandbox. Accumulate the detector's block history from the previous pressure field and scale only
eligible vertical components. Composite the coverage from the CPU renderer's final liquid, grain and terrain
masks into a separate image. Keep the frozen reference and volume checks available with the feature off.
