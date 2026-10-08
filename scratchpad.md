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
