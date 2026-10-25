# pixel-game-4


## 2026-10-05, scale spike, solver notes

- Cells holding one particle (fill 0.5) read as air at p = 0 inside a 9 m pool: a void collapsing at ~7 m/s a tick,
  mean speed 2 -> 65 m/s in one tick. Fill 0.2 (any particle) fixed it.
- Overfill correction as a velocity target added energy: front 2.3 sqrt(gH), above Ritter's 2. As a position-only
  second solve: 1.85, then 1.71 with free slip.
- Zeroing every face touching a solid made walls sticky through the kernel: the back of the column hung at 0.89 H.
  Free slip (faces inside solids left to extrapolation): 0.54 H.
- Grains: a falling stream has D ~ 0 and was classed rigid, joined to the grounded heap and stopped mid-air. Rigid
  now needs limit > 0. Lone grains on the floor are in AIR cells and never met friction: Coulomb at the particle's
  wall contact now. The impact still splashes like water: the projection turns vertical momentum sideways and the
  explicit, capped sliding stress cannot dissipate it (cap 1.0 goes unstable). Needs the granular spike proper:
  implicit friction, or the impact handled in the projection.

## 2026-10-07, pressure, loads and breakage (Robin, voice note 2026-10-07-141333 and chat; noted, not started)

What Robin wants:
- Pressure that builds. Pouring more into a container should raise the pressure, not only the level. In a closed or
  nearly closed box it should rise sharply and push on the walls. Through an opening, more head means faster outflow.
- Water loads freestanding things: a brick wall or a wooden plank standing in water feels the pressure, not only
  impacts.
- Strength and breaking: a weak wooden box filled with water cracks once the pressure passes its strength.
- Mechanisms: a wheel of four spokes on a pivot spins when water pushes it. Too much load, or too fast, breaks a
  spoke; more than that snaps the axle.
- Debug view: pressure as a heatmap, across the liquid and over the objects' faces.
- Save a scenario at a moment, to keep edge cases and test against later, tied to the voice note's time. Keep a list
  of edge cases. (The viewer's `save`, ADR 0031, may already cover most of this.)

Where it fits what exists:
- With an opening, the solver is already incompressible: head sets the pressure, and outflow should go as
  sqrt(2 g h). Measure that before changing anything (a tank with a hole, as a `jp twin` or case).
- In a closed box, overfill becomes the b2 correction: a displacement that never enters the pressure, so a sealed
  box just packs particles and the walls feel nothing. A sealed box needs overfill to become pressure: a bulk
  modulus, scaled down so it can run at our substeps (weakly compressible). That is an ADR.
- The bodies' `force` kernel already sums pressure on every face of a body (ADR 0041). The heatmap is the same
  number, written per face and per cell to a buffer the view draws: cheap, and the first step.
- Breaking needs loads inside an object, not only the net force on it:
  - Option A: an object is several rapier bodies held by joints (fixed joints for spoke to hub, a revolute joint for
    the axle). Rapier reports the impulse each joint carries, and a joint breaks when it passes strength times
    cross-section from the material table. Cheap; the break line is where the joint was.
  - Option B: stress per pixel in the body from the face loads. Breaks anywhere, but costs more. Ties in with
    "things break down to pixels" (brief) and the rock strength family.
  - Start with A for the wheel; keep B for walls and boxes that crack anywhere.
- Spinning too fast: the spoke's root carries m w^2 r. Under A that is joint force too, so the same rule breaks it.

## 2026-10-08: dispatching from the count (hinterland)

- `cross.wgsl` launches its particle-wide kernels by indirect dispatch from `live.np` (xclear writes the args; a
  dispatch cannot read its own bind group's storage buffer as them, so xclear has its own group). POTENTIAL: the
  substep's per-particle kernels (warm, gather, splat, brush) still dispatch over the capacity; the same trick
  solver-wide could save real time in sparse scenes. Measure with `jp budget --kernels` first.
- Crossing heads: counts are no height (0.85 to 1.15 a pixel at rest). What worked: occupancy bits, a window test for
  the surface, the top liquid row for films and pores unless a gap of 4 rows, median over the wet columns, falling
  liquid left out. Same toolkit will serve the grains' crossing (their surface is the heap's top, no film case).

## 2026-10-09 flats look defects, for ADR 0059 cases (each gets a small case, WRONG until fixed)

- FIXED c97641f: pale vertical bar in the front's raised water: the seen-through colour was the nearest top's, foam
  at the pour's foot included; now a robust mean (flatsprobe PROV=1 through jumps 117 -> 0).
- FIXED (next commit): the front sea raised by a pour ended in a hard vertical edge (x~740): the window's mean level
  lifted a film running down from the pool to the pool's height; now capped by the tops within REACH, tapering a
  pixel a column (flatsprobe PROV=1 walls 36 -> 0 rows; flat 1 and 2 water pours' walls are the surge slabs, open).
- Lava on the middle flat sinks under its sea: no lava visible anywhere; the look draws ~60 lava columns against
  ~140 particles' span (viscous agent's finding 1).
- Water lifted by that lava, and water poured on the back flat, stand as tall flat-topped sheets with vertical sides
  (strip /tmp/strip-s10.png shots 3 and 4): heightfield runs of a stream or surge drawn through depth.
- Tar spreads in its own flat from 4 to 345 columns in 14 s at nu 97 m^2/s: the in-flat solver is not that viscous.
- cross.wgsl: with want 0 and q > 0 the unit stores the receiver's top as mat, so the m != mat check drops q each
  tick (water into a dry column).
- The front heap's top over its cut face separates less from the face since the new light (luma 66-74 vs 81).
- RESOLVED as physics, not look: lava on flat 1 "missing" from the look has soaked into the island's soil and spread
  under it, cols 9..246 in 5 s (soil on top of each). Darcy through soil pores at mu ~290 Pa s gives ~0.1 mm/s, so
  this is the in-flat viscous solver far too fluid, the same family as tar spreading 4 -> 345 columns in 14 s. Needs
  a case on the matter path (porous flow of a viscous liquid through grains, Darcy band), not a look fix.
- The back-flat "slab" after a 1 s pour on flat 2 is real water: flat 2's left sea stands 20 px over its right
  (cols 0..48 at 70..74 against 50), a surge front, extruded through the back flat's slab of depth because a 2D
  flat makes every pour a sheet across its depth. Design question for Robin, not a level bug.
- FIXED 4e5df83: crossing's momentum check compared the donor with mat (the receiver's top on a tick that traded
  nothing), dropping q each such tick; now fmat.
- FIXED (next commit): cracks were every gap in the front's picture, a pixel wide where no particle fell that tick,
  drawn dark and flickering as grains settle. A gap with matter either side, across or down, is drawn as that matter
  (MEASURE=1 cracks share: rest 0.090 -> 0.010, gravel pour 0.207 -> 0.041; crack part of the kind flicker at rest
  0.72 -> 0.18).
- From the look-measures agent, open: sky between a doubled meniscus line (gravel, x 595-645 y 415) and meniscus
  teeth; Through standing up to 15 rows over the meniscus (gravel x 260-310); Seabed over the meniscus (lava x~850);
  Seabed/Meniscus source column stuck at 5 across x 24-144 (lava); pinholes in the heap's card fringe (~90 px, every
  scene); vertical stripes on slab faces.
- RESOLVED as measure (bc69f1c): lava-look-columns counted columns holding any lava, buried under soil included; the
  look draws lava where it is the bed (agreement 0.85-0.98).
- FIXED (next commit): a wide pour's stream was the column's surface word, so the heap cones drew it as an arch
  through the depth with striped faces. Grains falling faster than 0.5 m/s are flagged FALLING in view.wgsl and
  skipped by surface.wgsl as drops are. `look_over_rest_px` 137 -> 7. The splash "meniscus teeth" are blobs of front
  water over the column's surface, drawn as is: minor beside this.
- FIXED (next commit): a lava pour's stream was the column's top as well (lava stands, so the look takes it as
  matter): an arch 145 rows over the lava at rest, and relief's provenance called the 2D stream FrontWater, so the
  waterline measure saw 11-26k px of water. view.wgsl flags a liquid pixel FALLING by its last particle to splat;
  surface.wgsl drops it only where its matter stands (a dam break's whole column falls and is still the sea);
  relief.wgsl's `front_kind` calls standing liquid matter. Tried and dropped: a STILL flag so a heap under a stream
  stays drawn (no change in any series), and a steepness test on falling (worse on both streams).
- The lava jet digs the island to the floor in 0.5 s (rest tops 3-10 rows where the soil stood at 40). Physics
  question, not the look: a 2.25 m fall at 2600 kg/m3 scours loose soil, but this deep this fast wants checking.
- Open: the crater's lava pool shows vertical bands in its picture at 2 s; `v streaks` reads 0 there.
- Measures: `look_under_rest_px/cols` judge the ground as drawn (the median, word 8) under the matter at rest;
  gravel's loose top grains stand up to 9 rows over the median, so a column counts from 10. The bed's material and
  `bed_columns` now leave out particles in flight, as the look does.

## 2026-10-09 grains crossing (hinterland)

- Gravel poured on flat 1's summit (strip `gravel/1/0.5/3`) is gone from the picture by 6 s, crossing on or off:
  sinking into the island's soil (denser grain percolating?) or the look dropping it. In-flat; not looked into.
- The avalanche's tail is slow (e sqrt(g e)): a pile 0.15 m past repose takes ~10 s to come within 0.07 m. A fixed
  drift speed would be faster but churns a bed sitting a pixel past repose. POTENTIAL: grains crossing during the pour
  (the jet's landing heap) is when it should look busiest.

## 2026-10-09 the hollow, and gravel sinking (hinterland)

- The hollow (`flats/hollow-off`, `-on`, measure `hollow_share`): crossing does not fill the air under a plunging
  surge at this spacing (0.10 against 0.11 over 1.5 to 3.3 s); dz / sqrt(g h) is about 0.6 s, the hollow lives 0.3
  to 0.5. A head less the air under it (bed pressure) was tried in `cross.wgsl` `xsurf` and measured no better. After
  the surge, half the air with crossing on. Gaps under 3 rows are porosity (a released block opens 460 single cells
  in 0.1 s), not air; a gap of 3 or more is.
- Gravel on soil sinks on the GPU, flats or not, water or not (`flats/gravel-on-dry-soil`: mean height 52 to 29 px
  from 4 to 8 s, the soil rising 28 to 40 round it). Two grains of different density (1800 on 1300) interchange like
  a Rayleigh-Taylor pair; the friction rows (`friction.wgsl`, ADR 0038/0044) do not hold it. Suspects, unread: the
  PGS sweeps leave a creep each substep that the projection's buoyancy feeds; or the rows' bound takes the weight
  above per cell and a mixed cell at the interface gets a bound too small. First check: gravel on gravel (no
  inversion) and sand (1600) on soil, to see whether it scales with the density contrast.

## 2026-10-09 sleep on the GPU built (hinterland)

- Built per ADR 0050 stage B, changed to judge stillness per region (mean velocity). Wake by speed with a reach that
  grows with it, by count, by contagion from a moving neighbour, by support, by rectangles (edits, brush, bodies).
- The island: soil 72 to 80 % asleep, water 15 to 22 %, about 8000 cells solid, the three kernels 0.03 to 0.07 ms.
  The water's poor sleep is the shore churn, the grain inversion's family: fixing that should raise it for free.
- POTENTIAL: compact the particle dispatches over sleepers (they still launch a thread each); wake on load (a face's
  pressure past rest) for the rigid-bed limit.

## 2026-10-25 the game: Noita x Limbo/Inside x Helldivers 2 (Robin)

- Robin: a game on this engine, "Noita crossed with Limbo/Inside crossed with helldivers 2 for insane reasons";
  platforms of more or less substantial material that can be blasted away; a character in the pixel world with a
  gun that blasts a stream of material; "massive creatures in the background that keep trying to fuck you up in the
  foreground with laser cannons".
- **Flat, not 3D** (Robin, 2026-10-25): no 3D look for the pixel engine or the game. 3D is only how things are
  built: characters and creatures modelled and animated in 3D (rigs, clips, IK), then rendered flat, side-on, to
  sprites on the pixel grid. **Hinterland is a different idea entirely; never use it for this.**
- Decided in chat: keep this engine, the game in its own repo on the `jp-*` crates; not Kaigen (porting 5.2k WGSL and
  rapier to C forks the engine).
  Later that day kaigen-game-1 ported the 2D set anyway (41 minutes, generated kernels, a C mirror); ADR 0063 keeps
  this repo canonical and Kaigen as a showcase mirror.
- Maps onto what exists: the gun is the hose (ADR 0051); a blast is a few ticks of volume source (ADR 0061); the
  character a kinematic body in the pressure solve (0041/0042), drawn as its flat render.
- The creatures: a flat background layer, painted or rendered from 3D, big and slow, not simulated. Their laser is a
  drawn beam; where it meets the play plane it deposits heat through the heat grid (ADR 0045): rock past its melt goes
  to lava, water boils (0057), wood lights (0055). A telegraph sweep first, so the dodge is the game.
- Character pipeline, open: render the 3D rig to sprites offline (Dead Cells' route: a clip baked to frames, cheap at
  runtime) or live into a texture each frame (any pose, IK on terrain, a ragdoll). Either way, nearest-neighbour at
  the world pixel so it sits in the grid.
- **Pseudo-3D world, Limbo-style** (Robin, 2026-10-25): all gameplay on the 2D plane; the look gives it volume.
  Render only, never physics (the camera never changes the outcome):
  - each matter pixel gets a depth from its distance to air (a jump flood or a few chamfer passes on the GPU,
    reused while a region sleeps), so a mound extrudes backwards as a rounded bank, deepest at its core; water a
    flat trough at the pool's width; solids a fixed slab per material;
  - drawn oblique (each depth row shifted up a pixel or so), back to front, so tops show; normals from the depth
    gradient for light; fog with depth; still crisp, axis-aligned world pixels;
  - behind it, Limbo's parallax layers: silhouettes, fog, grain, vignette; the creatures live there;
  - characters and creatures stay flat renders from 3D rigs, standing at depth 0.
  Not hinterland: no second flat, no crossing, one pass over the one grid. Estimate 0.2 to 0.5 ms, unmeasured.
- Gates: bug 1 (soil carries no load) before any platform can hold; breakable solids (strength per material, cells
  to grains past it); a coarser game pixel (3 to 5 cm) for level-sized scenes.
