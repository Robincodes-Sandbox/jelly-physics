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
  (viewer.js `menuRows`), saved as prefs `backdrop`. mountain.js and forest.js are placeholders re-exporting the hall.
  backdrop-check imports the module relative to the page (it imported the root's on a branch viewer).

## Next

- 3. mountain.js for real; then 4, 5, 6.
