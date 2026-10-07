# Snow (2026-10-06)

Robin: "look at snow, it's not acting realistically at all". Cases in `data/cases/7-snow.toml`.

## What it does today

- Poured from 0.8 m it spreads like dry sand: no repose angle forms, the front still runs at 7 s (73 to 98 px).
- A 16 x 32 px block (0.24 x 0.48 m) slumps to 12 px tall in 0.3 s. With c = 1 kPa it should stand: cut height
  H_c = (4 c / rho g) tan(45 + phi/2) = 2.8 m. `snow/column` is WRONG on that.
- Cohesion barely acts: c = 0 gives a run-out of 88 px, 1 kPa 82, and 100 kPa blows the block apart (front at the
  world edge). materials.toml is compiled in (`include_str!`): rebuild after editing it.
- It falls at free-fall speed, 3.9 m/s after 0.75 m. No air drag exists yet (brief 6.3).
- Not modelled: compaction (brief 5.4: 50 to 200 fresh, toward firn 550 to 830), soaking on water, melting.

## Cause found: the corner shear rows read air faces

`granular.rs` builds a shear row at every corner with a grain beside it. The row's rate sums all four faces,
including faces with matter on neither side. Those hold leftover velocity from the transfer and gravity: nothing
constrains them before friction (`invalidate_free_faces` runs after). A sticking row drags the grains toward that
leftover. That is why cohesion pulls the surface down, and large cohesion explodes.

Two fixes tried, full cases and report against the same baseline (HEAD 5d10bde):

| variant | snow block top at 3.8 s | gains | losses |
|---|---|---|---|
| A: no shear row at a corner touching air (traction-free surface) | 20.5 px | sand-on-water PASS (both), settle/gate PASS, sand-pour 0.05 aspect PASS | sand-pour 0.1 and 0.2: spires (aspect 0.94), grains still moving at the end; report 22 WRONG against 19 |
| B: rows keep the corner but leave air-only faces out of the rate | 31.5 px (stands) | rest/gravel-heap PASS, sand-pour 0.1 repose and aspect PASS | sand too stiff: column-collapse runout 46.5 (56 to 80), sand repose 36.8, gravel 42.4 |

B is the right reading of the rate for snow; for sand, the leftover face velocity was standing in for something
real (dilation or slip at the surface, which the rows do not model), so removing it makes cohesionless grains too
strong. Next: B, plus an explicit free-surface treatment for cohesionless grains (no tension at the surface: a
surface cell whose shear would pull it from the heap yields), judged on column-collapse and the sand pours.
Then air drag for airborne snow (flake fall speed 0.5 to 1.5 m/s, Locatelli and Hobbs 1974) and compaction.

## On the GPU (2026-10-07, ADR 0044)

The air faces were only part of it. Measured on the GPU path:

- **The projection never sees the friction.** On the CPU (a particle dump) the column's top is at -48 cm/s by
  0.05 s, for any density and friction on or off. That is free fall, and the base compacts. On the GPU it moves at
  0.32 m/s by 0.05 s and sinks steadily. The pressure is solved as for a liquid, and
  friction only holds what is left. Applying the warm start's kept impulses before the projection makes the column
  stand: 31.3 px, vmax 1e-6 m/s. But it shortens the sand collapse to 49 px. Not committed: the fix is a coupled
  solve.
- **The yield was a box** (|s|, |tau| <= b separately), up to sqrt 2 too strong. The disc brings sand to 31.8 deg
  and gravel to 40.1 (were 40.8, 47.8).
- **Variant A is right once floor and wall contacts keep their rows.** Without that exception, lone grains slide
  on the floor forever (front 118 px). Leaving air-only faces out of the rate (variant B) made no difference once
  surface corners have no row: no surviving row reads one.
- More sweeps change nothing (55 against 220 to 300). This is not convergence.
- A trap: `jp cases --dump` steps the CPU sim, even for a GPU case.
