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

14. **Hinterland: how far should hot lava cross?** https://pixel-game-4.projects.localhost/cases/ (filter `flats/lava`):
    lava poured on the front spreads into the flat behind by the viscous-current law at its measured 300 Pa s, about
    half the flats' depth in the case's time (`flats/lava-mound` WRONG, share 0.45 against 0.9). Your note was "a
    little crosses while hot". Options: lava stiffer when hot (physics changes everywhere); the case's limit lowered
    to what 300 Pa s gives (it is right by the law); or a look-over-physics exception for lava in depth. Which?
15. **Hinterland: tall sheets of water in the back flats.** https://pixel-game-4.projects.localhost/b/hinterland/?flats=3,
    `]` twice, pour water: a surge in a back flat stands as a sheet with hard sides, because a flat is 2D and its wave
    is drawn through its whole depth. Options: damp a back flat's waves toward its level in the picture only; spread a
    tall wave's top into the depth as spray (as splashes already are); or leave it as the flats' honest look. Which?
16. **The 3D look has no line in the frame budget.** `data/budget.toml` allocates `view` 0.25 ms for the plain viewer;
    the flats' picture in depth takes about 1.6 ms of GPU on top (`flatsbench 3 island`). Give it an allocation (from
    which line?), or treat the flats as their own budget? `jp budget island` (2026-10-09) now runs three flats at rest,
    then a pour in front, and reads `view` 4.5 ms there on a machine at load 95: until this is decided it fails a
    quiet `jp budget`.
17. **Hinterland: how should a film of water on a slope look in depth?** (bugs 32, 31) After a splash, the island's
    slope holds 5 to 16 px of water over soil in each column for seconds, and the look takes each column for a sea at
    the water's top: the waterline climbs the island diagonally (`flats/slope-film-look` WRONG, 431 columns against
    30). Two tries were reverted: soaked soil (barely moved it) and tilting the film along the slope (patchy boxes).
    Live: https://pixel-game-4.projects.localhost/b/hinterland/, pour into the front's left sea by the island's shore.
    Options: a film thinner than some depth is drawn as wet soil (darker, glossy) and never as sea; a film is water
    only on the cut face, not into the depth; or it stays drawn as sea while it drains. Which?
18. **Hinterland: the island's terraces.** (bug 35) The island is laid in 5 px steps (`crates/harness/src/flats.rs:29`)
    gentler than soil's repose, so they never slump, and the look draws them faithfully as hard terraces through the
    water. Smoothing the generated island is a setup change that moves every island case's bands once. Do it?
19. **Hinterland: where does spray over a box's top go?** (bug 19) A hose's spray that leaves a flat over the top of
    its box, into the air between flats, is deleted (`flats/cross-hose-wall` WRONG: 1759 to 2365 units lost after the
    hose stops). A rock lid between the flats stops the loss but seals the boxes, and the big hose then packs the front
    full at 52 to 55 m/s with substeps at the cap: a machine-freeze risk, so it was not kept. Options: spray over the
    top falls back into the flat it left; the hose stops pouring into a box that is full; or the loss stays as spray
    lost to the air. Which?
