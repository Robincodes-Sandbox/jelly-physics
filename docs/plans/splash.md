# Splashes run too far up the walls (pixel-game-4#324)

Robin, 9 Nov: *"feels like things are moving way more than they should be e.g. splashing water down seems to travel
way further up the walls"*. Branch `splash` from origin/master.

## The measure

`tools/splash-check.mjs <viewer url> [runs] [label]`, on `?start=empty` at a given `&scale=`. Reads the GPU's particle
copy each landed copy tick (sim ticks, not wall time). Two drops, the same every run:

- **block** (default): a 40 x 60 px block of water placed at rest 60 px above the floor, 20 px from the left wall
  (the view's `paint`). Falls 0.9 m at x1.
- **hose** (`&splash=hose`): the viewer's own pointer pour (its width, aim and pressure as it opens) held for 60 ticks
  at the block's top middle, as Robin pours.

Per row: the left wall's run-up (5th highest water particle within 3 px of the wall face, px above the floor), the
same at the right wall, the splash top, mean |v|^2, mean height, and energy per kg (0.5 v^2 + g h). Per run: peaks,
the time from the impact's peak v^2 to a tenth and a hundredth of it, and for the block the peak energy over the
block's at rest (`e_gain`, must stay at or below 1). Series in `~/Movies/jelly-splash/series.jsonl`.

The GPU path is deterministic per device: repeat runs of the block give the same numbers to the hundredth, so one run
a point separates nothing from noise; the hose's start depends on when the pointer lands, so it varies a little.

## Bisect, block at x1

| point | date | wall peak px | run-up px | splash top px | v^2 to 1/10, s | runs |
|---|---|---|---|---|---|---|
| 876a1e09 | 26 Oct | 221.7 (box top; over-the-top removed) | 214.7 | 222.0 | 2.77 | 1 |
| 07fe064b | 3 Nov | 221.4 (same) | 214.3 | 222.0 | 2.77 | 1 |
| f57928cb | 4 Nov | 270.0 | 260.5 | 281.5 | 2.62 | 1 |
| 5d0e69c1 | 6 Nov | 270.0 | 260.5 | 281.5 | 2.62 | 1 |
| 77ca63b7 | 7 Nov, before wisp | 270.0 | 260.6 | 281.5 | 2.63 | 1 |
| 926eab1c | 7 Nov 20:27 | 270.0 | 260.5 | 281.5 | 2.62 | 3 |
| 4f80e105 | 9 Nov, impulses | 270.0 | 260.6 | 281.5 | 2.62 | 1 |

x10, one run each: 926eab1c and 4f80e105 both 315.1 wall peak, 443.7 top, 9.83 s to a tenth. x2.5: both 330.9 wall
peak, 376.2 top, 4.65 s. Energy a kg never rises over the block's at rest (`e_gain` 1.00 at every point): no energy is
made; the tall run-up is a thin sheet carrying a small share of it.

Hose (the viewer's own pour as it opens, 60 ticks from 120 px, 3 runs a point): wall 31.5, top 117.9, a tenth in 3.23 s
at both 926eab1c and 4f80e105 (x1); at x2.5 30.0 / 117.6 at 77ca63b7 and 4f80e105. The tap does not show it.

## What did change on 7 Nov: the default scale

The viewer opened without `&scale=` (each point its own default), block, 2 runs each:

| point | default scale | wall peak px | splash top px | right wall px | v^2 to 1/10, s |
|---|---|---|---|---|---|
| 50874c1d (7 Nov 18:16, last before toyscale) | x1 | 270.0 | 281.5 | 113.1 | 2.62 |
| 77ca63b7 (7 Nov 18:17, toyscale on master, ADR 0107) | x2.5 | 330.9 | 376.2 | 157.0 | 4.65 |

Same drop in the same pixels: 23% further up the wall, the splash top 34% higher, the far wall 39% higher. Nothing in
the physics changed between those two commits for water; the scale the page opens at did.

## Why: the solver's clock is in seconds, not Froude-scaled

`crates/harness/examples/splash.rs`, the same block headless on the live GPU path (matches the browser: x1 top 282.1 vs
281.5, x2.5 375.1 vs 376.2). The substep is the floor, 2 a tick (1/120 s) at every scale here; the CFL never asks for more.

| run | wall peak | top | substeps a tick |
|---|---|---|---|
| x1 | 279.5 | 282.1 | 2 |
| x2.5 | 308.9 | 375.1 | 2 |
| x2.5, tick, substep and flip_relax_s all x sqrt(2.5) (Froude) | 266.0 | 273.3 | 2 |
| x2.5, flip_relax_s x sqrt(2.5) only | 265.5 | 365.1 | 2 |
| x2.5, tick and substep x sqrt(2.5) only | 256.6 | 286.3 | 2 |
| x1, max_substep_s halved (4 a tick) | 309.5 | 433.6 | 4 |
| x1, quartered (8 a tick) | 258.5 | 439.2 | 8 |
| x2.5, halved | 280.2 | 439.1 | 4 |

The laws scale by Froude (ADR 0107), but the tick (1/60 s) and the substep floor (`max_substep_s`, 1/120 s) do not: a
flow over the same pixels takes sqrt(k) times as many seconds, so at x2.5 it gets 1.58 times as many substeps as at x1.
Scale the clock with it and x2.5 splashes as x1 does (top 286 vs 282); the FLIP relax time is a small part.

Which is right: the finer clock. Halving the substep at x1 raises the splash top to 434, and again to 439: that is where
the solver converges, and x2.5 (375) and x10 (444) are nearer it than x1 (282). x1's two substeps a tick at up to 10 m/s
move water 3.7 px a substep and damp the splash; at x2.5 and x10 the step is finer and less of it is lost. So the
splashes are not over-delivered by a bug since 7 Nov; x1 under-delivered, and the default moved off it.

## Not fixed

No code change: there is no bug to fix. Making x2.5 look like x1 means adding back the step's damping on purpose (a
coarser clock at larger scales, or a damping law tuned to x1's look), which is a game choice, not a correction. Options
for Robin:

1. Keep it: x2.5 is the more converged answer.
2. Froude-scale the clock (tick and `max_substep_s` by sqrt(k)): every scale then looks like x1 in pixels, and larger
   scales get cheaper; but it changes every scale's behaviour (tanks, guns, cases at x10) and needs an ADR.
3. A physical loss the engine lacks at the jet tip, if the converged splash still looks too tall: air drag on loose
   water (a 1.5 cm drop's terminal speed is about 9 m/s, so a 6 m jet is not what real water does). Measured, not tuned.


The block's splash is the same at every point from 4 Nov to 9 Nov; on 3 Nov and before, the same splash went over the
box's top (220 px) and was removed there. The world is 408 x 224 px at x1, so 270 px is above the walls.

