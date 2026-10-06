# 0019 Settle and wake

2026-10-06. Brief 4.4 (the settle and mobilise stages), 5.2 (settle and wake), 9 (sleeping parity).

## Context

Matter at rest costs as much as matter in motion: a still sand heap is 3 to 5 us a particle a tick (cases, ADR 0018),
against a budget of 0.05, and one still grain keeps the whole world on the grains' elastic substep (case
`cost/water-pour-one-grain`: 13 substeps instead of 2 to 3). Robin's order is speed, then look, then accuracy, and he
asked for a principle that holds for every material, not a rule per material.

## Decision

**Matter at rest is world; matter in motion is particles. The solver is the only law; settling is bookkeeping.**

Nothing about a material decides when it settles or wakes. The solver decides what moves; a settled pixel is matter
the solver had already stopped, frozen until something moving comes near. Every family the solver handles, now and
later, settles and wakes the same way, with no per-material rule to drift out of step with the solver. Whatever a
material's strength (friction, cohesion, a yield stress), it acts through the solver while the matter is particles,
and the stage below never second-guesses it.

- **Still.** A particle slower than `still_px_s` counts a still tick; faster, its count resets. The threshold is in
  pixels a second because "still" is about the look: matter that takes half a second to cross a pixel reads as at
  rest.
- **Settle** (end of the tick). Particles are grouped in square tiles of `tile_px`. A tile whose particles have all
  been still for `settle_s` settles whole, so a moving region never freezes in part. Each particle takes the nearest
  free pixel: its own first, claimed in order of (pixel, distance to the centre, id); one that loses searches a fixed
  ring, downward first, then sideways, then up, out to two pixels; with none free it stays a particle. The pixel
  takes the particle's material, colour seed, enthalpy and moisture and carries `FLAG_SETTLED`.
- **Wake** (after commands, before the solvers). A settled pixel becomes a particle at its centre, at rest, when a
  particle faster than `wake_px_s` is within `margin_px` of it, or when a command changed a pixel within the margin
  (erase, fill). Wake is local for every family. A woken particle that starts to fall is itself fast next tick, so
  waking spreads through unsupported matter tick by tick at `margin_px` a tick, faster than anything falls.
- **Hysteresis.** `still_px_s` is 2, above a resting heap's jitter (1.3 px/s at most). `wake_px_s` is 8, above the
  3.5 px/s at which a woken elastoplastic grain sags while its stress rebuilds; at 4 that sag woke the next grains
  and a sleeping heap kept waking itself. Arrivals land at 60 to 150 px/s and wake regardless.
- **Stable rest only.** Still is not at rest where the rest is unstable. Denser matter on a lighter liquid (oil under
  water) stands still while a Rayleigh-Taylor wave grows out of noise, which took 4 s in case `settle/inversion`,
  longer than `settle_s`, and settling it froze the oil under the water for good. So a tile does not settle while
  any column through it holds a liquid under denser matter (the run of particles and settled pixels connected
  vertically, read from the top down), and a slow particle in such a pair with a settled pixel wakes it. This is one
  law over density and whether the matter holds shear, not a rule per material.
- **Mass is exact.** A particle's mass is its material's density times the pixel volume, the same expression on both
  sides (`Material::pixel_mass_kg`), so settling and waking move mass between particles and pixels without change.
- **Determinism.** Every pass runs in index or sorted order; settled pixels are world state and hashed.
- **Solids.** World pixels of any material are fixed boundaries for the matter grid; bodies still collide with
  anchored pixels only, as they still pass through particles (no body-matter coupling yet).
- **Parity.** `settle.enabled = false` turns the stage off. Cases carry a sweep on it: the same expectations hold with
  sleeping on and off (brief 9, item 5).

## What it does not do yet

- **Liquids wake locally.** The brief's hydrostatic margin boundary is not built: a wave reaching settled water wakes
  it a margin at a time, which is right while the wave is faster than `wake_px_s`; a slow rise of a settled lake (a
  trickle into it) piles a mound until the mound moves fast enough to wake its edges. The parity cases watch this.
- **The GPU path does not settle.** Its terrain buffer is built once; `advance_with` runs with settling off until the
  GPU solver rebuilds its solid cells from changed chunks.
- **Elastic state is not kept.** A woken elastoplastic grain starts unstressed and sags a little as its stress
  rebuilds; `wake_px_s` sits above that sag. A non-elastic grain model would remove the question.
- **Load does not wake.** A settled heap is rigid under new load where an awake one would spread. On sand the
  difference is within the law's band (second pour: peak 23 px asleep, 20 to 22 awake); on gravel it is not: the
  flanks settle mid-pour, the late slump that relaxes the awake heap from 44 to 35 deg cannot reach them, and the
  heap ends at 44 (`granular/gravel-repose`, WRONG). Waking on load needs woken grains that do not sag, above.
- **Bodies neither wake matter nor stand on settled matter.** Both arrive with coupling.

## Consequences

A settled world costs a pass over its chunks near motion and nothing else; the bookkeeping is about a tenth of a
water pour's tick (1.38 against 1.25 ms). Settled matter also looks better: a settled sand heap has 1.8 % empty
pixels under its surface, the same heap awake 30 %, because a moving grain draws one pixel and grains bunch. The elastic substep applies only while a
grain is awake, so a quiet heap beside a pour stops taxing it; a pour of sand still pays the wave, which is the next
decision (a non-elastic grain model, brief 5.4 candidate A).
