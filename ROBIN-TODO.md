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

## Character and guns (ADR 0065, proposed, 2026-10-26)

Read `docs/adr/0065-character.md` ("Open for Robin"). The build goes ahead on the defaults below; say if you want
otherwise and it is a data change.

7. **The game's pixel: 3 cm** (default). An adult is 58 px; at the sandbox's 1.5 cm he is 117 px, half the demo
   world's height. The sandbox keeps 1.5 cm. Coarser grains in the game is the cost.
8. **The grenade: a real 40 mm launcher round at 75 m/s with an impact fuse** (default), rather than the 22 m/s
   timed lob. A thrown hand grenade can come back as its own weapon.
9. **Rate of fire: 13/s** (780 rpm, an M4's cyclic rate) (default), rather than 11/s.
10. **Steam at twice the resolution, now with eddy mixing** (#124, #125): compare
    https://pixel-game-4.projects.localhost/b/steam-detail/ with https://pixel-game-4.projects.localhost/ (boil water
    with the heat tool, or lava on water). After your "hollow, too dense, too fast" note the air mixes heat and steam
    across eddies a few cm wide (air.mixing_m2_s 0.003), which fills the hollow outline and thins it: fog max 0.243 ->
    0.199, gone 5.55 s after the boil (6.2 before, master 4.4). Air costs 0.48 ms a frame against 0.10 on master.
    More mixing (0.006 and up) slows the plume so much it hangs in the box. Smoke at cell 1 is denser than master's.
    Merge, tune, or keep 2?
11. **Foam and three dense liquids** (#127, #128): https://pixel-game-4.projects.localhost/b/new-materials/ — a new
    palette row on alt+1 to alt+4: foam, bromine (3103 kg/m3), Clerici solution (4250), galinstan (6440). Foam is
    light (100 kg/m3) and cohesive, so a pour stands as a steep heap (59 deg) rather than spraying; say if it should
    be looser. Bromine doesn't fume (no vapour for it). Merge?
12. **Guns, step 1** (#110): https://pixel-game-4.projects.localhost/b/guns/ — X opens Weapons, 1/2/3 picks rifle,
    pistol, shotgun; press sets the muzzle, drag aims, release fires, hold for automatic. Defaults assumed: rifle
    13/s, a 9 mm pistol (8 g at 360 m/s), muzzle at the cursor. Loose sand barely stops a rifle round yet (it goes
    through a 96 px heap); penetration by force (ADR 0066) is the next step.

## Lava churn (#161) and liquid in sand (#160), 4 Nov

Diagnosis on branch `pockets`, hand-over `docs/plans/pockets.md`, design `docs/adr/draft-pore-water.md`.

- **#161 fix approach.** The churn comes from lava cooling into its viscosity curve (300 Pa s hot, 1e6 by 800 C), not boiling: holding viscosity at 300 drops lava still moving at 16 s from 30% to 0-2%. Likely cause: the viscous solve's 16 sweeps can't hold a face where crust (1e6) meets melt (300), so pressure is solved for a resistance that never arrives. Pick one, after a residual readback confirms it: (a) sweeps run until converged (a loop-ceiling change, so yours to allow), (b) cap the viscosity contrast per face, (c) treat crust past a threshold as solid.
- **#160 first step.** Stage 0 (liquid slips through sand at Darcy speed, about 1e-4 m/s, instead of floating up at 0.2 m/s; no GPU cost) as a stopgap, or straight to stage 1 (each grain holds water, darker when wet).
- **#160 mud.** Do soil/mud and sand share the one saturation field? Decide before stage 1.
- **Ledger mode.** It goes NaN on viscous liquids. Fix it before the instability hunt's next stage (H1)?
