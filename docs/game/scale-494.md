# Physical scale review · High Meadow 487

## First pass

A 1.8 m person at 37.5 mm/px would stand 48 px tall. The Workshop atlas and contact mask span 36 px, or 1.35 m. The difference is 25%. A 48 px cosmetic sprite would misrepresent the collision mask. Keep the shared geometry and report both units. Changing the atlas, masks and grips together is a character change. Changing the world scale to 50 mm instead would change gravity in pixels, blast radius and all the saved distance relationships. Neither is a quality setting.

| Quantity | Reference and observation | Where it belongs |
|---|---|---|
| Stride | 114 px/s = 4.275 m/s, 3.17 sprites/s or 2.38 adult heights/s. A run. | Game controls |
| Jump | 60.2 px = 2.26 m. Free fall from this height at 9.81 m/s² takes 40.7 ticks. Dry ascent uses 38.25 m/s² and previously took about 20 ticks to descend. | Deliberate platform movement, independent of water gravity |
| Falling water | At initial −2 m/s and 345.5 px travel, solving d = 2t + 4.905t² gives 86 ticks. Remote water takes 126 ticks, lava 86 at the new feedback boundary. | #490 drag applies even in flight. #491 regional frequency must not delay gravity. |
| Hose | Width 1 px = 37.5 mm, 1/36 of the actual mask. 7.5 m/s = 200 px/s. From 32 px away expect about ten ticks to the wall. The old 1× trace peaked at y53.94, 34.94 px or 1.31 m above the pool, just below the nozzle. First sustained ≤2 px spread took 253 ticks after shutoff. | #490 settings and contact response |
| Ground | One loose chip is 37.5 mm wide. A 20 × 10 px bounding box for the cut is 0.75 × 0.375 m. The 0.30 m authored length at ×2.5 gives 0.75 m. All 152 chips accounted for. | Solver fracture determines the cut. #491 reserves capacity. |

## After movement changes

On the recorded 202 px drop (7.575 m), ordinary gravity predicts 1.243 s. The game takes 45 steps, 0.750 s. The two apex ticks use 9.56 m/s², dry descent 47.8125 m/s², limited to 12.375 m/s versus the 13.5 m/s safety ceiling. This is assisted traversal. Loose material must never use that acceleration.

The old gravel release at x151–161 was separated from the pool by the wall at x128–140. The new drop at x50–60 crosses y20 at tick 162. The original settings finish with a spread of 2.0002 px after that disturbance, outside the two-pixel criterion. Measure both peak height and residual speed.

## Second scale review and recheck

The speed/drag sweep showed why a quiet-looking pool alone is a poor target. At 1.1/s the remote drop took 126 ticks. At 0.1/s the same column reaches y30 at tick 89, three ticks from the ideal 86. Separate the hot and cold columns with rock to keep a later collision from boiling any of the water. All 96 of each remain. Retain a one-pixel jet and reduce its launch to 6.5 m/s (173.3 px/s). Give the liquid 0.9 s to redistribute before settling. At 0.3 s the wall-only fixture arrested a 3.16 px uneven surface.

The final 1× and 2× wall tests have peak return speeds 0.207 and 2.387 m/s, down from 3.575 and 4.877 with the original three-pixel jet. Height above the nozzle 0 and 9.52 px. The final continuous two-pixel spread starts 341 and 227 ticks after shutoff. Both keep every particle. In the actual gravel-drop run the same criterion begins 209 ticks after shutoff, ending at 1.949 px. The dry control still takes 5.68 seconds for the last isolated drops to settle. The result is resolution-dependent across explicitly authored densities. All new games use 1× independent of quality. The cutter now frees 19 chips with 700 water particles. These are game settings, with no new wall or solver compensation.
