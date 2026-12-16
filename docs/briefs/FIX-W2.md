# FIX-W2: the close plane for every object and material, and depth without tunnels

Robin, 16 December 2026, after FIX-W1:

> "doesn't need to be massively realistic, just a way of making it look deeper - you see what I mean about the
> tunnels, it takes away the illusion of it being a pool of water essentially. same for any material. solutions?"
> "the "close plane" is only when water is rendered in front of e.g. a cube, or even a ring or the player"
> "or other material e.g. standing in a pile of sand"

FIX-W1 (`docs/design/close-plane.md`) did this for liquid in front of the lava chamber. Keep what it fixed.

## 1. The close plane for every object and every material

Any object with a silhouette in the play plane (cubes and chambers, rings, placed bodies, the player) gets material
drawn in front of it where the material's level reaches it. Any material that pools or piles (water and the other
liquids, sand, soil, gravel, snow, salt, the viscous ones) is drawn there. Standing in a pile of sand, the sand
surface runs across in front of the player's legs at the pile's height, the same contour as either side. Wading in
water, the same with a wave. The front layer always reads as the continuation of the material either side: one
contour, no seam, no flecks, no jump when material is added or removed. Gases and fire are unchanged.

Rendering only where possible. Where W1's half-depth flow is needed for the look (liquid running round a big
object), keep it; do not extend the simulation to small objects or the player unless the picture cannot be made
right without it, and say why in the design note.

## 2. Depth without tunnels, for every material

The grid is 2D and the world's depth is drawn as an extrusion, so every gap in a body of material is drawn as a
full-depth slab: a pour into a pool opens a tunnel through it, a dug hole in sand becomes a trench through the whole
pile. Cheat it in the renderer (CLAUDE.md allows cheats that read right; mass and the simulation untouched):

- **Thickness from surroundings.** Each material's drawn depth at a pixel comes from how full its neighbourhood is
  (a blurred occupancy per material), so bulk is full depth, a falling stream or a few loose drops are thin and
  centred, and the edge of a body rounds off.
- **The front stays closed below the surface.** Under a body's top contour, a gap does not show the background.
  It shows as something inside the volume: for liquids a darker, attenuated pocket with bubbles; for powders a
  shaded hollow. The top contour itself still moves with the simulation.
- **Craters taper.** A hole dug into a pile is drawn as a dish, shallower at front and back, not a trench.
- **Entry aeration.** Where a stream enters a pool, draw foam and bubbles at the entry instead of an opening.

## Do

Design note first (extend `docs/design/close-plane.md`): the per-material rules, how objects register their
silhouette, the thickness field and its cost at HIGH and LOW. Then build. Measure from recorded series, as W1 did:
background pixels showing through below each body's contour (target zero) for a top pour into water, a hole dug in
sand, the player standing in sand and in water, and a ring half-submerged; front contour against the surface either
side per column; frame time at HIGH and LOW. Shot pairs for each case. Existing suites green, #454 separate. Receipt
`docs/receipts/FIX-W2.json`, a preview URL, commit and push each step, no deploy.
