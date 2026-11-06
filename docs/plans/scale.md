# World scale (pixel-game-4#218)

Branch `scale`. Hand-over first; the write-up sections fill in as the runs land.

## Hand-over

- Done: the world-scale dropdown (`#scl` in `public/index.html`, `pickScale` in `viewer.js`, `?scale=10` in the URL),
  `Settings.play_pixel_m` so the quality still divides the play pixel at every scale, `jp_create_scaled`,
  `GpuView.create(.., play_pixel_m, ..)`, `jp cases --scale k`. The viewer's runaway guard is the same cells a tick at
  every scale (x1 unchanged).
- Next: the physics fixes ranked below, then the case suite and recordings at x10 and x100.
- Rule: x1 stays bit-for-bit (case hashes against master's binary), no band widened, no ceiling loosened.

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
at 1.5 cm, 4.6 km/s at x10, 46 km/s at x100 (viewer.js's comment says 230, counting the cell as a pixel). The viewer's
guard pauses at 200 m/s at x1, so the guard binds first.
