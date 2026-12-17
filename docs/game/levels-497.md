# High Meadow · Traversal and destruction

Seed 487. Rooms are numbered left to right from the bottom. The authored switchbacks carry a weaponless route through 0, 1, 2, 5, 4, 3, 6, 7, 8. One set of terrain spans supplies the visual surface, sprite contacts, weapon contacts and the native runner test. Seeds vary the widths, depths, washes, ceilings, rock and soil. The order of major destinations is deliberate and shared.

## How it plays

Follow the pale green signals. A and D move, Space jumps. The flag is visible above the last ridge. In the middle gallery dig through the sandy bridge and explore to the left. The second cache is beneath a cracked strip in the upper basin. Discovery is credited near the far end of each branch. These side trips require destruction. The summit needs no firing, pickups or switches.

The strata use existing materials. Sod, packed soil and root accents cap clay-coloured brick, gravel and rock. Exposed steel represents ore and the surviving stair angles. A blue seam holds a finite water supply and the glowing orange vein in the lowest band vents lava when opened. These are metered reserves under the region budget. Dry land starts entirely anchored. The hoists and forest are scenery. The spanning deck and its abutments are real. A four-neighbour search releases only unsupported components, in batches of at most 12 grains per tick.

## Review rounds

Scores out of ten. The pairs are level design and appearance. Two independent reviews used the same nine stationary views per round, with additional traversal data for design.

| Room | First | Second | Final | What changed |
| --- | --- | --- | --- | --- |
| 0 | 7/7 | 7/7 | 7/7 | Aquifer and protected spawn |
| 1 | 5/5 | 5/6 | 5/6 | Smaller intermittent ore seams, still a quiet corridor |
| 2 | 6/5 | 7/6 | 7/6 | First climb supported above the hot vent |
| 3 | 5/4 | 6/5 | 7/6 | Second climb on splayed trestles |
| 4 | 7/7 | 8/7 | 8/7 | Visible bridge supports and an optional mine |
| 5 | 4/3 | 6/7 | 7/8 | A lantern and pulley mark the empty shaft |
| 6 | 6/5 | 7/7 | 7/7 | Forest to the horizon, single recessed cable |
| 7 | 4/5 | 5/6 | 6/7 | Removed false cliff, cracked cap over a cache |
| 8 | 4/5 | 7/8 | 8/8 | A lit summit flag and clearer skyline |

The first route check stranded five of 100 runners under the gallery. A walkable wash keeps enough clearance. Shallow pits also needed ramps up both sides. Before varying the washes, the whole route took 18–20 jumps. In round two the cables resembled climbable ladders and the upper secret was invisible. Dimmed the hoists, removed rungs, split the two climbs visually, marked the hatch and credited discoveries. A crossbar detached from the trestle was corrected after round three. The flag now registers in mid-air above ruined turf. No serious route or legibility issue remained in the recheck. The low corridor and small lava seam remain the least distinctive details.

A separate moving review caught a cave silhouette drawn over the sky at the summit. The old backdrop used the bottom edge, which drops when the camera widens. Using the centre instead brought the sampled summit overlay alpha from 0, 38, 135 to 0, 0, 0 at zoom 1, 0.9, 0.78. The underground sample remained 255 at all three zooms.

## Measured route

The native probe sends the full generated 768 × 432 collision mask and the eight current profile values to the shared runner. It walks both ways with real inputs, no teleporting and no shots. It requires 12 waypoints, all nine grounded room bits and a live player. The damage pass removes all six cells of tread above every steel plate before repeating the run.

| Round trips | Successful | Ticks min / median / p95 / max | Length range px | Jumps |
| --- | --- | --- | --- | --- |
| Intact | 256/256 | 2252 / 2270 / 2291 / 2302 | 5127–5687 | 10–19 |
| Stripped | 256/256 | 2259 / 2278 / 2301 / 2315 | 5145–5748 | 10–20 |

All finished with 100 HP. This is finite seed coverage under the default movement settings. It does not guarantee arbitrary custom settings, arbitrary excavations or all 32-bit seeds. The masks contain 97,567–106,617 fixed cells and no loose particles. Seed 487 has 100,409 fixed cells. Nothing detached in 600 idle game steps. A grenade converted 152 cells into 152 particles. The 2,271-tick full browser simulation also made the return. Actual keyboard handlers reproduced five outbound checkpoints within 0.001 px. Peak horizontal and vertical camera jerk was 0.423 and 0.634 px/tick³. Minimum headroom was 11.57 px.

## Adversarial runs

- Cut alternate supports in sequence. All 246 grains held after the first cut, all fell after the second. The player escaped and both finite vents emitted. A separate pair of cuts inside the span released 12 direct grains and the 138-grain island.
- Open the cache underfoot, reach its end and jump back onto the ridge. Dig a 34-pixel shaft straight down through the starting bank. Both initially lost ten fragments where the boots moved onto a vacated cell between reservation and GPU admission. ADR 0169 records the cause. The same 1,626-cell shaft now returns 1,626 particles. After restoring the missing grains the old 217-cell hatch admitted every particle but spoil blocked the return. Allowing headroom for that debris gives 183/183 on the new hatch. All 698 one-step comparisons agree.
- Offer 7,020 water particles over spawn. 5,200 entered and 1,820 were refused. The runner escaped past x508. Fire grenades from the upper tread and restart the approach below it without restoring terrain. The blast removed 128 cells. The runner landed on the damaged step and retained full health. All five trajectories in destruction.json finished at 100 HP.
- Eight WebGPU seeds each get a normal run and a deliberate high jump into the first depression. Both keep zero active particles. Two badly timed jumps cost up to 3.06 HP. No normal approach took damage. The load probe measures simulation and world paint through GPU completion. It excludes browser layout, sky and display scheduling. The heavier budget probe includes waiting for the next display callback after each completed step. Those durations cannot be compared as the same clock.

The final 16 starts measured 9.51 ms median and 15.34 ms p95 over 1,120 timed ticks, alongside the native suite. The separate admission stress run hit 8,200 loose particles, 10,776 refusals, 16 region transitions and 0.04 ms p95 host policy time on transitions. Its callback interval rose from 25 to 33.33 ms p95. It waits for a fresh display callback after GPU completion on every step.

The separate cadence case uses the shipping clock, High preset, real cursor and weapon 8. It records changes of displayed simulation tick on the browser animation clock without overriding it. From ticks 30–145, 190–520 and 920–1140 it averaged 59.94, 60.01 and 59.87 ticks/s on b95d7edf. Corresponding p95 intervals were 25.30, 24.61 and 25.05 ms. The maximum-rate test and normal play have different clocks and material mixes. Neither is a claim about every machine. Long frames remain tracked under #493.

## Repeat

Run from the feature worktree with the built bindings and the workspace Playwright installation.

    cargo build --release -p jp-play --example route
    node tools/levels.mjs 256 target/intact.json
    node tools/levels.mjs 256 target/damaged.json --damage
    node tools/feel-check.mjs climb gallery ground load destruction budget cadence
    node tools/meadow/route-camera.mjs target/feel-check

The WebGPU traces land in target/feel-check. For the visual gallery, run the screens case separately. For the keyboard replay, run climb before play. Use the same machine and a quiet GPU for timing. The headless checks exercise Metal on this Mac.
