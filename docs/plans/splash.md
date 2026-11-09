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
peak, 376.2 top, 4.65 s.

The block's splash is the same at every point from 4 Nov to 9 Nov; on 3 Nov and before, the same splash went over the
box's top (220 px) and was removed there. The world is 408 x 224 px at x1, so 270 px is above the walls.

## Findings

(in progress)
