# World scale (pixel-game-4#218)

Branch `scale`. The viewer's scale dropdown (x1, x10, x100, x1000; `?scale=10`), the physics that read the pixel sorted
so each scale is right by its law, the case suite and the weapons run at x10 and x100, and what that means for a 500 m
tank battlefield.

## Hand-over

- Robin, 6 Nov (via the coordinator): x10 (15 cm) is the working scale; vehicles come next and build on it. x100 is
  numbers only. A separate spike builds panning, zoom and the big world: no camera here.
- Commits: a03e189 the dropdown; f6af678 the physics fixes and weapon scaling; b9f1154 `jp cases --froude`; 2fc4025
  this doc; e66a0b2 the wasm; 7f6d4f2 a viewer.js fix (start()'s local `scale`, the canvas zoom, shadowed the world
  scale it now reads, so every load threw; renamed `zoom`). Gate green at 2fc4025 (193 tests); viewer-check clean at
  x1, x10 and x100 on https://pixel-game-4.projects.localhost/b/scale/?scale=10. x1 is bit-for-bit against the branch base (bdc15a2) on the 144 GPU cases that are deterministic run to
  run; the other 44 differ between two runs of the same binary and keep their pass and fail.
- 6 Nov, merge of master (79 commits: world objects ADR 0096, compaction ADR 0102, debris and sparks on motion.js):
  1a44916. motion.js's `PX_M`, `GRAV_PX`, `V_REST_PX` are live bindings set by `setPixel(px)` from the Guns made for a
  view, so debris, sparks and dust fly in the scaled pixel. `at_scale` takes the object row (mass units k^3 exactly,
  length and arming k, fuze delay and self-destruct sqrt(k)) and the motor's `propellant_units` (k^3 in integers).
- Open: #228 oil under water never rises from x5 up (x2 and x3 pass); #220 the overlay's `PX_M` at high and ultra; the body face
  cap for vehicles (below).
- `source /tmp/bb-wait.sh` sets `k` (gpuwait's counter): never use `k` as a loop variable around it.

## Recommendation

- **Build the battlefield at x10.** The screen is 61.2 x 33.6 m; 8 screens across is 490 m, the 500 m between tanks.
  Everything a battlefield needs holds there by its law (table below): sand and gravel heaps keep their angle, a column
  of sand runs out as far, a dam break's front and a pool's level hold, a shell's crater keeps its pixels, and the
  tank-scale guns land on real weapons (120 mm APFSDS, 76 mm AP, 240 mm mortar). What fades does so as the physics
  says: cohesion (flour's heap 55 to 28 deg), soaking (water runs over sand), slow cooling (lava stays molten longer).
- **One scale, not two.** x100's pixel is 1.5 m: a tank is 5 by 2 pixels, its heaps squash under the softened
  stiffness, its shells bury themselves in rock, and its launcher is 32 t of TNT. Nothing on a 500 m field needs it.
  x1 stays for the close-up sandbox. If the game wants a wide strategic view, that is the camera spike's zoom over an
  x10 world, not a coarser physics.
- **The world 8 screens wide** costs 156 MB and about 8 times the work a tick as the solver is built today; if the grid
  and the dispatches follow what is awake, it costs what one screen costs now (below).

## Vehicles at x10

- **Body face speed cap**: `MAX_FACE_SPEED_M_S` 30 m/s (`live/bodies.rs:344`, `couple.wgsl:36`), "a fall of 45 m". At
  x10 that is 108 km/h for any point of a body. A tank's top speed (about 70 km/h) fits, a shell or a thrown wreck
  does not. It is a crash guard, not physics; the vehicle work should decide it, not this spike.
- **Viewer runaway guard**: bodies past 30 x k m/s pause the viewer (`viewer.js:886`), 300 m/s at x10, so the face cap
  binds first.
- **Sleep** is counted in pixels a second (`still_px_s` 2, `wake_px_s` 8): 0.3 and 1.2 m/s at x10. A vehicle creeping
  slower than 0.3 m/s over sleeping ground does not wake it by speed alone (the margin and contact wake still do).
- **A figure** is 3 x 12 px at x10 (1.8 m): the character controller builds and runs.
- **Mass**: a pixel of steel one pixel deep is 26 kg at x10 (3.4 L). A tank seen side on, about 7 x 2.5 m, is 47 x 17
  px, 800 pixels: 21 t of solid steel one pixel deep, against a real tank's 50 t. What depth a drawn body carries is
  the slab question (#215).

## The escalation story

The same scene at three scales tells the weapons' story by itself: the launcher is a 40 mm grenade at x1, a 240 mm
mortar at x10 and 32 t of TNT at x100; the rifle a 5.56 mm round, a 120 mm APFSDS rod, then a 4 t kinetic rod. The
crater is the same pixels each time. A game that escalates (infantry, then armour, then artillery) can switch the
scale between rounds (a restart) and keep every material honest, with the palette thinning as the pixel grows.

## Where scale meets #215 (Flatworld)

Every 3D-reckoned share already reads metres (blast slice, grain impact `p_slice`, lasers' s/d, the plume slice, the
air's `depth_m` = world height), so each goes with the scale. The Flatworld loss term should keep that rule: a world
depth W that is a length in pixels (or the world height), not a fixed metre count, and a loss time W / sqrt(g W),
which goes as sqrt(k) like everything else on Froude's clock. A fixed W in metres would be right at one scale and
wrong at the others. Not implemented here.

## What holds and what breaks at x10 and x100

Three runs of every GPU case, the same pixels each time: x1 on the branch base's binary (bdc15a2), then the fixed tree
at x10 and x100 (`jp cases --gpu --scale k`, 188 cases each). Run for its x1 seconds, a scaled case shows a third (x10)
or a tenth (x100) of the motion in pixels, because gravity-driven motion keeps its pace in metres; 62 cases flip at x10
and 70 at x100, mostly for that reason. So the battlefield cases ran a third time on Froude's clock (`jp cases --scale k
--froude`, b9f1154: seconds, actions and windows sqrt(k) times as long, spout rows and launches by the same law), where
a case that is scale-free must land on its x1 numbers. Records: `/tmp/scale-x{1-base,10,100,10f,100f}.jsonl`, looks in
`~/Movies/jelly-scale/cases-x{10,100}/` and `froude-x{10,100}/`.

| case | measure | x1 | x10 (Froude) | x100 (Froude) | verdict | law |
|---|---|---|---|---|---|---|
| granular/sand-repose | repose, deg | 30.4 | 35.3 | 35.0 | holds | friction angle is scale-free |
| rest/sand-heap | repose, deg | 30.3 | 29.9 | 27.7 | holds | as above |
| granular/gravel-repose | repose, deg | 36.7 | 32.9 | 32.7 | holds (0.2 deg under the 33 deg band) | as above |
| granular/column-collapse | runout, px | 65.7 | 61.1 | 45.8 | x10 holds; x100 falls short | runout is set by aspect and friction; x100 squashes (below) |
| granular/turf-heap-on-soil | speed after 10 s x1, px/s | 0.002 | 0.005 | 0.016 | x10 holds | turf has no cohesion on master, as soil |
| flour/heap | repose, deg | 55.0 | 28.3 | none (flowed off) | cohesion fades | c / (rho g L) falls as 1/k |
| liquid/dam-front | front at 0.3 s x1, px | 74.5 | 71.6 | 70.8 | holds | Froude: front speed 2 sqrt(g H) |
| rest/water-pool | level spread, speed | 0, 1e-6 | 0, 1e-6 | 0, 1e-6 | holds | hydrostatic |
| blast/level (charge in water) | level mean after, px | 45.0 | 45.4 | 45.0 | holds (x100 misses the mass band by 0.003) | Hopkinson-Cranz with Froude |
| impact/gravel-into-pool | gravel at last, px; splash top | 2.9; 147 | 3.0; 171 | 2.9; 151 | holds | Froude |
| granular/water-into-sand | liquid churn after 15 s x1 | 0.11 | 0.40 | 0.61 | soaking switches off | Darcy speed K is m/s: in pixels 1/k, against the flow's 1/sqrt(k) |
| granular/oil-into-sand | liquid churn | 0.06 | 0.38 | 0.55 | soaking switches off | as above |
| phase/lava-sets | basalt particles at last | 3780 | 3320 | 0 | x10 sets slowly; x100 stays molten | conduction time goes as L^2 = k^2, the flow's as sqrt(k) |
| thick/honey-slump 7.4 Pa s | front, px | 54.0 | 118.1 | 118.0 | runs much further | viscous gravity current: Reynolds number goes as k^1.5 |
| liquid/oil-rises | oil above water, px | 11.9 | -12.0 | -12.0 | **breaks**: never moves | not a scaling law; see below |

What the x1-seconds runs show on top (`/tmp/scale-x10.jsonl`): heat and phase cases (newton cooling, slabs, freeze-top,
ice-melts, sand-melts-to-glass, snow-melts-under-tool) change as conduction says, a pixel k^3 the heat to move through
k times the length; fire counts fall by k^2 to k^3 as intended (oil-burns 3544 to 349 fire pixels at x10) and the kg
burnt rises by about 90 against a pool of 1000 times the kg; steam fog and the air's boiling clear sooner; nitrogen on
water makes no ice. None of those is battlefield-critical; all go the way their law says.

Sleep (`still_px_s` 2, `wake_px_s` 8, both in pixels a second): GPU cases outside the flats run without it, so the
Froude table is not touched by it. In the flats cases at x10 (live path, sleep on) the turf heap sleeps less
(`asleep_soil` min 0.65 against 1.0) and pours look busier, because at x1 seconds everything moves fewer pixels a
second; on Froude's clock the thresholds would go as 1/sqrt(k) to keep the same pixels asleep. Not changed: it is the
first thing to check if a heap at x10 freezes or creeps.

Oil under water at x10 and x100: on Froude's clock (32 s and 100 s) and on x1's, not one pixel moves; at x1 it turns
over in 10 s. `settle/inversion` with settle on and off breaks the same way, so it is the solver, not sleep. On
Froude's clock it passes at x2 (3.8 px) and x3 (2.7 px) and freezes from x5 (-12.0, the same as x10), so it breaks
between 4.5 cm and 7.5 cm pixels. Logged as pixel-game-4#228; the battlefield has no oil at x1000 and little at x10, so it does not block the vehicle work.

### x100 squashes heaps

Every granular material is softened to E = 2 MPa (sand's comment in `data/materials.toml`: "a 4 m heap compresses 3 %").
A heap of 30 pixels is 4.5 m at x10 (3.5 % strain) and 45 m at x100 (about 35 %): x100's column collapses short and its
heaps sag because the softened ground is a sponge at that height. Real sand is 10 to 100 MPa. This is the one material
number that is right at x1 and x10 and wrong at x100; raising it there costs substeps (the elastic wave crosses a cell
per substep, `elastic_cfl` 1.0), so it belongs with any decision to use x100 for anything but numbers.

## Wetting, cohesion, surface tension and slumping

| effect | on master | x10 | x100 |
|---|---|---|---|
| cohesion (flour 689 Pa, snow 1 kPa, ice and basalt 10 kPa, glass 50 kPa) | `cohesion_pa` in the friction step, SI | fades as 1/k: flour 55 to 28 deg; snow's c/(rho g L) is 2.3 (still holds a face) | gone for flour and snow (0.2); basalt's 0.25 lets it heap at 40 deg, its friction |
| soil and turf cohesion | 0 Pa since #140 | nothing to fade | nothing to fade |
| wetting: pore pressure, submerged weight | `friction.wgsl` buoyancy on wet grains, Darcy flow by `permeability_m2` | water runs over sand before it soaks: soaking is a third as fast against the flow | effectively off, as Robin's call |
| wet sand's apparent cohesion | not on master (the wetting branch) | would fade as 1/k | gone |
| surface tension | no term on master; Bond number of a 1.5 cm water pixel is 31 already | off | off |
| slumping (repose, runout) | friction angle | holds | holds in angle; heaps squash (above) |

## Weapons at each scale

`crates/harness/examples/aabench_blast` in the `layers` scene (rock 0 to 40 px, packed soil 40 to 47, one round fired
down at x 200), high quality (pixel 0.0075 k m), at x1, x10 and x100; the launcher run 4, 12 and 30 s so the fuse
(1.5 s x sqrt(k)) goes off. Output in `/tmp/scale-bench/`, stills in `~/Movies/jelly-scale/{blast,strike}-x{1,10,100}/`.

| scale | round (`[[gun.at]]` label) | charge | blast tick | crater reach | in pixels | throw | substeps max |
|---|---|---|---|---|---|---|---|
| x1 | launcher, 40 mm grenade, 0.23 kg at 76 m/s | 32 g | 121 | 0.165 m | 22 | 7.2 m/s (calm) | 2 |
| x1 | | 500 g | 121 | 0.48 m | 64, the march ceiling | 7.2 | 2 |
| x1 | | 2 kg (slider max) | 121 | 0.48 m | 64 | 7.2 | 2 |
| x10 | 240 mm heavy mortar, 230 kg at 240 m/s | 32 kg | 316 | 1.84 m | 24.5 | 15 m/s (`HEAVE_MAX_M_S`) | 2 |
| x10 | | 500 kg | 316 | 3.79 m | 50.5, stopped by the rock | 15 | 2 |
| x10 | | 2 t (slider max) | 316 | 3.79 m | 50.5 | 15 | 2 |
| x100 | "32 t of TNT, past any bomb", 230 t at 760 m/s | 32 t | 936 | 4.1 m | 5.5, buried in rock | 15 | 2 |
| x100 | | 500 t | 936 | 10.5 m | 14 | 15 | 2 |
| x100 | | 2 kt (slider max) | 936 | 16.9 m | 22.5 | 15 | 2 |

| scale | rifle (label), x2 speed | pistol (label) | loose pixels made | debris speed max | substeps max |
|---|---|---|---|---|---|
| x1 | 4 g at 900 m/s; 1800 | 8 g at 360 m/s | 16; 44; 8 | 0.2 to 0.6 m/s | 2 |
| x10 | 120 mm APFSDS, 4 kg at 2850 m/s; 5690 | 76 mm tank gun AP, 8 kg at 1140 m/s | 56; 56; 56 | 0.6 m/s | 2 |
| x100 | kinetic rod, 4 t at 9000 m/s; 18000 | 800 mm railway gun, 8 t at 3600 m/s | 128; 76; 120 | 0.7 m/s | 2 |

What this says:

- **The speed ceiling never meets a round.** A strike is resolved in play (Poncelet depth, the struck pixels broken
  loose and handed to the solver at its calm speed), so the solver saw at most 0.7 m/s and 2 substeps at every speed up
  to 18 km/s. The ceiling (4.6 km/s at x10, default quality) and the viewer guard (2 km/s) bind only on matter: the
  fastest matter any weapon makes is the heave at 15 m/s and the hose at 28.8 m/s. The fastest round at x10 is
  whatever the overlay can draw; a 2850 m/s round crosses the 61 m screen in 21 ms, about one tick.
- **The largest charge is the slider's 2 kg x k^3** (2 t at x10). At default quality its crater is about 44 px, under
  the march ceiling `CRATER_MAX_PX` 64 (`blast.rs:25`, not loosened); at high quality the ceiling binds from about
  0.8 kg x k^3. The crater holds its pixels from x1 to x10 (22 to 24.5 px), as Hopkinson-Cranz and the strength-regime
  crater say.
- **x100 buries its shell.** Scaled by the laws, a shell's dynamic pressure rho v^2 goes as k while the ground's
  strength stays, so the 230 t round at 760 m/s goes through the soil and goes off deep in rock (5.5 px camouflet, the
  still shows the mark 25 px down). At x10 the mortar seats at the soil and rock boundary. That is Poncelet being
  right, and one more reason x100 is numbers only.
- **The throw is held to 15 m/s at x10 and x100** (`heave.rs:15` `HEAVE_MAX_M_S`, a game choice), where Froude would
  give 23 m/s at high quality and 45 at default. Left as it is: ejecta of a 32 kg charge at 15 m/s rise about 11 m
  (76 px at x10), close to what a mortar's plume does; Froude's 45 m/s would throw them 100 m. Gravity-regime craters
  throw relatively lower as they grow, which the fixed cap happens to follow.

## Scaling laws used

Every fix and every weapon row follows one of these, and each is exactly 1 at x1, so x1 keeps its numbers.

| law | what it says | where it is used |
|---|---|---|
| geometric | lengths go as k: the pixel, a diameter, a plume, a tube | `Settings.play_pixel_m`, `guns::at_scale` diameters, `VENT_M`, `CRACK_M` |
| Froude (gravity-driven flow) | speeds go as sqrt(k), times as sqrt(k), so a pour or a heap looks the same in pixels a second apart from the clock | tap rate (`live/pour.rs`), viewer `ROWS_PER_S`, muzzle speeds, fuses, motor burn and delay, gun rate |
| Hopkinson-Cranz (cube-root blast scaling) | a blast k times the size carries k^3 the charge | charge rows, the charge slider, propellant, fragment and casing mass |
| Gurney | fragment speed is set by charge to casing mass, not size | `frag_speed_m_s` unchanged |
| strength-regime crater | R = (3 share E / (2 pi sigma))^(1/3) (`blast.rs` `crater_radius_m`) | unchanged: with E as k^3 the crater goes as k, the same pixels |
| per-area and per-volume counts | a count per m^2 goes as 1/k^2, per kg burned in pixels as 1/k^3 | fire brush `light_per_m2`, `fire_px_kg` (`gpu/src/heat.rs`) |

What stays in cells (numerical, not physics): cfl, the 64-substep cap, `WALK`, sweep steps, loop ceilings, kernel
reaches, the viewer guard counted in cells a tick (200 x k m/s blowup, 30 x k m/s runaway).

Two numbers show which physics fades with size. With a pixel L = 0.015 k m:

- cohesion number c / (rho g L): sand's 0 Pa stays 0; soil and turf cohesion, basalt's 10 kPa and wet sand's
  apparent cohesion all fall as 1/k. A cohesive heap at x100 behaves as a dry one.
- Bond number rho g L^2 / sigma: water at x1 is 0.015^2 x 9810 / 0.072 = 31 already, so surface tension is a few
  per cent at x1 and nothing at x10. The engine has no surface-tension term on master, so nothing switches off.

## World width at each scale

The sandbox is 408 play pixels across at every scale (the same pixels, the same cost a tick).

| scale | play pixel | sandbox width | solver ceiling (h = 2 px, cfl 4, 64 substeps, 60 Hz) | viewer blowup guard |
|---|---|---|---|---|
| x1 | 1.5 cm | 6.12 m | 461 m/s | 200 m/s |
| x10 | 15 cm | 61.2 m | 4.6 km/s | 2 km/s |
| x100 | 1.5 m | 612 m | 46 km/s | 20 km/s |
| x1000 | 15 m | 6.12 km | 461 km/s | 200 km/s |

The ceiling is at default quality. High quality halves the pixel and so the ceiling (230 m/s at x1, the number in
viewer.js's comment at :882), ultra thirds it. The guard binds first at every scale and quality.

## Per-scale palette

Every material is correct at every scale: its numbers are SI and read the pixel's metres, nothing is fixed per scale
below the grid. What changes is which materials make sense in a pixel of 3.4 L (x10), 3.4 m^3 (x100) or 3400 m^3
(x1000). `viewer.js` `SCALE_DROPS` and `SCALE_ADDS`; slot keys are kept, a dropped place leaves its key empty.

| from | leaves | why |
|---|---|---|
| x10 | baked beans | a bean (about 1.5 cm) is under a pixel |
| x100 | honey, turf, mercury, liquid nitrogen, bromine, clerici solution, galinstan, flour, oobleck | turf's roots hold its top 10 cm; the rest come in containers, not hillsides |
| x1000 | oil, crude, tar, brine, salt, wood, steel, foam, molten glass, glass | a 15 m pixel is a building or a tree; only geology is left |
| x100 joins | basalt | lava's rubble, the landscape rock |

At x1 the palette is unchanged.

## Screen size at x10, and a world 8 screens wide

The screen is the sandbox: 408 x 224 play pixels (400 x 220 inside 4 px walls, `scene/src/scenes.rs:43,85-86`), drawn
on the 1225 x 672 canvas. At x10 that is **61.2 m x 33.6 m**; 8 screens across is 490 m, about the 500 m battlefield.

How the solver sizes itself today (static reading of `crates/gpu`, nothing run): the grid is one dense allocation over
the world's whole box, cells of 2 px (`gpu/src/lib.rs:231-257`), every buffer flat. About 131 four-byte words a cell,
526 B (core grid 39, pressure solve with multigrid 15, friction 21, viscosity 8, heat 21, air 27, sleep regions 0.5),
and 72 B a particle of capacity (`Part` 48 B, heat state 16, leavers 8). Every substep kernel dispatches over the
whole grid or the whole particle capacity; frozen cells and particles return early in the shader but are still
launched (`p2g.wgsl:42`, `g2p.wgsl:149`). Only the pressure solve skips work, on 16 x 16-cell tiles that hold matter
(`solve.rs:14,31-33`), and it still dispatches every tile. Sleep regions are 4 x 4 cells (`sleep.rs:12`).

| world (default quality, one world pixel a play pixel) | cells | grid | particles (bound: one a pixel) | total |
|---|---|---|---|---|
| one screen, today | 25.4 k | 13.4 MB | 6.6 MB | 20 MB |
| 8 screens wide, as the code allocates | 197 k | 104 MB | 53 MB | 156 MB |
| 8 wide, only the awake 1/8 allocated and dispatched | 25 k | 13 MB | 6.6 MB | 20 MB |
| 8 wide, awake 2/8 | 49 k | 26 MB | 13 MB | 39 MB |

High quality is 4x these (8 wide as coded: about 620 MB), ultra 9x (1.4 GB). The air's 18-word quantities buffer
alone reaches about 128 MB at 8 wide on ultra, the WebGPU default `maxStorageBufferBindingSize` (128 MiB); the device
asks for the adapter's limits (`kernels.rs:220`), a browser may give less. The band (matter thrown above the grid,
`band_screens` 20) depends only on the height, so width does not touch it. Dispatch counts fold past 65535 workgroups
(`kernels.rs:58-60`).

Time goes with the same counts: today's reference water pour is 4.8 ms of GPU a tick at 2 substeps against the 10 ms
budget (`tests/history/budget.jsonl`, `data/budget.toml`), so 8 screens as coded is roughly 8x the launched work, over
budget before anything moves. If the grid, the particle buffers and the dispatches followed the awake area, an 8-wide
world with one screen awake costs what one screen costs now, plus the asleep matter held somewhere cheap. For the big
world spike: the grid has to stop being one box over everything (tiles or a moving window), and the kernels have to
launch over awake tiles, not return early from asleep ones.

## Recordings

`~/Movies/jelly-scale/`: `cases-x1/`, `cases-x10/`, `cases-x100/` (the case looks and speed strips: pour, sand heap
and repose, column collapse, water into sand, turf, flour, lava, the blast in water, gravel into a pool, the dam front,
the water pool, snow), `froude-x10/` and `froude-x100/` (the same on Froude's clock), `blast-x{1,10,100}/` and
`strike-x{1,10,100}/` (before, 100, 300, 600 and 2000 ms after).

## Audit: what reads the pixel

Two read-only sweeps, 6 Nov (solver side; weapons and viewer side). Already SI and scale-correct: pressure and
viscosity (`dt/h^2`), heat conduction (`heat.wgsl` k A / d with A = h s), heat capacity (rho s^3 c), Darcy pore flow
(`permeability_m2`), cohesion (`cohesion_pa`), drag on a pixel-sized sphere, the band, the blast march (cost in
metres, reach goes as charge^(1/3)), Poncelet penetration, the fireball slice, `strike_wet`. Numerical, stays in
cells: cfl, the substep cap, `WALK`, sweep steps, loop ceilings, kernel reaches.

Physics held in pixels or at 1.5 cm (the fix list):

| where | what | at x10 / x100 today |
|---|---|---|
| `gpu/src/live/pour.rs:55` | tap 60 rows/s clamped to at least 60: 0.9 m/s at 1.5 cm | 9 m/s / 90 m/s |
| `gpu/src/live/pour.rs:94` | hose ceiling is 4 substeps of CFL: 28.8 m/s at 1.5 cm | 288 / 2880 m/s at full pressure |
| `data/settings.toml` `fire_px_kg` -> `heat.wgsl:447` | fire pixels per kg burned, counted in 1.5 cm pixels | 1000x / 1e6x too many (capped at 16) |
| `gpu/src/heat.rs:41` | fire brush 1500 per m2 = a third of the pixels at 1.5 cm | 34 / 3375 per pixel, at the 768 cap |
| `settings.toml` `still_px_s`, `wake_px_s` | sleep at 2 and 8 px/s | sleeps below 0.3 / 3 m/s |
| `gpu/src/live/bodies.rs:344`, `couple.wgsl:36` | body face speed cap 30 m/s | clamps a long fall |
| `play/src/blast.rs:35,41` | `VENT_M` 0.1 m, `CRACK_M` 0.02 m | one march step exceeds them |
| `play/src/impact.rs:91,93` | stress share radius 10 and 6 px | 1.5 m / 15 m |
| `public/viewer/debris.js:14`, `guns.js:34,43,161` | `PX_M = 0.015` in the overlay's flight | debris falls 10x / 100x too fast in pixels |
| `viewer.js` `ROWS_PER_S` | as the tap | |
| `character/src/controller.rs:76` | a 1.8 m figure under one pixel at 1.5 m | fails to build |

The solver ceiling: the matter cell is 2 px (`gpu/src/lib.rs:268`), so cfl 4 x 2 px x 64 x 60 is 30720 px/s: 461 m/s
at 1.5 cm, 4.6 km/s at x10, 46 km/s at x100 (viewer.js:882 says 230 m/s: right at high quality, where the cell is 1.5 cm; at default it is 3 cm). The viewer's
guard pauses at 200 m/s at x1, so the guard binds first.

Update, 6 Nov (pixel-game-4#243): the launcher and rpg rows are `unscaled` (Robin: rockets "way too big for 10x view", an RPG
is shoulder-mounted). They keep their real mass, length, charge and speed at every world scale, and the x10, x100 and
x1000 rows that described their law-scaled stand-ins (cruise missile, mortar, nuclear yields) are gone; the grenade and
the rifle still scale. The flying object's mask and the crater come from metres and the charge, so both use the real size.
