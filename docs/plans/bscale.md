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
- [ ] forest   - [ ] mountain   - [ ] hall   - [ ] lodge
- [ ] stills --scale, numbers, checks, publish

Baseline x1 build ms (headless, no GPU): hall 69, mountain 84, forest 101, lodge 46.
