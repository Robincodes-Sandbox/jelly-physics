# 0077 Three liquids: viscosity that follows the shear rate, and film boiling

Status: accepted on the branch `liquids-three`, 2026-11-03 (ticket pixel-game-4#59). Extends ADR 0045 (viscosity
that follows temperature) and ADR 0057 (vaporising). Adds three rows: mercury, oobleck, liquid nitrogen, on shift+8,
shift+9 and shift+0 in the viewer.

## Context

The palette had every liquid between oil and tar on one law: a viscosity per particle, fixed or following its
enthalpy (ADR 0045), solved implicitly (ADR 0039, 0046, 0047). Three liquids asked for things it did not have:

- **Mercury** needs nothing new: 13,534 kg/m3 and 1.5 mPa s are a row. It is a test of the variable-density
  projection and the slip (ADR 0037, 0075) at a density ratio of 13.5, which no liquid had reached.
- **Oobleck** (cornflour and water, 55:45) thickens under shear. A law where viscosity depends on the flow itself.
- **Liquid nitrogen** boils on contact with anything in the box. In the real thing a film of vapour sits between it
  and what it touches (Leidenfrost), and that film, not the liquid's conductivity, sets how fast heat gets in.

## Decision

### One viscosity law, two factors

The viscosity a particle gathers into its cell is its temperature curve (ADR 0045) times a factor of its shear rate:

    mu = mu_T(h) * (1 + (r - 1) * s^m / (1 + s^m)),   s = gd / gd_c,   r = viscosity_sheared / viscosity

`gd` is the second invariant of the strain rate, sqrt(2 ux^2 + 2 vy^2 + (uy + vx)^2), the velocity gradient at the
particle taken from this substep's scattered faces, before any force: the same quadratic B-spline sums g2p uses for
APIC, over the faces a particle reached, a face no particle reached standing at the weighted mean of those that did,
so a free surface adds no shear (`rate_sums` in viscosity_mu.wgsl and transfer.rs). It is a Cross-type step: 1 at
rest, half way at the critical rate, r far past it. With r above 1 the liquid thickens under shear (oobleck); below 1
it would thin (paint, ketchup) with no new code. A row without the three keys (`viscosity_sheared_pa_s`,
`shear_rate_critical_per_s`, `shear_exponent`) has a factor of exactly 1, so every existing liquid is untouched on
both paths and every CPU hash stands.

- The exponent is an integer from 1 to 8, so the power is repeated multiplication on both paths (no `powf` on the
  CPU, ADR 0003's determinism). `s` is held to 1e3 before the power so s^m stays finite.
- The factor is bounded: the viscosity lies between mu_T and r mu_T. The contract caps the sheared viscosity at 1e7
  Pa s, where the GPU's coarse sums are sized (`viscosity.rs` includes it in `mu_max`).
- The rate is this substep's (it was first the gradient g2p left on the particle, a substep old; a jet at 6 m/s
  moves 3 px a substep, so it struck oobleck still at rest). It adds two 3 by 3 gathers per rated particle to the
  existing gather dispatch: no new pass, no new dispatch, nothing indirect. The viscosity phase of a 3 s oobleck pour
  (a temporary `jp budget` workload, the honey pour's shape) measured 0.42 to 0.47 ms a frame with it and 0.49 to
  0.52 with the lagged rate, on a busy machine: within the noise. The viscous solve is backward Euler and stable for
  any viscosity.

Oobleck: 1240 kg/m3, 3 Pa s at rest, 1e4 Pa s sheared, critical 5 /s, exponent 4. Real oobleck jams discontinuously
(Brown and Jaeger 2009) to something closer to a solid; 1e4 Pa s is where the GPU's stiff faces (ADR 0047) already
hold tar, so the jump stays inside what the solver is known to take. Exponent 4 is as sharp as reads well.

### Film boiling as the half cell

A liquid with `film_w_m2_k` meets every neighbour through its vapour film: its half cell of conduction is replaced by
the film's where that conducts better, so its row's conductivity is max(k, film h / 2). This is applied when the heat
rows are built (`Material::face_conductivity_w_m_k`, `heat.rs`), not in the shader: such a liquid spawns at its
boiling point and nothing in the box is colder, so it is always film boiling and the condition "at the boiling point"
is always true. Liquid nitrogen: k 0.14 W/m K, film 150 W/m2 K; at 1.5 cm pixels its face conducts as 1.1 W/m K, at
5 mm as 0.375.

### Nitrogen in the steam slot

`vapour = "nitrogen"` is a third species, carried by the air in the steam slot. What shows over a real pour of liquid
nitrogen is the room's moisture condensing in the cold, not the nitrogen, and the air draws steam as fog below 100 C,
so the fog is right for the look. The air's temperature does the rest: the nitrogen's surface convects with the air
cell over it, chilling it, and the air's buoyancy g (1 - T0 / T) sinks cold air, so the fog rolls along the floor.
`boiled_steam_kg` and `air_steam_kg` count nitrogen with steam. Visual over accuracy, and said so here.

## Results

(Measured 3 Nov 2026; `jp cases liquids-three/` and `--gpu`.)

| case | measure | band | CPU | GPU |
|---|---|---|---|---|
| mercury-floats-gravel | gravel underside, mean from 3 s | 9 .. 13 px | 10.2 | 10.5 |
| mercury-floats-gravel | gravel centre, mean from 3 s | 11 .. 16 px | 12.1 | 12.1 |
| oobleck-crater-slow (1 m/s) | oobleck left under the jet, min | 60 .. 120 | 68 | 87 |
| oobleck-crater-slow | the same at 3 s, recovered | 100 .. 125 | 119 | 118 |
| oobleck-crater-slow, control 3 Pa s | min | 0 .. 50 | 18 | 39 |
| oobleck-crater-fast (6 m/s) | min | 60 .. 120 | **8, WRONG** | **9, WRONG** |
| oobleck-crater-fast, control | min | 0 .. 50 | 0 | 0 |
| nitrogen-on-water | nitrogen gone (settles below 0.5) | 60 .. 240 s | - | 152 s |
| nitrogen-on-water | ice, max | 10 .. 80 px | - | 19 |

Mercury: the gravel floats with its underside on the 10.2 px level, as Archimedes says; 2 substeps, no instability at
a density ratio of 13.5. Oobleck at 1 m/s: the dent under the jet is a third to a half of the control's and fills back
in once the jet stops (3 Pa s at rest). Oobleck at 6 m/s is WRONG on both paths, and the rheology is not why. Taking
the rate from this substep moved it from 6 and 4 to 8 and 9. Oobleck made Newtonian at 1e4 Pa s (rest and sheared
alike) is dug nearly as far, 11 on the CPU and 26 on the GPU; the same with `matter.density_correction = 0` keeps 64
and 56. The overfill correction (ADR 0032) moves particles out of a cell the jet has packed whatever their viscosity,
so a stiff liquid is pushed aside as freely as water. The GPU's stiff faces (ADR 0047) weight the correction solve
too, which is why it does better than the CPU, but not enough. The fix belongs in the correction: hold a viscous
cell's particles against it, or weight the correction's faces by the viscous row as ADR 0047 does the pressure's, on
both paths; that is a solver change past this ADR. (ADR 0081 found otherwise: the case pour started its rows inside the pool.) Speeds stayed under 7 m/s, 2 substeps; nothing ran away.

Liquid nitrogen, 6 px on 2 px of water at 2.5 mm pixels: it boils off in 152 s, the water reaches 0 C by 60 s and
sits there, and ice starts at 240 s, mostly from the cold fog pooled over the water after the nitrogen has gone (19 px
by 360 s and still growing). The first version, 4 px of each, made no ice: the pool turned over to 0.14 C (no 4 C
maximum, ADR 0074) and about half the boiling came from the air. The fog is nitrogen in the steam slot, cold and
dense, so it stays in the box over the water; nothing in the engine condenses or removes steam except the box's open
edges, so it lingers like the steam in #61, for a different reason (cold air pools; #61's is hot water keeping the air
humid). Air speeds stay under 0.6 m/s and finite.

## CPU backport

- Mercury: both paths, no change.
- Oobleck: both paths. The CPU gathers its per-cell viscosity as a mass-weighted mean (`grid.rs`); for a row with the
  rate keys each particle's share is multiplied by `Material::rate_factor` of `Mac::scattered_rate`, the rate from the faces as scattered this substep. Same law, same
  numbers as the shader.
- Liquid nitrogen: the CPU carries no heat (ADR 0074's backport). There it is a thin liquid at 807 kg/m3 that floats
  on water and never boils or freezes anything. That is the sensible degradation; the row in `docs/backport.md` says
  so.

## Consequences

- Any liquid can now thin or thicken with shear from data alone.
- The p2g momentum sums are fixed point, 2^20 a unit in an i32: a cell's sum is the weights times (1 + d) v, so
  mercury (1 + d = 13.5) overflows past about 38 m/s. The hose's ceiling and the substep CFL keep it far below; noted
  in case a later tool throws mercury.
- Mercury has no surface tension (the engine has none), so it spreads flat rather than beading, and no reflectance:
  its silver is colour and deep colour with a high absorption. The lighting work (#56) can use it.
- Not modelled: mercury freezing at -38.8 C (liquid nitrogen poured on it only cools it), oobleck's water freezing,
  nitrogen on ground or the box's edge (adiabatic, ADR 0045, so a pool on bare terrain boils only from the air over it).
