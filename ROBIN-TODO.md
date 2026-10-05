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
5. **Pixel size** (after the scale spike). A dam break and a sand pour at 0.05, 0.1 and 0.2 m pixels; the smaller the
   pixel, the faster everything looks.
