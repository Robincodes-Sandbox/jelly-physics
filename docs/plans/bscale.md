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
- [x] stills --scale, numbers, checks, publish (6 Nov). Sheets and stills in ~/Movies/jelly-bscale/.

## Numbers (6 Nov)

Sheet columns are tools/backdrop-sheet.mjs, headless and GPU-free, build median of 3 with the range. Viewer columns are
tools/backdrop-stills.mjs --scale k on /b/bscale/: one build, then 4 s idle with the pointer wandering. The GPU is
shared with other agents and noisy. Frames are vsync-bound at 120 Hz (8.33 ms) in every case.

| backdrop | scale | build ms | layers (animated) | anim ms/frame mean/worst | viewer build ms | idle frame mean/p99 | backdrop work mean/worst |
|---|---|---|---|---|---|---|---|
| hall | x1 | 78 (54-85) | 7 (0) | 0/0 | 98 | 7.75/10.69 | 0.053/0.360 |
| hall | x10 | 64 (51-64) | 7 (0) | 0/0 | 80 | 8.33/10.31 | 0.055/0.360 |
| hall | x100 | 48 (42-53) | 6 (0) | 0/0 | 70 | 8.33/10.30 | 0.053/0.470 |
| hall | x1000 | 60 (45-60) | 5 (0) | 0/0 | 70 | 8.33/10.30 | 0.083/0.745 |
| mountain | x1 | 366 (366-373) | 17 (3) | 0.194/0.300 | 416 | 7.71/11.15 | 0.361/0.690 |
| mountain | x10 | 329 (320-331) | 16 (2) | 0.191/0.300 | 397 | 8.33/10.24 | 0.315/0.710 |
| mountain | x100 | 255 (253-258) | 15 (1) | 0.080/0.200 | 320 | 8.33/10.24 | 0.212/0.575 |
| mountain | x1000 | 189 (188-189) | 11 (1) | 0.055/0.200 | 214 | 8.33/10.28 | 0.332/1.895 |
| forest | x1 | 128 (122-136) | 14 (2) | 0.108/0.300 | 155 | 8.25/10.27 | 0.391/1.185 |
| forest | x10 | 149 (144-149) | 12 (2) | 0.112/0.200 | 181 | 8.33/10.30 | 0.287/0.840 |
| forest | x100 | 63 (59-64) | 9 (1) | 0.048/0.200 | 116 | 8.33/10.29 | 0.218/0.995 |
| forest | x1000 | 65 (58-65) | 8 (0) | 0.001/0.100 | 83 | 8.33/10.31 | 0.120/0.905 |
| lodge | x1 | 86 (72-109) | 13 (1) | 0.093/0.200 | 109 | 7.79/10.76 | 0.152/0.615 |
| lodge | x10 | 67 (49-72) | 14 (1) | 0.015/0.100 | 86 | 8.33/10.31 | 0.049/0.240 |
| lodge | x100 | 50 (46-54) | 6 (0) | 0/0 | 89 | 8.33/10.29 | 0.026/0.320 |
| lodge | x1000 | 48 (41-48) | 5 (0) | 0/0 | 64 | 8.33/10.30 | 0.024/0.350 |

No backdrop, x1: idle frame mean 7.65, p99 10.77 ms. Master's modules in the same sheet run: hall 52 ms and 5 layers,
mountain 66 ms and 13 (3 animated, 0.196 ms), forest 86 ms and 12 (2, 0.096 ms), lodge 41 ms and 10 (1, 0.060 ms).

## Checks (6 Nov, /b/bscale/?scale=1,10,100,1000)

- viewer-check: clean at x1, x10 and x100. At x1000 nothing pours in 3 s and Shift+1 gives sand, not crude. The
  scale branch drops those materials at x1000.
- layout-check: the phone (390x844) top bar overflows at every scale, and x1000 fails "9 material tiles" at every size.
  Both are the same on /b/scale/ and absent on master, so they come from the scale dropdown and palette (#218).
- backdrop-check: four WRONGs (URL choice override, ?backdrop=0 see-through, matter pixels changed, a backdrop on the
  CPU path). Master shows the same four, so the check is behind the current viewer. Parallax is clean at every scale:
  max step 1 px a frame, no overshoots, back to rest.
- gate.sh not run here: it covers Rust only. bscale changes no Rust after scale's 2fc4025, where the gate was green
  with 193 tests. A fresh target here would cost about 5 GB at 13 GB free.

Baseline x1 build ms (headless, no GPU): hall 69, mountain 84, forest 101, lodge 46.
