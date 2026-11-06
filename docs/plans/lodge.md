# Lodge: a Twin Peaks red room backdrop

Robin, voice note 6 Nov: "set up, in the same style as our background, a Twin Peaks style background. Red thread
curtains, the weird chairs, the black and white floor. Cooper sitting in one of the chairs, staring straight ahead
with no expression. Another World, the old Amiga game, that kind of polygon style characters. And the one-armed man
from the modern series, The Return. And the little tree with a brain on it. All nicely spaced along the way."
Ticket pixel-game-4#203. Branch `lodge`. JS only: `public/viewer/backdrops/lodge.js`, the `KINDS` entry in
`backdrop.js`, the picker option in `public/index.html`. Nothing in the palette, materials or viewer.js mode code
(the `twinpeaks` branch owns those).

## Design

One room seen from a little under standing eye height, built once from seed 203, a pixel a play pixel, dithered with kit's Bayer.

- Geometry: a horizon (vanishing line) at 0.42 H, the curtains' foot at 0.545 H, eye height 1.35 m (1.6 made the
  figures too small to read). Something standing
  on the floor with its feet at row y is (y - horizon) / eye px a metre, so every figure, chair and lamp is scaled
  from where its feet are, and the floor's stripes compress toward the horizon with the same projection.
- Palette: `colour(v, t)` with `t` a hue index (red cloth, warm neutral for the floor and lamps, skin, suit,
  coat, chair cloth, brain pink, bark), interpolated between neighbours only if fractional; values 0..1 as the
  other backdrops.
- Curtains (back, par 0.8): vertical pleats from a per-column fold profile (a phase from two noises so the pleat
  width wanders 7..11 px), crests lit on the side facing the nearer lamp, troughs near black. A light map: dark at
  the top, warm pools about the two lamps, a band of bounce light above the floor, a shadow line at the foot. The
  only animated layer: the pleats sway (a slow travelling wave, about 0.8 px, 9 s and 5.3 s), redrawing a quarter of the rows
  a frame from a precomputed light map and a packed colour LUT, as the mountain's sky; all rows when dt is 0
  (attach and reduced motion).
- Floor (par 2.5, static): the chevron zigzag, black and cream bands across the room whose zigzag points face the
  viewer, projected from world coordinates (X across, Z back); 4x4 supersampled coverage so the far bands merge into
  a dithered grey instead of aliasing; darkening with distance and lit near the lamps.
- Lamps (two, static sprites): a thin stand, a tapered pleated shade glowing warm. Far left and far right.
- Chairs and figures (static sprites, flat polygons rasterised per pixel, two or three tones a surface, no
  outlines, no texture): an angular lounge armchair (tall raked back, boxy arms, short splayed legs); Cooper in
  one, upright, hands on knees, face a plane of shadow with at most a darker brow line, staring out; the one-armed
  man standing apart, dark coat, the left sleeve empty and pinned up; the arm tree, a bare sapling with a few
  spindly branches and a pinkish-grey knotted brain at its top. Each sprite carries its own parallax by depth
  (2..3.5) so they slide against the curtains as the pointer moves.
- Spacing across the width, left to right: lamp 0.06, empty chair 0.18, Cooper 0.34, the tree 0.53, the one-armed
  man 0.71, empty chair 0.86, lamp 0.94. Nothing clustered in the centre.
- Near (par 9): the parted edges of a nearer curtain at both sides, almost black, a few play pixels wide.

## Steps

1. Plan (this file).
2. lodge.js with every layer, `KINDS` entry and the picker option.
3. Preview without the GPU: a page on the worktree's own origin that builds the layers and composes them to a PNG
   (headless Chromium, canvas 2D only), to iterate on the look.
4. Publish `tools/branch-viewers.sh lodge`; `backdrop-stills.mjs --only lodge` (and hall, forest for the frame
   comparison); backdrop-check and viewer-check on /b/lodge/.
5. `tix review`.

## Done

- 1. Plan (79c272f): this file.
- 2. `backdrops/lodge.js` (e5dfd55), `lodge` in `KINDS` (backdrop.js) and the `#bkd` option (index.html); Start's
  settings row takes `backdrop.NAMES`, so it is there too. Ten layers: curtains (the one animated), floor, two lamps,
  two empty chairs, the tree, the seated man in his chair, the one-armed man, the near curtain edges.
- Curtain breath made lookup-only per pixel (c5d58d3): per-column wave once a frame, shading pre-scaled into dither
  levels; 0.21 -> 0.05 ms a call in isolation.
- 3. Previewed at 400 x 216 with a throwaway harness (/tmp/lodge-preview/preview.mjs, not in the repo: builds the
  layers on the worktree's own origin and composes them, canvas 2D only). Iterations: floor darkened and its front
  faded harder so matter reads; chair backs lowered so the seated man's head and shoulders clear them; eye height
  1.6 -> 1.35 m for larger figures; the one-armed man's empty sleeve folded across to a pin at his chest; brows as
  two eye shadows instead of a band (it read as a hat brim / sunglasses).
- Tools (d5dc075): lodge added to backdrop-check's choice loop, backdrop-stills' default list and its strips.
- 4. Published `/b/lodge/` (view 408 x 224 play px). Checks on d5dc075: backdrop-check ok (lodge picked through the
  dropdown, stored, one engine canvas, zero reduced-motion frames, still identical, motion resumes); viewer-check
  clean. Stills `~/Movies/jelly-backdrops/lodge.png`, `lodge-strip.png`, `lodge-zoom.png`.

## Frame cost (Metal, headless, 1920 x 1080; GPU shared with other agents, three runs)

| | build ms | own work idle, mean / worst ms | own work pouring, mean / worst ms |
|---|---|---|---|
| lodge | 57, 54, 54 | 0.095 / 0.270, 0.096 / 0.275, 0.095 / 0.245 | 0.082 / 0.275, 0.080 / 0.320, 0.073 / 0.235 |
| forest | 147, 116, 118 | 0.224 / 0.580, 0.212 / 0.585, 0.228 / 0.630 | 0.177 / 0.680, 0.139 / 0.505, 0.160 / 0.710 |
| hall (one run) | 100 | 0.065 / 0.635 | 0.036 / 0.575 |

Whole frames 8.33 ms mean, p99 9.2..9.3 ms for all of them at 120 Hz. Lodge is under half the forest on build and
own work.

## Open

- The view is only MARGIN (12 px) wider than the play area, so parallax shifts layers a few pixels; the elements are
  spread across the visible width instead of being revealed by panning.
- Waiting on Robin's look (`tix review`).
