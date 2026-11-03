# 0076 The sun: shadows, bounce, an ambient floor and shimmer

Status: accepted on the branch `lighting`, 2026-11-03 (ticket pixel-game-4#56). Builds on ADR 0073 (contiguous
matter in the picture) and 0074 (overlays). The brief's section 7 names 2D GI by radiance cascades with shadowed
point lights as the fallback; this is a cheaper single directional light, and leaves cascades for later.

## Context

Robin (voice note 3 Nov): the lighting should be "a bit more realistic". A sun from the top right whose light solids
block, so things cast shadows; bounce light filling in past a surface; an ambient floor so nothing goes black;
shimmer inside water; light getting a little way into a body, the inside never below a minimum, the lit side showing
the light's direction. The view had 0.03 ms of its 0.27 left, so the light had to be paid for first.

## Decision

### Paying for it

`view.column` walked each column top to bottom in one thread: 408 chains of 224 dependent steps, too few threads to
hide the latency, 0.147 ms of the view's 0.24. It is now three kernels: `column_sum` walks each 32-row segment twice
(coming in with no material and with one: only whether there is one changes the depth) and keeps what it does to
the depth and the material; `column_join` runs down each column's segments; `column` walks each segment again from
its start state and draws. Same pixels, by the GPU picture tests against the CPU renderer. 0.054 ms for the three.
The segment words live in the box sum's density buffer, done with by then.

### The light (GPU, `sun.wgsl`)

Five kernels after `drops`, before the overlay, plain view only (`nflat` 1), all returning at once while
`ctl.light` is 0:

1. `sun_sum`, `sun_join`, `sun_walk`: the sun's transmittance exp(-tau) to each pixel along 45-degree rays from the
   top row and the right column, summed in 32-pixel segments the same way as the column. Optical depth a pixel:
   terrain and bodies 0.13, grains 0.06, liquid 0.014, spray 0.03; air 0. Terrain a ray meets on entering, up to 12
   px, is the view's own wall and does not count. The liquid pixels crossed are counted for the shimmer's fade.
2. `sun_bounce`: per 8x8 block, the mean of transmittance times (0.35 + the matter's luminance).
3. `sun_shade`: each matter pixel times AMBIENT + (1 - AMBIENT) min(1, sun + 0.55 bounce), AMBIENT 0.55; bounce is
   five bilinear taps of the blocks, so no block edge shows. Plus a rim of 0.18 sun where the neighbour towards the
   sun is air. Inside a liquid, shimmer: bands along the rays, u = x - y, bent by a slow term in x + y, on a clock
   (`ctl.clock`) that advances only while the sim runs, faded by the liquid crossed (28 px) and by the sun.

Air is never written; a result equal to the background's colour is nudged by one, so lighting cannot make a hole
(ADR 0073). The overlay tints after the light, so both overlays still read.

`Live::set_lighting(on)` sets it; off by default, so every GPU-against-CPU picture test compares the unlit picture.
The wasm `GpuView` turns it on for a canvas (the side-by-side page's offscreen mirror stays unlit); the viewer's
`?light=0` turns it off. `jp budget` measures with it on.

## Consequences

- View 0.21 of 0.27 ms on `jp budget water --kernels` with the light on (GPU busy, 75 to 82 %, not a verdict): the
  sun's kernels 0.066 ms, the column 0.054 where it was 0.147. No allocation moved.
- `--example layered`, unlit: identical to master on every row (motion all r1 165.6 px both, rest 118.5 both).
  `--example litstrip`: no pixel that was matter turns background when lit, with or without either overlay, in the
  four ticket setups.
- Rough: the water keeps the column's vertical depth ramp under the light, so a disturbed surface still shows faint
  vertical bands; replacing the ramp index with the liquid crossed along the ray is the next step. The sun's angle is
  fixed at 45 degrees. Bounce is one bounce from 8 px blocks, not GI. The flats view (`nflat` > 1) is unlit.
- Filmstrip: `public/light/strip.png`, unlit left and lit right: water bowl, soil over water, brine over a soil bed,
  a concrete block over sand.

## CPU backport

`jp_render::light::shade`, called by the CPU viewer's `jp_render` (`jp_light(h, 0)` turns it off): the same rays
and wall rule, one optical depth (0.08) for all matter since the CPU picture carries no per-pixel kinds, the same
ambient floor and rim; no bounce and no shimmer. `render()` itself is unchanged, so the CPU reference pictures are.
Row in docs/backport.md.
