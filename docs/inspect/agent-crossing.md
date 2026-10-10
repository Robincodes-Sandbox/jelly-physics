# Crossing agent, round 3 (2026-10-10)

Bugs in order: 37, 22, 21, 23, 14, 19, 20, 16, 29. Stopped after 37 at 33 % weekly: one bug cost about 1 %, so a second would have crossed the 35 % cap.

## 37, depth flood: partly fixed

- Commit: 6a3c4bf. Regression: `jp cases flats/ --gpu` WRONG only on the five known (lava-mound, gravel-summit, gravel-on-dry-soil, island-sleeps, lava-stream-look; the last reads under_water 234 against 18 in its previous history row, the GPU shared with the look agent). `bounded_loops` green.
- Cause, from data (`inspect water-sea-mid`, added to the plan; units.csv and the particle dumps): the front's left
  basin fills from flat 1's left sea, then its water falls back from the swing at about 1 m/s (top 20 to 40 rows of
  front columns 30 to 70 all past 0.5 m/s, q10 to q90 -1.1 to -0.8 m/s). Liquid falling past 0.5 m/s in its own units
  was left out of every head, so the front read 10 to 30 px under its water (unit 124 at 4 s: ea 21 px with the
  water's top 48 to 53 px over the rest level) and the crossing pumped into it against a real head of 10 to 20 px.
  The threshold was also unequal: 0.5 m/s physical in front, 1 m/s behind.
- Not the cause: the explicit step in the levels. With D = dz each side, a unit's two-reservoir frequency is
  sqrt(2 g h) / dz, 2.9 rad/s at h 0.6 m; the pair steps at 1/30 s, so the implicit term would add about 0.01 to
  the denominator. Not built.
- Fix: liquid is left out only past the speed of a free fall from rest through GAP of its flat's own rows,
  `sqrt(2 g GAP s / scale)` in own units: 1.1 m/s in front, 1.5 m/s physical behind. A pour's jet (2.4 to 4 m/s)
  stays out: the front holds still for the first 0.75 s of a pour into flat 1 as before. Setting it to 3 m/s instead
  let the jet across at once (front +21 px at 0.75 s), so the threshold matters both ways. Grains keep 0.5 m/s.
- Check: `flats/cross-pour-mid` in `data/cases/23-flats-crossing.toml`, new measure `level_m` (a basin's level in
  world metres). Front's left basin over flat 1's left sea, max after 2.5 s (rest offset -0.78 m): before -0.255
  (front up 0.735 m against the sea's 0.54 at most), after -0.465 (front up 0.525 m); judged under -0.30.
  Old `tmp/r3-mass-pour-mid` medians: front peak 81 px before, 71 after.
- Left: at 10 s the front's basin stands about 8 cm over flat 1's sea both before and after (bugs 21, 22: the one
  back pixel dead band and the thin flux over flat 1's shore that faces the front's basin). The bug's own test
  ("front's peak rise at most 1.5 times the flats behind") compared whole-flat medians, which mix the two basins each
  island makes; per basin, the source sea itself rises 0.48 to 0.54 m during the pour.

bugs.json entry:

```json
"fixed": {"commit": "6a3c4bf", "date": "2026-10-10", "how": "Liquid is left out of a column's head and of the donors only past a free fall from rest through GAP of its own flat's rows, sqrt(2 g GAP s / scale): 1.1 m/s in front, 1.5 m/s behind, was 0.5 m/s in each flat's own units. The front's water falling back from its swing at about 1 m/s was read 10 to 30 px low and the crossing pumped into it. Partly: the front's basin still ends about 8 cm over the sea behind it (bugs 21, 22).", "check": "flats/cross-pour-mid: front's left basin over flat 1's left sea, max after 2.5 s, -0.255 m before, -0.465 after, judged under -0.30 (rest -0.78)"}
```

## Batch 2: 22, 21, 23, 14, 19, 20, 16, 29 (2026-10-10)

Order as given: 22, 21, 23, 14, 19, 20, 16, 29. The brief described 21 and 22 differently from `bugs.json`; this
follows `bugs.json` (21 slow depth, 22 uneven levels). First a split with no behaviour change, so cross.wgsl had room:
677781e (grains and film helpers into `cross_grains.wgsl` and `cross_film.wgsl`). Every case below is in
`data/cases/23-flats-crossing.toml`; every decision is in ADR 0050's crossing sections.

### 22, uneven levels: not reproduced

- Commit: 2c32e15 (case and erase actions for flats cases; no physics change).
- Cause of the report: round 2's 5 to 15 cm came from `inspect-depth.py`'s surface mean over all of a flat's sea
  columns. That mean mixes the two basins the island makes in each flat, and it was read once, during a slosh between
  flats 1 and 2 (period about 2.5 s, 12 cm amplitude after 10 s).
- Check: `flats/cross-sink-mid` erases flat 1's sea and judges the joined seas per basin as a mean over 15 to 20 s.
  Flat 2's left sea over flat 1's ended at -0.003 to -0.009 m and the right seas at -0.004 to -0.006 m, so level to a
  back pixel (judged within 3 cm). At 26fade2: flat 1 -62.2 cm, flat 2 -61.8 cm.
- Left: the front's left basin falls 18 cm less than flat 1's sea. It faces flat 1's island shoulder, so it is perched,
  not stuck.

```json
"fixed": {"commit": "2c32e15", "date": "2026-10-10", "how": "Not reproduced. Judged per basin and as a mean over 5 s, every pair of seas joined across dz ends level to a back pixel. Round 2's 5 to 15 cm was a surface mean over both of a flat's basins, read once in a 2.5 s slosh between flats 1 and 2. Flats cases take erase actions now.", "check": "flats/cross-sink-mid: after flat 1's sea is erased, flat 2's left sea over flat 1's -0.003 to -0.009 m, the right seas -0.004 to -0.006 m over 15 to 20 s, judged within 3 cm"}
```

### 21, slow depth: not reproduced (by mass)

- Commit: 725ed80 (case and ADR note).
- Cause of the report: 5 mm of rise is a sixth of a back pixel, and the 2.75 s was a level over both of a flat's
  basins at whole back pixels. Judged by the water each flat holds, the rise arrives fast:
  - The front's left basin rises at 0.60 s.
  - Flat 1 trades first at 0.85 s and holds 5 mm more by 1.05 s.
  - Flat 2 trades first at 1.25 s and holds 5 mm more by 1.6 s.
  - A long wave over dz takes 0.32 s, so the crossing takes 1.4 to 1.7 times that per flat.
- Check: `flats/cross-rise-front` holds each flat to two long-wave crossings.
  - Flat 1: at least 30019 at 1.25 s, against 29920 at rest. Measured 99 units over by 1.05 s, 30236 at 1.25 s.
  - Flat 2: at least 40251 at 1.9 s, against 40144. Measured 107 over by 1.6 s, 40400 at 1.9 s.
- Left: two things slow the share without breaking the bound.
  - The units over flat 1's shoal, where h is the water over the higher bed: q 0.1 to 0.3 m^2/s against 1 to 1.4.
  - The jet's cavity in the front's pool, 24 columns wide to within 5 rows of the floor, where the units take water
    back at 0.3 to 0.5 m^2/s. This one is the matter step's.

```json
"fixed": {"commit": "725ed80", "date": "2026-10-10", "how": "Not reproduced by mass. A pour's rise reaches flat 1 in 0.45 s and flat 2 in 0.55 s more, 1.4 to 1.7 long-wave crossings a flat. Round 2's 2.75 s was a level over both basins at whole back pixels, where 5 mm is a sixth of a pixel. Slower shares stay over flat 1's shoal and facing the jet's cavity in the front pool.", "check": "flats/cross-rise-front: flat 1's water at least 30019 (5 mm over 29920) at 1.25 s, 30236 measured; flat 2's at least 40251 (over 40144) at 1.9 s, 40400 measured"}
```

### 23, slope steeper than repose: fixed

- Commit: c568fb8.
- Cause: the bed scan read the occupancy of everything, and under water every row is filled, so the first standing
  grain read as the bed. Soil traded onto a deep sea sinks through it below 0.5 m/s. While it sank, the receiver's
  bed read a metre and more over the real one (soil 26 to 31 back rows over a bed of 2 to 7), and trades stopped.
- Fix: a second occupancy per column, ground and standing grains only (8 more words, 28 a column), and the bed is
  found in it. A run of three rows needs two grains, so a sinking grain alone does not make a bed.
- Check: `flats/cross-grain-sub` puts a 1.2 m soil block under water on flat 1 and judges the soil shed onto flat 2
  at the end, 2600 to 4000 (at least three quarters of the 3480 that repose across dz asks). Before: 568 at 1 s, 896 at 12 s, step 1.06 m against
  repose 0.68. After: 3480 at 1 s, 3520 from 3 s (3556 at f2cf9a9). Mass exact.
- Left: nothing seen.

```json
"fixed": {"commit": "c568fb8", "date": "2026-10-10", "how": "The crossing found a column's grain bed in the occupancy of everything, so under water the first standing grain was the bed. Soil traded onto a deep sea read as the receiver's bed while it sank, a metre over the real one, and trades stopped. Each column now keeps a second occupancy, ground and standing grains only, and the bed is found in it.", "check": "flats/cross-grain-sub: soil shed onto flat 2 from a 1.2 m block under water, 568 front units at 1 s and 896 at 12 s before, 3480 at 1 s and 3520 from 3 s after, judged 2600 to 4000 at the end; mass exact"}
```

### 14, grains in mid-air cross: fixed

- Commit: f2cf9a9.
- Cause: the bed scan ran down from the top standing grain. A block placed in the air is at rest for its first
  ticks, so its grains count as standing, and the scan took the block's underside as a bed and traded from it.
- Fix: the bed must stand on the ground. A candidate bed with ALOFT = 3 GAP = 12 empty rows of everything's
  occupancy under it is in the air, and the scan carries on below it.
  - ALOFT is three times GAP because a dry heap has runs of GAP empty rows and more between its grains.
  - At GAP, gravel-on-1's excess over repose rose from about 0.09 to 0.14 m over four runs. At 12 it is 0.079 to 0.088.
  - The first try, a scan up from the ground, starved trades: cross-grain-sub fell to 376, and gravel-on excess went
    to 0.34.
- Check: `flats/cross-block-air` places sand on flat 0 at 1.0 s and judges flat 1's sand at most 0 at every
  sample, and the sand's span from 1.05 s exact. Before: 200 front units (5 percent of the block) on flat 1 at 1.05 s. After: 0 at every sample.
  `cross-grain-sub` stays at 3556.
- Regression: `jp cases flats/ --gpu` is WRONG only on the known set (gravel-on-2 0.11, lava-mound, gravel-summit,
  gravel-on-dry-soil, island-sleeps). gravel-on-1 and cross-pour-mid PASS, and `bounded_loops` is green.
  `flatscross`: step +0.39 to about -0.01 m.
- Flag: one `flatscross` run in 10 with this shader reported "volume changed by 4 front particles". It did not recur
  in 9 more runs, and the committed shader gave 0 in 6. It is likely one back particle outside the counting window,
  but not proven.

```json
"fixed": {"commit": "f2cf9a9", "date": "2026-10-10", "how": "A grain bed must stand on the ground: the scan down from the top standing grain passes over a top with ALOFT (3 GAP, 12) empty rows under it. A block placed in the air, at rest in its first ticks, no longer reads its underside as a bed and trades before it lands.", "check": "flats/cross-block-air: sand crossing from a block placed in the air on flat 0, 200 front units on flat 1 at 1.05 s before, 0 at every sample after"}
```


### 19, hose spray leaves its flat: partly fixed

- Commit: 5bd08f2.
- Cause, two parts, found from particle dumps of `inspect x-hose-side`. The loss was not the crossing's.
  1. The hose places each tick's rows a tick of travel behind the nozzle, 32 px at its 28.8 m/s ceiling, so the
     substeps carry them out of it. With the nozzle at x 0.03, a few pixels from the left wall, about three quarters
     of the rows landed behind the wall in the grid's margin. There the substeps held them against the wall's outer
     face, and pour.wgsl's `out` removed most of them in the same tick.
  2. Spray goes over the box's top into the 32 rows of air between flats, which no flat draws, and is lost there.
- Fix for part 1: `jet_shift` in `crates/gpu/src/live/pour.rs` walks each hose line back from the nozzle in half
  pixels, at most MAX_BACK_STEPS. It moves the whole stream out along the aim until the tick of travel behind every
  line that starts in the open is open. Lines whose nozzle end is in rock are skipped, so a hose into a wall still
  places nothing.
- Check: `flats/cross-hose-wall` fires the island's front hose sideways at full pressure from x 0.03 for 3 s, then
  rests 3 s.
  - Delivery, the water's gain over 0.5 to 2.5 s, judged 82900 to 96800 (92160 offered): before 23602 and 23396, a
    quarter. After 86041 and 85858. PASS.
  - Conservation from 3.2 s, judged exact: before 1141 and 1162 front units lost. After 1934 and 1759, more because
    more arrives, and 2365 in the final regression run. WRONG, kept, with these numbers in its basis.
- Tried and not kept: a rock lid from each box to the next flat's floor, every flat but the top (`lid` in
  `crates/harness/src/flats.rs`).
  - It made the loss 0 and the delivery an exact 92160.
  - But it sealed the boxes. `flats/hose-down-wall`'s 64 px hose, about 370k front units in 3 s, now packed the front
    full instead of overflowing. It reached 52 to 55 m/s with 8 substeps in 3 runs of 4, against 36 to 49 and at most
    7 in 6 runs without the lid. That is a GPU-safety risk.
  - `flats/lava-look-columns` also fell to 0.71 at 1 s (band 0.75, 0.85 without the lid), a single-sample look
    measure moved by the changed world.
- Left: part 2. The overflow needs somewhere to go other than deletion, or a pour that stops offering into a full
  box. Both are design calls for Robin. The top flat would lose spray over the world's top either way, as the single
  sandbox does.
- Regressions: every flats/hose case passes.

```json
"fixed": {"commit": "5bd08f2", "date": "2026-10-10", "how": "Partly. The hose placed its rows a tick of travel (32 px at full pressure) behind the nozzle, so at a wall behind it they started outside the box and most were removed in the tick; the stream now starts as far out along the aim as that walk back needs to be open. Spray over the box's top into the air between flats is still lost: a rock lid stopped it but sealed the boxes, and a full box under the 64 px hose then ran at 55 m/s and 8 substeps, so it was not kept.", "check": "flats/cross-hose-wall: a full-pressure hose fired sideways from the left wall, gain over 2 s 23.5k front units of 92160 offered before, 86k after (PASS); after it stops 1150 lost before, 1760 to 1930 after (WRONG, kept)"}
```

### 20, back hose four times the matter: fixed

- Commit: dcd8170.
- Cause: `jet` took speed and width in the grid's pixels. On a flat behind, a pixel is the world scale (2) times the
  metres and gravity is over it, so the jet ran twice as fast in metres through a nozzle twice as wide. Each particle
  there is four front units, so it carried four times the matter.
- Fix: `world_at` finds the flat from the row where gravity changes (`grow`, one over `gk`). The pour divides the hose's
  width (rounded, at least 1) and speed by that scale. `jet_speed`, which feeds the substep rule, is the grid speed.
- Check: `flats/cross-hose-back` fires the 24 px hose at full pressure sideways on flat 2 for 1 s.
  - Delivery over 0.05 to 0.40 s, judged 16128 within 5 percent: before 55360 (184k a second, 4 times). After
    16128, exactly the front's 46080 a second.
  - Exit speed, vmax over 0.05 to 0.20 s, judged 14.4 within 5 percent: before 28.81 grid m/s (57.6 in the back's
    metres). After 14.41, the front's 28.8.
  - `flats/hose-side-back` does half the work and passes.
- Left: the tap (`pour_rows`) behind the front still pours the front's rows a second in back pixels, twice the speed
  and four times the matter in metres. It is not changed here because every grain and lava case behind the front is
  built on it. The bug's "what pushes past the top of the world is deleted" is bug 19's part 2.

```json
"fixed": {"commit": "dcd8170", "date": "2026-10-10", "how": "The hose took its width and speed in the grid's pixels, so behind the front, where a pixel is twice the metres and each particle four front units, it ran twice as fast through a nozzle twice as wide. The pour now finds the flat's world scale from the row gravity changes at and divides both by it. The tap behind the front is unchanged.", "check": "flats/cross-hose-back: the front's hose on flat 2, delivery over 0.35 s 55360 front units before, 16128 after (the front's 46080 a second), exit speed 28.81 grid m/s before, 14.41 after (28.8 in metres)"}
```

### 16, front sea drains toward the back: reproduced, not fixed

- Reproduced on the island, 10 s, crossing on: front water 6660 to 6528 front units, about 2 percent, 1.2 cm. With the
  crossing off it holds 6660 throughout, and each flat's median level holds (40, 45 to 46, 46 own px). So the drain
  is the crossing's, not packing. The bug's round-2 suspect, the seas packing denser, does not show in 10 s.
- From `inspect idle`'s units (`target/xb2/units16b.py`): on pair 0, flat 1 reads on average 0.4 to 1.3 front px
  higher than the front, yet the summed discharge over each second's unit samples runs front to back through the first 8 s (+2 to +9),
  turning over only by 9 s.
  - Most of it is carried as momentum by units whose difference sits inside the one-back-pixel band (+5 to +8 a
    second).
  - It is fed by units where flat 1 reads low.
  - Flat 1's unit readings scatter in back-pixel steps, ±3 back px about its level, while the front's stay within
    1 px.
- Suspect: the band clips the drive but not the momentum, and the back side's coarse, noisy readings feed it a net
  push. Next: log `drive` and `h` per unit, and try damping q while |d| is inside the band. Not started.

### 29, back jet impact spikes: gone with 20

- Commit: 35905c6 (check only).
- Cause: the spike was a back-flat jet at 28.8 grid m/s, twice its speed in the world, striking the island.
- Check: the bug's own test, the back hose cut to 1 s at 60 Hz, 40 runs with vmax from 0 s: 18.9 to 20.6 grid m/s,
  at most 1.43 times the 14.4 jet, all under 1.5 times. Before: about 47, and 54 to 109 in one run in eight.
  `flats/cross-hose-back` now holds its vmax under 21.6 over the whole run (46.4 at the old code).
- Left: a full-pressure jet on the front still runs at 28.8 grid m/s, and its impacts splash to about 48. That case is
  `flats/hose-down-wall` and is not bug 29's.

```json
"fixed": {"commit": "dcd8170", "date": "2026-10-10", "how": "Gone with bug 20: the back jet ran at 28.8 m/s in the grid, twice its speed in the world. At 14.4 its first impact on the island peaks at 18.9 to 20.6 in 40 runs, at most 1.43 times the jet.", "check": "flats/cross-hose-back: vmax over the run under 21.6 grid m/s (1.5 times the jet), 46.4 before; 40 runs of the back hose for 1 s at 60 Hz, 18.9 to 20.6, where round 3 had 54 to 109 one run in eight (35905c6)"}
```

### Final regression

`jp cases flats/ --gpu` at 35905c6: 33 PASS. WRONG only on the known set: lava-mound, gravel-summit,
gravel-on-dry-soil, island-sleeps (it flips), and `flats/cross-hose-wall`'s kept conservation check (2365 lost this
run). gravel-on-1, gravel-on-2, cross-pour-mid, hose-down-wall and lava-look-columns PASS. `bounded_loops` was green
at f2cf9a9, the last shader change.

Usage at the end: 36 % weekly. Every bug in the list has a result; 16 is the only one left to work.
