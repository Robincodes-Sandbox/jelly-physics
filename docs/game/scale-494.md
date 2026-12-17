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
