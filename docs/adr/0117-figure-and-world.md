# ADR 0117: the figure and the world, both ways

Status: accepted (pixel-game-4#300), 8 Nov 2026. Branch `figure2`. Plan `docs/plans/figure2.md`. Follows ADR 0112
(characters as puppet bodies) and takes the scale laws of ADR 0110 (b = k/10: lengths b, masses b³, speeds and
times √b).

## Context

ADR 0112's figure stood on the matter but the matter did not feel it: to the solver the puppet is infinitely heavy, so
it parted water, was never floated, dragged or pushed, and its feet gave the sand nothing back. Hits moved it but did
not hurt it, its own gun gave no recoil, a fall lay through walls, and a save dropped the figures. #300 asks for the
two-way coupling the tanks have, mass exact, hits in proportion to the physics, walls, and saves.

## Decision

- **The ground's contact is an impulse the box keeps** (`controller.rs`): each tick the support, the friction-capped
  drive, the jump's push and every stop against matter are summed as `contact_ns`, the impulse the ground gave the
  box. It is the one number both the harm and the reaction read.
- **The grains under the feet take it back** (`crates/webgpu/src/figure_world.rs` `feet_reaction`), in two parts.
  The push the ground bears (below) goes back into the `LAYER_PX` layer under the feet, dv = +borne / layer mass,
  so the solver's concentrated push down is cancelled where it landed. The ground's contact goes into the bed's
  stress bulb, `BULB_WIDTHS` box widths deep and out either side (a Boussinesq bulb), dv = −J / bulb mass: a load
  spread over a two-pixel layer excavated under a stalled foot. Both are `jp_bodies::Reaction`s over the loose share
  (grains of the solid cells under the feet); rock bears its share. The puppet frame sits on whole pixels both ways.
- **The matter's push on the puppet is measured, then split three ways** (`crates/character/src/held.rs`). The
  pressure solve already pushes on the puppet's cells (`Coupling::puppet_ns`, summed until the figure takes it). On
  the ground, the vertical share is support the box has from the ground already, and the loose share of the
  sideways push is the grains' friction on the feet, which the walk has: both are borne, and the feet's reaction is
  given that much less, so matter and figure keep their momentum together. Off the ground the matter floats the
  figure up to its weight per tick and no more. The rest (water dragging, sand falling on it) is held on the box as
  a force, bounded at the knock bound, and released over `push_tau_s` (0.2 s at x10, √b below; `held.rs` `settle`)
  with nothing lost: the measured push swings tick to tick by many times the figure's weight and arrives late, and
  taken whole a one-tick air flicker threw the figure backward. What is neither held nor borne is spare and goes back to the matter round the
  box (`round_reaction`). The three add up to the push.
- **Hits harm by change of speed** (`harm.rs`): a knock or a stop past `hurt_m_s` costs health in proportion, all of
  it at `lethal_m_s`, both scaled by √b. A hit past hurt topples a standing figure. Bodies landing on it reach it as a
  knock through the bodies' paths; the figure's gun hands it its round's momentum back as recoil.
- **A fall respects walls** (`lying.rs`): the lean stops at the last one whose bones stay out of matter higher than a
  step, found by halving within the tick; the arms fling out as the fall goes, so a figure upright by a wall is not
  already in it; a fall that stopped before it leant a pixel (thrown flush on the wall) turns back the other way from
  rest. Lying, a lean that the box's slide pushed into the wall is eased back to the last clear one.
- **Figures are saved with the scene** (`persist.rs`, `FIGURE_FORMAT` 1): the controller, the pose state, health and
  falls, read back exactly; bytes that do not read change nothing. The page keeps the cast in sessionStorage under K
  and brings it back with L.

## Consequences

- Standing on sand the feet sit within a pixel or two of the surface and the reaction gives back all the weight; the
  check measures both from series. Walking on sand still digs: the feet sink up to a few pixels and the walk can
  stall in its own trench. The matter view the stamp and the step-down read lands up to six ticks late, and the
  solver's push lags; both are suspects, neither is fixed here.
- The figure carries the world's pistol scaled by world scale, not by its own: at x2.5 a 0.125 kg round at 569 m/s,
  about 72 N s, against a 1.17 kg figure. Every shot throws the shooter over at the knock bound (6 m/s at x2.5) and
  costs it most of its health. Physically consistent, but a sidearm sized to the figure is the fix, and it would change
  characters-check's pistol knockdown. Left for Robin.
- The ragdoll can still replace the pose (ADR 0112): the coupling reads the box and the raster, not the limbs.
