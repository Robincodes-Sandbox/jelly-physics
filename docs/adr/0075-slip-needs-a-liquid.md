# 0075 Slip needs a liquid in the cell

Status: accepted on the branch `grain-slip`, 2026-11-03 (tickets pixel-game-4#55, #58, the overturn half of #6).
Amends ADR 0037 (densities and slip) on both paths. The slip part of the parked `sleep-displacement` commit 4555178
(#43), without its sleep changes.

## Context

ADR 0037 lets a particle drift through its cell by its density against the cell's: brine settles through water, oil
rises. The cell qualified when it held more than one material. A cell of soil and gravel qualified too, so a packing
of grains sorted by density at rest, with nothing to flow through: gravel sank through soil (#55, Robin: "when I drop
gravel on soil it just filters all the way down through it really quickly"), soil through snow, and a heap's turf
slid off and its core turned over long after the pour (#58). On the GPU nothing froze it first; on the CPU settling
did, so the CPU only showed it with `settle.enabled=false` (grains.md Bug 1, #6).

## Decision

1. Slip runs only in a cell that holds a liquid as well as another material. Grains with only grains are a packing and
   do not sort by density.
2. GPU: `mix.wgsl`'s `mixed` takes the grain materials as a bit mask in `cfg.e` (`taken.grain_mask()`, bound in
   `lib.rs`) and sets the cell's relative density only when its material bits hold more than one material and some
   bit outside the mask.
3. CPU: `grid.rs`, `mixed[c] &= gmass[c] < cmass[c]`: some of the cell's mass is not grain.
4. A grain in a liquid still settles (ADR 0038's terminal speed), and brine and oil slip as before.

## Results

| case | master | this |
|---|---|---|
| `granular/gravel-block-on-soil --gpu`, gravel com from 0.5 s (band 38 to 80) | 4.9 px, soil span 3.7 | PASS |
| `granular/gravel-poured-on-soil --gpu` (band 35 to 80) | 11.7 px | PASS |
| the same two, CPU with `settle.enabled=false` | 3.8, 10.3 | 40.1 to 45.0, 37.3 to 40.9: PASS |
| `granular/gravel-layer-on-soil`, CPU settle off | PASS | PASS |
| `flats/turf-heap-rests` (new, the viewer's path, sleep on): heap mean speed from 10 s | 1.42 px/s max | 0.23; about 0.06 from 13 s |
| the same, soil asleep | 0.63 to 0.68 | 0.74 at 10 s, 0.86 at 11 s, 0.88 to 0.94 from 12 s |
| the same, turf centre creep from 10.5 to 19.5 s | 2.4 px | 0.8 px |
| `granular/turf-heap-on-soil --gpu` (new, no sleep): mean speed from 10 s (band 1 cm/s) | 0.0167 m/s | 0.0068, 0.0017 by 20 s |
| `flats/gravel-on-sleeping-island`, gravel com at 14 s | 21 px, through the soil | 52.1 off, 52.7 on: re-banded to 47 to 57 |
| `flats/gravel-summit`, gravel com span on the island from 4 s (band 0 to 2) | 23.8 px | PASS |
| `granular/soil-poured-on-snow` (new), soil com from 4 s (band 35 to 80), GPU / CPU settle off | 13.9 / 11.8 px | 23.4 / 22.0: half as deep, still sinking 0.7 px/s, WRONG (below) |
| `flats/gravel-on-dry-soil`, gravel com span from 4 s (band 0 to 2) | 22.3 px | 5.0: no longer sinking, still WRONG (below) |

In the browser (master's viewer at 1.5 cm, 4 s of soil from the hose then 3 s of turf, frames every 0.5 s from 7.5 s,
a heap core of about 13,600 px): on master 6 to 9 % of the core's pixels change between frames through 20.5 s; here
5.5 % at 10 s, 1 % at 12 s and none from 13.5 to 20.5 s, the dark pixels a constant 323. The heap stands steeper, a
soil core under a turf cover, where master's turf slid off to the sides.

Unchanged on both paths: `rest/*` and `granular/sand-repose`, `gravel-repose`, `column-collapse` give master's
numbers; `tests/gpu_liquids.rs` (oil floats up, brine sinks) passes.

## Consequences

- Single-material cells never slipped, so packs of one grain are untouched; mixed beds are now held by friction alone.
- Soil on snow still sinks, half as far: snow is a grain, so no slip runs there; the creep below lets a five-to-one
  density pair overturn slowly. Its case stays WRONG.
- What is left of #6 is the frictional creep, a separate cause: `flats/gravel-on-dry-soil`'s heap spreads at 0.2 to
  0.4 px/s for 16 s with the soil steady under it, and the flats gravel heaps stand at 24 to 27 degrees against a band
  of 30 to 43 (`flats/gravel-on-0`, `-1`, `-2`, WRONG on master too). grains.md has the options.
- Plain `--gpu` cases run no sleep, so a resting heap there still changes 5 to 7 % of its soil pixels a sample (8 to 9
  % before); the viewer sleeps it. `granular/turf-heap-on-soil` records the figure without a verdict.
- The heap is still for the eye about 6 s after the pour, though its mean speed is under 1 cm/s within 3 s.
