# The look agent, round 3 (2026-10-10)

Branch `worktree-agent-a9c294f07899d9f3e`, from `hinterland` 717befa. Crossing, pour and physics files untouched.
Stopped at the weekly usage line (33 %, against the brief's 34 %) after bug 30's leftovers; bugs 17, 33, 31, 32, 36, 34, 35 and 18 not
started.

## Bug 30a: lava-stream-look under water at the impact

Fixed, 2efbe07. A measure fault, not a look fault. `look:under water` took a lava splash's lip, and the roof of a
pocket in a breaking wave, as the front's waterline: 2 to 5 rows of the front's water with air under it on the cut
face, where the march draws what is behind (the sea at depth 0.1 to 0.3, the island's cone), and it counted all of
that as opaque under water. `flatlook/water.rs` `waterline()` now takes a run with sky, sea, ground, heap or card
straight under it, past the front's drops, as matter in the air, as `surface.wgsl`'s `hung` does. A unit test with a
lip, drops and a heap under it.

Check: `flats/lava-lip-look` (new), under_water max over the impact: 243, 1593 and 234 px at 0.8, 0.9 and 1.0 s
before, 0 at every sample after. `flats/lava-stream-look` back to PASS: under_water 234 to 9, v_streaks 0. The look
did not change, so no strip. Tried and rejected: capping the water level in dry columns in `shape` made it worse
(234 to 405), the heap's cones showing under the lips.

Ready entry:

```json
"fixed": {"commit": "2efbe07", "date": "2026-10-10", "how": "flatlook/water.rs: the under-water measure takes a run of the front's water with sky, sea, ground, a heap or a card straight under it on the cut face (past the front's drops) as matter in the air, as surface.wgsl's hung does, not as the waterline. The look was right; the measure read a splash's lip and a breaking wave's pocket roof as the surface.", "check": "flats/lava-lip-look: under water max 243, 1593, 234 px at 0.8, 0.9, 1.0 s before, 0 after. flats/lava-stream-look PASS (under water 234 to 9)."}
```

## Bug 30b: dark lines down a water block on its landing frame

Partly fixed, a9ad49a. Cause: a block of water touches down column by column. A column that has touched has no
air gap under its liquid, so it takes the block's top as its surface and the front pass draws the block as glass
to the back of the tank; its neighbours are still `hung` and draw as falling water. One column alone in having
touched (or alone in not) was a dark line down the block for that frame. `surface.wgsl` `hung_vote`: whether a
column's liquid is in the air is the majority of `hung` over two columns either side (a fixed loop of 5); a column
that is hung keeps its own gap end, one voted hung takes the highest of its neighbours'. Recorded in ADR 0050's
Looking 3D, the AIRGAP bullet.

New measure `look:glass lines` (`flatlook/water.rs`): in a row, a run of the front's water seen through (Through or
Seabed) at most two look pixels wide, with FrontWater drawn on both sides. `look:v streaks` could not judge it: the
falling block's own picture carries void stripes (bug 18) that read 0 to 8622 px either way.

Check: `flats/water-block-landing-look` (new), glass lines max over 1.1 s, band [0, 300]. The landing is chaotic run
to run on the GPU (vmax varies 12.3 to 13.7 m/s between identical runs), so four runs each way: before 9, 1485,
2043, 36 px, all at the 0.8 s frame; after 54, 54, 18, 18. Strip `public/inspect/r3/fix-30b.png` (0.7, 0.8, 0.9 s;
before, after, cards).

Left: when many columns land together the block is still drawn half as glass and half as falling water at 0.8 s (the
strip's middle frame): a wide dark band, an edge rather than a line. A fix would draw a landed column see-through
only below the sea's general level, not from the block's top.

Ready entry:

```json
"fixed": {"commit": "a9ad49a", "date": "2026-10-10", "how": "surface.wgsl hung_vote: whether a column's liquid is in the air is voted over two columns either side, so a column alone in having touched down no longer draws as a line of glass down a landing block.", "check": "flats/water-block-landing-look, look:glass lines max: 9, 1485, 2043, 36 px before (four runs, the 0.8 s landing frame), 54, 54, 18, 18 after. Left: a wide band of the block that landed together still draws as glass for the landing frame."}
```

## Regressions

`jp cases flats/ look/ --gpu` with both fixes in: 30 PASS. WRONG, none new from these changes:

- flats/lava-mound, gravel-summit, gravel-on-dry-soil, island-sleeps: on the known list, physics bands, the look
  not involved. island-sleeps reads asleep_water 0.175 against 0.5.
- flats/gravel-on-1: excess 0.1235 against 0.1, the known edge at 0.1; a physics band, the look not involved.
- look/lava-air, lava-water, fire-pool, fire-spread (/gpu): the same four WRONG with the same numbers with the vote
  taken out (surface_c settle 120, hottest_c 1198, height mean 0.96, width max 0.18), so they are there at 717befa.
- flats/lava-stream-look is PASS now, and the two new cases PASS.

## Not started

17 (whether it went with bug 30 wants a stream-width measure against the particles', which does not exist yet; the
`slabs` measure is for seas), 33, 31, 32, 36, 34, 35, 18. Notes from reading them: 36 (a stream drawn hollow) is
likely the pour's own picture and so the other agent's area; 18's void stripes in a falling block are visible in
`fix-30b.png` (0.7 s, in the cards too, so the picture, not the march). `/tmp/agentlook/drycap.patch` holds the
rejected dry-column cap in `shape`, possibly of use for 32 and 33.

## Notes

- `surface.wgsl` is 433 lines, over the 400 soft limit (it was 410 before).
- `data/cases/22-tmp-round3.toml` was a working copy, deleted, never committed.

# Batch 2 (2026-10-10)

Branch `worktree-agent-adb0ed266b9b59bd3` from hinterland 26fade2. Bugs in the order given: 33, 31, 32, 34, 35, 18, 17.
Strips in `public/inspect/r3/` (gitignored), full paths below. New image measures in `crates/harness/src/flatlook/`
(`boxes.rs`, `jets.rs`): opaque water, dark faces, meniscus climb, meniscus teeth, jet width. Look rules are in ADR
0050's Looking 3D section. First, f6403f7 splits `surface.wgsl` into `surface.wgsl` and `landform.wgsl` (the ground's
shape and heaps kernels), with no behaviour change: it was over the soft limit.

## Bug 33: light-blue boxes as a block lands. Partly fixed, 003e28e

Cause: as the block lands, its stopped columns become a tall heap. The heap's cone at the glass spreads over the
columns where the block is still falling, so the ground at the glass there stands over the water. The water under the
cone, under the block and trapped by the block was drawn as the picture's own light blue, a box at the bed. Now
`relief` walks each column down after the cut face and sees through the front's liquid in three places: straight under
water already seen through, under the column's level over its own bed, and in a pocket under the level at least
POCKET (4) flat pixels deep. Pores, and the water among a heap's grains, stay as drawn.

Check: `flats/block-landing-boxes-look`, look:opaque water max. 13440, 13581 and 12996 px before (three runs);
2367, 2682 and 2901 after. Band [0, 4000].

Left: the black bar beside the block. The cone's face between the glass and the front flat, turned to the eye in the
hollow, lights at about 0.13 of its colour (ambient times the AO floor of 0.3). look:dark faces max is 513 to 909 px
over six runs, kept WRONG against [0, 100] in the same case. There is also a grey slab over the block's foot.

Strip: `/Users/robin/Projects/pixel-game-4/.claude/worktrees/agent-adb0ed266b9b59bd3/public/inspect/r3/fix-33.png`
(before on top, after below; 0.9 s and 1.2 s; frame, then the provenance kinds).

```json
"fixed": {"commit": "003e28e", "date": "2026-10-10", "how": "relief.wgsl: after the cut face, each column is walked down and the front's liquid seen through straight under water seen through, under the column's level over its own bed, and in a pocket under the level at least POCKET (4) flat pixels deep, so the water under a landing block's cone and under the block is no longer drawn as the picture's light blue.", "check": "flats/block-landing-boxes-look, look:opaque water max: 13440, 13581, 12996 px before, 2367, 2682, 2901 after. Partly: the cone's face beside the block still draws near black (look:dark faces max 513 to 909 px, kept WRONG against 100)."}
```

## Bug 31: slope water drawn as a sea in depth. Not attempted

It has the same root as 32: water left on the slope is taken for sea and extruded in depth. The crater lake's box also
needs a design for features that fade in depth (`ground.wgsl` mixes `side` and `ground` flat to flat). A summit pour
probed at 3.5 s drew the whole front island as seabed under the film's level. Waits on 32's design call.

## Bug 32: the meniscus climbs the slope after a splash. Measured, kept WRONG, 9724369

Cause, from the column dump at 3 s: front columns 18 to 174 have the particles' top water (top_water 1). Each holds 5
to 16 px of water over a soil bed with almost no grains between. The look takes each one for a sea at the water's top,
and the meniscus runs up the island to the summit.

Check: `flats/slope-film-look`, look:meniscus climb cols. 0 at rest; 348, 315, 273, 642 and 600 over 2 to 4 s; mean
431 against [0, 30], WRONG.

Tried and reverted:
- A soaked-soil rule (a grain every 4 rows): 336 to 288 cols at 3 s.
- A film tilt in `landform` (FILM 20, TILT 2, SPAN 12, then 24): mean 293 and 314, but it drew patchy opaque boxes on
  the slope.

Left: how a film of water on a slope should read (wet ground, a thin sheet, or nothing) is Robin's call. No `fixed`
entry.

## Bug 34: teeth in the meniscus at rest. Partly fixed, 35d2370

Cause: at rest the front sea's top is rough by a flat pixel where its particles jostle, and notched where voids reach
it. The line at the glass followed each column's own top. The column's level (word 2) is no better on its own, because
`shape` caps it by the tops within REACH, so a notch pulls its own level down. Now, where a column is wet at the glass
and its line is within a flat pixel of its level, `relief` takes the highest level LINE_REACH (3) columns either side.
It sees through the dip under that level, leaves the picture's water over it to the march, and draws the line there.
Farther than a pixel away (a wave, a shore, a splash), the line stays at the top. A dip at the glass under the ground
now carries the line too.

Check: `flats/rest-teeth-look`, look:meniscus teeth max over 1 to 3 s. 33 and 31 before (two runs), 8 and 10 after,
9 in the case run. Band [0, 14].

Left: the spray dots over the back sea and the light streaks fanning across the back seas at rest. Neither is
measured.

Strip: `/Users/robin/Projects/pixel-game-4/.claude/worktrees/agent-adb0ed266b9b59bd3/public/inspect/r3/fix-34.png`
(before on top, after below, 2.9 s, 2x).

```json
"fixed": {"commit": "35d2370", "date": "2026-10-10", "how": "relief.wgsl: where a column is wet at the glass and its line is within a flat pixel of its level, the meniscus is drawn at the highest level three columns either side, the dip under it seen through and the picture's water over it left to the march; a dip at the glass under the ground carries the line too.", "check": "flats/rest-teeth-look, look:meniscus teeth max 1 to 3 s: 33 and 31 before, 8 and 10 after. Partly: the spray dots and the streaks over the back seas at rest are not touched."}
```

## Bug 35: the island drawn in steps. Reproduced, the cause is in the setup, not fixed

The island is laid in STEP = 5 px terraces (`crates/harness/src/flats.rs:29`). They don't slump under water, because
a slope of 5/12 is below soil's repose. The front's bed words read 4, 4, 10, 11, 13 and on; flat 1's read 5, 5, 5, 10,
10, 10, 15, 15, 15, 20. The look draws the terraces faithfully. The fix belongs in the setup (STEP 1, or a sloped
fill), which changes every island case's start and their bands, so it is outside a look batch. No `fixed` entry.

## Bug 18: small look faults. Triaged, not fixed

Checked on this branch with the inspect pours (water-sea to 5 s, lava-sea at 1 s).

- The light-blue sliver at the island's left toe: still there at 5 s. It is a slot seen through to the floor (kind
  through) between the front seabed and the island's toe, with a light edge of the front's water picture down its
  right side. look:opaque water reads 486 px at 5 s, two seconds after the pour stops. A look bug of its own: where
  the seabed of the flats behind ends against the front's island.
- The dome over a splash (lava-sea 1 s): the arcs are kind front water, the particles' own 2D picture of the splash
  crown thrown up by the lava. The look draws the matter as it is. Not a look bug.
- The ladder in the lava jet: the jet's 2D picture has gaps at regular intervals, and water-sea's cards show the same
  ladder in its jet. It comes from the pour's emission, not the look.
- Vertical streaks in liquids: look:v streaks reads 612, 432 and 252 px at 1 to 3 s while water pours, 0 at rest, and
  117 at 0.75 s for lava. Not studied further.
- Banded back seas in the cards: the cards view, not the 3D look. Not looked at.

Strip: `/Users/robin/Projects/pixel-game-4/.claude/worktrees/agent-adb0ed266b9b59bd3/public/inspect/r3/fix-18.png`
(water-sea at 5 s with the toe slot, then lava-sea at 1 s; frame, then kinds). No `fixed` entry. The bug could be
split: the toe slot stays as a look bug; the dome and the ladder belong to the matter.

## Bug 17: jets drawn as slabs. Already fixed by c02668b, confirmed with a new measure, fbf1e8a

New measure, look:jet width: above the sea, the front's water at the glass is the particles' own picture. Row by row,
the measure takes the run of drawn pixels round that picture, less the picture's own pixels. It leaves out 24 look
pixels over the sea's top, where a splash's crest meets the jet's foot.

The before was built from 597c426 (the commit before c02668b) in a detached worktree at `/tmp/lookb2/wt-pre`. There the
jet's column took the jet's top for its level, and the water under it was seen through as sea: a slab of kind through,
a jet wide, from the jet's top to the bed, with a lit meniscus for its flat top. c02668b (bug 30, matter in the air is
not the surface) removed it.

Check: `flats/jet-width-look`, the water-sea pour at 4 Hz to 3 s, look:jet width over max. 63 to 102 px in every
sample from 0.25 s over two runs at 597c426; 0 and 6 over two runs on this branch. 6 is 2 look px, the bug's
tolerance. Band [0, 12].

Strip: `/Users/robin/Projects/pixel-game-4/.claude/worktrees/agent-adb0ed266b9b59bd3/public/inspect/r3/fix-17.png`
(597c426 on top, this branch below, 3 s).

```json
"fixed": {"commit": "c02668b", "date": "2026-10-10", "how": "surface.wgsl (bug 30): matter in the air is not the surface, so a pour's jet no longer sets its column's level and is drawn as the particles' own picture at the glass instead of a seen-through slab to the bed. Measure and case in fbf1e8a.", "check": "flats/jet-width-look, look:jet width over max: 63 to 102 px in every sample at 597c426, 0 and 6 after (two runs each)."}
```

## Regressions (batch 2)

The final state, fbf1e8a.

`jp cases flats/ --gpu`: 29 PASS. The WRONGs:
- lava-mound, gravel-summit, gravel-on-dry-soil and island-sleeps (asleep_water 0.113 against 0.5): on the known
  list, physics bands.
- gravel-on-2 (excess 0.130 against 0.1): its known 0.1 edge, a physics band; gravel-on-1 passed this run. This batch
  touched only `relief.wgsl` and the harness's image measures, so no physics band can move from it.
- block-landing-boxes-look (dark max 630) and slope-film-look (climb mean 360): this batch's own, kept WRONG as above.

All new cases pass: rest-teeth-look and jet-width-look.

`jp cases look/ --gpu` after 35d2370: only the known four WRONG (lava-air, lava-water, fire-pool, fire-spread), with
the same numbers. `cargo test --release -p jp-gpu --test bounded_loops` passes. Every new loop in `relief` has a
constant ceiling: MAX_ROWS, POCKET_ROWS, LEVEL_ROWS and 2 LINE_REACH + 1.

Frame budget: the machine was busy throughout (the other agent's GPU runs, GPU 85 to 95 %), so `jp budget` gives no
verdict. The island's view, alternating builds under the same load: base relief (26fade2's) 7.38 and 9.55 ms; this
branch 6.56 and 7.78 ms. No cost I can measure. The island's view is far over its 0.25 ms allocation at base too
(4.47 ms at 1ceef44): the 3D look has no budget line of its own yet.

## Notes (batch 2)

- `relief.wgsl` is 516 lines: over the 400 soft limit, under 600. Its new passes (the see-through walk, the level
  line) could move into a kernel file of their own.
- look:opaque water counts a falling jet's own picture as opaque water (the run starts one row under the jet's top),
  so it only suits cases without a pour, as block-landing-boxes-look is.
- The before build for bug 17 is a detached worktree at `/tmp/lookb2/wt-pre` (597c426, with jets.rs copied in). Once
  read, it can go with `git worktree remove --force /tmp/lookb2/wt-pre`.
- `data/cases/22-tmp-*.toml` were working copies, deleted, never committed.
