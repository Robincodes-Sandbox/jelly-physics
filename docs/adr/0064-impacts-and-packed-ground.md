# 0064 Impacts: rounds marched through the matter, packed ground that breaks into grains

Status: accepted, 2026-10-25. Robin: "should see very realistic physics e.g. shrapnel, chips pinging off surfaces
based on real velocity"; "platforms with a thin plaster outer, inner is e.g. reinforced iron that won't blast away";
"ensure our platforms are 100% powered by jelly engine".

## Context

The blast demo kept its own hit points and melt mask over the engine's ground, so a rifle only chipped the page's
copy. The landscape was rock. Robin wants rounds with real mass and speed, chips and ricochets that follow from them,
layered structures, and ground of sand, soil and grass.

## Decision

- **Materials carry `impact_pa`**, the energy a cubic metre takes to break or throw under impact, tuned for feel, and
  solids a `debris` naming the granular material they break into. Zero `impact_pa` on a solid is unbreakable
  (steel). New: plaster, concrete, steel, turf, loose soil, and **packed** sand, soil, gravel and sod: solids that
  hold still as engine ground and break into their loose grains (the Noita approach).
- **`GpuView::strike`** (`crates/webgpu/src/strike.rs`) marches a round in half-pixel steps for a frame. Ground
  breaks when its accumulated damage reaches `impact_pa` x s^3, which erases it and returns a chip event. Liquid takes
  energy with a 0.3 m decay length. Grains are kicked where they lie. Hard solids (from 30 MPa) glance a round under
  22 degrees; unbreakable ones stop it at cos > 0.8 with sparks, otherwise reflect it. Ejecta take 15 % of the break
  energy, capped at 6 m/s, between the normal and the reflection.
- **The kick** (`Live::kick`, pour.wgsl): the eraser's rectangles carry a word, an erase or a velocity to set on the
  particles inside at the end of the tick. Throwing a grain moves what is there rather than erasing and respawning
  it, so no mass is lost to a particle map a frame or two old.
- The page flies its rounds and the chips until they rest, then hands them back with `spray`. `spray` places each in
  the nearest free pixel at or above it, at most 16 a tick.

## Found on the way

- An erase past ERASE_RECTS (1024) a tick widens the last rectangle. A grenade breaks about 1000 pixels a frame, so
  the merged box took the whole pool. Breaking ground no longer erases matter, and kicks stop at the limit.
- Cohesive grains heaped by an impact blow up on the GPU friction step: soil chips reached 2145 m/s, turf 435, with
  substeps at the cap, which stalls the GPU. This is bug 1's defect (`docs/learnings/grains.md`: the step adds
  energy under large cohesion). Debris is cohesionless for now: turf has no cohesion, packed soil breaks into loose
  soil. Even cohesionless chips spike to about 70 m/s for a second when a burst lands in a crater (ticket pixel-game-4#7).

## Revision, 2026-10-25: per round, by cell, and splashes

Robin: rounds hit "for absolutely insane amounts of force", water explodes when shot, it should make "a tiny, tiny
little splash" and a trail that slows down, simulated through physics.

- **The crater spike was the grid, not the solver.** A grid cell is two pixels square and solid while two of its four
  pixels are ground (`crates/gpu/src/ground.rs` `cell`). A pixel broken alone left its cell solid; the chip in it
  was thrown out at 76 to 425 m/s, with hundreds of particles lost through the top. The track widening had hidden
  this. Ground now breaks **a cell at a time** (`Live::cell_px`): the cost is the cell's breakable pixels, and the
  debris goes in only where the cell ends open. Placed at rest the spike was worse (397 m/s), which ruled out the
  ejecta speeds.
- **Chips join the engine in the pixel they broke from**, the one place sure to hold no particle, and the engine flies
  them. The page's flight and `spray` placement met a loose map frames old and put chips into water. `spray` stays
  as an API; the demo no longer uses it.
- **Packed ground is about four times stronger** (sand 25, soil 30, turf 30, sod 35, gravel 50 MPa-equivalent) and
  the track is one round wide: a rifle round buries itself in a cell or a few, about 30 cm into sand, as rounds do in
  sandbags. Grenade fragments are 0.5 g, not 4 g.
- **Water takes the round's momentum.** Each liquid pixel on the track is kicked along the path with the momentum the
  round lost there over the pixel's mass, capped at 2.5 m/s (`SPLASH_MAX_M_S`), at most 48 a round: the cavity and
  wake, which the solver then carries and closes. At entry the surface pixels beside it are thrown up and out, the
  splash.
- `tools/demo-check.mjs` fires the rifle into the pool and fails over 12 m/s. After: peak 2.0 m/s, substeps 2,
  particles at rest exactly the start plus the pixels broken (1172 + 431 = 1603).

## CPU backport

None yet: `strike` is in the WebGPU crate and reads the CPU sim's ground and table, so the rule ports as is; the kick
needs the CPU erase to take a velocity, a few lines. Row in `docs/backport.md`.
