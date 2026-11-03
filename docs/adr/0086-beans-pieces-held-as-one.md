# 0086 Baked beans: pieces carried by a liquid and held as one by shape matching

Status: accepted on the branch `beans`, 2026-11-03 (ticket pixel-game-4#91). Replaces oobleck on the palette's
shift+9 with baked beans; oobleck's row (ADR 0077) and its cases stay as the shear-thickening test material.

## Context

Robin asked for baked beans in place of oobleck: a tomato sauce that carries beans, the beans small clumps of a few
pixels that hold together, tumble and settle, a little denser than the sauce. Nothing in the sim keeps a few
particles together. The candidates:

- rapier bodies (ADR 0036): rigid already, but at most 256 and stepped on the CPU; a pour of beans is thousands.
- A per-bean buffer of particle slots: particle slots are compacted when particles leave (`pour.wgsl` `leave_move`
  copies whole `Part`s), so a slot list goes stale every frame.
- A side buffer keyed by slot: `pour.wgsl` is at the ten-storage-buffer limit, and it would need moving with every
  compaction anyway.
- Cohesion on the grain: holds a heap together, not a two-pixel piece apart from its neighbours.

## Decision

A general mechanism, not a bean special case: a liquid row may name a grain it carries.

- `materials.toml`: `carries = "<grain>"` and `carries_share` (0 to 0.8, the share of the poured pixels that are
  pieces) on a liquid row; the contract checks the grain exists and the share's range. Baked beans: sauce at
  1080 kg/m3, 2 Pa s (canned bean sauce is 1050 to 1100 kg/m3, 1 to 10 Pa s), carrying `bean` at 0.35; bean
  1120 kg/m3, a granular row with no cohesion.
- `Part` gains two words, `b` (the piece's slot plus one, 0 for a loose particle) and `r` (its offset in the piece
  at rest, two halves). They ride in `Part`, which every copy and compaction moves whole, so no slot list goes
  stale. 40 to 48 bytes a particle.
- The live path spawns pieces where a carrying liquid is poured (hose, pour rows, the pen's place): within a row,
  adjacent pairs closer than 1.2 px become a two-pixel bean with a fresh id, drawn with probability
  q = share / (2 - share) so the bean pixels are `share` of the row.
- `shaders/beans.wgsl`, four passes after the gather (`clear`, `sum`, `fit`, `hold`): per slot, fixed-point atomic
  sums of count, position, velocity, the fit's dot and cross against the rest offsets, angular momentum and
  inertia. `hold` moves each particle toward the centre plus its rest offset turned by the best-fit angle (2D shape
  matching, Mueller et al. 2005), at most 0.5 px a substep and never into solid, and sets its velocity to the
  bean's mean plus the spin. A bean pulled more than 3 px apart is torn and left loose that substep; so is one in
  the overhead band or asleep.
- The four ops are encoded (`GpuMatter::extras`) only once a bean has been poured. No indirect dispatches: direct
  over capacity with an early return, like the other optional ops.

## Results

- `beans/sauce-slump` (GPU): a 10 x 10 px block of sauce on a 120 px floor reaches 65.7 px at 10 s. Huppert's 2D
  viscous gravity current, x = 1.411 (rho g A^3 t / 3 mu)^(1/5), gives 68 px for 1080 kg/m3 and 2 Pa s; the band is
  58 .. 78.5. PASS.
- `flats/beans-hold` (live path, the tap) and `flats/beans-hose` (the hose at 2 kPa): 3 s of baked beans poured on
  flat 0, then 7 s settling. 1230 and 1473 beans; settled, a bean's two particles 1.01 px apart (rest 1 px); torn
  share at most 0.0025 at any sample. One bean in the tap pour was pulled 7 px apart for one sample at 3.25 s and
  was whole again at the next. Mean bean height 8.36 px against the sauce's 9.39 at 10 s: they settle low, slowly.
  PASS. The start draw was first keyed on the bean count, so a row whose draws all missed repeated them for good:
  the hose stopped at 87 beans and the viewer poured sauce only. Keyed on the spawn count it does not stall.
- Budget: the bean ops are absent from every budget workload (no beans poured), so dispatches are unchanged
  (1317 .. 1987, as master). The wider `Part` costs bandwidth in every per-particle kernel; interleaved runs against
  master under other agents' load put it within the run-to-run noise: gpu total by workload, second pair, master 3.88,
  6.30, 4.20, 6.27, 4.38, 4.27, 15.24 ms, branch 3.89, 6.32, 4.28, 6.43, 4.56, 4.41, 15.36. Both verdicts are OVER on
  the same lines (the heaviest workload's view and friction), so that is master's, not this branch's.

## CPU backport

The CPU path is frozen (ADR 0035). It pours baked beans as the sauce only: the row is a viscous liquid the CPU
already handles, and `carries` is ignored there. A port would need a piece id on the CPU particle, the spawn in
the CPU pour, and the four passes as a loop after the CPU gather; small, but not worth it while the CPU is frozen.
Plain `jp cases --gpu` (no live path) pours from the CPU fill and is sauce only too.

## Consequences

- Saves and any readback to the CPU drop `b` and `r`: a reloaded pot is sauce and loose bean grains.
- The flats crossing (ADR 0071) moves particles as loose ones; a bean that crosses comes apart.
- A bean is two 1.5 cm pixels, twice a real bean's length; at this pixel size a smaller one is a single grain.
- Beans sink through the sauce slowly: Stokes at 40 kg/m3 over 2 Pa s gives about 0.16 px/s, so a pot settles
  over minutes, as a tin does.
- The cost shows in the budget's "gather" phase, where `extras` lands.
- The ring of 65536 slots wraps; two live beans sharing a slot read as torn and neither is held. Past 65536 beans in
  the box the oldest are loose.
- The mechanism takes any carrying liquid and grain: fruit in syrup, gravel in a slurry. Pieces of more than two
  particles need only the spawn to write more rest offsets.
