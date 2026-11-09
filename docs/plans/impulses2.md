# impulses2: does the impulses merge make the Loader spill more on the flat? (pixel-game-4#321)

Branch `impulses2` from origin/train 4f80e105. The question: scoop-check's "carries the load out of the pit and on"
(held >= 0.8 of out_kg) missed on train 2 of 3 (lost 0.23, 0.15, 0.204) and passed on master b8f160e0 2 of 2 (0.14,
0.12). Is ADR 0122 (every edit rect applies, impulses sum) doing something wrong for the Loader?

## Answer: no. The change cannot reach the Loader's run

The Loader's only edit rects are its two tyres' reaction patches (bodies/loose.rs `loose_ground`, the `Some(wheels)`
arm): half a chord `sqrt(2 r z)` each side of the tyre's bottom with z = LAYER_PX (2 px), so about 3.8 px either side
at x10, rounded outward in scene/bodies.rs `react`, and the axles are 2.2 m (14.7 px) apart. The bucket sends no
reaction, and on the tankfield the tanks and the turret stand on rock and send none. Nothing else queues a kick,
stain or erase in this run.

Measured: `impulse_overlap loader` at x10, 40 s (dig, curl, raise, back out with the boom low, on to x 209, past the
check's ON_X 231), two runs on train: 2400 ticks each, 946 and 254 impulse rects, **0 overlapping, 0 ticks with an
overlap**. With one rect over a particle the old and new `leave_count` compute the same thing (v + dv, bounded at
IMPULSE_VMAX, scorch 0), so on every particle of every tick the result is identical to master's.

So the difference between the sides is run-to-run variance, not the merge. Two runs on one side differ too: the
native `tanksand_scoop` on train run twice diverges at 7.7 s, when the machine meets the sand (the bodies' readback
timing), and the browser check is driven by wall-clock waits on top of that.

## The samples

scoop-check, bare base URLs, x10 tankfield. lost = 1 - held / out.

| side | out kg | held kg | lost | source |
|---|---|---|---|---|
| train | 140 | 108 | 0.23 | overseer |
| train | 158 | 135 | 0.15 | overseer |
| train | 157 | 125 | 0.20 | overseer |
| train | 99 | 92 | 0.07 | here |
| train | 122 | 113 | 0.07 | here |
| master | 119 | 103 | 0.14 | overseer |
| master | 122 | 108 | 0.12 | overseer |

(more below as they land)

The share lost tracks how much comes out of the pit, on either side: one grain is 5.4 kg, so the band is four to
six grains, and a bucket brought out heaped above its rim (26 to 29 grains) sheds them as the machine levels off the
ramp and the floor rolls back from about 30 to 58 degrees.

## Also found

The bucket's tilt pins shear on the curl in some runs on both sides: master 3 of 3 here, train 1 of 3 here (none of
the overseer's 5). The dig overshoots (61 grains, about 330 kg, in a 47-pixel box at the end of the drive in), the
curl crowds against it, the tilt joint parts and `machines()` reports no `tilt` and no `bucket`; the check then reads
every row as gone and reports 0 kg with `pins_hold: true`, which hides the shear.
