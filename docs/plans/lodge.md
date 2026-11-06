# Lodge: a Twin Peaks red room backdrop

Robin, voice note 6 Nov: "set up, in the same style as our background, a Twin Peaks style background. Red thread
curtains, the weird chairs, the black and white floor. Cooper sitting in one of the chairs, staring straight ahead
with no expression. Another World, the old Amiga game, that kind of polygon style characters. And the one-armed man
from the modern series, The Return. And the little tree with a brain on it. All nicely spaced along the way."
Ticket pixel-game-4#203. Branch `lodge`. JS only: `public/viewer/backdrops/lodge.js`, the `KINDS` entry in
`backdrop.js`, the picker option in `public/index.html`. Nothing in the palette, materials or viewer.js mode code
(the `twinpeaks` branch owns those).

## Design

One room seen from seated eye height, built once from seed 203, a pixel a play pixel, dithered with kit's Bayer.

- Geometry: a horizon (vanishing line) at 0.40 H, the curtains' foot at 0.56 H, eye height 1.6 m. Something standing
  on the floor with its feet at row y is (y - horizon) / 1.6 px a metre, so every figure, chair and lamp is scaled
  from where its feet are, and the floor's stripes compress toward the horizon with the same projection.
- Palette: `colour(v, t)` with `t` a hue index (red cloth, warm neutral for the floor and lamps, skin, suit,
  coat, chair cloth, brain pink, bark), interpolated between neighbours only if fractional; values 0..1 as the
  other backdrops.
- Curtains (back, par 0.6): vertical pleats from a per-column fold profile (a phase from two noises so the pleat
  width wanders 7..11 px), crests lit on the side facing the nearer lamp, troughs near black. A light map: dark at
  the top, warm pools about the two lamps, a band of bounce light above the floor, a shadow line at the foot. The
  only animated layer: the pleats sway (a slow travelling wave, about 0.7 px, 8 s), redrawing a quarter of the rows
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

- 1. Plan.
