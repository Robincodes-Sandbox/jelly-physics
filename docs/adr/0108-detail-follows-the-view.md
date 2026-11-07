# ADR 0108: simulation detail follows the view (draft)

Status: draft (pixel-game-4#268, relates #5, #221, #222, #267), 7 Nov 2026. Branch `zoom`. Stage 1 built behind a
flag, default off (`crates/world/src/zoom.rs`); nothing in the solver reads it yet.

## Context

Robin, 7 Nov: "allow zooming out between 4x 10x 100x (or make 100x 25x) and some way of adjusting simulation scale
smoothly as zoom in and out and an equivalent world that remains same throughout e.g. as zoom in run sims at that level
in that area etc though can taper off sim so it's not like a sudden line of detail".

Today a scale is a new world: `?scale=k` rebuilds the sandbox with a play pixel of 1.5 cm times k, the laws read the
pixel's metres (#218), and the vehicles are drawn at x10 with the toy factor below it (ADR 0107). The menu (#267) is
x1 (test), x2.5 (game), x4, x10, x25. Zooming out by changing k makes a different world: the tank is the same pixels
and a different size in metres, the terrain is re-made. What Robin asks for is one world whose detail changes.

#221 says fidelity follows activity and events, never the camera, so a result never depends on where you look. This
ADR does make the result depend on the view (coarse regions are a coarser physics), which Robin asked for. The
reconciliation proposed: the view is an input recorded with the inputs, so a replay is still deterministic; the
coarse levels conserve mass, momentum and heat exactly, so what the view changes is detail, not totals; and a vital
pin (#5) holds full detail at events (a shell landing, a vehicle driving) wherever the camera is. That is Robin's call.

## The model

- **One world in metres.** The finest level is the play pixel of the game scale (x2.5, 3.75 cm). Level L is a block of
  2^L by 2^L play pixels: 7.5 cm, 15 cm, 30 cm, 60 cm, 1.2 m, 2.4 m at L = 1..6. The menu's x4, x10 and x25 become
  camera zooms over the same world, a view at log2(zoom / 2.5) levels: 0.68, 2 and 3.32. The fraction is what makes it
  smooth: a view at 0.68 runs about 68% of its blocks at level 1 and the rest at level 0, dithered.
- **Resolution-independent storage.** Two stores, as now. Anchored and settled ground stays in the sparse chunk store
  at the play pixel (`crates/world`, chunks), free until disturbed, the same at every zoom. Moving matter is held in
  parcels: one material in one aligned block at its level, integers only (`Parcel`): `units` (pixels of that material,
  its mass), momentum (units times m/s in 2^-20, the GPU scatter's FX), heat (units times J/kg in 1/16), moisture
  (1/1024 px of water, as the GPU's u16 count), the first moment (the centre of mass), and the APIC gradient (Jiang et
  al. 2015), which is not a conserved sum. A level-0 parcel is today's particle.
- **Exact handover.** Coarsening sums a block's four children per material. Refining shares a parent out: units a
  quarter each, the remainder round the children from a fixed hash; momentum, heat, moisture and first moment by units
  with the remainder on the last child; then the sub-block offsets and the gradient's momentum (C·d) added to the two
  diagonal pairs with opposite signs and the same weight, so they cancel exactly. A block's parcels are refined in turn
  with the remainder carried from one material to the next, so the children's totals differ by at most one unit: a
  block that held at most a pixel's worth per pixel still does after any number of handovers, and settling a coarse
  parcel back to world pixels never stacks two in one. The merged gradient is the units-weighted mean of the
  children's plus the least-squares fit of their velocities about the centre of mass, APIC's own transfer, so a
  rotating or shearing clump keeps its motion through a merge.
- **The taper.** A block's wanted level is continuous: the view's level plus its distance from the view rectangle over
  a ramp (48 px a level by default). The fraction is compared with a per-block threshold from a fixed hash, so across
  each ramp the share of coarse blocks rises from 0 to 1 over many blocks: a dithered band, not a line (the clipmap's
  nested rings, Losasso and Hoppe 2004, with the ring edge dithered). The threshold is drawn inside [h, 1 - h] and a
  block refines only below `level - h` and coarsens only above `level + h` (h = 0.15 levels, about 7 px of view
  motion), so a view nudged back and forth hands nothing over. A block with more than `MAX_PER_BLOCK` (4) materials stays
  fine: the ceiling that bounds every loop, and the place where mixing is rich enough to need the detail.
- **Things moving between levels.** Matter: a parcel crossing outward merges when its block wants coarser, inward splits
  when it wants finer; mass, momentum, heat and moisture are exact either way, shape below the block size is lost
  (the coarse level's resolution) and comes back as a quarter split, deterministic. A hot spot smaller than a block
  mixes into the block's enthalpy on a merge: heat is exact, the peak temperature is not. Bodies (tanks, turrets,
  debris on motion.js, world objects) are not matter: they keep their own resolution everywhere and couple to whatever
  level of grid is under them; a vital pin around each awake vehicle keeps the matter under it at level 0, so a tank
  never drives on coarse sand. Projectiles and ejecta are objects and are unaffected.
- **Coarse physics is the scale physics.** A level-L region runs its laws on a cell 2^L as large, which is what `?scale`
  does today, so #218's findings carry over: past about x5 equivalent (level 1 from the game scale), oil under water
  freezes (#228), sand heaps squash under the softened stiffness, cohesion fades. Those are what a far ring would show
  until they are fixed; #228 is the one that matters for the taper.

## Options

| | what | cost (an 8-screen world, one screen of view) | risk |
|---|---|---|---|
| A | **Two-scale overlay** (Solenthaler and Gross 2011): the whole world always at one coarse level, the view a fine layer whose parcels replace the coarse ones they split from, fed back each step | coarse everywhere (a quarter of the cells at level 1) plus the view: about 3 screens' work | one coarse level only, so the taper is one band and zooming out further does not get cheaper; the coupling at the window's edge is the hard part and A has only one, so it is also the smallest build |
| B | **Clipmap levels with exact split and merge** (this ADR's model): rings of the same cell count, each twice as coarse (Losasso and Hoppe 2004), parcels moving between them (Adams et al. 2007 for split and merge; Winchenbach et al. 2017 for continuous adaptivity; Gao et al. 2017, AGIMP, and Losasso, Gibou and Fedkiw 2004 for MPM and fluids on an adaptive grid), coarse rings ticking less often (Fang et al. 2018, regional time stepping) | about N(1 + 0.75 L) cells for L rings of N cells, about 3.25 screens for 8 screens; with regional steps about 1.75 screens; zooming out keeps the view's cost constant | the level interface in MPM: the grid nodes where a fine and a coarse cell meet (AGIMP's hanging nodes) are new code in the GPU solver, whose one fixed box (`box_of`) becomes one box per level |
| C | **Reduced far field**: away from the view matter sleeps or becomes columns, liquids as a heightfield (Chentanez, Müller and Kim 2014; Huang et al. 2021 couple a near-field particle simulation to a far-field wave model) | the cheapest: far rings cost a column each | a different physics away from the view (sand in a heightfield needs its own slope rule), so the seam is a model change, not a resolution change; mass exact at the handover, momentum's distribution not; most at odds with #221 |

## Recommendation

**B**, built up from A's single band. It is the only one where zooming out is the same physics at a coarser cell,
which is what "an equivalent world" means; its handover is exact by construction in integers (stage 1 shows it), and
the GPU solver's integer atomics make the grid side exact too: restricting four fine cells' mass and momentum to a
coarse one is a sum of integers. C stays available for one thing, distant still water, if B's far rings are measured
too costly (#222's order). A is stage 2: two levels are A's overlay without the coarse layer under the view.

## Stages

1. **The exact handover, CPU, behind a flag** (done, `crates/world/src/zoom.rs`, `ZoomDetail::enabled` false): parcels,
   coarsen, refine, the dithered taper with its dead band, the per-block material ceiling. Tests (`zoom_tests.rs`):
   8,168 play pixels of three materials handed over 161 times as the view pans across a 128 by 80 px field and zooms out
   to level 3 and back: units, momentum, heat, moisture and the first moment exact per material at every step; 399 to
   6,066 parcels, coarsest level 4; zoomed back in, all 8,168 at the play pixel, none sharing a pixel. The taper's share
   of coarse blocks rises over 16 columns of 2 px (0.05, 0.10, 0.17 ... 0.89, 0.97), never more than 0.11 a column. A
   nudge inside the dead band hands nothing over; a block of six materials stays fine.
2. **Two levels on the GPU** (`?zoomdetail=1`): the view at level 0, one ring at level 1 with its own grid, the band
   dithered, parcels split and merged on the GPU with the same integer rule, the CPU module as the oracle. Seam tests:
   a dam break and a sand column run across the band against all at level 0, the front position and the heap angle
   within their case bands; a mass test as stage 1's on the GPU; frame cost against the 10 ms budget.
3. **Clipmap rings and the continuous view level**: L levels from the view's log2(zoom / 2.5), the menu becomes a camera
   zoom over one world (the scale switch stays for tests). Vital pins (#5) around awake vehicles and events.
4. **Regional time stepping** for the coarse rings, the interface's flux accumulated over the fine steps (Fang 2018).
5. **#228 and the softened sand** at the coarse levels, so a far ring looks like the near one.

## Consequences

- Mass stays exact in integer units across every handover; momentum, heat and moisture too, in their fixed points.
- The level a block runs at depends on the view: deterministic given the recorded view, not independent of it (#221).
- The toy factor (ADR 0107) belongs to the scale switch; in the one-world model the vehicles have one size in metres
  and shrink on screen as the view zooms out.

## References

- Adams, B., Pauly, M., Keiser, R., Guibas, L. J. Adaptively sampled particle fluids. ACM TOG 26(3), SIGGRAPH 2007.
- Chentanez, N., Müller, M., Kim, T.-Y. Coupling 3D Eulerian, heightfield and particle methods for interactive
  simulation of large scale liquid phenomena. SCA 2014; IEEE TVCG 21(10), 2015.
- Fang, Y., Hu, Y., Hu, S.-M., Jiang, C. A temporally adaptive material point method with regional time stepping.
  Computer Graphics Forum 37(8), SCA 2018.
- Gao, M., Tampubolon, A. P., Jiang, C., Sifakis, E. An adaptive generalized interpolation material point method for
  simulating elastoplastic materials. ACM TOG 36(6), SIGGRAPH Asia 2017.
- Hu, Y., Fang, Y., Ge, Z., Qu, Z., Zhu, Y., Pradhana, A., Jiang, C. A moving least squares material point method with
  displacement discontinuity and two-way rigid body coupling. ACM TOG 37(4), SIGGRAPH 2018.
- Huang, L., Qu, Z., Tan, X., Zhang, X., Michels, D. L., Jiang, C. Ships, splashes, and waves on a vast ocean. ACM TOG
  40(6), SIGGRAPH Asia 2021.
- Jiang, C., Schroeder, C., Selle, A., Teran, J., Stomakhin, A. The affine particle-in-cell method. ACM TOG 34(4),
  SIGGRAPH 2015.
- Losasso, F., Gibou, F., Fedkiw, R. Simulating water and smoke with an octree data structure. ACM TOG 23(3),
  SIGGRAPH 2004.
- Losasso, F., Hoppe, H. Geometry clipmaps: terrain rendering using nested regular grids. ACM TOG 23(3), SIGGRAPH 2004.
- Solenthaler, B., Gross, M. Two-scale particle simulation. ACM TOG 30(4), SIGGRAPH 2011.
- Winchenbach, R., Hochstetter, H., Kolb, A. Infinite continuous adaptivity for incompressible SPH. ACM TOG 36(4),
  SIGGRAPH 2017.
