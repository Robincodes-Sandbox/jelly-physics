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
