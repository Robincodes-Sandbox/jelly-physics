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
