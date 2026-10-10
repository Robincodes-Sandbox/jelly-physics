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

## 22, 21, 23, 14, 19, 20, 16, 29: not started

Stopped at the usage cap.
