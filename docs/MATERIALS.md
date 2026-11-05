# Materials: units, values, interactions

Status: written 2026-11-04 on master 3930c35 for tickets pixel-game-4#138 (mixtures) and #139 (the bible), after Robin:
"if you pour water on soil, that should turn into mud. So it's more of a mixture. So allow for mixtures as well. And all
with the correct units, so the correct behaviour. Start trying to think about all the ways that the materials can
interact. Log them all down."

This is the reference for what a material is, what the engine does with it, what the real thing does, and which
interactions exist. It is a ledger, not a design for one feature. Update it in the same commit as any change to
`data/materials.toml`, `data/settings.toml` or an interaction's status.

Sources of the engine's values: `data/materials.toml`, `data/settings.toml`, `crates/materials/src/lib.rs`, ADRs 0030,
0043, 0045, 0048, 0053, 0055, 0057, 0058, 0077, 0082, 0087, BRIEF parts 2, 5.1, 5.3, 5.4, 5.6, 5.7, 6 and 13. Materials
only on the branch `new-materials` (foam, bromine, Clerici solution, galinstan) are marked **(branch)**.

The real-world values below are standard handbook figures (CRC Handbook, Incropera, Perry, Das and soil-mechanics
texts, the sources named in the rows), given from knowledge and not re-fetched for this document. That is the same
standing BRIEF part 13 gives its own tables: check each before it becomes a band, and record the check beside the band.

## 1. Units and scale

### 1.1 The rule

Every value is SI: metres, kilograms, seconds, kelvin (Celsius in rows and the UI), pascals, joules; the unit is in the
key name (ADR 0003). Every value has a cited source in its row's `source`, or is a **named fudge**: a value changed from
reality on purpose, with the reason beside it. A value that is neither is a bug. Today the rows mark most heat values
"typical handbook values from memory, unchecked" (ADR 0045); that is a source gap to close, not a source.

Named fudges in use:

| fudge | where | reason |
|---|---|---|
| Young's modulus softened to 2e6 Pa for sand, gravel, soil, salt, turf, ice; 5e5 snow; 1.7e5 foam (branch) | `youngs_modulus_pa` | the explicit elastic wave sets the substep; 2e6 gives about 42 m/s (ADR 0009) |
| cohesion of ice 10 kPa | `ice` | stands in for sintering, unmeasured (ADR 0048) |
| `impact_pa` of every breakable | `impact_pa` | tuned for feel (ADR 0064) |
| viscosity below 0.01 Pa s not solved | `viscosity_min_pa_s` | the grid's own dissipation stands in (BRIEF 5.3) |
| the air is incompressible | air grid | steam's expansion is not carried (section 2.6, F1) |
| `absorption_per_m`, `colour_*` | look only | not physics |

### 1.2 Scale

| quantity | value | where set |
|---|---|---|
| pixel (play) | 0.015 m, a cube: slice depth is one pixel, 0.015 m | ADR 0015; `case/mod.rs:88`, `sandbox_bench.rs` |
| `pixel_size_m` in `data/settings.toml` | 0.1 m, the scale-spike default; callers override it to 0.015 | F15 |
| pixel volume | 3.375e-6 m3 (3.375 cm3) | s cubed |
| matter grid cell | 2 x 2 pixels, 0.03 m | BRIEF 5.1 |
| air grid cell | `air.cell` 2 matter cells, 4 x 4 pixels, 0.06 m; a one-pixel slab, so 54 cm3 | ADR 0052; `steam-detail` tries cell 1 |
| gravity | 9.81 m/s2 | `gravity_m_s2` |
| tick | 1/60 s; heat, salt, air and phase change run once a tick | `tick_hz` |
| matter substep | at most 1/120 s (`max_substep_s` 0.0084), at most 64; CFL 4 matter cells | ADR 0023, 0032 |
| rigid-body substep | 1/480 s (8 a tick) | `bodies.solver_iterations` |
| ambient | 20 C; convection 10 W/m2 K; radiation linearised each tick | ADR 0045 |
| heat tool range | -50 to 1200 C; this is also the heat pass's clamp | ADR 0048 |
| air guard | 2000 C | `air.max_c` |
| mass unit (salt, boiling) | the heaviest pixel / 2^24; counts are exact | ADR 0053 |

The world is one pixel thick, so a 2D number is a per-unit-depth number with the depth set to a pixel: a pixel's mass
is density times s^3, forces and areas per unit depth use s. Gravity-driven times go as sqrt(L / g): at 1.5 cm a
dam-break column falls in about 0.4 s, a pixel in free fall takes 55 ms. Heat and diffusion times go as L^2: a pixel's
conduction time d^2 rho c / k is 26 min for water. So the world is fast in gravity time and slow in heat time, which is
why the pairs need the contact law (ADR 0082) and the skin (ADR 0058).

Two scale consequences that decide design:

- **Strength scales badly down.** A yield stress tau_y holds a layer up to h = tau_y / (rho g sin theta). A pixel of
  water is 147 Pa of head. Mud with tau_y 100 Pa (the low end of 10 to 1000) stands 6 mm / sin theta thick: under a
  pixel on any slope. Only stiff mud (500 Pa and up) makes visible piles (section 4.3).
- **Capillary length** sqrt(sigma / (rho g)) is 2.7 mm for water, 1.9 mm for mercury, about 5 mm for oil on water: under
  a pixel in every case. Surface tension is correctly absent from the liquids. It is not absent from wicking in
  grains, where the pore (0.03 mm in fine sand) is what sets the rise, 0.3 to 0.5 m in fine sand, 20 to 30 pixels.

### 1.3 A pixel of each material

Mass of one pixel, density times 3.375e-6 m3, in grams. Mass counted in water pixels (wp) is the unit moisture and
solutes use.

| material | g | | material | g | | material | g |
|---|---|---|---|---|---|---|---|
| water | 3.375 | | rock | 8.78 | | lava | 9.11 |
| brine | 3.71 | | sand | 5.40 | | mercury | 45.7 |
| oil | 2.80 | | gravel | 6.08 | | steel | 26.5 |
| crude | 3.04 | | soil | 4.39 | | concrete | 8.10 |
| tar | 3.48 | | snow | 1.01 | | brick | 6.41 |
| honey | 4.79 | | ice | 3.10 | | wood | 1.69 |
| oobleck | 4.19 | | salt | 4.05 | | plaster | 3.71 |
| liquid nitrogen | 2.72 | | turf | 3.88 | | baked beans | 3.65 |
| bromine (branch) | 10.47 | | foam (branch) | 0.34 | | bean | 3.78 |
| Clerici (branch) | 14.34 | | galinstan (branch) | 21.7 | | packed sand | 5.74 |

Derived figures the rest of the document uses:

- Water pixel to steam at 100 C: 7.6 kJ of latent heat, 3.375 g of steam. At 0.598 kg/m3 that is 5.6 L, 1672 pixel
  volumes.
- A lava pixel at 1150 C holds 9.11 g x 1200 J/kg K x 1130 K = 12.4 kJ, enough to bring 11 water pixels to the boil
  (ADR 0058).
- One salt pixel saturates 3.3 water pixels (0.36 kg/kg of 3.375 g is 1.215 g).
- A snow pixel melts for 337 J; a water pixel at 20 C cooling to 0 C gives 283 J, so about 1.2 water pixels melt a
  snow pixel.
- A sand pixel at porosity 0.40 holds 0.40 wp at saturation; a soil pixel at 0.50 holds 0.50 wp.

## 2. Tables by family

Format: **engine** / *real*. A cell with `[Fn]` is more than about 2x off, or absent where the real thing has it; the
flags are listed with consequences in section 2.6. Real values are at 20 C unless a temperature is given. "-" means the
engine has no such key, "n/a" that the real thing has no such property.

### 2.1 Liquids

Keys: density kg/m3, viscosity Pa s, c_p J/kg K, k W/m K, expansion 1/K.

| material | density | viscosity | c_p | k | expansion | phase points and latent heats | other |
|---|---|---|---|---|---|---|---|
| water | 1000 / 998 | 0.001 / 0.001 | 4186 / 4182 | 0.60 / 0.598 | 4.5e-4 (20 to 80 C secant) / 2.07e-4 at 20 C, 6.4e-4 at 80 C | freezes 0 C, 334 kJ/kg / same; boils 100 C, 2257 kJ/kg / same | no 4 C density maximum; no surface tension (by design); solvent for salt |
| brine | 1100 / 1025 sea, 1197 saturated | 0.0012 / 0.0011 sea, 0.0019 saturated | 3990 / 3990 sea | 0.58 / 0.6 | 3.5e-4 / 2.6e-4 | none / sea water freezes -1.9 C, saturated -21 C [F11] | a fixed pourable row; salt dissolved into water is a separate carried concentration (ADR 0053) |
| oil (kerosene, diesel) | 830 / 800 to 850 | 0.003 / 0.0016 kerosene, 0.002 to 0.005 diesel | 2000 / 2000 | 0.15 / 0.13 | 7e-4 / 9e-4 | boils 250 C, 250 kJ/kg / distils 150 to 300 C, about 250 kJ/kg; **flash point 38 to 72 C (kerosene), autoignition about 210 C** [F2] | vapour only at the boil today |
| crude | 900 / 850 to 950 | 0.5 / 0.05 to 1 | 1900 / 1900 | 0.15 / 0.14 | 7e-4 / 6 to 9e-4 | boils 300 C, 300 kJ/kg / light ends below 350 C | as oil |
| lava (basalt melt) | 2700 / 2600 to 2700 | 300 at 1150 C, 1e6 at 800 C / 10 to 100 (pahoehoe up to 1000) at 1150 C, 1e6 at 800 C | 1200 / 1200 (1500 with latent heat) | 1.5 / 1.2 to 2 | 1e-4 / 1e-4 | **none** / solidus about 1000 C, liquidus about 1200 C, latent about 400 kJ/kg [F3] | cools slowly in air [F4] |
| tar (bitumen) | 1030 / 1010 to 1050 | 1e5 at 20 C, 9.2e5 at 0 C, 1.5 at 120 C / 1e5 to 1e8 at 20 C, 0.44 at 135 C | 1800 / 1800 | 0.17 / 0.17 | 6e-4 / 6e-4 | boils 400 C (pyrolysis), 500 kJ/kg / softening point 45 to 55 C, no sharp melt | one log-linear line, 6x too stiff at 60 C [F14] |
| honey | 1420 / 1395 to 1455 | 7.4 at 20 C, 73 at 0 C / 2 to 10 at 20 C, 0.24 at 50 C | 2400 / 2400 | 0.5 / 0.5 | 5e-4 / 4 to 5e-4 | none / caramelises 110 to 180 C; crystallises | miscible with water, viscosity falls steeply with water content [M03] |
| mercury | 13534 / 13534 | 0.0015 / 0.00152 | 140 / 139.5 | 8.3 / 8.3 | 1.81e-4 / 1.81e-4 | none / freezes -38.8 C, boils 357 C | emissivity 0.1; no beading (no surface tension) |
| oobleck | 1240 / 1240 (computed) | 3 at rest, 1e4 sheared above 5 /s / few Pa s, jams discontinuously | 2500 / mixed by mass | 0.4 / 0.4 | - | none | Cross step, exponent 4 (ADR 0077) |
| liquid nitrogen | 807 / 807 | 0.00016 / 0.00016 | 2040 / 2040 | 0.14 / 0.14 | - | boils -195.8 C, 199 kJ/kg / same; Leidenfrost film 150 W/m2 K | film coefficient replaces its half cell |
| baked beans (sauce) | 1080 / 1050 to 1100 | 2 / 1 to 10, shear-thinning | 3800 / 3800 | 0.55 / 0.55 | 4e-4 / - | none | carries bean pixels (ADR 0086) |
| bromine **(branch)** | 3102.8 / 3102.8 | 0.00097 / 0.00097 | 473.6 / 473.6 | 0.122 / 0.122 | 1.1e-3 / 1.1e-3 | none / boils 58.8 C, freezes -7.2 C; vapour pressure 0.23 bar at 20 C so it fumes [F9] | slightly soluble in water (about 35 g/L); reacts with most things [M20] |
| Clerici solution **(branch)** | 4250 / 4250 saturated, 5000 at 90 C | 0.003 / not found | 1200 / estimate | 0.5 / estimate | none set / negative (denser when warm) | none | miscible with water, dilutes toward 1000; very toxic |
| galinstan **(branch)** | 6440 / 6440 | 0.0024 / 0.0024 | 296 / 296 | 16.5 / 16.5 | none set / 1.0e-4 | none / melts -19 C | wets and embrittles aluminium; oxidises in air |

Notes on the engine side:

- Every liquid under 0.01 Pa s (water, brine, oil, mercury, nitrogen, bromine, Clerici, galinstan) takes the grid's
  numerical dissipation as its viscosity. That value has not been measured against the true one [F13].
- A thick liquid's viscosity follows its enthalpy between two points, log-linear, clamped, never below 1e-3 (ADR 0045);
  the shear factor of ADR 0077 multiplies it. Both are one code path for every liquid.
- Temperatures: lava spawns at 1150 C, nitrogen at -195.8 C, everything else at 20 C.

### 2.2 Grains and soils

Keys: bulk density kg/m3, friction angle phi, cohesion c, c_p, k.

| material | density | phi, deg | cohesion | c_p | k | E, Pa | phase points | impact_pa | other |
|---|---|---|---|---|---|---|---|---|---|
| sand | 1600 / 1400 to 1700 dry bulk (grain 2650) | 33 / 30 to 35 | 0 / 0 dry; 1 to 5 kPa peak damp | 830 / 740 to 830 | 0.3 / 0.15 to 0.25 dry, 2 to 3 saturated [F12] | 2e6 / 1e7 to 1e8 [F7] | none / quartz melts 1713 C, about 140 kJ/kg [F10] | 5e6 | permeability 8.4e-12 m2 / K 8.25e-5 m/s (Carsel and Parrish 1988); no grain size or porosity keys |
| gravel | 1800 / 1500 to 1800 | 40 / 38 to 42 | 0 / 0 | 840 / 840 | 0.5 / 0.4 to 0.6 | 2e6 / 1e7 and up [F7] | none | 10e6 | K 1e-2 to 1 m/s: drains at once |
| soil (dry loam) | 1300 / 1100 to 1600 | 30 / 28 to 35 | 0 / 0 dry; few kPa damp | 800 / 800 | 0.3 / 0.15 to 0.3 dry, 1 to 2 wet [F12] | 2e6 / 5e6 to 5e7 [F7] | none | 6e6 | moisture, mud, cracking absent |
| loose soil | 1200 / - | 32 / - | 0 / - | 800 | 0.3 | 2e6 | none | 5e6 | broken loam, impact debris |
| turf | 1150 / 1000 to 1300 | 36 / - | 0 broken; 5 to 30 kPa rooted / same | 1400 / - | 0.4 / - | 2e6 | none / burns | 30e6 | |
| snow (settled) | 300 / 200 to 400 | 38 / 30 to 45 | 1000 / 500 to 5000 | 2100 / 2100 | 0.2 / 0.1 to 0.5 | 5e5 / 1e6 to 3e7 [F7] | **spawns at 20 C; no melt** / melts 0 C, 334 kJ/kg [F5] | 1.5e6 | compaction to firn absent |
| ice | 917 / 917 | 30 / 30 to 35 | 10000 / tensile 0.7 to 3 MPa [F6] | 2100 / 2100 | 2.2 / 2.2 | 2e6 / 9e9 [F6] | melts 0 C, 334 kJ/kg / same; spawns at -5 C | 8e6 | freezing's 9 % expansion not modelled |
| salt | 1200 / 1150 to 1300 bulk | 32 / 30 to 35 | 0 / 0 | 880 / 880 | 0.5 / 0.5 | 2e6 | none / melts 801 C, boils 1465 C | 5e6 | soluble 0.36 kg/kg at 20 C / 0.358; D 1.5e-9 / 1.5e-9; grain 0.3 mm; crystal 2165 / 2165; solution density 998 + 750 x (fits CRC within 0.4 %) |
| bean | 1120 / 1100 to 1150 | 24 / guess | 0 | 3500 | 0.5 | 1e6 | none | - | two pixels held as one piece (ADR 0086) |
| foam **(branch)** | 100 / 20 to 200 (10:1 expansion) | 45 / - | 300 / yield stress of a stiff foam, from memory | 4186 / solution | 0.06 / estimate | 1.7e5 | none | 0.3e6 | no drainage, collapse or bubbles |

`permeability_m2` (every granular row, pixel-game-4#160 stage 0): a liquid in a grain-majority cell drains down at
k g rho / mu instead of the blob drag. Sand 8.4e-12; soil, turf, loose soil 2.9e-13 (loam K 2.89e-6 m/s, Carsel and
Parrish 1988); gravel, ice, basalt 1e-9 (gravel's K 1e-3 to 1 m/s, Freeze and Cherry 1979, from memory); snow 2e-9
(Calonne et al. 2012, from memory, unchecked); salt 2.7e-10 and bean 8e-8 (Kozeny-Carman from grain size and
porosity).

Grain density is not carried. A sand pixel is 1600 kg/m3 of bulk (a quartz grain is 2650 and the pore is air). Settling
through water uses the bulk figure, 1.7x slower than a bed of quartz grains would (a gap under 2x, so not flagged). Once
pores carry water the bulk figure must include it (section 4.2).

Pressure-hose profiles (#179, ADR0098): optional `median_grain_m`, `restitution` and `fines_fraction` on grains.
Sand0.4mm/0.3/1%, gravel8mm/0.4/0.5%, soil1mm/0.1/5%are MODEL profiles anchored in USDA/FHWA size/fines classes
and bead-splash experiments, not measured material-specific hose data. `median_grain_m` does not enable the
Ferguson/Church liquid-settling law. Nozzle rotations keep speed/KE; bounded contact cells conserve momentum and
spend only incoming KE. Fine parcels transfer exact scatter mass units into a separate mineral-dust air quantity,
settling as5um quartz by Stokes; deposits and outflow remain owned mass. Details, sources and before/after values:
`docs/plans/spray.md`. Moisture-dependent dust and bonded soil clods wait for material-state work.

### 2.3 Solids

Solids are anchored terrain pixels or rigid bodies. Their heat keys are read by nothing yet [F8].

| material | density | friction (mu) | restitution | c_p | k | emissivity | impact_pa | debris | real-world notes |
|---|---|---|---|---|---|---|---|---|---|
| rock (granite) | 2600 / 2600 to 2700 | 0.65 / 0.6 to 0.7 | 0.3 | 790 / 790 to 840 | 2.8 / 2.5 to 3.5 | 0.9 | 120e6 / compressive 100 to 250 MPa | gravel | melts 1215 C and up; thermal shock cracks it |
| wood (pine) | 500 / 400 to 600 | 0.4 / 0.3 to 0.5 | 0.3 | 1700 / 1700 | 0.12 / 0.12 across the grain | 0.9 | 25e6 | gravel | air-dry moisture 12 %; pyrolysis from about 300 C; piloted ignition 350 C |
| brick | 1900 / 1800 to 2000 | 0.6 | 0.2 | 840 / 840 | 0.7 / 0.6 to 1.0 | 0.9 | 40e6 | gravel | porous: absorbs 5 to 20 % water |
| plaster (gypsum) | 1100 / 1000 to 1200 | 0.6 | 0.1 | 1090 / 1090 | 0.4 / 0.4 to 0.5 | 0.9 | 4e6 / compressive 3 to 10 MPa | salt (white grains) | dehydrates 100 to 150 C (a fire barrier) |
| concrete | 2400 / 2300 to 2400 | 0.7 | 0.25 | 880 / 880 | 1.7 / 1.4 to 2.0 | 0.92 | 70e6 / compressive 20 to 40 MPa | gravel | spalls when trapped water boils |
| steel | 7850 / 7850 | 0.6 | 0.55 | 490 / 490 | 50 / 45 to 55 | 0.3 / polished 0.1 to 0.2, oxidised 0.7 to 0.8 | none | none | melts 1370 to 1510 C; rusts (hours to years) |
| packed sand, soil, gravel, sod | 1700, 1400, 1900, 1200 | 0.65 | 0.1 | 900 | 0.5 | 0.9 | 25, 30, 50, 35 MPa | their loose forms | ground at rest that breaks to its grain when struck (ADR 0064) |

### 2.4 Gases, air and fire

Gases are fields on the air grid, not pixels (ADR 0052). They are listed here so every species has its values in one
place. Settings are `data/settings.toml [air]` and `[heat]`.

| species or law | engine | real | note |
|---|---|---|---|
| air | 1.204 kg/m3, c_p 1005, O2 0.232 by mass | 1.204, 1005, 0.232 | ISA tables; incompressible but for combustion sources |
| steam | a mass field; shown as fog below 100 C at 150 m2/kg | 0.598 kg/m3 at 100 C, 1672 pixel volumes a water pixel | **volume not carried** [F1]; never condenses except as fog [F16] |
| fuel vapour | a mass field; combusts above 260 C with O2 | autoignition 210 C; lean limit about 1 % by volume; flash 38 to 72 C | no lean limit, no oxygen limit [F2] |
| combustion | 43 MJ/kg, O2 3.43 kg/kg, soot 0.042, water 1.29, burn 8 /s | kerosene LHV 43.1, 3.43, 0.042 (Tewarson), 1.29 | `burn_s` is a time constant, not measured |
| flame | 1.7e7 fire pixels per kg of fuel | 15 kg air a kg, about 60 m3 at 1000 C, so 1.8e7 | consistent |
| pool burning | 0.039 kg/m2 s | 0.035 to 0.05 (Babrauskas) | regression 2.8 mm/min |
| nitrogen gas | rides the steam slot as fog | 1.165 kg/m3 | look only (ADR 0077) |
| smoke (soot) | 1800 kg/m3 particles, kappa 1862 fv T | same | |
| wind, lapse rate | designed, none in `settings.toml` | | BRIEF 5.6, 6.3 |
| methane, hydrogen, other gas | none | | BRIEF 5.6 designed |

### 2.5 Special and missing rows

Rows the brief or an ADR names that do not exist yet. Each would be a row in `data/materials.toml` (ADR 0043).

| material | why wanted | family | key values |
|---|---|---|---|
| mud | pour water on soil (Robin, 4 Nov) | liquid, Bingham (section 4) | 1500 to 1900 kg/m3, tau_y 10 to 1000 Pa, plastic viscosity 0.1 to 10 Pa s |
| damp and wet sand, damp and wet soil | same | granular | density + theta x 1000, cohesion peak 1 to 5 kPa, then falling |
| basalt, obsidian | lava sets (#119) | granular (ADR 0082) | 2900 kg/m3 solid, solidus 1000 C, c 840, k 2 |
| glass, molten sand | sand melts (#135) | granular / liquid | quartz 1713 C, soda-lime glass softens about 700 to 850 C, 2500 kg/m3 |
| ash | wood and oil burn to it (BRIEF 5.4) | granular | 500 to 1000 kg/m3, phi 35 to 40, wind-borne |
| charcoal, coal | wood chars (BRIEF 5.6) | granular | 200 to 400 kg/m3 bulk, burns at the surface |
| gunpowder | BRIEF 2.3, 5.6 | granular, fuel | 900 to 1000 kg/m3, 3 MJ/kg, burns without air |
| clay | BRIEF 5.4 | granular | 1600 to 2000, phi 15 to 25, cohesion 10 to 50 kPa, K 1e-10 to 1e-8 m/s |
| firn | snow compaction (BRIEF 5.4) | granular | 550 to 830 kg/m3 |
| methane, hydrogen | BRIEF 5.6 | gas | 0.66 and 0.084 kg/m3; lighter than air |

### 2.6 Mismatches: engine more than about 2x off reality

| id | what | engine / real | likely consequence |
|---|---|---|---|
| F1 | steam volume | 1 water pixel boils into 3.375 g in an air cell of 54 cm3 (62.5 kg/m3), or 250 kg/m3 at `air.cell` 1; real steam is 0.598 kg/m3, so 100x and 420x too dense | fog far too thick and too slow to clear; an expansion that should push the air out does not; Robin 4 Nov: "way too dense and thick", "expands too much" (#125, #136). Mass is right and volume is wrong; the fix is a divergence source of 1672 pixel volumes a pixel boiled, ADR 0030's compressible-air amendment, or a thin and short-lived visual stand-in |
| F2 | fuel vapour | none until the boil: oil 250 C, crude 300 C, tar 400 C / flash point 38 to 72 C (kerosene), autoignition 210 C | a poured oil pool is inert until a flame or lava heats it past 250 C; no flash across a warm pool, no lean limit, no oxygen limit (ADR 0055 proposed; I found no evaporation or lean-limit key in `settings.toml`) |
| F3 | lava never solidifies (closed on `pockets`: sets to basalt at 1070 C, 400 kJ/kg, #161) | no `melt_c` or latent heat on lava; viscosity only / solidus 1000 C, latent 400 kJ/kg | lava stays a (very viscous) liquid forever, no basalt, no crust to build on or break through; branch `basalt #119` and ADR 0082's "Next" |
| F4 | lava cooling in air | surface crosses 800 C at 30 s (`heat/lava-crust` WRONG, 4.7 to 7 s band); under water 1104 C at 120 s before ADR 0082 / real crust forms in seconds, lava is dark in about a minute | glow persists for minutes. The contact law (ADR 0082) and vapour fix (ADR 0087) cured water contact (mean 144 C at 60 s in the draw scenario); air is still WRONG, awaiting the skin node (ADR 0045) |
| F5 | snow | spawns at 20 C, has no melt pair / snow is at or below 0 C and melts at 0 C | a snow pile at 20 C beside water at 20 C; hot things never melt it; ADR 0082 "Next" (snow to water, with 3.3x mass) |
| F6 | ice strength | cohesion 10 kPa, E 2e6 Pa / tensile 0.7 to 3 MPa (70 to 300x), E 9e9 (4500x) | a frozen pond is a heap of weak grains: it cannot bear loads or bridge a gap, breaks into crumbs instead of plates |
| F7 | grain and snow stiffness | E 2e6 (sand etc.), 5e5 (snow), 1.7e5 (foam) / 1e7 to 1e8, 1e6 to 3e7 | named fudge for the wave-speed limit: a 4 m heap compresses 3 %, real sand under 0.1 %; heaps settle slightly more than real |
| F8 | solid family carries no heat | c, k and emissivity are in the rows but nothing reads them (ADR 0082) / steel k 50, wood k 0.12 | wood cannot ignite from lava or a flame, steel cannot be heated or quenched, ground does not warm, stone does not crack; two of the `pairs/` cases cannot run. Steel's emissivity 0.3 against 0.7 to 0.8 oxidised matters only after this is fixed |
| F9 | bromine | stays liquid at 20 C / vapour pressure 0.23 bar, boils 58.8 C, fumes brown | none of the visible behaviour of the real liquid; it is a dense orange water until a vapour and a reaction exist |
| F10 | sand's melting point | 1713 C / the heat tool and lava top out at 1200 and 1150 C; the air guard is 2000 C | melting sand (#135) is unreachable by tool or lava unless the clamp rises or a flux row (soda ash, ash, lime) lowers it: soda-lime glass batch melts about 1400 to 1500 C, still above the tool. Needs a decision |
| F11 | salt and freezing | water freezes at 0 C whatever it holds / sea water -1.9 C, saturated brine -21 C | a salted pool freezes like fresh water; salt does not melt ice; no freezing mixture |
| F12 | moisture | grains are dry always; no porosity, permeability, damp cohesion, wet density or wet conductivity / damp sand c 1 to 5 kPa, saturated sand 2000 kg/m3 and k 2 to 3 W/m K (7 to 10x dry) | poured water runs past sand and soil; nothing soaks, stands damp, slumps wet or turns to mud (#138) |
| F13 | low-viscosity liquids | below 0.01 Pa s the grid's dissipation stands in / water 0.001 | effective viscosity unmeasured; thin liquids may be several times more or less viscous than their rows say |
| F14 | tar | one line, 1e5 Pa s at 20 C to 1.5 at 120 C / bitumen bends: 200 at 60 C | 6x too stiff at 60 C; warm tar flows late |
| F15 | scale default | `settings.toml` says 0.1 m, play and cases use 0.015 m / 6.7x | a caller that forgets to override gets slow-motion water (ADR 0015); bodies, heat and gpu read `settings.pixel_size_m` |
| F16 | steam and water in the air | no condensation, no humidity, no dew, no rain / condensation at the dew point, saturation 17.3 g/m3 at 20 C | steam lingers; cold surfaces and cold air never wet; the fog is a look |

Not flagged but worth a line: all `expansion_per_k` values are within 2x of reality except water's secant (2.2x at 20
C by design, ADR 0074); `conductivity_w_m_k` for dry grains is within 2x of dry values (0.3 against 0.15 to 0.25); ice's
9 % expansion on freezing is absent but energy is kept (ADR 0048); mercury, nitrogen, honey, oobleck, brine, sand,
gravel, rock, concrete and the brick density all match their sources.

## 3. Interactions

### 3.1 Principle

From ADR 0058: every interaction is one of three things. **State a particle carries** (enthalpy, dissolved salt, in time
moisture, volatiles, char). **Fluxes across contacts** (a carried quantity moves by its difference times a coefficient
from both sides' properties and the contact's age). **A material's own rules on its own state** (phase plateaus,
ignition, dissolving to saturation, setting, drying). A new interaction comes from a new property, not a pair table.
Pair data stays only where the physics is pairwise: solubility (a solute names its solvent) and wetting (a contact
angle against water).

### 3.2 Matter by matter

Classes: **Wa** water, **Br** brine, **Oi** oil and crude, **Vi** tar and honey, **La** lava, **Ln** liquid nitrogen,
**De** dense liquids (mercury, bromine, Clerici, galinstan), **Sa** sand and gravel, **So** soil, turf and loose soil,
**Sn** snow and ice, **Sl** salt, **Ro** rock, brick, concrete, plaster and steel, **Wo** wood, **Fo** foam **(branch)**.

Cell = status letter and the rule below that governs it. **D** done, **d** designed (BRIEF or ADR, not built), **-**
missing, **.** nothing worth modelling. A pair with several rules shows the one that matters most for play; the list
holds the rest.

| | Wa | Br | Oi | Vi | La | Ln | De | Sa | So | Sn | Sl | Ro | Wo |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| **Br** | D01 | | | | | | | | | | | | |
| **Oi** | D02 | D02 | | | | | | | | | | | |
| **Vi** | -03 | -03 | -03 | | | | | | | | | | |
| **La** | D04 | D04 | D04 | D04 | | | | | | | | | |
| **Ln** | D04 | D04 | D04 | D04 | D04 | | | | | | | | |
| **De** | D19 | D19 | D19 | D19 | D04 | -22 | | | | | | | |
| **Sa** | -06 | -06 | -15 | -16 | -11 | -22 | D19 | | | | | | |
| **So** | -07 | -07 | -15 | -16 | -11 | -22 | D19 | -17 | | | | | |
| **Sn** | -08 | -10 | D02 | . | -12 | -22 | D19 | . | . | | | | |
| **Sl** | D09 | -09 | . | . | -11 | . | D19 | -17 | -17 | -10 | | | |
| **Ro** | D18 | D18 | D18 | -24 | -14 | -22 | D18 | D18 | D18 | D18 | . | | |
| **Wo** | D18 | D18 | -23 | -24 | -14 | -22 | D18 | D18 | D18 | D18 | . | . | |
| **Fo** | -21 | -21 | -21 | . | -21 | -21 | D19 | . | . | . | . | . | . |

Diagonal (a material with itself) is the table's own laws: pressure, levelling, heaps at their angle, conduction. All
of it is done except same-material mixing between different temperatures, which is heat (H01).

Matter against the other four agents:

| | heat | fire | air | impact |
|---|---|---|---|---|
| Wa | D H01 H03 H04 | d F03 | D A03 (too dense, F1); d A07 | D I02 |
| Br | D H01 H04; - M10 | d F03 | D A03 | D I02 |
| Oi | D H01 H04; - H07 | D F01; d F02 | D A01 | D I02 |
| Vi | D H01 H04 (tar); - H09 | D F01 (tar vapour) | - | D I02, I03 |
| La | D H01; - H03 (sets, F3) | D ignites fuels (M04) | D glow | D I02 |
| Ln | D H04 | D puts out | D A04 (cold fog sinks) | - |
| De | D H01; - H04 (Hg, Br) | . | - A04 (bromine fumes) | D I02 |
| Sa | D H01; - H03 (glass, F10) | d F04 (smothers) | d A02 | D I01; - I04 |
| So | D H01; - H03 (bakes) | - F08 | d A02 | D I01; - I04 |
| Sn | D H01; - H03 (melts, F5) | . | d A02 | D I07 |
| Sl | D H01; - H03 (melts 801 C) | . | . | D I01 |
| Ro | - H10 | . | . | D I01, I05; - H06 |
| Wo | - H10, H09 | d F05 | . | D I01 |
| Fo | D H01 | d F04 | . | D I01 |

### 3.3 Rules

Each entry: what happens in reality, the law and figures, status. "ADR" gives where it is built or designed.

**Matter and matter**

**M01 Fresh water and brine layer, then mix by flow.** Brine sinks under fresh water by density (998 + 750 x kg/m3, x the
dissolved mass fraction). Molecular diffusion of salt is 1.5e-9 m2/s, h^2 / D = 40 h for a pixel, so only stirring mixes.
Status **D**: layering by the projection (ADR 0037); dissolved salt as a carried concentration (ADR 0053). The pourable
`brine` row has fixed density and does not blend; folding it into water plus salt is a later change (ADR 0053).

**M02 Immiscible liquids sort by density.** Oil (830) floats on water (1000) and brine; tar (1030) barely sinks in
water; mercury (13534) under all of them. Interfacial tension (oil on water about 0.04 N/m, capillary length 5 mm) is
under a pixel. Terminal slip uses Newton drag, Cd 0.44 (`slip_drag_coefficient`). Status **D** (ADR 0037, 0038, 0075).
Emulsions do not form.

**M03 Miscible liquids blend.** Honey in water (sinks as a thread and dissolves over minutes with stirring; honey is 17 %
water, 10 Pa s, and at 25 % water about 1 Pa s); Clerici in water (density falls toward 1000, linear in mass fraction,
Clerici's source says "diluting down to 1.0"); oil in crude (hydrocarbons are fully miscible; blend viscosity by the
Refutas rule, log of the viscosity blending index); tar in kerosene (cutback bitumen). Mechanism: a carried
concentration like salt's (section 4), with density and viscosity read from the concentration. Today each particle keeps
its identity, so a honey and water pour makes stripes that never merge. Status **-**.

**M04 A hot liquid against a cold one: contact heat transfer, boiling at the contact, quench.** Contact temperature
Ti = (e1 T1 + e2 T2) / (e1 + e2) for effusivities e = sqrt(k rho c) (lava 2205, water 1585, ice 2058, crude 506, oil 499,
snow 355 W s^0.5 / m2 K); the exchange starts large and falls as 1/sqrt(t). Above the cold side's boiling point a vapour
film forms (Leidenfrost, Bromley 1950: about 300 W/m2 K for water, 150 for nitrogen). Lava into water, crude, oil, ice;
liquid nitrogen into water or lava. Status **D**: the contact law (ADR 0082), the vapour that rises to the first cell
that can take it (ADR 0057, 0087), film boiling for nitrogen (ADR 0077). Not done: a film coefficient for water and
crude (ADR 0082 Rough), vapour explosions (F07).

**M05 Hot oil with water underneath: boilover.** Water (1000) sinks below oil (830), flashes to steam (1672 volumes) under
the oil, and throws it out burning; a grease fire's flare-up. ADR 0055 says it should come out of the general rules
without a special case. Status **d**; needs F1 fixed first or the steam has no volume to throw anything.

**M06 Sand and gravel with water: wetting, soaking, capillary rise, damp and saturated states.** Pore volume
n = 1 - rho_bulk / rho_grain: sand 0.40, gravel 0.32. Infiltration into dry ground follows Philip's i = S sqrt(t) + K t
with sorptivity S of order 0.2 to 1 cm/min^0.5 (1e-3 m/s^0.5, to check) and saturated conductivity K: gravel 1e-2 to 1
m/s, coarse sand 1e-3, fine sand 1e-4 to 1e-5. Darcy: q = -K grad(h), unsaturated K falls as saturation^3.5 (Brooks and
Corey). Capillary rise h = 2 sigma cos(theta) / (rho g r) is 0.3 to 0.5 m in fine sand (pore r 30 micrometres). Cohesion
from capillary bridges peaks at 3 to 10 % of pore volume, then falls to zero near saturation; damp sand stands a
vertical cut H_c = (4c / gamma) tan(45 + phi/2), 0.42 m for c 1 kPa, phi 33, gamma 17.7 kN/m3 (28 pixels). Saturated:
effective stress sigma' = sigma - u (Terzaghi), friction falls, slopes slide; undrained loading liquefies. Wet sand is
2000 kg/m3 and conducts 7 to 10x dry (F12). Status **-**; designed in BRIEF 5.4 "Moisture" and ADR 0030 stage 4. Settling
of grains through water (the suspended case) is **D** (ADR 0038).

**M07 Soil, turf and clay with water: mud.** The same as M06 with low K (loam 1e-7 to 1e-5 m/s, clay 1e-10 to 1e-8) and
high sorptivity, so water ponds and the top layer saturates; real mud forms by mixing (puddling, splash, footfall) as much
as by soaking. Saturated loam is about 1800 kg/m3 (1300 + 0.5 x 1000), inside the 1500 to 1900 of BRIEF 5.3. Above the
liquid limit (water content 30 to 60 % of dry mass for silty clays, which saturated loam reaches) it flows as a Bingham
fluid: tau = tau_y + mu_p gamma-dot, tau_y 10 to 1000 Pa, mu_p 0.1 to 10 Pa s. Drying cracks clay (shrinkage). Status **-**;
designed BRIEF 5.4 "Mud", 6.5 ("granular plus water | damp grain, mud | moisture uptake"). Section 4.

**M08 Snow and water: percolation, slush, melt.** Snow holds water against gravity at 3 to 7 % of its mass (irreducible
liquid content). Water at T above 0 C melts snow at c T / L = 4.186 x T / 334 kg per kg: 0.25 kg of snow per kg of water
at 20 C, 1 kg at 80 C. Slush is snow near saturation: weak, flows. Ice floats (917 against 1000) and freezes onto ice.
Status ice **D** (ADR 0048: phase/freeze-top, ice-floats, ice-melts PASS); snow melt, soaking and slush **-** (ADR 0082
Next; F5).

**M09 Salt in water: dissolving to saturation.** Shrinking grains: dm/dt = m0 x 12 D rho_w / (rho_c d0^2) f^(1/3) (c_s - c);
saturation 0.36 kg/kg at 20 C; one salt pixel saturates 3.3 water pixels; a pixel of table salt in fresh water lasts
45 s. Status **D** (ADR 0053; cases salt/layer-under-water and salt/grain-used-up PASS). Gap: `soluble_in = "water"` names
the water row only, so salt on the pourable `brine` row does not dissolve and brine does not saturate (-09 in the grid).
Salt also dissolves slightly endothermically (+66 kJ/kg), ignored.

**M10 Salt with ice and brine: freezing-point depression, freezing mixtures.** The freezing point falls with
concentration to the eutectic, -21.1 C at 23.3 % NaCl; sea water -1.9 C; boiling point rises 0.5 K per molal. Salt
scattered on ice melts it and the melt draws its latent heat from the ice, so the mixture cools toward -21 C. Rejected
brine as ice forms. Mechanism: `melt_c` as a function of the carried concentration. Status **-** (ADR 0053 Known gaps).

**M11 Lava, heat and sand, gravel, soil, salt.** Conduction: **D**. Real consequences: wet soil under lava steams (M06),
organic soil and turf burn, clay fires to a brick-like ceramic at 600 to 900 C, sand sinters and with a flux vitrifies
(F10), salt melts at 801 C and boils at 1465 C. Lava at 1150 C cannot melt pure quartz (1713 C) but fuses sand with
alkali or lime. Status heating **D**; transformations **-**; the melting work is #135 on branch `melting`.

**M12 Lava on snow and ice.** Ice melts at the contact about 2 mm/s at 1 s, slowing as 1/sqrt(t), and the melt flashes
to steam (Edwards 2015: an insulating steam and water layer slows it). Status ice **D** (ADR 0082 pairs/lava-on-ice,
80 px melted in 10 s); snow **-** (F5).

**M13 Lava cools and sets.** Basaltic melt crystallises between liquidus 1200 C and solidus 1000 C, latent about 400
kJ/kg; a crust forms as the surface radiates (Stefan-Boltzmann, eps 0.9) and under water in seconds; the interior stays
hot. Becomes basalt (2900 kg/m3, granular with cohesion; pillow lava under water). Mass count: lava 2700 to basalt
2900 changes pixel mass by 7 %. Status **D** on branch `pockets` (#161): lava sets at 1070 C, the crust base
measured in Hawaiian lava lakes, with 400 kJ/kg, to a granular `basalt` row at lava's 2700 kg/m3 (case
phase/lava-sets); crystallisation spread over the 1200 to 1000 C range and pillow shapes are not modelled. F4 open.

**M14 Lava and hot things on solid terrain: wood, rock, brick, concrete, steel.** Wood: dries (100 C plateau), pyrolyses
above 300 C, ignites with a pilot at 350 C, chars; a branch falls when its joint burns. Rock: melts above 1215 C (not
reached), cracks by thermal shock. Concrete: spalls as trapped water boils. Steel: conducts 50 W/m K, melts 1370 to 1510
C, quenched in water passes through film boiling (Leidenfrost) to nucleate boiling at about 300 C (Nukiyama 1934). Brick:
holds. Status **-**: solids are adiabatic (F8); `pairs/lava-on-wood` and `pairs/steel-quench` cannot run (ADR 0082).

**M15 Oil and fuel in grains: soaking, wicks, smothering.** A liquid enters pores with K proportional to 1/mu: oil
(0.003 Pa s) at a third of water's K, crude (0.5 Pa s) at 1/500. Residual oil saturation 10 to 20 % of pore volume stays
after drainage. Oil-soaked sand is a wick: it burns slowly and spreads fire; dry sand poured over a fire cuts oxygen and
heat, which is the smother of ADR 0055 (`look/fire-sand`, flame out within 3 s). Status soaking **-**; smother **d**.

**M16 Tar and honey with grains and solids.** Sand denser than tar sinks in it at Stokes speed v = 2 (rho_s - rho_f) g r^2
/ (9 mu), vanishing at 1e5 Pa s (sand caught in tar, Robin 7 Oct). Hot-mix asphalt is about 5 % bitumen by mass binding
95 % aggregate; cold it is a solid with cohesion. Honey and tar cling to surfaces (adhesion, wetting). Status sinking
**D** by viscosity (ADR 0046, 0047, cases tar-on-puddle); binding, coating and cling **-**.

**M17 Grains with grains.** Distinct grains keep their colour as they move (BRIEF 2.3, **D**). Mixed heaps take a mixture
friction angle and bulk density (gravel in sand fills voids: bulk 2000 or more); large grains rise through small
(Brazil-nut), small percolate down through large. Status **-** beyond the density sort the solver already gives.

**M18 Matter and bodies: buoyancy, pressure, drag, wave push.** Archimedes by the pressure integral on a body's boundary
(BRIEF 6.1); wood floats at its draft; steel floats on mercury; a body in sand feels frictional stress. Status **D** (ADR
0029, 0041, 0042; cases flats, floats). Resting bodies in sleeping water use hydrostatic pressure.

**M19 Dense liquids and flotation.** Anything lighter floats on mercury (13534), galinstan (6440), Clerici (4250), bromine
(3103): rock, brick, steel (7850 floats on mercury only), sand and gravel as bulk grains. Mercury and gravel float with
the underside at 10.2 px (Archimedes band PASS, ADR 0077). Status **D**. Real quartz grain (2650) floats in Clerici too, a
density-separation method; not distinct from the bulk-density result here.

**M20 Bromine chemistry.** Bromine adds across the double bonds of oils and kerosene (decolourises, forms HBr and heat),
oxidises wood and organic matter, corrodes steel, ignites aluminium and many powdered metals, dissolves 35 g/L in water
forming an orange acid. Its vapour (5.5 g/L, 5.5x air) pools. Status **-** (needs vapour and reaction rows; F9).

**M21 Foam.** Water drains from foam with a half-life of minutes (drainage under gravity, bubble coarsening, collapse);
oil and fuel destroy protein foam, fluorinated foams spread a film over fuel; foam over a fire cools, blocks vapour and
oxygen. Hosed on water it floats (100 against 1000). Status density **D** (branch cases 28-dense-foam); drainage,
collapse and fire suppression **-** (branch note: no drainage or collapse modelled).

**M22 Liquid nitrogen and cold.** Freezes moisture in grains and soil, embrittles steel and rubber (ductile-to-brittle
transition below about -50 C for mild steel), shatters frozen objects, makes ice from water by the cold fog (ADR 0077
liquid-nitrogen cases). In a sealed vessel its 694x expansion on boiling bursts it (F07). Status water **D**; others
**-**.

**M23 Porous and soluble terrain.** Brick takes up 5 to 20 % water by mass, wood swells to the fibre saturation point at
about 30 %, gypsum plaster softens and loses strength when wet (solubility 2 g/L), sugar and similar solids dissolve. The
world-pixel layer has a `moisture` channel from ADR 0043 that nothing writes. Status **-**.

**M24 Adhesion and surface films.** No surface tension (by design), so no beading, no meniscus, no sticking to walls;
tar, honey and mud cling to and coat surfaces. Status **-**; a wetting angle against water is the one pair datum
ADR 0058 allows.

**Heat**

**H01 Conduction.** q = k_eff (T_a - T_b) A / d with series half cells, capped at what would equalise the pair; the contact
law g = max(grid, h s e_a e_b / (e_a + e_b) / sqrt(pi t)) between two different bodies (ADR 0082). Status **D** (ADR 0045,
0082). Solids excepted (F8).

**H02 Convection and radiation to air.** h = h_air + eps sigma (T^2 + Ta^2)(T + Ta); h_air 10 W/m2 K; flame to a surface
about 3e4 W/m2. Status **D** (ADR 0045, 0052, 0054).

**H03 Melting and freezing.** An enthalpy curve with a plateau of width L: water and ice **D** (ADR 0048). Missing rows and
pairs: snow (F5), lava to basalt (F3), salt 801 C, sand to glass (F10), steel, rock, tar softening, honey, mercury
-38.8 C, galinstan -19 C, bromine -7.2 C, brine's depressed point (M10).

**H04 Boiling as a second plateau, vapour rising through liquid.** Water (100 C, 2257 kJ/kg), oil, crude, tar, nitrogen
**D** (ADR 0052, 0057, 0087). Missing: mercury 357 C, bromine 58.8 C, brine's raised point, honey. The boiling point does not
rise with depth (102.6 C at 1.1 m real; ADR 0057 Not done).

**H05 Thermal expansion and convection.** Liquids expand by `expansion_per_k` and warm liquid rises (ADR 0074, **D**).
Solids do not expand (steel 3.6e-5 /K volumetric: a 10 m girder 0.1 m per 300 K) and the 4 C density maximum of water is
absent. Status liquids **D**, solids **-**.

**H06 Thermal shock and freezing expansion.** Brittle solids crack when a surface changes faster than the interior (rock,
concrete, glass, ceramic); water freezing expands 9 % and splits confined rock (frost wedging, through the strength
check of ADR 0030). Status **-** (designed, ADR 0030 amendment; F8).

**H07 Evaporation below the boiling point.** Flux h_m (rho_v,sat - rho_v,air) with p_v from Clausius-Clapeyron; latent
heat leaves the surface. Dries wet ground (M06), makes humidity and fog over warm pools, makes a flash point arise from
the boiling point and latent heat, cools a wet surface. Status **-** (ADR 0055 rule 1 proposed).

**H08 Condensation.** Vapour condenses at its dew point or on cold surfaces, giving up latent heat: steam to water, fog
to rain, dew on cold metal; also BRIEF 5.6 "steam condenses back to water (liquid particles)". Status **-** (F16). The
vapour that rises through a liquid and condenses into cooler matter is **D** (ADR 0057, 0087).

**H09 Pyrolysis and char.** Wood above about 300 C gives vapour and char; charring advances 0.5 to 0.8 mm/min; tar and
bitumen give fuel vapour from about 400 C. Fuel vapour of oil, crude and tar **D** (as H04); wood and char **-**.

**H10 Solids carry heat.** The rows have c and k; the solver ignores them (ADR 0082 "Solids carry no heat"). Status **-**;
the largest single gap in the heat matrix (F8).

**H11 Sleeping heat.** BRIEF 5.7: heat keeps moving in sleeping regions on a slower clock, parity-tested. The GPU path has
no settle, so nothing is asleep there. Status **d**; the CPU does not carry heat (ADR 0035).

**H12 Heat tool and glow.** Warm or cool within -50 to 1200 C; black-body colour above the Draper point (525 C) from a
64-entry table. Status **D** (ADR 0045, 0048). Glow is drawn from cell means and lingers (F4).

**Fire**

**F01 Fuel vapour burns.** Gasification at q A / L_g, combustion in cells above 260 C with fuel and oxygen, min(fuel, O2 /
3.43, rate dt); 43 MJ/kg less radiation; soot 0.042, water 1.29 kg/kg; pool regression 2.8 mm/min; flame height
Heskestad L = 0.235 Q^(2/5) - 1.02 D. Status **D** (ADR 0052, 0054; pool fire within the Babrauskas band). Flame height
and spread cases `look/fire-pool`, `look/fire-spread` are WRONG (ADR 0055 Context).

**F02 What sustains and what stops a flame.** Lean limit about 1 % fuel by volume, limiting oxygen concentration 12 to
15 %, a temperature floor; premixed flash across a warm pool at 1 to 2 m/s above the flash point (1 to 10 cm/s below);
puffing at 1.5 / sqrt(D) Hz; turbulent mixing. Status **d** (ADR 0055, not built).

**F03 Water on fire.** Evaporation takes 2.26 MJ/kg, steam displaces oxygen (1672 volumes), the fuel surface cools below
its flash point; on hot oil it flares first (M05). Status **d** (ADR 0055; the cooling already comes from H04).

**F04 Smothering by sand and foam.** Covering the surface stops evaporation and takes heat. Status **d** (ADR 0055).

**F05 Wood burns, chars, burns through.** Dries at 100 C, pyrolyses, char burns at the surface; connectivity breaks and a
branch falls. Status **d** (BRIEF 5.6); needs H10.

**F06 Gunpowder and dusts.** Black powder carries its oxidiser, 3 MJ/kg, a large gas volume as a divergence source in the
air projection (Feldman 2003); dusts (flour, coal, ash with fuel) explode when suspended. Status **d** (BRIEF 5.6), no row.

**F07 Vapour explosions and bursting vessels.** Water flashing to steam against hot rock or lava (1672 volumes); liquid
nitrogen in a sealed vessel (694x); a boiling liquid expanding vapour explosion when a pressurised vessel fails. Needs
compressible air (ADR 0030 amendment) and the strength check. Status **d**, not built; today's incompressible air gives
a shove, "accepted" (BRIEF 5.6).

**F08 Fire spread over solids and turf.** Vegetation and wood ignite from a neighbour's flame by radiation and contact.
Status **-** (needs H10, F05).

**Air**

**A01 Buoyancy and plumes.** g (1 - T0 / T) from the cell's temperature; vorticity confinement 0.3. Status **D** (ADR 0052).

**A02 Wind drag and lift-off.** F = 1/2 rho_air Cd A |u| u on light grains, snow, ash; Bagnold threshold for surface
grains; drifts and dunes. No wind key exists. Status **d** (BRIEF 6.3).

**A03 Steam and fog.** Steam as a species, fog below 100 C at 150 m2/kg (ADR 0052). Status **D**, with F1 and F16.

**A04 Heavy and light gases.** Cold nitrogen fog sinks and rolls along the floor (ADR 0077, **D**); bromine vapour, carbon
dioxide, chlorine pool; methane, hydrogen rise. Status nitrogen **D**; others **-**.

**A05 Bubbles and gas in liquid.** Boiling vapour rises at 0.25 m/s (Harmathy) and condenses into cooler matter
(**D**, ADR 0057); free bubble particles, merging, release at the surface (BRIEF 5.6) **d**.

**A06 Compressible gas and pressure.** Ideal gas, steam in a sealed pocket pushes on walls (a steam engine's bands:
work out under the Carnot bound). Status **d** (ADR 0030 amendment), not built.

**A07 Humidity.** Saturation vapour pressure of water in air (17.3 g/m3 at 20 C). Status **-** (H07, H08).

**Impact**

**I01 Break by impact.** `impact_pa` is the energy a cubic metre takes to break or throw; a struck solid breaks into its
`debris` grain; a rifle round buries itself about 30 cm in packed sand. Status **D** (ADR 0064, 0066).

**I02 Splash and wave from a falling body.** Scales with impact in the solver. Status **D**.

**I03 Rate-dependent liquids.** Oobleck solidifies under a fast blow (Cross step, 3 Pa s to 1e4 Pa s above 5 /s). Status
**D** (ADR 0077; the 6 m/s crater is WRONG on both paths, ADR 0081 found the case pour to blame).

**I04 Wet grain under impact.** Wet sand packs hard and resists a footfall (dilatancy: dense sand must expand to shear,
drawing water in); loose saturated sand liquefies under a shock. Needs M06. Status **-**.

**I05 Ricochet and penetration.** Steel rounds ricochet or stop; ground absorbs. Status **D** (ADR 0064; `data/guns.toml`).

**I06 Blast shove.** Divergence source in the air projection pushes bodies and loose matter. Status **d** (BRIEF 5.6).

**I07 Brittle break of frozen things.** Ice `impact_pa` 8e6 against its low cohesion (F6) breaks into grains. Status **D** by
data.

**Erosion and transport**

**E01 Flow carries and drops grains.** Shields: motion starts at a dimensionless stress theta of about 0.05: for 0.2 mm sand
tau_c = 0.05 x 1650 x 9.81 x 0.0002 = 0.16 Pa, a flow of about 0.2 to 0.3 m/s; cohesive soils erode at the Partheniades
rate above a critical stress. Grains already in water are carried by the solver (**D**, ADR 0038); erosion of packed
ground by flow, channels cut by an overtopping lake, deposition where flow slows **-** (BRIEF 2.4, 5.8, 6.2).

**E02 Slope failure of wet banks.** Saturated banks fail at lower slopes (M06, M07). Status **-**.

**E03 Undermining and collapse.** A settled heap or overhang that is undercut wakes and slumps; a cut in cohesive soil
stands to H_c. Status **d** (ADR 0019 settle and wake; ADR 0030 stage 1 checks).

**E04 Wind erosion.** A02. Status **d**.

## 4. Mixtures

### 4.1 What a mixture is here

Two kinds exist and only one needs new state.

- **Suspension.** Separate particles of two materials in one cell (sand grains falling through water). Each particle
  keeps its identity and the solver's density per face does the rest. **Done** (ADR 0037, 0038). Nothing to add.
- **Carried composition.** One particle holds another substance inside it, as a quantity: salt dissolved in water (ADR
  0053), water in the pores of a grain, binder in sand, honey in water. The particle's properties are a function of its
  composition. This needs a per-particle quantity, exact mass bookkeeping, and rules for how it moves.

The machinery for the second kind exists. ADR 0053's particle state is four words: enthalpy; `w`, the units boiled away
or, for a grain, given up; `s`, the units of solute dissolved in it; `q`, heat units handed to it. Units are the heaviest
pixel / 2^24, so counts are exact in f32 and transfers are one atomic add matched by the same count taken. A donor that
runs out leaves the solver (`y = -1`), as a boiled-away or used-up grain does. The pass is `dissolve` in `heat.wgsl`,
after the hand-back, a fixed loop of five over the cell and its four neighbours, cost zero when nothing is soluble.
Density follows composition at the hand-back (`rise x s / (s + water)`). A phase change rewrites the particle's material
id, keeping mass and position, and scales its enthalpy by the density ratio (ADR 0048).

Salt-in-water uses `s` on a liquid carrier. A granular particle does not use `s` today. That is the slot for the water in
its pores: the same integer, the same units, the same atomic transfer, with the water particle as donor through its `w`
counter, as a boiling particle is.

### 4.2 Moisture in grains

Per grain particle: `s` = water units held. Saturation S = s / (n x pixel units), n the row's porosity (a new granular
key: sand 0.40, gravel 0.32, soil 0.50, turf 0.5, snow 0.67 with an irreducible share, salt 0.45, ash about 0.6).
Mass is exact because every unit that enters a grain leaves a water particle. The grain's effective properties:

| property | law | figure |
|---|---|---|
| bulk density | rho_dry + theta rho_w, theta = S n | sand 1600 to 2000, soil 1300 to 1800 |
| cohesion | c_peak x (S / S_p) exp(1 - S / S_p), then to 0 at S = 1; a named fudge for the shape | c_peak sand 1 kPa, soil 15 kPa, gravel 0.2 kPa; S_p about 0.1 to 0.2 |
| friction | tan phi (1 - r_u), r_u the pore-pressure ratio rising 0 to 1 over S 0.8 to 1 when drainage is slower than loading | saturated slopes slide |
| conductivity | between dry and saturated k by S (Johansen) | sand 0.3 to 2.5 |
| specific heat | mass-weighted with the water | sand 830 to 1400 |
| spawn temperature | the water's enthalpy joins the grain's | |

Transport on the once-a-tick pass, in integer units, by the same gather-faces-handback stencil as heat:

- **Soaking:** a dry grain beside water draws units at a rate from sorptivity, i = S sqrt(t), then Darcy.
- **Drainage:** downward flux K(S) = K_sat S^3.5 per face (gravity), to a free surface or a pool below.
- **Wicking:** sideways and upward flux from the suction gradient, up to the capillary rise (0.3 to 0.5 m for fine sand).
- **Mixing:** agitated contact between wet soil and water (splash, a pour landing, relative speed above a threshold) moves
  units at a rate set by the shear, the puddling that makes real mud.
- **Evaporation:** the top layer gives units to the air cell by H07, at 2.26 MJ/kg.

Conductivity and density feed back to the heat and pressure passes through the tables the hand-back already refreshes.

### 4.3 Mud

Mud is not a state of the soil grain, it is a different material: past the liquid limit the particle flows. Two parts.

**The liquid.** A `mud` liquid row with the shear factor of ADR 0077 running the other way (its sheared viscosity below
its rest viscosity, which the contract allows: `viscosity_sheared_pa_s` must be positive and at most 1e7, nothing
requires it above the rest value). A regularised Bingham fluid in Cross form, mu = mu_p + (mu_0 - mu_p) / (1 + gamma /
gamma_c): at high rate the stress is mu_0 gamma_c + mu_p gamma, so gamma_c = tau_y / mu_0.

| key | value | reason |
|---|---|---|
| `density_kg_m3` | 1700 | saturated loam 1800, silty mud 1500 to 1900 |
| `viscosity_pa_s` (rest, mu_0) | 1e6 | creep rate under a pixel of head (250 Pa) is 2.5e-4 /s; 1e4 would creep 0.025 /s and slump on its own; 1e6 is lava's cold value, inside the 1e7 contract and the stiff-face solver |
| `viscosity_sheared_pa_s` (mu_p) | 1 | plastic viscosity 0.1 to 10 |
| `shear_rate_critical_per_s` | tau_y / mu_0 = 5e-4 for tau_y 500 Pa | |
| `shear_exponent` | 1 | Bingham's knee; 2 sharpens it |
| tau_y | 500 Pa to start, varying by row (thin 100, stiff 2000) | at 1.5 cm a layer stands h = tau_y / (rho g sin theta): 500 Pa gives 11 px on a 10 degree slope, 100 Pa gives 2 px |

The yield stress must be real at this scale (section 1.2). A thin mud with 100 Pa spreads to a film under a pixel, which
is what real thin mud does. A viewer wanting mounds will need stiff mud (500 to 2000 Pa) or a larger pixel; neither
changes the rule.

**The switch.** A grain at S above S_mud (taken at saturation for soil, where the liquid limit and saturation coincide
at 0.4 to 0.5 of dry mass) rewrites its id to `mud`, as a phase change does, with its moisture units and mass kept, and
the reverse when S falls (drains or evaporates) back to damp soil, then to `dry mud` (a granular, cohesion 20 to 50
kPa, cracking later). Sand at S = 1 does not become mud (no fines); excess water over saturation makes a slurry, a
liquid of density up to 2000 and viscosity rising with solids fraction as (1 - phi / 0.6)^-2.5 (Krieger-Dougherty
form), whose rows are the same pattern with a different table.

### 4.4 What else the same mechanism covers

A carried quantity `s` moved by faces, with the donor leaving when empty:

| pair | carried quantity | host | what it gives |
|---|---|---|---|
| sand + water | water | sand | damp, wet, saturated sand; castles, slumps |
| gravel + water | water | gravel | drains at once: K 1e-2 |
| soil, turf, clay + water | water | grain, then mud | mud, cracked clay on drying |
| snow + water | liquid water | snow | slush; melt from heat |
| salt + water | salt | water (done) | brine, saturation, density |
| salt + damp grains | water into salt | salt | caking, then brine |
| ash + water | water | ash | paste (lye), cement-like set in time |
| oil, crude + sand, soil | oil | grain | stained ground, a wick that burns (M15) |
| tar + sand, gravel | tar as binder | grain | asphalt; stiff when cold |
| honey + water | sugar | water or honey | thinning, dilution, density |
| Clerici + water | solute | water | density falls with dilution |
| oil + crude | crude fraction | liquid | blended viscosity |
| wood, brick, plaster + water | water | world pixel `moisture` channel | wet wood will not burn; brick takes water |
| foam + water | water | foam | drainage and collapse |
| mercury, galinstan + metals | amalgam | liquid | outside the table (no aluminium) |

Not the same mechanism: chemical reactions that make a new substance (bromine, rust, combustion) take a reaction row
(ADR 0048 `[[reaction]]`); suspensions need none (4.1).

### 4.5 Build order for mud, cheapest first

Ceilings that must not move: ten storage buffers a stage (`Gpu::module` asserts it; the heat module and the viscosity
module are at ten; the friction module is already over its budget, 4.31 ms against 3.00 in `data/budget.toml`, STATE 4
Nov); the viscosity range up to 1e7 Pa s; heat allocation 0.1 ms a frame; the hot guard and the clamps; determinism per
device (integer sums). Each stage below states what it touches. Every stage carries its cases first and its budget row.

1. **Rows only.** Add `mud` (liquid), `wet sand` and `wet soil` (granular, cohesion and density from section 4.2 at one
   fixed saturation each) to `data/materials.toml`, with the contract as it stands. No code, no new buffer, no solver
   change: nothing moves a ceiling. Cases: mud slope stop h = tau_y / (rho g sin theta) within 10 %; wet sand cut stands
   to H_c within 20 %; mud slump height against the minislump law; mud at rest does not creep over 60 s. This also tests
   whether the stiff-face viscous solve holds a 1e6 Pa s liquid with a shear-thinning factor at 1.5 cm, which decides
   whether stage 3 is worth building. Poured with the existing tools.
2. **Buckets, by contact, in the existing pass.** Soaking as an id rewrite: a dry grain with water in its own or the four
   neighbouring cells (`dissolve`'s gather already sums wet cells) takes water units through `s` and moves to the next
   bucket row (dry, damp, wet, saturated) as S crosses a threshold; the water particle drains through `w` and leaves when
   empty. Friction and cohesion read per-id arrays the GPU already has, so `friction.wgsl` and `taken.rs` are untouched;
   the only new code is one more rewrite condition in the hand-back and a `porosity` key. Cost: a tile with no grain
   beside water pays nothing (skipped as dry tiles are). Mass exact by units. Cases: a pour on dry sand soaks in and the
   water volume equals the pore volume taken, to the unit; a damp sand column stands, a saturated one slumps (BRIEF 9).
3. **Drainage and wicking.** Moisture flux between grain cells by Darcy and suction, in the heat pass's gather, faces
   and hand-back stencil. Integer units, so mass stays exact; fluxes capped at equalising, as heat is. Cases: infiltration
   front against Philip's law; a wick rises to the capillary height in fine sand; a column drains to field capacity.
4. **Mud by mixing.** The switch of 4.3: saturated soil under shear or splash rewrites to `mud`; mud that drains returns
   to damp soil. Cases: water poured on soil makes a mud pool whose composition (water mass per soil mass) matches the
   units poured; a mud flow stops on a slope at the Bingham thickness.
5. **Evaporation and drying.** H07 for the top layer; cracked clay as a final bucket. Depends on ADR 0055 rule 1.
6. **Effective stress in the friction pass.** r_u from S and the drainage rate, so saturated slopes slide and loose
   saturated sand liquefies. This reads a state word in `friction.wgsl` and adds a buffer to a module that is over its
   budget, so it is last, behind a budget review. Stages 1 to 5 already give damp stands, saturated slumps and mud.

## 5. The ten most valuable missing interactions

Ranked by what shows in play against the work to build, each as one sentence.

1. **Water into soil and sand: soaking, damp sand, mud** (M06, M07, section 4): pour water on dirt and it turns into mud, which is Robin's ask and the largest hole in "pour things together".
2. **Lava sets to basalt, with a crust** (M13, F3): lava becomes rock you can stand on or break through, and cools in air, which closes the oldest WRONG in the lava cases.
3. **Steam with a believable volume, and condensation** (F1, F16, H08): a water pixel's 1672 volumes pushes air out, then rains back on cold surfaces, fixing the fog Robin called "way too dense" (#125, #136).
4. **Solids carry heat** (H10, F8): wood ignites from lava, steel heats and quenches, ground warms, and every row of the solid table becomes live.
5. **Snow and ice melt properly** (M08, M12, F5): snow spawns cold, melts with the 3.3x mass change, soaks water to slush, and lava on snow steams.
6. **Fire responds to water, sand, foam and oxygen** (F02, F03, F04, M21): extinguishing, smothering, starving and grease flare-ups, the play loop of fire, which ADR 0055 already specifies as general rules.
7. **Sand melts to glass; ground bakes** (M11, F10): sintering, glass and baked clay under lava (#135), with the decision on the 1200 C clamp.
8. **Erosion and sediment by flow** (E01, E02): a lake that overtops its rim cuts a channel, dams fail by piping, saturated banks slump.
9. **Explosions and pressure: gunpowder, steam, bursting vessels** (F06, F07, A06): a hot pan of water or a sealed pot of nitrogen goes off, which needs compressible air.
10. **Salt and ice, freezing-point depression** (M10, F11): salt melts ice and chills the mixture to -21 C, and brine stays liquid below 0 C, a cheap rule through the existing carried concentration.

Close behind: miscible blending (M03: honey into water, oil with crude), oil soaking into ground as a wick (M15), tar as
binder (M16), wood burning (F05), bromine fuming (F9, M20).

## 6. Open points

- Whether the pixel stays 1.5 cm decides which yield stresses show (section 1.2). Mud at 500 Pa is 11 px on a 10 degree
  slope; at 5 mm pixels it would be 33.
- F10 needs a call: raise the heat clamp above 1200 C, add a flux, or let sand melt under a special tool.
- F15: `settings.toml` should say 0.015 or the callers should stop overriding it.
- The brine row and salt: allow `soluble_in` to name a family or two rows, or fold brine into water plus salt (M01, M09).
- Real-world columns above are unfetched handbook knowledge. The first value to become a band should be checked at its
  source first.
