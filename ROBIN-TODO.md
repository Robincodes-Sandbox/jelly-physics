# Waiting on Robin

From `docs/BRIEF.md` part 12. Answer any time; the pixel size waits on the scale spike's filmstrips.

1. **Gas and fire as fields.** Smoke, steam, fuel vapour and flame live on a coarse air grid (4 x 4 pixels) and are
   drawn at pixel resolution, rather than being pixels in the grid. This is what gives flame its turbulence and lets a
   fire burn until its fuel or air runs out. Yes or no?
2. **Native and web.** Must the two give bit-identical results (shared hashes), or is the same behaviour within the
   same bands enough? The determinism spike will say whether identical is achievable.
3. **Rubble.** Should broken pieces stay as sleeping bodies forever, or may long-buried pieces merge into the ground?
   Sleeping makes either cheap.
4. **Language.** Rust with wgpu, native plus wasm, is recommended on the merits (brief 4.1). Confirm or redirect.
5. **Pixel size: films ready.** https://pixel-game-4.projects.localhost/report/ has the dam break and the sand pour at
   0.05, 0.1 and 0.2 m, stacked, with the bands; https://pixel-game-4.projects.localhost/ runs them live. Same
   geometry in pixels, so only tempo differs (smaller pixel, faster water). Judge the water's tempo; the sand is
   known WRONG (splashes like a liquid, no heap) and waits on the granular spike. Record in `docs/adr/0005-scale-spike.md`.
6. **Rigid bodies: does the tumbling read right?** https://pixel-game-4.projects.localhost/report/restart/topple-strip.png
   (0.5 s a frame) and https://pixel-game-4.projects.localhost/report/restart/topple.mp4: a tall rock block and a
   brick column tip, an 8-brick stack pushed along its height falls as a curved chain, planks, stones and a brick
   thrown at a rock step tumble and come to rest by 3 s. Live at https://pixel-game-4.projects.localhost/ (scene
   "topple"; pick rock, wood or brick with "body" beside the palette and drag a rectangle; press a body to carry
   and throw it). Fracture's look waits on your verdict: too bouncy, too floaty, too stiff?
7. **Grains without the elastic wave: does the look hold?** https://pixel-game-4.projects.localhost/report/grains/
   puts the grains now (top) against the frictional model (below, ADR 0020) on your sandbox floor, sand and gravel
   pours, a column collapse and a settling heap; strips and films. Your floor goes from 15.4 to 2.5 ms a tick.
   Differences to judge: the frictional heap is rounder and smoother, the column runs out where the old one stood,
   and a resting heap's surface still creeps (WRONG, fix in hand). Yes makes it the default for every granular
   material, then threads.
