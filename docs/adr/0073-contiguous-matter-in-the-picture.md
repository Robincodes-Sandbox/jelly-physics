# 0073 Contiguous matter in the picture: grain beds and liquid pinholes closed in the view

Status: accepted on the branch `contiguous-matter`, 2026-11-03 (ticket pixel-game-4#46). Extends ADR 0015's look.
0071 and 0072 stay with `sleep-displacement` and `character-rig`, which planned 0071 before this.

## Context

Robin, 3 Nov 2026, on the works film: "lots of e.g. little black specks in say sand etc where I assume it's gaps
between things, I want material to look much more contiguous."

Two causes, both in `view.wgsl`:

- **Grains** were drawn one pixel per particle (`spray` tagged the pixel under each grain). A matter cell is 2 x 2
  pixels with four particles, so a bed at rest has about one grain a pixel, but they jitter and stack: 27 to 33 % of
  a settled bed's pixels had no grain and showed the background.
- **Liquid** was the box-summed density over `SURFACE_THRESHOLD` (ADR 0015). A thin or torn sheet falls under it in
  pinholes and lace: 3 to 6 % of a falling stream's closed region, about 1 % of a resting pool's.

Measured by `crates/harness/examples/contiguity.rs`: four pours at the viewer's canvas on the live GPU path, each
picture sampled per world pixel, split into grain, liquid and background, and the background's share of each
material's region (its mask closed by a square of radius 1) reported.

## Decision

1. Grains tag their own pixel in `splat`, so the tags are ready before anything reads them.
2. **Enclosure** (`meets`): from a pixel, look left, right, down and up up to 4 pixels each; each way meets terrain,
   a grain, the liquid or nothing. A pixel every way of which meets something is inside matter. A pixel over a heap,
   beside a jet or at a bed's edge has a way that meets nothing, so outlines do not grow.
3. **Seam**: below and above both meet matter with at most 2 pixels between. Closes the long pixel-high gaps along a
   bed's top under water and between rows of grains, which no left or right look within 4 pixels crosses.
4. **`seal`**, a kernel after `boxsum`: boxsum now marks DENSE; `seal` turns DENSE into LIQUID and makes an empty pixel
   liquid when it is enclosed or in a seam with the liquid among what it met. A grain moving faster than 0.5 m/s closes
   nothing here, or a gravel stream poured through spray filled with liquid.
5. **`grain_drawn`**: an empty pixel takes the colour of the nearest grain it met when no way met the liquid's body and
   it is enclosed with two grains met, or in a seam with a grain above or below. Never between a grain moving faster
   than 0.5 m/s and one slower (a stream or a splash meeting its heap, which drew the heap taller in the 3D look); a
   pixel filled between moving grains only is FALLING, so the 3D look reads a stream as a stream. Used by `drops` and
   the thermal view.
6. Everything reads only tags, particle velocities, boxsum's bits and the terrain, so pixel order does not matter and
   the picture stays deterministic.

Reach 10 and 16 for the liquid were tried: they filled more of a torn stream, but in rectangular plugs and stripes.
4 closes voids up to 7 pixels across and leaves the big tears, which are the sim's.

## Results (background % of region, r = 1; before / after)

| scene | s | grain | liquid |
|---|---|---|---|
| sand (falling) | 1.5 | 27.13 / 5.40 | |
| sand (bed) | 6.0 | 27.35 / 0.69 | |
| water | 1.5 | | 6.11 / 3.79 |
| water | 3.0 | | 3.62 / 2.19 |
| water | 6.0 | | 0.90 / 0.67 |
| sand into water | 1.5 | 24.39 / 4.66 | 0.36 / 0.23 |
| sand into water | 5.0 | 32.78 / 0.76 | 0.21 / 0.16 |
| two heaps, then water | 5.5 | 26.83 / 0.86 | 4.62 / 2.55 |
| two heaps, then water | 9.0 | 29.24 / 1.01 | 0.75 / 0.62 |

Regions at r = 3 are the same size within a few pixels before and after: the outlines did not grow.

`view`: see docs/BUDGET.md's row for 2026-11-03.

## Consequences

- What is left of the background in a falling stream is mostly real: the nozzle's rows separate as the 64 px stream
  narrows, leaving tears 20 to 40 pixels across (pixel-game-4#47). That is the sim, not the picture.
- Dense water still shows vertical bands from `column`'s depth ramp, restarting at each gap. A look issue of its own.
- `flats/pour-stream-look` reads WRONG (over_px 17 against 0 to 12, master 5): the 3D look now bridges a crack a
  column wide in the gravel heap where the particles' top dips 13 to 17 rows (column 291 at 2 s). The other 41 flats
  cases and the look cases keep master's verdicts.

## CPU backport

Done in the same branch, because `tests/gpu_picture.rs` and `gpu_ground.rs` hold the view to the CPU renderer pixel
for pixel: `crates/render/src/contiguous.rs` (`seal`, `grain_drawn`) over a wall mask, a grain-index image and the
threshold mask, in `crates/render/src/lib.rs`. Bodies are now gathered first so they count as walls. The optics path
(`render_with` with optics) still carries materials by the threshold alone.

## Amendment, 2026-11-03 evening (pixel-game-4#49): the fill counts the liquid, seam 3

Robin, on the merged build: "I still see a lot of black pixels appearing ... also see e.g. water pixels on top of sand.
set up a test with a bunch of layers of things dynamically, try and reduce total amount of black pixels."

Measured by `crates/harness/examples/layered.rs`: sand, water over it, gravel, sand into the water, oil, then a sand
stream onto the gravel heap, 13.5 s of pouring and 3.5 s of rest at the viewer's canvas on the live GPU path, every tick
read back and judged. The sim never reads the picture, so two builds of the view see the same particles at the same tick
(two runs of one build differ by 1 or 2 pixels on 9 frames of 1020: the device's own noise).

Causes found, in order of size:

1. **A pore beside a sealed pinhole stayed black.** `seal` reads only DENSE, `grain_drawn` read the sealed LIQUID and
   gave up whenever a way met it. In a wet bed, a pixel whose way met a pinhole `seal` had closed was neither liquid
   (its own ways met only grains) nor grain. Most of the black dashes in wet sand and churned sand.
2. **Seam 2 left the second row of a two-row gap.** Every pixel still black in a bed at rest had all four neighbours
   drawn, and the shader judged it not enclosed: a gap row filled by the seam is untagged, so left and right looked
   along it past the reach. Seam 3 closes it.
3. **Never between a moving and a resting grain** left the seam where a stream lands black.
4. A liquid pixel with no splat above it in its column (a sealed pixel at a body's top) had no material and drew the
   background. Rare.

The lone liquid pixels on grains: during pouring about 9 a frame, almost all real particles (a liquid particle within 2
pixels): splashes and drops left on the sand, which the sim makes. At rest none are real; the 6 a frame were the
picture's and are down to about 1.

Decision, replacing 5 above (`grain_drawn` becomes `filled`, `view.wgsl` and `contiguous.rs` alike):

- An empty pixel that is not the liquid's body, enclosed (each way meets a grain, the liquid as `seal` left it, or
  terrain within 4) or in a seam (below and above, at most 3 pixels between), takes the look of the nearest grain or
  liquid pixel met, ties to the liquid, then below, left, right, up; in a seam alone only below and above count. A
  liquid pixel's look is the colour `column` drew there, copied (no flag changes, so the 3D look is as before).
- Between a moving grain and a resting one only when enclosed, and then FLY, so the 3D look never takes it for ground;
  by a seam alone never, so a splash over a heap does not grow it.
- `column` gives a liquid pixel with no material carried down the nearest splat's within 2 pixels.

Results (`layered`, mean per frame; motion 1 to 13.5 s, rest 16 to 17 s; bg % of the material's region at r = 1):

| window | material | master bg % | branch bg % | master bg px | branch bg px | region r3 master / branch |
|---|---|---|---|---|---|---|
| motion | sand | 1.70 | 0.57 | 227 | 76 | 13684 / 13619 |
| motion | gravel | 1.48 | 0.72 | 106 | 52 | 7376 / 7337 |
| motion | water | 0.89 | 0.53 | 76 | 46 | 8734 / 8795 |
| motion | oil | 0.96 | 0.71 | 69 | 52 | 7495 / 7522 |
| motion | all matter, r1 / r2 | | | 404 / 689 | 178 / 410 | |
| rest | sand | 0.70 | 0.29 | 183 | 77 | 26312 / 26260 |
| rest | gravel | 0.73 | 0.51 | 56 | 39 | 7724 / 7720 |
| rest | water | 0.13 | 0.00 | 12 | 0.4 | 9243 / 9276 |
| rest | oil | 0.27 | 0.23 | 23 | 20 | 8441 / 8456 |
| rest | all matter, r1 / r2 | | | 282 / 297 | 150 / 165 | |
| motion | lone liquid on grains, real / picture's | | | 9.1 / 3.8 | 4.9 / 0.7 | |
| rest | lone liquid on grains, real / picture's | | | 0 / 5.9 | 0 / 1.2 | |

Regions at r = 3 move by 0.2 to 0.7 % (water and oil grow by up to 60 pixels in motion, where the stream's seam to its
pool now fills; sand shrinks by 50 to 65, its holes now liquid or filled): the outlines did not grow.

What is left in motion is mostly the sim's tears in falling streams (#47), which no closing within 4 pixels reaches,
and a few-pixel gap between floating oil and the water under it.

The optics path (`render_with` with optics, CPU only, `opticstrip`) still reads the old threshold for its carry.
