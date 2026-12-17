# Camera review · 496

Run node tools/feel-check.mjs framing camera clocks toggles. GAME-4/framing.json records tick, player x and feet y, left, bottom, zoom, width, height, centre x/y and centre velocity x/y in px per tick. Each trajectory has 300 fixed ticks and the actual grouped paint positions at 30, 60 and 144 Hz. The stress inputs are prescribed trajectories in player units. The separate camera and clock runs drive the real player via keyboard. Before measurements use the old camera and the same trajectories except the extra +48 step case.

## Review one

The old view climbed 40.46 px and changed zoom by 0.168 while jumping back to the same floor. Wall reversal jerk peaked at 7.78 px/tick³. The camera ignored aim and explosions. The first replacement held level but left a 22-tick wrong-way lead, 14 ticks of aim lag and just nine ticks of fall preview. The comfort review also found a step snap (2.919 px/tick³ on the first ascent) and a 24.67 px return pan at a stop. The small screen showed the landing lip too late.

## Second pass

Lead and aim now brake separately. The horizontal window contracts near rest and retains a little lead. Two consecutive contacts confirm a new platform, then the height target and view ease independently. Look-down starts only below the previous platform. Keep the widened view briefly on a long landing. Shake is applied to the stage after following, with the displacement removed from aiming. All thirteen camera controls and blast shake are adjustable in Feel. Hard world and sprite bounds remain on when edge easing is disabled.

| Stress case | Measured outcome |
|---|---|
| Run and stop | Peak zoom change 0.22. Return pan 10.27 px. |
| Repeated jump | Zero vertical travel and zoom change. |
| +48 px landing | 48 px of travel, no overshoot. Peak jerk 0.132 px/tick³. |
| Long fall | Floor enters 12 ticks early. Peak jerk 0.490. |
| Wall reversal | Correct lead after 12 ticks. Peak jerk 0.534. |
| Grenade impulse | Zoom excursion 0.066. No centre displacement. |
| World edge | No sprite clipping. No final drift. |
| Fast aim swing | Correct direction after 10 ticks, including a later alternating input burst. |
| Idle and landmark | Stationary in both. The landmark pulls the centre eight pixels. |

All matched ticks are identical across cadences. The tests bound jerk below 0.75 px/tick³, horizontal and vertical speed below five and eight px/tick, and the distance between paints by the number of elapsed ticks. All return to zoom 1 with zero velocity over the final 15 ticks. The readability recheck found no serious failure. Reversal and landing preview are at their current limits. The real view tests use a separate subpixel aim check and flag drift at rest.

A third pass replayed the full climb with node tools/meadow/route-camera.mjs docs/receipts/GAME-4. A short downward landing still reached 1.144 px/tick³. Blending the falling target at half the vertical damping time and adding preview on drops deeper than 95 px brought the route peaks to 0.423 horizontal and 0.663 vertical, preserving 12 ticks of preview in the long drop. The lowest recorded headroom was 11.96 px. On the revised #497 terrain the 2,271-tick route peaks at 0.423 and 0.634 px/tick³ with 11.57 px of headroom. Both display sizes finish with zero idle drift.
