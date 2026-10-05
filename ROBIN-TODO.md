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
6. **Fluid restart: does this read as water?** https://pixel-game-4.projects.localhost/report/restart/dam-apic-vs-flip.mp4
   is the dam break at a 1.5 cm pixel (7.2 m tank, 9k particles), 3 screen px per world pixel. Top: the old transfer.
   Bottom: the new one (ADR 0014), where the sheet off the far wall breaks into drops and lone drops show as pixels.
   Yes means build the per-pixel look and the live view on it; no means the method changes.
