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

## Isometric redraw (#213, branch `twinpeaks`, twinpeaks2 agent, 6 Nov)

Robin, 6 Nov: "also possible to update the background so it's isometric? review stills from The Return please, try
and match look of cooper, seats, lamps, curtains, MIKE, tree."

### References

Stills from Idyllopus Press's Return pages (https://idyllopuspress.com/idyllopus/film/tpr2.htm), images under
https://idyllopuspress.com/idyllopus/film/images/tp/. Fandom's wiki is behind a bot check, so not used.

- `tp_redroomreturn_sm.jpg`, the room in Part 2: low wide club chairs in very dark velvet with tufted backs, the
  arm fronts rounded and banded in curved strips of pale wood; one black crushed-velvet chair with a patterned
  nap; a small dark side table carrying a green Saturn lamp (a ball inside a ring); the white Venus statue between
  chairs; thin silver cone uplighters on disc bases, a trumpet shade lit at the mouth; crimson curtains in dense
  narrow folds; the floor reddish-brown and cream chevrons turning 90 degrees.
- `tp_redroomdoppelcatch_sm.jpg`, a high wide shot: the curtain walls round the corners instead of meeting in a
  crease, the floor fills two thirds of the frame, furniture strung along the walls with the middle clear.
- `tp_redroomonearm_sm.jpg`, MIKE (Al Strobel) in Part 2: seated in a club chair, grey-brown beard, grey hair swept
  back, a dark brown tweed jacket over a black turtleneck, the empty left sleeve. No standing still of him in the
  Return's lodge turned up, so he sits.
- `tp_armevolution_sm.jpg`, the Evolution of the Arm: a bare silver-grey tree, thin branches fanning wide from a
  straight trunk, a pink-red knot of flesh on top.
- `tp_lauraandcooper_sm.jpg`: Cooper in the patterned velvet chair by the Saturn lamp, two cone lamps, the statue,
  Laura in a club chair opposite.
- `tpr1.jpg`: the chevrons close up. `tp_redroomdoppelhall_sm.jpg`: the corridor.
- `cooperbw_sm.png`, the Fireman's room in Part 1 (not the red room): Cooper frontal, dark suit, white shirt, black
  tie, and a fringed pleated lampshade. The first lodge's pleated shades came from here; the Return's red room has
  cone uplighters.

### Design

- Projection: parallel, 2:1 pixel iso, no vanishing point. A back corner at the middle of the view, its foot at
  0.29 H, the two walls running down-left and down-right at 1 px down per 2 across, the corner rounded (a hyperbola,
  `foot(x) = yc - R + sqrt(((x - cx) / 2)^2 + R^2)`, R 7 px) as the wide shot shows. The floor fills the rest, so
  the front of the view, where matter lands, is floor: darkened to near black at the bottom so the sim reads.
- Floor: chevrons in screen space, `z = y - rise * tri((x - cx) / (4 rise))`, bands of 5 px, rise 13; the legs run
  along the two walls, so each turn is 90 degrees on the floor as in the stills. Cream at 0.43 and a reddish maroon
  (hue index 12) at 0.095, a red bounce near the curtain foot, pools under the lamps. Static, par 1.4.
- Curtains: pleats every 6.5 px in a per-pixel hang map, the light falling off into the corner fold, warmer toward
  each lamp, near black at the top. Rows the floor covers are skipped (`skip0`, `skip1` a row). The breath is as
  before: about 0.8 px, 9 s and 5.3 s, a quarter of the rows a frame; all rows when dt is 0 (attach, reduced motion).
- Sprites: front-view polygons in metres, 40 px a metre across, 0.866 of that up, tops seen from 30 degrees above
  (a metre of depth shows as about 0.58 m), so seat cushions and arm pads show their lit tops. Two or three flat
  tones a surface, no outlines. Each part carries a bounding box so a pixel tests only the parts over it (51 ms to
  about 12 ms for the sprites).
- Along the walls, left to right as a share of W: cone lamp 0.06, club chair 0.165, the table and Saturn lamp
  0.265, Cooper in the black velvet chair 0.355, the tree before the corner 0.5, MIKE in a club chair 0.645, the
  statue 0.75, club chair 0.845, cone lamp 0.94. Everything on the floor shares the floor's parallax (1.4) so
  nothing slides over it; the near curtain edges are gone (they read as a frame in iso).
- Eleven layers: curtains, floor, nine sprites drawn back to front by their feet.

### How close each one is

- Curtains: close. The folds, the falloff into the rounded corner and the breath read as the stills; the real folds
  are narrower and more even.
- Floor: close in pattern and turn; the cream is warmer and the dark band redder than black, as on screen.
- Club chairs: fair. Low and wide, tufted back, the wood bands on the arm fronts read; the curved arm profile is
  squared off at this size.
- Cooper: fair. Dark suit, white collar, black tie, upright, hands on knees, in the black velvet chair by the
  Saturn lamp. The face is a few pixels; the stare is the brow shadow.
- MIKE: fair. Grey hair, beard, tweed fleck, black turtleneck, the empty pinned left sleeve, seated. At six
  pixels a head he is identified by the tweed and the sleeve more than the face.
- Tree: close. Silver trunk, thin branches fanning wide, the flesh knot on top; shortened so the branches clear
  MIKE's face.
- Lamps: close in shape (pole, flared cone, lit mouth, disc base); the real ones are thinner.
- Statue and the Saturn lamp: recognisable at a glance, little more.

### Checks and frame cost (d081a60, published /b/twinpeaks/)

viewer-check clean; twinpeaks-check clean (card, radial, starts, backdrop lodge, prefs apart, plain URL untouched);
backdrop-check ok (lodge chosen and stored, one engine canvas, zero reduced-motion frames, still identical, parallax
max step 1 px a frame, no overshoot). Stills `~/Movies/jelly-twinpeaks/lodge.png`, `lodge-strip.png`,
`namecard.png`, `crude-on-coffee.png`.

| | build ms | own work idle, mean / worst ms | own work pouring, mean / worst ms |
|---|---|---|---|
| iso lodge, Metal 1920 x 1080, one run | 41 | 0.063 / 0.290 | 0.071 / 0.350 |
| iso lodge, headless canvas only, five runs | 31, 34, 36, 37, 47 (median 36) | breath alone 0.033..0.042 / 0.1..0.3 | |
| first lodge (above), three runs | 57, 54, 54 | 0.095 / 0.27 | 0.08 / 0.28..0.32 |

Whole frames 8.33 ms mean, p99 9.23 idle and 9.28 pouring, against 9.23 and 9.17 with no backdrop. The GPU and CPU
are shared with other agents' runs, so single figures move by a few tenths of a millisecond; the build by about
plus or minus 8 ms.
