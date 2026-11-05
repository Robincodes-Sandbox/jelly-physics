# Backdrops: a choice of hall, mountain, forest

Robin, 2026-11-04: "give me a choice of backgrounds create two more - one is a beautiful snowy mountain backdrop,
greyish turbulent skies (render some weird floating monoliths) and light snowfall (realistic, proper noise based snow
flurries), second is a beautiful forest, leaves falling from the trees". Ticket pixel-game-4#177. Branch `backdrops`.

## Design

- `public/viewer/backdrop.js` keeps the machinery: attach under the engine's canvas, pointer parallax, drift,
  `under()` for stills, the picker's `use(name)`. Each backdrop is a module in `public/viewer/backdrops/` whose
  `build(W, H, kit)` returns layers; shared helpers (seeded random, Bayer dither, noise, the layer painter, the wind
  field) in `backdrops/kit.js`.
- A layer is a canvas with a parallax depth; optional drift, a position and size (monoliths), a bob, a canvas
  scale (a low-res canvas drawn crisp), and `anim(t, dt)` for the few that redraw (sky, snow, leaves). Animated
  canvases sit in a shadow root so the tools' `.pane canvas` still finds the engine's canvas.
- Static layers cost nothing a frame, as the hall's do. Under prefers-reduced-motion the animated ones are drawn
  once and the loop sleeps.
- Picked from the top bar's dropdown and Start's settings (controller menu), saved in prefs as `backdrop`;
  `?backdrop=hall|mountain|forest` picks for one load, `?backdrop=0` is off.

## Steps

1. Plan (this file).
2. Split backdrop.js: machinery + kit + hall, no change to the hall's look; picker and prefs.
3. Mountain: ranges with snow, churning sky, floating monoliths, snow flurries.
4. Forest: trunks, canopy, light shafts, haze, falling leaves.
5. `tools/backdrop-stills.mjs`: stills and motion strips to ~/Movies/jelly-backdrops/, frame times per backdrop.
6. Checks: viewer-check, layout-check, backdrop-check on /b/backdrops/.

## Done

- 1. Plan.
- 2. Split: `backdrop.js` (machinery, `use`, `choose`, `NAMES`), `backdrops/kit.js`, `backdrops/hall.js` (the hall's
  build moved unchanged). Picker `#bkd` in the top bar (index.html), a `backdrop` row in Start's settings
  (viewer.js `menuRows`), saved as prefs `backdrop`. mountain.js and forest.js began as placeholders; both are now implemented (final record below).
  backdrop-check imports the module relative to the page (it imported the root's on a branch viewer).

- 5 (run and corrected, 5 Nov): `tools/backdrop-stills.mjs [base] [--out dir] [--only hall,mountain,forest,0]
  [--no-time]`: per backdrop build ms and layers, rAF intervals idle (pointer wandering) and during the check's
  pours (mean, p99, worst), the backdrop's own work a frame (`jpBackdrop.series[i][6]`), stills to
  ~/Movies/jelly-backdrops/<name>.png, strips (8 crops 100 ms apart) and 4x zoom crops for mountain and forest,
  `frames.json`. Syntax-checked only.
- The split (step 2) was verified on 5 Nov; its initial check was: `tools/branch-viewers.sh backdrops`, then
  `node tools/backdrop-stills.mjs --only hall --no-time` to see the hall still comes on as before.

## Mountain design (step 3, implemented)

`backdrops/weather.js` (mountain only):
- `churn(W, H, rand, { colour, base, bottom = 0.64, par = 0.4 })`: half-res canvas (s = 2 play px a pixel),
  ceil((W + 2 MARGIN) / 2) x ceil((0.64 H + MARGIN) / 2). Three 512 x 128 periodic tiles from `kit.tile` (cloud C:
  10 cells, 5 octaves, gain 0.55; warps A, B: 3 cells, 3 octaves), wrapped integer lookups with `& 511` / `& 127`
  (fine for negatives). Per pixel: a = A[i + 1.9 t] - 0.5, b = B[i - 1.3 t, j + 0.45 t] - 0.5; u = i + 0.7 t + 90 a,
  v = j + 40 b; d = 0.62 C[u, v] + 0.38 C[2u - 2.1 t, 2v + 30 a]; cloud k = smoothstep((d - 0.5 + 0.2 cover) / 0.26);
  value = base(y) (1 - 0.34 k) + 0.07 k (1 - k) + 0.04 (1 - k)(1 - cover), cover = 1 - 0.45 smooth(0.15, 0.62, y/H).
  Palette as a packed Uint32 LUT (dither level x 4 tints), Bayer added before the level. A quarter of the rows a
  frame (j & 3 == phase); every row when dt is 0 (attach, reduced motion).
- `snow(W, H, rand, air, { n, z0, z1, colour, bright = 0.62 })`: a W x H canvas, layer x 0, y 0, par 0 (it
  parallaxes its own flakes by 1.5 + 9 z). z skewed far ((i + r) / n)^1.6; fall (5 + 30 z^1.5)(0.8..1.2) px/s; wind
  scale 0.3 + 1.1 z, sampled at (x, y + 700 z) so depths see different eddies; sway 3 s sin(t w + ph). Four depth
  buckets, one fillStyle each: 1 px far, 2 x 2 nearer, the nearest with a soft 1 px cross halo at alpha 0.22. Two
  instances: far (about 500, z 0..0.5) after the mid range, near (about 160, z 0.5..1) last.

`backdrops/mountain.js` (seed 177; colour v * mix(cold [0.86, 0.95, 1.1], pale [1, 1.02, 1.06], t)):
- air(y) = 0.25 + 0.17 smooth(-0.05, 0.55, y/H) - 0.1 smooth(0.6, 1, y/H): the sky's base and the ranges' haze.
- Ranges from ridged 1D noise (sum of (1 - |2 noise1 - 1|)^1.5 over 4 octaves): top(x) = H (base - amp R(x)), three
  facet lines below the top each with its own ridged noise; a pixel's facet is the lowest line above it. Rock lit by
  the facet's slope toward the left (clamp(-slope)); snow where the depth below the facet top is under a cap that
  grows with altitude and shrinks on steep slopes, plus couloir streaks (high-frequency noise of x + 0.3 d). Far:
  base 0.56, amp 0.32, rock 0.26, snow 0.42, haze 0.45, par 1.2; mid: 0.72 / 0.28 / 0.14 / 0.36 / 0.2, par 3; near:
  0.95 / 0.2 / 0.06 / 0.24 / 0, floor darkening 0.7, par 6. Mist sinks each range's foot into air(y).
- A valley mist between mid and near: a wide drifting layer like the hall's haze (alpha bands at 0.62 H and 0.8 H).
- Monoliths: small painter canvases (`painter`'s w, h, x0 0, y0 0) placed by layer x, y with `bob` [1.5..3 px,
  6..11 s, phase]: a slab (slight shear), a pierced slab (a square hole the sky shows through), an inverted shard
  tapering to a point, one with a faint pale seam down its face. Dark 0.07, hazed toward air(y) by depth, a 1 px snow
  line on top, lit left edge. Two far (par 1.8), two mid (par 4.5), one near and large (par 8).
- Order: sky, far range, far monoliths, mid range, far snow, mid monoliths, valley mist, near range, near monolith,
  near snow.

## Forest design (step 4, implemented)

Palette v * mix(shade [0.78, 1, 0.92], light [1.35, 1.12, 0.7], t). Static: a misty void, pale at mid height and
toward a light source off the top left, darkest at the floor; far trunks (2..4 px, near the haze value) under canopy
masses from a `kit.tile` threshold, dense at the top; light shafts (alpha, warm, Bayer-dithered) slanting down right
from the source, between far and mid; mid trunks (6..12 px, bark streaks from 1D noise, root flare, a lit edge toward
the shafts, a few limbs) and canopy; near: one or two huge trunks at the edges, hanging foliage across the top,
undergrowth along the floor, near black. `backdrops/leaves.js`: sprites built once (8 in-plane angles x 3 flip widths
x 6 muted colours: ochre, rust, umber, faded green, dull gold, deep red; a small and a large size); leaves spawned in
the canopy band, fading in, falling as a pendulum flutter (x offset A sin phi, slowest at the swing's ends, tilting
with the swing) or a tumble (continuous rotation and flip), carried on `kit.wind` with a lag, landing at a floor y by
depth (far ones higher on screen), resting and fading over 2..4 s, then respawning. About 140 far small and 60 near
large, drawImage from the atlas, two canvases (after the mid trees, and last).

## Then

- `node tools/backdrop-stills.mjs` on /b/backdrops/ (gpuwait first, alarm 600): frame cost per backdrop against the
  hall and none; mountain.png, forest.png, hall.png and the strips to ~/Movies/jelly-backdrops/.
- viewer-check, layout-check (watch the extra top-bar dropdown at 390 px; hide `#bkd` under `body.phone` if it
  overflows), backdrop-check with the branch URL.
- docs/branches.md section for `backdrops`; `tools/branch-viewers.sh backdrops`.

## 5 Nov: mountain implementation

Merged current master at 1d7774f; the only conflict combined the heat-level and backdrop prefs. Hall baseline
opened on Metal: five layers, 74 ms build, still `~/Movies/jelly-backdrops/hall.png`; its paint code is unchanged.
Mountain now has three ridged/faceted ranges with altitude/slope snow caps and couloirs, five floating monoliths
(including a pierced slab and a seam), valley mist, two noise-driven snow depths (500/160 flakes) and a quarter-row
half-resolution churning sky. Static layers paint once. Explicit URL choices now beat saved prefs without saving the
one-load choice; runtime reduced-motion/coarse-pointer changes rebuild once and stop the animation loop.
Next: open the mountain and motion strip, then forest, full frame timings/checks and merge.

Mountain first browser pass: 13 layers, 109 ms build. It exposed Playwright piercing the animated layers' open shadow
roots and finding four engine canvases. Roots are now closed: regular page selectors and Playwright both find only the
engine canvas; the owned layer canvases still compose through `under()`. Choice/reload and live reduced-motion checks
added to backdrop-check. Next: re-run the mountain still/strip, then forest.

## Forest, 5 Nov

Forest implemented as twelve depth layers: hazed far trunks, canopy masses, warm Bayer-dithered shafts, mid trunks
with bark/limbs/root flare, near edge trees, hanging foliage and floor undergrowth. Two animated canvases carry 140
far and 60 near leaves from a cached pixel atlas (8 turns, 3 flip widths, 6 inks, 2 sizes). Curl wind with lag,
pendulum flutter/tumble, depth floors, rest/fade/respawn; dt=0 does not advance state.

Mountain still/strip reviewed at 57bdb60: 13 layers, 111 ms build; files in ~/Movies/jelly-backdrops/.
Choice checks pass for explicit hall over stored forest, persistence, one engine canvas, runtime reduced motion
(no frames and identical still) and resumed motion for all three choices. The 390 px layout exposed 63 px overflow
from the new picker; it is hidden in phone mode as planned (choice remains in Start settings). Other four sizes pass.
Next: forest still/strip, all-backdrop frame measures, gate/build and final browser checks.

First full timing run completed and both new stills/strips reviewed. Own backdrop work during pours: hall 0.030 ms,
mountain 0.293 ms, forest 0.157 ms mean. Whole-frame tails were contaminated by the concurrent threaded web build
(even none was slower). Also fixed the timing tool's second record phase leaving the old rAF recorder alive, which
duplicated pour frame samples. Repeating the comparison with no build/GPU job alongside it before reporting numbers.

## Final measured comparison, 27f806e

Isolated serial Metal browser run after the full web build; corrected recorder has one sample per displayed frame.
Milliseconds, mean / p99 / worst; the complete counts and own-work distributions are in
`docs/measurements/backdrops-2026-11-05.json` and `~/Movies/jelly-backdrops/frames.json`.

| backdrop | idle frame ms | pouring frame ms | own work during pours, mean / worst ms |
|---|---|---|---|
| hall | 8.42 / 10.59 / 41.72 | 8.64 / 11.19 / 33.59 | 0.030 / 0.585 |
| mountain | 8.71 / 16.40 / 58.76 | 8.55 / 16.66 / 35.03 | 0.289 / 0.690 |
| forest | 8.92 / 25.39 / 42.11 | 8.38 / 10.78 / 25.42 | 0.159 / 0.645 |
| none | 8.41 / 10.76 / 14.97 | 8.43 / 15.82 / 24.89 | 0.000 / 0.000 |

The viewer targets 120 Hz (8.33 ms); these runs include occasional longer frames on hall and none as well as the
new scenes, so they are not a claim that every frame met that period. New scene work stays below 0.82 ms in this run.
Build times: hall 83 ms, mountain 140 ms, forest 212 ms. No new physics/GPU pass. All static canvases paint once.
Final stills hall.png, mountain.png, forest.png and eight-frame motion strips/4x crops are in ~/Movies/jelly-backdrops/.
Gate green at 27f806e: 186 passed, zero failed, three existing ignores. Final viewer-check, layout-check (all five sizes), backdrop-check and pad-check (85/85) pass at 27f806e.
Backdrop-check: 100% clear air, 100% identical opaque matter, rec still opaque, CPU backdrop off, reduced motion zero
frames/transforms, no parallax overshoot; hall/none pouring both 8.33 ms mean at 120 fps. All three choice persistence,
explicit temporary URL override and live reduced-motion/resume checks pass. Source: a59808e mountain, 57bdb60 canvas
isolation/prefs checks, e2a8350 forest/mobile picker, 27f806e corrected timing. Next: integrate newer master feedback,
re-run gate as required, fast-forward master, then create spray from master for #179.

Latest master feedback/handoff merged at cd63265 (no physics changes); required repeated gate green: 186 passed,
zero failed, three existing ignores. Final browser checks remain on identical executable source. Ready to
fast-forward master. The live handoff now inserts blast performance #89 before spray #179; scope clarification
was requested because the original user instruction said four jobs. No source work begun on either remaining branch.
