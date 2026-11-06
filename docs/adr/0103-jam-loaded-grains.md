# 0103 Jam slow, loaded grains inside their yield (a game choice)

2026-11-06, solid, pixel-game-4#230. GPU path only. A game choice, not a law of grains.

Robin: ice poured into a tower on MOUNTAIN "feels like foam ... the whole thing wobbles like jelly", and "if e.g.
using it as a game base, don't want the world wobbling. So even a dampening fudge factor here would work well as
weight increases."

## What the wobble was

The GPU solver has no elastic mode to damp. It is incompressible FLIP with rigid-plastic Mohr-Coulomb friction
(ADR 0038), and it never reads `youngs_modulus_pa`, which belongs to the frozen CPU path. Measured on a 32 px pour
of ice at 1.5 cm pixels (`crates/harness/examples/solid.rs`), the tower's vertical ringing was 0.1 to 0.3 px. What
reads as jelly is creep and sway: the body keeps moving at 1 to 3 px/s for as long as it stands, never sleeps (17%
of its grains asleep 6 s after the pour), and slumps (its top fell by two thirds of the height in 6 s). During the
pour the upper body sways sideways at up to 16 px/s. The rows sit well inside yield in the upper body, but a residual
of about g dt a substep survives the friction rows' fixed sweeps, and the overfill correction keeps shuffling grains.
Four times the sweeps (220) did not stop it and cost five times the friction phase.

## Decision

Per grain cell and substep, g2p keeps exp(-d) of a grain's velocity and affine terms, with

    d = jam_rate_hz * dt * W / (W + jam_stress_pa) * (1 - u) * max(1 - |v| / jam_speed_m_s, 0)

- W is the weight above the cell (the friction pass's overburden, `cell_law(c).w`), counted only when the column
  stands on something: `column` scans each column up from the floor, and a cell is supported when matter runs down
  from it, unbroken, to SOLID or the grid floor. A falling clump has air under it and keeps its motion.
- u is the largest share of yield used by the cell's rows (its own and its four corners). Grains at yield (flowing,
  avalanching) keep their motion.
- |v| is the cell's grid speed. Grains moving faster than `jam_speed_m_s` (thrown, falling, splashing, poured) are
  not held.
- The density correction is not held. It carries no momentum, and holding it left overfilled heaps shuffling awake
  (flour/heap never slept).
- Only dry grains are held: not a cell with liquid in its pores (`pore_liquid`, over a quarter of a pixel that is
  not grain), nor one beside a liquid cell or such a cell. Water never passes through the jam itself (g2p scales
  grain particles only, and the pass skips cells that are not over half grain), but held grains at a sea's bed and
  shore, or round a pocket of melt, changed the liquid they share the grid with: the right sea of
  flats/water-on-sleeping-island, the meltwater of phase/snow-melts-under-tool, the last lava of phase/lava-sets.
- Nor a cell still compacting (ADR 0102): a grain whose dilation fell this substep clears its cell's support in
  `compact`. Compaction frees space its grains move into; held, they reach it by the density correction alone, and
  that drift, crossing into regions already asleep, kept flour/heap from ever sleeping (asleep 0.55 from 15 s at every
  jam rate down to 20/s; with flour's compression line removed it slept). Once the load stops rising the line stops
  and the jam holds.

It only scales velocities down, so energy never rises, and it moves no particles between cells, so mass is exact.
No substep cap, loop ceiling or runaway guard changes. It is one dispatch over cells after the friction sweeps
(0.022 ms a substep on the tower's grid), writing its exponent into a fifth plane of `gsum`, which g2p already binds
(both stages are at the 10 storage buffer limit). `jam_rate_hz = 0` switches it off and the dispatch is skipped.

## Constants

In `data/settings.toml` `[matter]`, all in physical units, so they hold when the pixel size changes:

- `jam_rate_hz = 2000`: near-critical once loaded, so a held grain keeps under 1/e of its motion within half a
  millisecond, inside any substep.
- `jam_stress_pa = 3000`: half strength under 3 kPa of weight above (about 0.33 m of ice or 0.2 m of sand). The top
  few centimetres stay loose, so surfaces still avalanche and splash.
- `jam_speed_m_s = 0.15`: swept 0.05, 0.1, 0.15 and 0.3 against the tower and the heap cases. 0.05 and 0.1 left the
  tower's middle creeping at 1.1 to 1.2 px/s. 0.3 froze cohesive heaps steep (flour/heap 63 degrees, band 45 to 60;
  dense-foam/foam-heap aspect 1.48, band to 1.4). 0.15 held the tower and passed both.

## Consequences

- The ice tower stands. Creep after the first second fell from 16.5/0.35/1.97 px/s (top, middle, flank) to
  0.05/0.01/0.01, the slump from 68% to 0.7%, and 85% of it sleeps (half by 2.25 s) against 17%. It also stands
  steeper (flank 85 degrees against 70), because the baseline's slump was the creep. Ice is cohesive enough to stand
  there (unconfined strength 34.6 kPa against a 36 kPa column), but it is a visible change.
- Sand and gravel are unchanged: same heights and flank angles, sleep at the same time.
- Snow, before compaction, was not helped: the density correction shuffled it at 2 to 4 px/s and the middle crept
  1.3 px/s with or without the jam. With compaction (ADR 0102, merged) the two together hold it: the 32 px snow tower
  slumps 15% against 29% with compaction alone, creeps 1.4/0.26/0.13 px/s (top, middle, flank) against 4.4/3.2/0.39,
  stands at 70 degrees against 60, and 59% of it sleeps against 17%.
- Liveliness: free fall is within 0.15% of g either way. Column collapse runout, sand and gravel repose, dam break
  and the pool blast all stay in their bands; gravel's repose moves from 36.7 to 33.7 degrees (band 33 to 42).
- Against master's physics (the same build, `jam_rate_hz = 0`), over the suites granular rest settle snow liquid
  blast impact dense-foam flour flats phase: five cases WRONG there pass, and three pass there and go WRONG, none
  of them through the jam alone. flats/block-in-air-look flakes run to run either way (air_px over 0.4 to 0.75 s,
  band to 8: 122, 1, 112, 112, 118, 106 without the jam, 1, 118, 115, 114, 1, 121 with it).
  flats/water-on-sleeping-island with settle on (level_right span 3, band to 1) and phase/sand-melts-to-glass (glass
  30 and 0.253 kg at the end, bands from 31 and 0.26) are knife edges: with the jam off and one friction sweep fewer
  (54 for 55), master's physics gives span 3 and glass 28; 56 and 60 sweeps give glass 30 and 29. The right sea's
  surface columns sit at 37 or at 40 to 41 px, so its median level flips with any change to the island; the last
  molten pocket of the sand heap freezes before 120 s or does not. Bands untouched; docs/plans/solid.md.
- After merging master at 0543751 (compaction, scale, objects) and the compaction gate, the same suites against the
  merged tree with the jam off: 63 PASS both, 37 WRONG both, 3 WRONG to PASS, 3 PASS to WRONG. The three are
  flats/water-on-sleeping-island settle on (as before), impact/gravel-into-pool (water level 43.5 against 42.8) and
  phase/lava-sets (basalt churn mean 0.059 against 0.05, a mean of the boil's spikes). Each goes WRONG on master's
  physics with one friction sweep more or fewer (54 or 56 for 55). phase/sand-melts-to-glass is WRONG on the merged
  tree either way (glass 28, 0.236 kg).

## Rejected

- Damping faces in the friction pass in proportion to the projected pressure: no effect, even at 100 1/s. The
  pressure is about half the weight above and small in the upper body, where the sway is.
- Damping by the pressure in g2p: weak, for the same reason.
- More friction sweeps: no fix, five times the cost.
- Lowering the density correction: the shuffle is driven by the motion, not by the factor; at zero the tower falls.

## CPU backport

None needed for the game. The CPU path is elastic-plastic MLS-MPM with its own Young's modulus; if it ever wants the
same feel, the law ports as a per-particle velocity scale after its grid-to-particle step, with W from its own
column scan.
