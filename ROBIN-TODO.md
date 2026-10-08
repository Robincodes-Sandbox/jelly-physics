# Waiting on Robin

**Now (2026-10-08): one command.** `crates/gpu/src/shaders/heat.wgsl` holds a rejected experiment (column
radiation, ADR 0055 "Rejected": it doubled the pool fire's burning rate past its band). The permission classifier
refused my `git checkout` of it, so it waits on you: `! git checkout crates/gpu/src/shaders/heat.wgsl`. Until then no
heat change or viewer build can be committed; the lava demo's fixes (ADR 0056) and the fire work (ADR 0055) both
live in that file.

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

8. **GPU water: does it feel like the CPU's now?** https://pixel-game-4.projects.localhost/ with the path select on
   webgpu, against the same pour on cpu. The pour no longer packs or churns. The particle-by-particle comparison
   is at https://pixel-game-4.projects.localhost/twin/ (dye pictures per setup; still water identical, slosh within
   0.6 px median after 10 s). The fix made the CPU take two substeps a tick, at about 1.6x its cost in calm scenes;
   it compressed the same way at one. The alternative is a GPU-only bound, leaving the CPU fallback faster but
   packing under heavy pours. Keep it on both (current), or GPU only?

9. **CPU and GPU side by side.** Decided (CPU pour and look on both). The pour is done; the renderer port is next.
   Waiting on you only to look: https://pixel-game-4.projects.localhost/ on webgpu, fling the pour left and right.

10. **Tools and the interface: a proposal, ADR 0034.** `docs/adr/0034-tools-pour-place-drop.md`.
    - The material is the noun, the verb is pour, place or drop. A press drops a 3 px pebble; holding grows it to a
      48 px boulder over about 2 s; a flick throws it. Place paints in place at rest: rock sticks, lava oozes from
      where it was drawn.
    - The gestures carry the quantity: hold time, release velocity, pen pressure, the wheel. Also lines, "fill to
      here" for lakes, and rewind as a scrub bar.
    - Reshaped by you and built (5d2782a): drop and draw on the left, draw a held pen. Still to decide: the drop
      sizes for stones, which gesture extras, metals.

11. **Structures: a plan, ADR 0036.** `docs/adr/0036-structures-on-the-gpu.md`. Bodies as moving terrain on the GPU,
    every substep: the solver's own pressure and grain stress, summed over each body's faces, push and turn it.
    Body against body is a spike between rapier on the CPU (one tick late) and contacts on the GPU (no readback; my
    pick). The cases are laws: float depth, jet force, tipping angle, and passive earth pressure for the bedded pillar.
    To decide:
    - the order: bodies with water before grains (proposed), or grains first;
    - how a drawn solid gets anchored: a modifier key, or by touching the scene's ground.

12. **On the phone, and the iPad later.** Same wifi as the Mac. Once per device, trust the Mac's local certificate:
    - open http://192.168.0.59/ca.crt in Safari and allow the download;
    - Settings, Profile Downloaded, Install;
    - Settings, General, About, Certificate Trust Settings: turn on "Caddy Local Authority - 2026 ECC Root".
    Then https://192.168.0.59/ (or https://robins-macbook-pro.local/). WebGPU needs iOS 26; older falls back to the CPU
    wasm. "menu" opens the controls; the top right reads fps and ticks a second, 60 ticks/s being real time. Tell
    me both numbers with water poured to about a third of the screen.

13. **Ice: how should a frozen crust look?** https://pixel-game-4.projects.localhost/filmstrips/ice-freeze.png: water
    poured, the heat tool on cool dragged along the surface, then warmed back (ADR 0048). Ice is a cohesive grain, so
    it rises and floats; between the grains the background shows, and the crust reads as white speckle with dark
    holes rather than a sheet. Live: https://pixel-game-4.projects.localhost/, pour water, H, pick cool, drag across
    the surface. Options: leave it; fill the gaps between touching ice grains in the view (a look change only); or
    draw ice grains that touch water with the water behind them. Which?
