# 0050 Hinterland: layers of stage behind the front

Status: proposed, 2026-10-08; stage A under way on `hinterland`. The layers are called flats, the theatre's word
for painted scenery at depth: "band" already means a realism band (`bands.rs`). A feature branch `hinterland` when Robin calls it. GPU first (ADR 0035).

## Context

Robin, 2026-10-08, two notes the same morning.

First: everything in the sandbox lives between two sheets of glass. A wave is as wide as the box, so it leaves a
hollow under itself that open water would fill from the sides; a pour of sand stacks as a wedge, a cutaway with
nothing to roll down behind it. He wants three to five layers one behind the other, in parallax, with some of the
front's matter going back, enough that a wave reads as a 3D wave and a heap as a mound, while most of the matter stays
against the front and the view stays a cutaway. Not a 3D solve.

Second, the direction it serves: a theatre, or an old puppet show. Three or more flats of scenery with things happening
between them. Soil placed in quantity makes an island shown as three distinct layers; grass grows on all of them at
about the same rate, trees come up on a couple; characters as stick puppets appear behind each flat. And three scales
of view, each with its own layers: close up, a settled world at household size (soil on a farm, a small house, water
that does not sweep land away); one out, more destructive (rubble on a house, a boat on the sea, waves to surf); one
further, everything at once (a meteor into the ocean). At each scale the layers mean different things: close up the
island is three layers; one out it is one or two with ocean behind; further out it is one, with ocean before and
behind. Visuals for now, not a game. **First: the simulation running fast with three layers.**

The name: the hinterland is the country behind the front, which is what these layers are.

## What it costs today

The last clean `jp budget` (BUDGET.md, 2026-10-07): the worst reference pour takes 6.7 ms of the 10 ms GPU lane in
1828 of the 2200 dispatches a frame allows. Three sandboxes run side by side as three solvers would be about 20 ms and
5500 dispatches: neither fits. Two facts decide the design:

- **Dispatches are fixed per grid.** A grid three times the size costs the same dispatches. GPU time is another
  matter: `tiles.wgsl` lists the tiles holding matter, but only the pressure and overfill solves run over that list;
  classify, faces, forces, friction, viscosity, extrapolation, heat and the view run over every cell. So a grid three
  times the size costs about three times as much in those phases, empty or not, until they also run over the active
  tiles (stage B's change). Estimated 12.9 ms for three flats at the worst pour before that; measured in stage A.
- **The GPU path does not settle** (ADR 0019, "What it does not do yet"). A tile of soil at rest is as dear as one of
  soil in flight. A theatre's flats are mostly scenery at rest; without settling they cost as much as a storm.

## Decision (proposed)

**The layers are flats of one grid.** The GPU world becomes K flats (K from 1 to 5, a compile-time ceiling; 3 to
start) stacked one above the other in one grid, each flat the sandbox as it is now. No wall between them: each
flat's own floor and the air above the one below (pressure zero) already split the pressure system, and with each
flat padded to 128 rows, a multiple of 32, no multigrid aggregate straddles two flats at any level. The conjugate
gradient's scalars are per flat, so a busy flat does not slow a quiet one at fixed iterations. A particle's flat is
its height, no tag; one thrown off the top of a flat lands under the next one's floor and leaves, as anything below
a flat's floor does. Each flat has matter, bodies, heat and the tools. One solver, one set of dispatches, one active-tile list covering them all. With K = 1 every case and
hash is as today; that is a test. Flat 0 is the front; the tools act on the flat the cursor is set to (front by
default), so placing soil on the back flat is a choice in the toolbar.

**Settled tiles sleep on the GPU** (ADR 0019 brought across). A tile whose matter has stayed under the rest speed
for the settle time, and whose neighbours' faces carry no flux into it, leaves the active list and is held as
terrain to the tiles around it, its particles frozen in place; it wakes when matter, a body, a tool or heat crosses
into it, or a neighbour's pressure on its face changes past a threshold. Exactness as ADR 0019 asks: a parity test,
a scene run with sleeping on and off giving the same settled state within the rest band. This is what makes the
flats nearly free: an island of soil, grass on it, a tree, cost nothing until something lands on them.

**Matter crosses between flats by the same laws in depth** (the first note). The flats are a distance dz apart, a
length in metres in the settings and the one knob. Between flat k and flat k + 1, column by column:

- **Grains** roll back where the front heap stands higher than the one behind by more than dz tan(phi), phi the
  material's repose angle from its Mohr-Coulomb yield: a flux proportional to the excess (the BCRE thin-layer
  avalanche), so a steep heap feeds a mound behind it and stops once the shoulders are at repose. The share that goes
  back is a consequence of dz and phi, not a constant.
- **Liquid** flows back where its surface stands higher than the flat behind, and forward where it is lower, at the
  transverse shallow-water rate (a discharge per column driven by g h d(eta)/dz, with its own momentum): a crest
  drains back, a trough fills from behind. That is the hollow under a wave filled.
- **Whole particles cross.** An integer accumulator per column counts the flux in particle masses; at a whole one the
  top particle of that column moves to the same column of the next flat, its velocity and heat with it. Mass exact,
  deterministic, no draws, a fixed column order.
- Bodies, structures, solids placed in place, gases and fire stay in their flat for now.

**Drawing.** Back to front: flat k scaled a little smaller, offset by parallax k * s * camera, darker and bluer with
depth. The camera sits slightly above; mouse on desktop and tilt on a phone move it a few pixels. Liquid's surface is
joined across the flats into one lit sheet (a strip through each flat's surface per column, normals from its
slopes); grains stay pixels.

**Scales** (the second note) are later and stay open: at each zoom the flats are filled from one world description
at that scale (the island three flats close up, one flat with ocean round it far out). What carries between scales is
a design question for when it is a game.

**Scenery and puppets** are later stages with their own ADRs: growth as a mechanism with measured rates (grass grows
millimetres a day, so a theatre runs a time scale, set out in the open), trees as structures (ADR 0036), puppets as
jointed bodies (ADR 0017, 0029) that live in one flat and can step between them.

## Cost

- Dispatches: unchanged with K, plus one exchange pass a tick. The draw is the same pass with a longer fragment
  shader: front to back over the flats, the first opaque pixel wins, fogged by depth.
- GPU time: the solves per active tile, everything else per cell until stage B moves it onto the tile list too;
  then three flats with matter moving in all three is about three times one, and scenery asleep is nothing. The
  budget's worst case becomes a pour into one flat while the other two rest, and must still fit 10 ms; a pour into all three at once is allowed to drop the frame rate, said in the hint.
- Memory: the grid's buffers K times; at 1.5 cm and the viewer's canvas, well within the device.
- Measured by `jp budget` with a three-flat variant of each reference pour before anything is allocated; the
  exchange and the draw taken from the reserve or a cheaper line in the same commit (ADR 0040).

Stage A's plan, file by file, with its bench and identity test: `docs/research/2026-10-08-hinterland-bands.md`.

## Detail by depth (Robin, 2026-10-08 evening)

Robin: the back flats don't need the front's accuracy; run them at a lower resolution. Two rules follow, both fixed
per flat so the world never depends on where the camera is. Culling what is hidden at the moment was rejected: the
visible surface of a liquid moves by the pressure through the whole body under it, hidden matter gets revealed in the
wrong state, and replays and cases would depend on the camera.

- **Back flats at twice the pixel.** Flats 1 and 2 are 3 cm cells, a quarter of the front's cells each, side by
  side in one band of half a flat's height above the front: about 1.5 times one flat's cells instead of 3, the same
  dispatches, one solver. The cell's size in metres becomes per flat (gravity in cells, the pressure's scaling, the
  heat's lengths), read through `flat_of`; the air between flats keeps the systems apart, so different scalings never
  meet. A back particle is four front masses, which stage C's accumulator turns into four front particles and back.
  Drawn 2 x 2 and fogged: the look is a filmstrip call.
- **Looser solves behind.** Where the bench says it is still needed: fewer pressure iterations (per-flat scalars, a
  flat that has converged leaves the tile list), fewer friction and viscosity sweeps, heat and air every Nth tick at
  N times the step. Mass stays exact and every safety bound holds; each back flat carries its own written bands
  (volume to 1 %, a dam-break front to 15 %), so "less accurate" is a number.

**Measured, 2026-10-08** (`flatsbench`, the dam break and a sand pour at the viewer's canvas, the machine's GPU 38 %
busy elsewhere, so read the ratios): one flat 7.45 ms a tick, 876 dispatches a substep; three flats, the back two
empty, 8.45 ms, 977; three flats, the same load in each, 9.48 ms. Far under the 12.9 ms estimated: the whole-grid
phases cost little on empty air (friction 2.70 to 3.41 ms, grid 0.14 to 0.24). Three equal flats fit the budget as they
are, so the coarse back band waits until the theatre's scenery needs the room.

The proof of concept, in order: three equal flats as the plan has them, benched one against three; then the coarse
back band, benched against that; a filmstrip of an island in both for Robin.

**Built instead, 2026-10-08 night: back flats as larger worlds.** Robin, on the first stills: the back flats need to
be wider so their ends never show, at a lower pixel density so the frame draws no more. The coarse pixel came out
as a scale, with no second cell size. Each back flat keeps the front's cells but is a world `flats::WORLD` (2) times
the size. Its matter is laid in half the pixels, and it is drawn that much larger before depth shrinks it: 1.6 times
the frame for flat 1, 1.28 for flat 2. Its ends sit off both sides, its pixels read chunkier, and it holds a quarter
of the particles a full-density copy would.

- **Gravity.** Matching Froude numbers, gravity is divided by the scale from midway through the air below flat 1
  (`Params.grow`, `gk`). The change reaches the grid's body force, the friction's weight and pore pressure, and the
  slip's terminal speeds.
- **Levels.** `Look.flat_level` pins each flat's sea row so that every flat back draws it `DEPTH_RISE` (0.22) of a flat higher, the back seas 46 of their pixels deep so their bed stays behind the water in front.
- **Ignored for now.** Viscosity, heat lengths and the bodies' gravity are not yet scaled.
- **Measured.** `flatsdrop` drops water in each flat's air on the live GPU path. The front falls at g t and the back
  two at g t / 2, to 0.0 % over 0.4 s. The viewer at `?flats=3` has 43k particles against 91k for equal flats, and
  runs at 91 fps against 88. One flat is unchanged: `grow` is `u32::MAX` and gravity is the same word.

**Robin, the same night:** shift the back flats up so they show even when the front layer is high. As the front
grows they can be hidden, which helps the cost: a tall front holds more particles, but hides more of what is behind.

The safe saving is the picture: no view kernels for back pixels that the front covers. A cheaper solve behind a tall
front follows the rule above, looser and never stopped, so what is revealed later is in the right state.

**Built, 2026-10-08 night.** Each flat back sits `DEPTH_RISE` (0.22) of a flat higher on the screen; the back seas are
46 of their pixels deep, islands widened to the same slope, so a back sea's bed stays behind the water in front.

The picture's skip: `boxsum` flags a pixel `HIDDEN` when the screen never shows it, and `column` and `drops` leave it as
it was. Hidden are the rows between flats, back pixels wholly off the frame (the magnified back flats overhang both
sides and the top), and back pixels wholly under the front's solid top, with a pixel to spare. The solid top is a word
a column after the per-pixel flags: the row below which the front drew no background, written by `column` and read by
the next frame's `boxsum`, so a back pixel uncovered faster than a frame would show its last colour once. Only the
front occludes; flat 1 does not hide flat 2. Nothing changes in the matter.

Comparing found a fault in the drawing itself: `column` carried the liquid's material down the stacked image from one
flat into the next, and counts depth only once it has one, so a flat's shading depended on the flat behind. A row
between flats now starts the column afresh, and a hidden row still passes its material down.

Measured with `flatsbench 3 island`, which draws every tick as the viewer does and at each second draws again with the
skip off (`Live::set_hiding`): 0 of 823k pixels differ in any second, pouring or at rest. The picture goes from
0.52 to 0.42 ms against about 11 ms for the solve: a small saving, which is what the picture has to give.

## Looking 3D (Robin, 2026-10-08: a demo video should leave people wondering how it's a 3D simulation)

Built (2026-10-08 night) as a heightfield and a voxel-space column march, not the signed distance fields and
per-pixel raymarch first planned. On by default with flats; `?depth=0` starts without it, V toggles it.

- **One surface a flat and column** (`surface.wgsl`): the top of the first run of three drawn pixels that are not
  terrain, read from the picture each frame, with its colour (a liquid's from the run's third pixel, under the
  bright surface row). `edges` carries the nearest real surface over a flat's wall columns; `shape` keeps a ±10
  column average beside the raw row. A run with AIRGAP (4) rows of air under it before the ground is matter in the
  air, not the surface, and the search goes on under the gap (2026-10-10, bug 30); otherwise a falling block, a pour's
  first blob or a splash's jet was the column's top, and the march stood it on the bed as a tower. A row of the gap is
  open in its column and in a neighbour's, or a void a pixel wide in moving water reads as one and the sea drops a
  line; both neighbours missed a curved splash's gap. Whether a column's liquid is in the air is voted over two
  columns either side (`hung_vote`): a block touches down column by column, and a column alone in having touched drew
  as a line of glass to the back of the tank down the falling block (bug 30, `flats/water-block-landing-look`). A drop and a sliver of liquid (air 3 px either side, 16 px for
  falling liquid, a stream) count as air; matter that stands in flight does not, as in a crater under a lava pour it
  is the heap. `flats/block-in-air-look` guards it: the look over the block's columns 64 to 127 rows over the sea
  before, 0 after.
- **Between flats** a surface at depth t is `mix(shapeA, shapeB, u) + detailA (1-u)^3 + detailB u^3`: landforms
  morph from one flat into the next while a grain or a drift of debris stays local rather than drawn out in depth.
  Flats mix by world column, narrowing by the flats' ratio a flat back (`pow(0.8, t - f)`), so lines running back in
  depth meet at the vanishing point. Mixing by screen column drew every back column as a streak.
- **The march** (`relief.wgsl`): one thread a frame column goes front to back in 512 steps over all the flats. The
  front is the cut face, drawn as the cards draw it. Each step's surface fills the rows it rises above everything
  nearer; at each flat it passes, that flat's spray over its surface shows from its picture. Colour comes from a
  dither between the two flats and a jitter of two columns. Light from behind and above (shadows fall toward the
  eye), 24-step cast shadows, per-grain brightness, ripples and a specular glint on liquids, fog by depth, haze at
  the horizon. The last flat's skyline is the horizon.
- **The camera drifts** 7 px a flat back on a 14 s Lissajous: the nearer flats slide over the further ones.
- **Cost, split for occupancy.** The march is a thread a column, about 1,200 threads, too few to hide latency. Doing
  each step's height, normal and shadow in the march cost 5 to 11 ms. A parallel `field` pass (513 steps x columns,
  three words each) now computes them first, and the march is a load a step: the view went from 0.5 ms as cards to
  1.5 ms in depth (flatsbench, 1225 x 672, a loaded GPU), and the viewer from 86 to 82 fps. The per-fragment
  raymarch it replaced ran at 7 fps. None of it is built or dispatched without flats.
- **Hiding.** The depth look needs every back surface, so `view.wgsl`'s skip only drops the rows between flats
  there. flatsbench 3 island diffs both looks against a full draw every second: 0 pixels.

**The fish tank (Robin, 2026-10-09).** "Consider the scene as if looking at a fish tank with eye height half way up.
Think in terms of above water and below water: below you'd see the other layers as material under the water, and be
able to see the tops of waves. Other material would remain hidden if the front layer is say gravel, but you still
have that mound effect." Built the same day:

- **Eye at half a flat's height** (`flats.rs` `EYE` 0.5). A flat back draws its rows `DEPTH_SCALE` as far from the eye
  as the one in front (`rise = eye + (front - eye) 0.8^k - scale level`), so the sea's surface, below the eye, rises
  toward it in depth and is seen from above, while what is above the eye would fall toward it. `DEPTH_RISE` is gone.
  The depth a flat (`cam[1].z`, the crossing's spacing) is held at 0.352 of a flat's height, the old 0.22 x 1.6, so
  the crossing's 1.18 m does not move with the eye.
- **A bed under each liquid surface** (`surface.wgsl`, six words a column): from the surface down, the first pixel
  that is matter but not liquid, or the box's ground. A column is a liquid's when its third pixel is, whatever the
  bright row or a floating grain on top: deciding by the top pixel left full-height opaque streaks through the water.
- **Below water, see-through.** The front's liquid pixels more than two rows under its surface are glass tinted by
  their own colour. The march carries a second line, each step's bed (`layer(t, x, 3)`, a fourth word in `field`):
  where it rises in the frame above every nearer bed, it fills those rows with the bed's colour, dimmed and lit by
  moving caustics, mixed toward the water by `1 - exp(-0.7 (t + 0.2))`. Rows no bed reaches are the water seen to the
  back of the tank, darkened by depth. The seabed of the flats behind shows as terraces running up toward the eye; a
  crater lake in front shows the island's soil behind it.
- **Above water** the surfaces in depth are the tops of the waves as before; a shallow one shows its bed through it
  by `0.7 exp(-depth / 7 rows)`.
- **Opaque matter in front hides everything behind it,** as it did: only liquid is seen through. The mound shows
  over the waterline because the surfaces behind are still drawn above the front's.
- **Cost:** none measurable. flatsbench 3 island: view 1.51 to 1.56 ms in depth against 1.53 to 1.59 at 9ddc96a, the
  GPU at 80 % from another tab both times. Parity with the full draw 0 pixels in both looks.

Still to come: grains in flight at a z jittered between flats, crossing in depth (stage C) for real motion between the
layers, smoke and steam drawn in depth, ambient occlusion, and a skip under each back flat's surface from the last
frame's surfaces.

**Spray in depth (branch `spray-depth`, 2026-10-09, as built).** A back flat's drops, and liquid standing over its
surface with no surface under it, leave the cards' pass (`drifting`) and go to `spray.wgsl`: each takes a depth up
to 0.4 flats either side of its own from a hash of the particle tagged on its pixel, so it holds while it flies, is
placed in perspective about the eye from there, slid by the drift at its depth, a share of them glinting, fogged, and
splatted as a 3 by 3 gaussian into atomic sums (`drops`, a thread a picture pixel). `relief`'s march stores each
column's highest surface row at the start of 64 bands of depth (`horizon`), and a drop is hidden below the horizon of
its band. `cloud` blends the sums over the finished frame where the front's own matter is not, and clears them. The
front's drops stay crisp. Cost on flatsbench 3 island, the GPU loaded by another tab: drops 0.025 ms, cloud 0.005 ms,
the horizon stores inside relief within its noise; parity with the full draw 0 pixels. What still reads as a sheet is
not spray: a tall crest is part of the heightfield, and `ground.wgsl`'s `side` extrudes it through the depth as a
fin (its fade, WAVE, is per unit of height). Bounding a crest's extent in depth by its width, or handing what stands
far above the level to the cloud, is the next step.
- **The front's water is seen through wherever it is sea** (2026-10-10, bug 33). The cut face sees the front's liquid
  through between the ground at the glass and the water's level. As a block lands, its stopped columns are a tall heap
  whose cone at the glass spreads over the columns where it still falls, so the ground at the glass there stands over
  the water, and the water under it, under the block and trapped by it was drawn as the picture's light blue: a box at
  the bed. `relief` now walks each column down after the cut face and sees through the front's liquid straight under
  water seen through, under the column's level over its own bed, and in a pocket under the level at least POCKET (4)
  flat pixels deep; pores and the water among a heap's grains stay as drawn (`flats/block-landing-boxes-look`). The
  cone's face between the glass and the front flat, turned to the eye in the hollow, still lights at about 0.13 of its
  colour: the black bar beside the block, kept WRONG in the same case.
- **Water casts no shadow and closes in no sky** (2026-10-10, bug 33's black bar). The shadow march and the occlusion
  read the field's ground under any liquid (`light.wgsl` `CAST`, `rise`'s fourth word), the normal still the surface
  (`SURFACE`). A landing splash's crest stood in the field as a wall of ground: the heap's face beside the block, between
  the glass and the front flat, was in its full shadow and at the occlusion's floor, lit at 0.13 of its colour.
  look:dark faces max 540 px to 9 (`flats/block-landing-boxes-look`); at rest no visible change, a sea's waves are too
  low to shade.
- **No slot to the back of the tank under the seabed** (2026-10-10, bug 18's toe). The bed march fills a column bottom
  up, each bed further back higher in the frame, so water seen to the back only ever shows over the beds. It started
  from the ground's line at the glass; water the front's picture holds under that line, seen through by the cut face
  (at the island's toe after a pour, under a landing block's cone), was never reached and drew as a dark slot. It now
  starts from the lowest row the cut face sees through, so those rows take the nearest bed's colour through the water.
  look:slots (`flatlook/boxes.rs`) 171 px to 0 at the toe (`flats/toe-slot-look`), 7515 to 0 under the landing block.
- **A back sea's jostling top is the sea, not spray** (2026-10-10, bug 34's spray). A sea's top particles at rest stand
  a few pixels over the body the picture draws, with voids between, and the picture draws them as drops; the cloud
  scattered them through the depth with glints, light dots over the back seas with nothing moving. `view.wgsl` now
  flags a drop or liquid pixel whose particle moves faster than 0.5 m/s (`FLYING`), and the cloud leaves out a slow
  one within 12 rows over its column's surface row (`spray.wgsl` `on_top`); the cards leave it out as before, so the
  march's sea is what shows. A splash's drops move fast and stay in the cloud (18054 px of drops at a back pour,
  18027 after). look:sea spray (`flatlook/boxes.rs`) max 823 to 66 to 75 at rest (`flats/rest-spray-look`).
- **The meniscus at the glass sits at the level, not at each column's top** (2026-10-10, bug 34). At rest the front
  sea's top is rough by a flat pixel where its particles jostle and notched where voids reach it, and the line at the
  glass followed each column's own top: teeth of a pixel that moved every frame. The column's level (word 2) is no
  better alone, since `shape` caps it by the tops within REACH and a notch pulls its own level down. Where a column is
  wet at the glass and its line is within a flat pixel of its level, `relief` takes the highest level LINE_REACH (3)
  columns either side, sees through the dip under it and leaves the picture's water over it to the march, and draws
  the line there; farther than a pixel (a wave, a shore, a splash) the line stays at the top. A dip at the glass under
  the ground now carries the line too (`flats/rest-teeth-look`). The spray dots over the back sea and the light streaks
  across the back seas at rest, the bug's other parts, are not touched.

## The landscape between the flats (Robin, 2026-10-09, as built)

Robin, on the fish-tank look: gravel dropped at the front should pile up at the front with its depth travelling
backwards; he wants to drop at the front, middle or back and see the piles there with the surface interpolated between
layers; water settles level, lava, tar and gravel stay undulating. Before this the surface between two flats was their
columns mixed, so a pile on one flat was drawn out through the whole depth as a prism, and anything odd in one column
(a drop, a gap in the soil) became a streak to the vanishing point.

`ground.wgsl` (new, shared by the module) holds the model; `surface.wgsl` builds its words per flat and column.

- **Ground shape.** The bed (`surface.wgsl`: two non-liquid pixels within 3 rows, or the box's ground), median of five
  across (`median`), then opened: the least over 40 columns either side (`low`), the most of that over 40 again
  (`shape`), kept under the median. Every heap narrower than the window is lifted off; slopes and hollows stay. Then
  softened: averaged over 12 columns either side, kept under the median (`soften`), so the opening's plateaus meet in
  slopes rather than steps. Between flats the two shapes are mixed linearly.
- **Heaps.** What the median holds over the shape is a cone at the angle of repose (tan 35 degrees), across and in
  depth: `max over dx of e - 0.7 sqrt(dx^2 + d^2)`, precomputed for 9 slices over one flat of depth (`heaps`), with the
  column it stands on kept for its colour. Between flats the higher of the two flats' cones stands. A pile at the front
  is a mound at the front, one at the back a mound at the back.
- **Water** is a level of its own: the average of liquid tops over 24 columns either side (`shape`), its colour the
  nearest open water's from 8 rows down. Between flats the two levels are mixed, or a sea runs down to the other flat's
  ground where that one has none, so a shore is where the ground rises through it. Wave detail over the level fades at
  0.25 a flat of depth. The surface is the higher of ground and water.
- **Drops are not ground.** `view.wgsl` flags a pixel drawn as a drop (`SPRAY`); the scan skips it. A drop sitting on a
  shore column had made that column's top light blue, drawn as a bright line to the vanishing point under the water and
  across the sea behind.
- **Light from the field.** `rise` finds each step's surface and bed; `field` takes the slope and the 24-step shadow
  from those heights mixed between steps and columns rather than the landscape again: the model cost 0.5 ms a frame
  when every shadow step re-read it.
- **The light model** (`light.wgsl`, 2026-10-09): the normal from the field across x and in depth; a key from the
  upper left and a little behind, wrapped past the terminator, so a heap's left flank is lit, its right in shade and
  its shadow falls forward and to the right; the shadow a 24-step march toward the key (fixed ceiling) keeping the
  closest the ray came to the field as a penumbra; ambient from the sky and the ground's bounce over the normal's
  hemisphere plus a weak cool fill from the front right, times an occlusion from the field's concavity at three radii
  (a heap's foot, a valley; a plane slope none); a rough surface loses some key where it turns from the eye. Light
  multiplies the material's colour, never adds white: a level surface about 0.8 of it, a flank to the key 0.95, away
  0.6, full shadow 0.45. Cost (flatsbench 3 island, GPU 87 % busy elsewhere, alternating runs): field 0.25 ms against
  0.22, relief 0.93 to 0.96 against 0.85 to 0.91; parity with the full draw 0 pixels.
- **Under the water** the seabed is lit by its own slope (across from the neighbouring columns, in depth from the last
  step, less a level bed's rise), 70 % of the way from flat to lit. Holes in the front's matter below its ground show the
  matter under them at 0.6 of its light, as a crack, where they had shown the background; a dip in the front's water
  surface under the sea's level is water.
- **Slope per material** (9cbc89d). Each column carries the steepest its surface stands (word 9): a grain's repose,
  `tan friction_angle_deg` (gravel 40 degrees, soil 0.58), or a viscous liquid's stand, 0.15 a decade of viscosity over
  10 Pa s, at most 0.7 (lava 0.22, tar 0.6). Those two are look constants, not physics: Robin wants lava and tar to
  stay undulating, and a liquid whose relaxation outlasts a session reads as one that stands. Water and anything under
  10 Pa s level. `view.wgsl` flags the liquid's material (bits 14 to 18) so the scan knows a viscous top; the cones
  take the slope of the column they stand on. Grains do not cross between flats (until "Crossing in depth, grains"
  below).
- **Viscous liquids keep to their flat** (9cbc89d, a stopgap). The crossing moves volume across the flats' spacing in
  one step: with laminar film drag `3 nu q / h^2` on the discharge and the drive over the film's depth, lava poured on
  flat 1 still stood in flats 0 and 2 within 5 s (`flatsprobe` with `TRADES=1`: films of 14 to 20 px, q 0.2 to
  0.9 m^2/s). It needs a front that travels across dz at the film's speed; until then `lmask` leaves out every liquid
  with a viscosity. Lava columns per flat after a 3 s pour on flat 1: 0, 150, 0, against 47, 52, 54 with the drag.
- **Cost:** flatsbench 3 island, view 1.81 ms in depth against 1.56 at ad27552 (the GPU 75 to 85 % busy from another
  tab both times): relief 0.90 ms, field 0.22, rise 0.03, the surface kernels 0.13 together. The 3D look is outside
  `data/budget.toml`'s sandbox line; three flats' worst tick stays at 12 ms on the loaded GPU, as before.

## Crossing in depth, liquid (stage C, as built 2026-10-08)

`shaders/cross.wgsl` and `live/cross.rs`, after the substeps and heat, before the leavers go. One pair of neighbouring
flats a tick, in turn, each stepping with `dt (K - 1)`.

- **Units.** A unit is one column of the flat behind (b) and the `ka` columns of the flat in front (a) that stand in
  front of it: ka = 2 from the front to flat 1 (twice the scale), 1 between back flats. A b particle is `ka^2` a
  particles.
- **Surface.** Not counts: water stands 0.85 to 1.15 particles a pixel from column to column at rest, so a count is no
  height, and the noise drove trades back and forth that stirred the seas at rest (vmax 1.3 to 1.7 m/s). Each column
  keeps a bit per row for whether anything, ground or matter, is there. Its surface is the highest filled row with two
  of the three rows under it filled, found scanning down (a scan up stops at the holes in loose soil). Its head, what
  drives liquid, is its top liquid particle's row where that stands in the pores under the surface, or above it with
  fewer than 4 empty rows between: a thin film over a shore, whose sparse rows the window misses, read 3 to 5 back
  pixels low and drained the front into the back at rest. Liquid falling past 1 m/s (below) is in no column and gives
  nothing: a pour's jet is not standing water, and counting it pulled the jet across in mid-air (the stills showed the
  pour spread over the back flats as a film instead of carving its crater). A unit's level is the median head over
  the wet columns within three units either side, which drops droplets and stray shore columns; less the flat's sea
  level (the look's `flat_level`), times its pixel in metres, that is eta.
- **Flow.** A discharge q per unit, m^2/s from a to b, by the transverse shallow-water law with friction:
  `q <- (q - dt g h (eta_b - eta_a) / dz) / (1 + dt / tau)`, tau 2 s. dz is the flats' spacing as the 3D look draws
  it (`flat_spacing_m`, 1.18 m at 1.5 cm). h is the depth of the interface between the two water bodies,
  `max(eta) - max(eta - depth)`, the same from either side: depth taken upwind made noise flow toward the shallow
  side at rest. A difference under one pixel of the coarser flat (a back pixel, 3 cm at 1.5 cm) is below what the
  surface resolves and drives nothing.
- **Whole particles.** The owed volume gathers in a float accumulator in b particles; a tick trades its whole part,
  at most 4 b particles a unit. A donor's particles are claimed from its top 12 rows, liquid of the same material as
  its top particle, and moved below the world, where the leavers take them out; the receiver gets them stacked on its
  surface (inside its top rows they made droplets that fed back), velocity scaled by the ratio of the pixels (a back
  flat's metre is the front's two, and its gravity half) and clamped to 4 m/s, heat copied. A trade spawns only into slots
  under the capacity, as a prefix, so a full buffer refuses trades rather than losing matter.
- **What is exact.** Mass per material over the flats, in front particles: `flatscross` counts it every tenth of a
  second and it has not moved by one. **What is not:** which particles give is the order threads land in, as with
  the leavers, so the live view is no bit reference. Bodies, gases and fire stay in their flat; grains cross by their
  own law (below).
- **Measured** (`flatscross`, the viewer's island, 2026-10-08). At rest for 30 s with crossing on, the front's sea
  stays within 3.5 cm of where it started and the flat behind within 1 cm, inside the one-back-pixel dead band; vmax
  0.2 to 0.6 m/s, as with crossing off. A 38 cm step poured into the front with crossing off: with two flats it
  stands at -3 cm after 20 s, period 5.4 s against 2.7 s for two reservoirs joined across dz (damped by tau and the
  dead band, and the poured water must go round the front's island to reach the units over its far sea). With three
  flats the step passes through flat 1 into flat 2 and all three stand within 1.6 cm at 20 s. Fastest particles in a
  slosh are whole groups at up to 1.7 m/s; nothing sprays. The viewer's stills, crossing on and off: alike at rest;
  a summit pour carves its crater in both, a smaller lake with crossing on and the back slopes below it wet. 0.16 to
  0.2 ms a tick on the GPU (`profile_cross`, with another GPU load at 90 %), most of it the columns' ground and the
  surface scan; the particle-wide kernels are dispatched from the count, not the capacity. Crossing runs only with
  flats, so the single-flat reference pours of `jp budget` do not see it.
- **Viscous liquids** (2026-10-09, replacing the stopgap that kept every liquid with nu > 0 in its flat). q also
  carries laminar film drag, `3 nu dt / hf^2` in its denominator, hf the depth capped at the film and at least a
  pixel. nu follows the heat: each column sums its standing viscous particles' thinness, nu_hot over their own nu from
  ADR 0045's curve, and a unit takes nu_hot over the mean. A film must also creep across dz before it trades. Each
  unit keeps a signed front, in metres. It advances at the film's mean speed, `g hf^2 |grad eta| / 3 nu` (capped at
  VMAX), and with no drive it decays by `1 + dt / tau`. It resets when the donor's material changes. Only a front
  that has reached dz on q's side lets the unit trade. A viscous top gives only to a unit of its own material, so tar
  never trades on a water unit's leftover accumulator. With no viscous liquid present, water is unchanged.
  Measured in `flatsprobe 1 0.5 <material> 3 <rest>` (pour on flat 1, particles per flat in front particles, the GPU
  busy elsewhere):
  - Lava: [44, 7178, 11] at 5 s and the same at 33 s. About 1 % crosses during the pour, while the film is hot and
    running at metres a second, and none after about 6 s, though flat 1's lava creeps on from 254 to 388 columns.
  - Tar: [0, 7200, 0] at 14 s; at nu about 97 m^2/s it does not cross in a session.
  - Honey: [4396, 5694, 407] at 5 s and [5532, 5303, 514] at 29 s; most of it crosses in the first 5 to 8 s.
  - Crude floats and spreads over the seas and crosses with them.
  - The look's lava columns (`slope 0.22`), per flat: 4/70/16 at 5 s and 3/10/3 at 33 s, against 0/139/0 with
    viscous liquids kept out. Flat 1 draws fewer lava columns than the 1 % that leaves explains. Counting thin
    liquid alone for the water flows' depth did not change that (4/61/6), so the cause is open.
  - `flatscross`: volume off by 0.
- **The hollow measured** (2026-10-09, `flats/hollow-off`, `flats/hollow-on`): a block of water 100 px by 110 at the
  front's left wall over a sea 8 px deep in every flat, let go. `hollow_share` is the air under the front's surface
  in gaps of three rows or more (shorter gaps are a moving liquid's porosity: the block opens 460 single cells in
  0.1 s) over all the cells under it. During the surge (1.5 to 3.3 s) crossing changes nothing, 0.10 on against
  0.11 off, peaks 0.19 and 0.18: a head difference crosses the 1.2 m spacing in dz / sqrt(g h), about 0.6 s at the
  surge's 0.45 m, longer than the plunge's hollow lives (0.3 to 0.5 s), and a wave 1.2 m wide traps air in nature
  too. Taking a column's head less the air under it (the bed pressure, not the top) was tried and measured no
  better (peak 0.15, the surge's mean the same), so not kept. After the surge (3.5 to 6 s) the air is half with
  crossing on, 0.025 against 0.047, the front at rest sooner as its water spreads in depth; judged under 0.035.
  So "the hollow under a wave filled" holds for a wave narrower in depth than its height, not at this spacing.
  In the viewer, `c` toggles crossing and `?cross=0` starts with it off.

- **The jet threshold, per flat** (2026-10-10, bug 37). Liquid was left out of every column's head, and out of the
  donors, past 0.5 m/s falling in its own flat's units: 0.5 m/s in front, 1 m/s physical a flat behind. A pour into
  flat 1's left sea fed the front's narrow left basin, whose water then fell back from its swing at about 1 m/s
  (`inspect water-sea-mid`, particle dumps at 3 and 4 s: the top 20 to 40 rows of front columns 30 to 70 all past
  0.5 m/s, q10 to q90 -1.1 to -0.8). Its head read 10 to 30 px under the water, so the crossing went on pumping into
  it against a real head of 10 to 20 px: the front's left basin rose 0.735 m against its source's 0.54. Now the
  threshold is the speed of a free fall from rest through GAP of the flat's own rows, `sqrt(2 g GAP s / scale)` in
  own units, the same rule GAP already makes for a drop: 1.1 m/s in front, 1.5 m/s physical behind. A pour's jet
  lands at 2.4 to 4 m/s and stays out (the front holds still for the first 0.75 s of the pour, as before); grains
  keep 0.5 m/s. `flats/cross-pour-mid` (`data/cases/23-flats-crossing.toml`): the front's basin over flat 1's sea
  peaks at +0.315 m over the rest offset against +0.525 m before. Not the cause: the explicit step. With D = dz on
  both sides, a unit's two-reservoir frequency is sqrt(2 g h) / dz, 2.9 rad/s at h 0.6 m, and the pair's step is
  1/30 s, so the implicit term `dt^2 g h (1/D_a + 1/D_b) / dz` would add about 0.01 to the denominator. What is left:
  at 10 s the front's basin stands about 8 cm over flat 1's sea, before and after (bugs 21, 22).

- **Levels per basin** (2026-10-10, bug 22, not reproduced). The island parts each flat's sea in two, and the crossing
  joins a basin only to the basins in front of and behind it. Round 2's 5 to 15 cm between flats came from
  `inspect-depth.py`'s surface mean over all of a flat's sea columns, both basins mixed, read once in a slosh between
  flats 1 and 2 whose period is about 2.5 s and amplitude 12 cm after 10 s. Judged per basin and as a mean over 5 s,
  every joined pair ends level to a back pixel: after flat 1's sea is erased, flat 2's left sea over flat 1's
  -0.003 to -0.009 m, the right seas -0.004 to -0.006 m, over 15 to 20 s (`flats/cross-sink-mid`, which records it).
  The front's left basin falls 18 cm less than flat 1's sea there, perched: it faces flat 1's island shoulder, eta about
  -0.55 m at flat 1's column 100. Flats cases take `erase` actions now, as the viewer's eraser.

- **How fast a rise reaches the next flat** (2026-10-10, bug 21, not reproduced). Judged by the water each flat holds,
  since 5 mm of rise is a sixth of a back pixel and a basin's level is a median of whole pixels: a pour into the front's
  left sea at x 0.08 raises its level at 0.60 s; flat 1 trades first at 0.85 s and holds 5 mm of its left sea more by
  1.05 s, flat 2 trades first at 1.25 s and holds 5 mm more by 1.6 s. A long wave over dz in 0.6 m of water takes
  0.32 s; the crossing takes 1.4 to 1.7 times that a flat, and `flats/cross-rise-front` holds it to two. Round 2's 2.75 s
  was the level over both of a flat's basins at whole back pixels. What does slow the share: the units over flat 1's
  shoal, where h is the water over the higher bed (q 0.1 to 0.3 m^2/s against 1 to 1.4 over its deep sea), and the jet,
  which blasts a cavity in the front's pool 24 columns wide to within 5 rows of the floor (particle dump at 1 s), so the
  units facing it take water back from flat 1 at 0.3 to 0.5 m^2/s. The cavity is the matter step's, empty rather than
  water falling past vfall: counting fast liquid in a column's height (tried, a second occupancy for it) changed
  nothing, and was taken out.

- **A hose at a wall** (2026-10-10, bug 19, partly). The loss was not the crossing's. The hose places a tick's rows a
  tick of travel behind the nozzle, 32 px at its ceiling, so the substeps carry them out of it; a nozzle nearer a wall
  behind it than that put the rows outside the box, where the substeps held them against the wall's outer face and
  pour.wgsl's `out` took most in the tick: fired sideways from x 0.03 at the left wall, three quarters of the flow never
  arrived. Now `jet_shift` walks each line of the hose back from the nozzle in half pixels and moves the whole stream
  out along the aim until the tick of travel behind every line that starts in the open is open; lines whose nozzle is
  in rock are skipped as before, so a hose into a wall still places nothing. `flats/cross-hose-wall`: 2 s of the hose
  added 23.5 thousand front units of the 92160 it offers, now 86 thousand. Left, and WRONG in the same case: spray over
  the box's top goes into the 32 rows of air between flats, drawn in no flat, and is lost there, 1150 front units after
  the hose stopped before and 1760 to 1930 now that more arrives. A rock lid from each box to the next flat's floor
  stopped it, but sealed the boxes: a box then fills where it used to overflow, and `flats/hose-down-wall`'s 64 px hose
  (about 370 thousand front units in 3 s) packed the front full, 52 to 55 m/s and 8 substeps in 3 runs of 4 against
  36 to 49 and 7 at most without it; `flats/lava-look-columns` read 0.71 at 1 s against 0.85. Not kept. The overflow
  wants somewhere to go that is not deletion, or a pour that stops offering into a full box. CPU backport: the CPU
  path's pour has no hose.

- **The hose behind the front** (2026-10-10, bug 20). The hose took its speed and width in the grid's pixels, so on a
  flat behind, where a pixel is the world scale (2) times the metres and gravity is over it, the jet ran twice as fast
  in metres through a nozzle twice as wide, each particle four front units: four times the matter. Now the pour finds
  the flat from the row gravity changes at (`world_at`, one over `gk` from `grow`) and divides both by its scale: 12 px
  at 14.4 m/s in the back flat's pixels is the front's 24 px at 28.8. `flats/cross-hose-back`: 184 thousand front
  units a second before, 46080 after, exactly the front's; exit speed 28.81 grid m/s before, 14.41 after.
  `flats/hose-side-back` does half the work. The tap (`pour_rows`) on a back flat still pours its rows a tick at the
  front's rate in pixels, twice the speed and four times the matter in metres; not changed here, since every grain
  and lava case behind the front is built on it.

- **The back jet's first impact** (2026-10-10, bug 29, gone with bug 20). The spike was a back-flat jet at 28.8 m/s in
  the grid's metres, twice its speed in the world, striking the island. With the hose over the world scale the jet is
  14.4 grid m/s and its first impact peaks at 18.9 to 20.6 in 40 runs of 1 s at 60 Hz, at most 1.43 times the jet,
  where it was about 47 and 54 to 109 one run in eight. `flats/cross-hose-back` holds it under 1.5 times the jet.

## Crossing in depth, grains (stage C, as built 2026-10-09)

The same pass, units and whole-particle trades as liquid (`cross.wgsl` `grains`), on a tick a unit trades no liquid.

- **The bed.** Each column keeps its ground's top row and its top standing grain (falling faster than 0.5 m/s is in
  no column, as for liquid). The bed is the ground, or the grains' top found as the surface is, scanning down from the
  top grain for a filled row with two of the three under it filled, so one grain resting over a heap or sinking in the
  water over it is not its height. A unit's bed is the median over its columns and one unit either side (`GSPAN`);
  less the flat's sea level and times its pixel, metres, as eta is for liquid. Grains under water count: a heap on a
  seabed is a bed.
- **The law.** Where one side's bed stands over the other's by more than dz tan(phi), phi the donor's top grain's
  repose (`friction_angle_deg`, the look's slope), the layer over repose, of thickness e, rolls across dz. Moving half
  of e dz brings the two sides to repose; it goes in the time a grain takes to cross at the speed of a granular
  avalanche of that thickness, sqrt(g e) (Savage-Hutter scaling), so q = e sqrt(g e) / 2, m^2/s, capped at QMAX
  quanta a step. A back pixel's difference is a dead band, as for liquid. The ADR's first note said proportional to
  the excess (BCRE with a fixed drift speed); the speed from the layer's own thickness has no constant to choose and
  leaves a bed a pixel past repose still, where a fixed speed churns it. The cost: the end is slow, e under 0.1 m
  runs at 1 m/s or less.
- **Trades.** An accumulator per unit for grains beside the liquid's; a tick whose liquid trades nothing takes up to
  QMAX whole b particles of the donor's top grain, from its top band under the bed (not the water's surface), and
  stacks them on the receiver's surface: on a dry bed that is the bed; under water they land on the sea and sink
  through it. Mass per material exact, as for liquid.
- **Measured.** The island at rest, crossing on, 10 s: no soil trades (12680, 12204, 9364 per flat throughout); a few
  flank units of the back pair stand up to 7 cm past repose and accrue, a particle in tens of seconds. Gravel poured
  4 s on the front's left sea against its wall (`flatsprobe 0 0.3 gravel 4 30`): front plus four times the back is
  9600 at every second; it crosses only at the wall's end, where the flat behind is deep sea, 81 back particles by
  12 s and 298 by 32 s, still 0.1 to 0.4 m past repose, because the back mound spreads over the deep seabed at its
  own repose and never builds. Elsewhere the island behind stands at the front's height and nothing goes. Cases
  `flats/gravel-on-0` to `-2` (12 s each, floor setup): the pile on the middle or back flat crosses 7 % and 4 %, its
  excess over repose (`depth_excess_m`, from the particles) 0.15 m at 4 s and 0.07 m at 14 s. The crossing pass costs
  0.19 ms against 0.16 to 0.2 before (`flatscross 3 20 3`, GPU 78 % busy elsewhere); liquid unchanged there (step
  +0.38 m to -0.01 m, volume exact).
- **The bed in the grains' own occupancy** (2026-10-10, bug 23). The scan down from the top standing grain read
  everything's occupancy, and under water every row is filled, so the first standing grain was the bed. Soil traded
  onto a deep sea lands on its surface and sinks through it below 0.5 m/s: for the seconds it took, the receiver's bed
  read at the grain, a meter and more over the real one (`inspect h3-opposed`, particle dump at 15 s: soil 26 to 31
  back rows over flat 2's bed of 2 to 7, under 60 rows of water), and the trades behind it stopped. Now a column keeps a
  second occupancy, ground and standing grains only (8 more words, 28 a column), and the bed is found in that: a
  sinking grain alone fails two rows in three. `flats/cross-grain-sub`: a 1.2 m soil block under water on flat 1 sheds
  896 front units onto flat 2 by 12 s before, 3520 by 3 s after, against 3480 for repose across dz. In
  `inspect h3-opposed` the steepest per-column step at 15 s goes 0.96 to 0.84 m; what is left over dz tan(phi) there
  is the per-column maximum against a unit's median over three, and the dead band.
- **A bed stands on the ground** (2026-10-10, bug 14). A placed block is at rest in its first ticks, so its grains are
  standing, and the scan down from the top grain took the block's top as the bed: a sand block placed 60 rows over the
  front's bare floor put 200 front units, 5 percent of it, on flat 1 by 1.05 s, before it had landed. The scan now
  goes on down to the ground in everything's occupancy, and a top with `ALOFT` empty rows under it is dropped and the
  scan carries on under it: the block is no bed until it lands, and `flats/cross-block-air` holds none behind at any
  sample. `ALOFT` is three times `GAP`, 12 rows, because a dry heap's columns hold runs of `GAP` empty rows: at `GAP`,
  gravel-on-1's excess went from 0.08 to 0.10 over four runs at the committed shader to 0.09 to 0.17, and at 12 rows it
  is 0.08 to 0.09 over three. Scanning up from the ground instead, until `GAP` rows fail, was tried first and starved
  the trades: loose heaps stop such a scan low, `flats/cross-grain-sub` fell from 3520 to 376 and gravel-on-1's excess
  rose to 0.34. Why a dry heap holds runs that long is not looked into; a heap with a run past 12 rows would read low.
- **CPU backport.** As liquid's: column words and units over the CPU's flats when it has them; the law is three lines.

## Sleep on the GPU (stage B, as built 2026-10-09)

ADR 0019's law brought across with one change: settled matter stays particles, frozen, and its cells are handed to the
grid as solid. The look reads particles and is unchanged; nothing converts to world pixels and back. The settings are
ADR 0019's `[settle]` (still 2 px/s, wake 8 px/s, settle 0.5 s, 8 px regions, margin 2 px); `enabled = false` is the
parity reference. `crates/gpu/src/sleep.rs`, `shaders/sleep.wgsl`.

- **Stillness per region, not per particle** (changed from the design). The GPU's liquid at rest carries a solver
  residual of a few px/s per particle (p90 1.6 to 2.5 px/s in the island's sea, each moving under a pixel a second),
  which ADR 0019's per-particle test never passes. A region (8 px, 4 by 4 cells) is still when its awake particles'
  mean velocity is under the still speed and none is over wake; a coherent slow flow fails the mean, the residual
  averages out. Settle ticks of that running put it to sleep.
- **State.** A particle's sleep is bit 31 of its material word (ASLEEP); the leavers, the crossing and the pour carry it,
  a spawned particle starts awake, a change of form clears the byte (`heat.wgsl`). Per region eight words: flags,
  ticks still, particles this tick, a wake request, the count when it fell asleep, the verdict, the velocity sums in
  fixed point. Only atomic sums, mins and ors cross threads: deterministic per device (ADR 0011).
- **Three kernels a tick**, after the heat and before the crossing and the leavers. `still` over particles sums
  velocities into the region and raises requests; `decide` over regions; `commit` writes the flags, sets or drops ASLEEP
  and marks `rest`, a cell per grid cell that `classify` makes SOLID. The substep skips a particle that is ASLEEP in a
  rest cell (`common.wgsl` `frozen`); P2G still counts it, so fill and kind see the matter. A tile with no MATTER cell
  drops off the active list as before, so the solves, friction and viscosity over a sleeping island cost nothing.
- **Falling asleep** needs, beside its own stillness, each of the 8 neighbours asleep, empty or still, and the region
  below asleep or empty: sleep grows from the bottom up and never cuts a moving neighbour or freezes matter over a void.
- **Waking.** A region wakes on any of:
  - a request: a particle over wake asks every region within a reach of margin + 2 |v| / tick rate, at most 16 px, a
    5 by 5 regions ceiling. A surge has to wake the water ahead of it before it arrives, or it runs into a solid wall of
    sleeping water (found by `flats/hollow-off` losing mass with the reach a fixed margin);
  - its count of particles differing from when it fell asleep: an arrival, or one taken by the crossing or the eraser;
  - a neighbour awake, populated and not still (contagion). Without it a wave reflects off a sleeping sea as off a wall:
    `flats/water-level`'s back flat came level with a 3 px step until this went in;
  - its support going: the region below awake and not empty;
  - a wake rectangle from the CPU side, up to 64 a tick (the last widens): ground edits and the eraser over their rect,
    the brush over its disc, a body that moved over its frame grown by its travel over two ticks.
  Heat needs nothing of its own: asleep particles keep conducting, and a change of form wakes as an arrival.
- **Known limits.** As ADR 0019's: a sleeping bed is rigid under slow new load until something moving reaches it. New:
  the island's water sleeps poorly (15 to 22 % of it at 8 s, against 72 to 80 % of the soil). Along every submerged
  slope soil and water churn into each other, a mean of about 1 px/s with clusters at 10 to 20 px/s, which keeps that
  band awake and, by the support rule, the water over it. The same family as gravel sinking through soil; judged WRONG
  in `flats/island-sleeps` until the grain inversion is fixed.
- **Parity, as measured.** Every flats case runs with sleep on and off (`--set settle.enabled=false`); the sleep-only
  expectations carry `when = "settle.enabled=true"`. `data/cases/20-flats-sleep.toml` holds the pair: water and gravel
  poured onto an island asleep in three flats, swept over `settle.enabled`. The left sea comes to 64 px on against 63 off;
  the untouched sea holds its level within a pixel and the same water; the gravel ends at 20.6 px against 21.0 off, both
  sinking (the inversion); the back flat stays 47 to 60 % asleep through a pour in front. Across `flats/` the verdicts match on and off but for
  `island-sleeps`. Two look bands (`front-gravel-look` holes, `pour-stream-look` under_px) first read WRONG with sleep
  on; three nudged runs each way showed them chaotic in both modes (holes 36 to 126 on, 36 to 99 off), so their bands
  were widened to the spread with that basis, still well short of the faults they guard.
- **Cost.** 0.03 to 0.07 ms a tick for the three kernels on a GPU busy with another load; `jp budget`'s `island`
  workload (three flats at rest 6 s, then water poured in front) times it as its own line, allocated 0.10 ms from the
  reserve (0.05 to 0.14 ms over the reference pours on a machine at load 95, 2026-10-09; a quiet reading is owed).
  The same workload shows the depth picture of three flats at 4.5 ms on that machine against the view's 0.25 ms line,
  which was set for one flat: hinterland's picture needs its own allocation before `jp budget` can pass with it.
- **CPU backport.** None needed for the law: the CPU settles by ADR 0019 already. The frozen-particle form is a GPU
  representation; `docs/backport.md` has a row saying so.

## Stages

A. **Three flats, fast.** The stacked grid, the tools choosing a flat, parallax drawing, no exchange, no sleep.
   Measured: ms and dispatches against one flat. A filmstrip for Robin of the look (an island in three flats, a pour
   in front of it) before anything is built on it.
B. **Sleep on the GPU.** Settled tiles off the list, the wake rules, the parity test; `jp budget` with two flats of
   rest scenery and a pour in front. Built 2026-10-09 (Sleep on the GPU, above).
C. **Crossing in depth.** Grains and liquid between flats; the hollow measured (air cells under the front's surface
   after a dam break, crossing on and off); conservation over all flats exact.
D. **The joined water sheet and the moving camera.**
E. **Theatre**: growth, trees, puppets, scales, each its own ADR.

## Verification

- K = 1: every case and hash unchanged, native and wasm. K = 3 with nothing in flats 1 and 2: the front's series
  unchanged.
- Sleep: the parity test; a pour landing on sleeping soil wakes it and the heap's repose band holds.
- Crossing: mass per material exact over all flats; no back slope past repose at rest; the share of a pour that goes
  back matches dz, phi and the heap's height within its flat; a transverse slosh at its shallow-water period.
- Hang safety: loops over flats have the ceiling 5, the exchange is bounded per column per tick, everything handed
  to the GPU finite (`docs/learnings/gpu-hangs.md`).

## Alternatives

- **Heightfield layers behind a full front** (this ADR's first draft): shallow water and a slope-limited heap on a
  coarse (x, z) grid. Cheaper, but a layer holds heights, not matter: no island with grass and a tree on it, no
  puppet standing behind it. Kept as the fallback if three full flats cannot be made fast.
- **Three solvers**: three times the dispatches; over the 2200.
- **Coarser pixels in the back flats** (a flat further back drawn smaller, so its pixel could stand for more): it
  needs a grid per pixel size and so a solver per flat, the dispatch problem again. Revisit with the scales.

## CPU backport

The CPU world already settles (ADR 0019), which is stage B's reference. Flats port as a world K times as tall with
walls; the crossing as a shared function in `jp_world` over columns, called from both paths, the WGSL a
transcription. A row in `docs/backport.md` per stage.

The 3D look is drawing alone and reads only the picture: `surface`, `shape`, `field` and `relief` port to the CPU
renderer as functions over its image, column by column, with the same constants. Not ported yet; a row in
`docs/backport.md`.

The liquid crossing ports as a loop over units in a fixed order: count the columns, step q, take the top liquid of
the donor by row (highest first, which also makes it deterministic where the GPU's claim order is not), spawn on the
receiver. About 150 lines in `jp_world`; the CPU's settled pixels must wake where a trade lands or leaves.

## Questions for Robin

1. Three flats or five to start.
2. A fixed camera slightly above, or one that moves with the mouse and a phone's tilt.
3. The tools: a flat chosen in the toolbar, or the flat under the cursor's depth (a modifier key steps back).
