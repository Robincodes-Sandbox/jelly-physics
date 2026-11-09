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

Measured natively: `impulse_overlap loader` at x10, 40 s (dig, curl, raise, back out with the boom low, on to x 209,
past the check's ON_X 231), two runs on train: 2400 ticks each, 946 and 254 impulse rects, **0 overlapping, 0 ticks
with an overlap**.

Measured in the viewer itself: a throwaway build of the train tree that summed `Live::edit_overlap()` before every GPU
tick in `GpuView` (`frame_rows`, `tick_once`) and was read into every row of a scoop-check copy. Two runs: 59 rects
to the shear in one; 157 through the hold and 252 to the end in the other (all impulses), **0 overlapping, 0 ticks
with an overlap** in every phase. The instrumentation was not kept.

Master b8f160e0 to train 4f80e105 changes the GPU only in pour.wgsl (the rest of `crates/gpu` is the `EditOverlap`
export and a doc comment). With one rect over a particle the old `edit_at` path and the new loop compute the same
thing: v + dv, bounded at IMPULSE_VMAX, scorch 0; for a mark the new code writes back the v it read. So on every
particle of every tick of this run the physics is identical to master's.

## The samples

scoop-check, bare base URLs, x10 tankfield. lost = 1 - held / out; the band misses above 0.20.

| side | out kg | held kg | lost | source |
|---|---|---|---|---|
| train | 140 | 108 | 0.23 | overseer |
| train | 158 | 135 | 0.15 | overseer |
| train | 157 | 125 | 0.20 | overseer |
| train | 99 | 92 | 0.07 | here, /b/train/ |
| train | 122 | 113 | 0.07 | here, /b/train/ |
| train | 140 | 82 | 0.42 | here, /b/train/ |
| new shader | 124 | 97 | 0.22 | swap |
| new shader | 131 | 108 | 0.18 | swap |
| new shader | 139 | 121 | 0.13 | swap, instrumented |
| master | 119 | 103 | 0.14 | overseer |
| master | 122 | 108 | 0.12 | overseer |
| old shader | 146 | 135 | 0.07 | swap |
| old shader | 112 | 103 | 0.08 | swap |
| old shader | 140 | 114 | 0.18 | swap (driven only 2.85 m) |
| old shader | 103 | 103 | 0.00 | swap |

"swap": one served tree, /b/impulses2/, its wasm swapped between the train build (new shader) and the train tree
built with master's pour.wgsl (old shader), strictly alternating runs, so nothing but the shader differs.

Pooled, new 0.19 mean (n 9, sd 0.11, 4 misses), old 0.10 (n 6, sd 0.06, 0 misses); Welch t about 2.0, so a gap at the
edge of noise. It cannot be the physics, which is identical tick for tick. The one route left from the shader to the
result is time: the new loop costs a little more per tick, and the browser check drives the machine on wall-clock
waits, so its controls land on different ticks. That is the same variance that makes two native runs on one side
diverge at 7.7 s, when the machine meets the sand (the bodies' readback timing).

The share lost tracks how much comes out of the pit, on either side: one grain is 5.4 kg, so the band is four to
six grains, and a bucket brought out heaped above its rim (26 to 29 grains) sheds them as the machine levels off the
ramp and the floor rolls back from about 30 to 58 degrees.

## Verdict

The impulses change is right and does nothing to this run. No fix; the band stays. The check's miss rate on train is
the check's own run variance (it passes and misses on both builds' outcomes with the same physics); making it
tick-driven rather than wall-clock-driven is the lever, not the shader.

## Also found

The bucket's tilt pins shear on the curl in some runs, unrelated to the shader: master's served viewer 7 of 7 here,
/b/train/ 1 of 4, the swap's old shader 0 of 4 and new shader 3 of 5, the overseer's 0 of 5. The dig overshoots (61
grains, about 330 kg, in a 47-pixel box at the end of the drive in), the curl crowds against it, the tilt joint parts
and `machines()` reports `broken: 1`, no `tilt` and no `bucket`; the check then reads every row as gone and reports
0 kg with `pins_hold: true`, which hides the shear.
