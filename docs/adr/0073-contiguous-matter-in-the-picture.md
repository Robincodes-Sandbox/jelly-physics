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
3. **`seal`**, a kernel after `boxsum`: boxsum now marks DENSE; `seal` turns DENSE into LIQUID and makes an enclosed
   empty pixel liquid when one of its ways met the liquid. `column` then shades it as body.
4. **`grain_drawn`**: an empty pixel enclosed with at least two ways meeting grains and none meeting the liquid's body
   takes the colour of the nearest grain it met. Used by `drops` and the thermal view.
5. Everything reads only tags, boxsum's bits and the terrain, so pixel order does not matter and the picture stays
   deterministic.

Reach 10 and 16 for the liquid were tried: they filled more of a torn stream, but in rectangular plugs and stripes.
4 closes voids up to 7 pixels across and leaves the big tears, which are the sim's.

## Results (background % of region, r = 1; before / after)

| scene | s | grain | liquid |
|---|---|---|---|
| sand pour, falling | 1.5 | 27.1 / 9.5 | |
| sand bed, at rest | 6.0 | 27.4 / 0.7 | |
| water pour, falling | 1.5 | | 6.1 / 5.9 |
| water, settling | 3.0 | | 3.6 / 3.3 |
| water pool | 6.0 | | 0.9 / 0.8 |
| sand into water | 5.0 | 32.8 / 1.7 | 0.21 / 0.21 |
| two heaps, water between | 5.5 | 26.8 / 0.5 | 4.6 / 4.1 |
| same, at rest | 9.0 | 29.2 / 2.1 | 0.75 / 0.71 |

`view` costs 0.20 to 0.23 ms on the sand pour and 0.23 to 0.24 on water (busy GPU, A/B against master): inside its
0.25 ms.

## Consequences

- What is left of the background in a falling stream is mostly real: the nozzle's rows separate as the 64 px stream
  narrows, leaving tears 20 to 40 pixels across. That is the sim, not the picture.
- Dense water still shows vertical bands from `column`'s depth ramp, restarting at each gap. A look issue of its own.
- The residual specks in a bed under water are seams the reach does not cross (a void wider than 7 pixels).

## CPU backport

Done in the same branch, because `tests/gpu_picture.rs` and `gpu_ground.rs` hold the view to the CPU renderer pixel
for pixel: `crates/render/src/contiguous.rs` (`seal`, `grain_drawn`) over a wall mask, a grain-index image and the
threshold mask, in `crates/render/src/lib.rs`. Bodies are now gathered first so they count as walls. The optics path
(`render_with` with optics) still carries materials by the threshold alone.
