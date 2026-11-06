# bscale: the backdrops follow the world scale (pixel-game-4#235)

Branch `bscale`, worktree `~/Projects/pixel-game-4-bscale`, served at https://pixel-game-4-bscale.projects.localhost/.
Robin: "lets make our backgrounds scale appropriately too to add to the sense of scale e.g. forest ends up zoomed all
the way out from above, mountains shrink and are visible stretching off into the distance etc, our liminal underground
caverns become vaster and more mysterious".

## How it works

- `backdrop.attach(canvas, view, W, H, pxM)`: pxM metres a play pixel (0.015 x SCALE); the viewer's one-line hook at
  the attach call passes `PLAY_M * SCALE`. `backdrop.zoom(m)` / `jpBackdrop.at(m)` rebuild at any m (the #221 hook).
- kit.js: `camera(W, H, m, hor)` (50 degree lens, lens shift, eye at (H - hor) m, earth curvature with refraction),
  `haze({V0, V1, Hs, y0})` (Koschmieder 3.912/V, stratified, integrated exactly), `hash/vnoise/fbm` in metres,
  `sheet` (object raster, dithered like `painter`).
- Each backdrop's `build(W, H, m)`; static layers built once per scale, animated layers as before.

## Tools

- `node tools/backdrop-sheet.mjs [--only forest] [--scales 1,10,100,1000]`: no GPU; stills, contact sheets and
  build/anim numbers into ~/Movies/jelly-bscale/.
- `node tools/backdrop-stills.mjs <base> --scale k`: the real viewer on Metal (gpuwait first).

## Status

- [x] kit + backdrop.js + viewer hook + sheet tool
- [x] forest (7616a25): among trunks at x1, a stand at x10, canopy carpet with clearings at x100, aerial with river
  and coast at x1000; leaves keep real size and drop out when sub-pixel, canopy gusts instead.
- [x] mountain (36dce5b): a height field marched per column, ranges at 3.6/9.5/27/55/100 km with passes, valley haze
  (V 70 km at the floor, 200 km above 1.2 km), stones at real size, snow at real size, a cloud sea from above.
  Build 450 ms at x1 (was 84): a one-off per scale, but the cost to watch once #221 zooms continuously.
- [x] hall (510edbd): the painted hall keeps its real size (11-66 m) and shrinks into a cavern in metres: a hypostyle
  of 12 m arcades (Karnak's columns ~21 m, spacing ~7 m), viaducts on 49 m arches (Pont du Gard) over an abyss, 120 m
  pillars on a 1.5 km grid carrying a vault lost at 4 km. Lamps by Allard's law E = I T / d^2, fog V 900 m at the
  floor (WMO fog < 1 km) thinning over 90 m, mist decks. Parallax rises with depth via the kit law.
- [x] lodge: the room at its real size among rows of curtained rooms (tiers at 1, 15.4 and 167 times, the VAB doors and a 1.5 km drape), lamps by Allard's law, floor pools, smoke by Koschmieder (V 500 m in a 40 m floor layer, 30 km above). Build 58-95 ms, 5-14 layers, anim 0.09 ms a frame at x1, none from x100.
- [ ] stills --scale, numbers, checks, publish

Baseline x1 build ms (headless, no GPU): hall 69, mountain 84, forest 101, lodge 46.
