# 0054 Flame radiation from soot

Status: proposed, 2026-10-08, on branch `reactions`. GPU path (ADR 0035). Amends ADR 0052.

## Context

Robin, 2026-10-08: fire, smoke and steam fill too much of the scene; make the gas physics more realistic. Most of the
excess came from radiation. ADR 0052 had the matter's open faces take radiation from a hotter air cell as if the air were a black body
at its own temperature. Air at 2000 C sends about 1.5 MW/m2 that way, against the 20 to 60 kW/m2 a real pool fire
feeds back to its fuel. The oil boiled four times too fast, the extra vapour kept the flame at the 2000 C guard,
and the plume filled the box. Separately, a fixed 35 % of combustion's heat was taken off as radiated (Tewarson's
radiant fraction), whatever the flame's soot or temperature.

## Decision

The gas radiates through its soot, and only through its soot: CO2 and water bands are left out, small at these path
lengths beside soot's continuum.

- Soot's Planck-mean absorption coefficient is kappa = 1862 fv T per m (Hubbard and Tien 1978, the TNF workshop's
  radiation model), fv the soot's volume fraction, its mass over its density, 1800 kg/m3 (Dobbins and Megaridis 1987).
  Both are settings, `[air] soot_kappa_m_k` and `soot_density_kg_m3`.
- **Onto the matter** (heat.wgsl, open faces): the air cell's emissivity over its own side L is eps_g = 1 - exp(-kappa L).
  A face takes eps_s sigma (Ta^4 - Ts^4) from the surroundings as before, plus eps_s eps_g sigma (Tg^4 - Ta^4) from the
  gas, the gas giving up what the face takes. Clear hot air sends nothing; sooty flame sends most of a black body's.
  One cell's path is the nearest gas only, a lower bound on what a deep flame sends.
- **Away from the box** (air.wgsl `combust`): each cell loses through the box's two faces, a pixel apart,
  2 side^2 (1 - exp(-2 kappa s)) sigma (Tg^4 - Ta^4) a second, which is 4 kappa sigma (Tg^4 - Ta^4) a unit volume
  while thin. Whole heat units, at most a quarter of the cell's heat above the ambient a tick, tallied (`T_RADIATED`,
  `air_radiated_j`). The fixed 35 % is gone; combustion releases its whole heat, and the radiant fraction is measured
  (`radiant_fraction`).

## Measured

`air/pool-fire` (oil 0.9 m wide, lit for 3 s at 1.5 cm), before and after:

| | before | after |
|---|---|---|
| fuel boiled, 5 to 12 s (the flame alone) | 1.56e-2 kg | 3.6e-3 kg |
| burning rate a unit of pool | 0.16 kg/m2 s | 0.038 kg/m2 s |
| hottest air after the tool | 1820 to 1860 C | 1300 to 1320 C |
| radiant fraction | 0.35, fixed | 0.62 |

Babrauskas gives kerosene pools m''inf 0.039 kg/m2 s, k beta 3.5 /m: 0.0373 for D = 0.9 m. The case now carries that as a
band (within the correlation's 30 %). McCaffrey's continuous flame region is about 900 C mean with peaks past 1200 C, so
1300 C as the hottest cell is plausible.

## Known gaps

- The radiant fraction, 0.62, is above the 0.3 to 0.4 of real sooty pool fires. The box is a pixel deep, so a cell's
  soot radiates through 1.5 cm, while its heat release is that of a flame whose vapour burns too slowly: only about
  55 % of what boils once the tool is gone burns before it cools past ignition or leaves (`burn_s` 8 a second is a time constant, not
  measured). Faster mixing-limited burning would raise the heat release and lower the fraction; not yet done.
- The view still draws soot and fog by their own extinction; a flame's glow is drawn from temperature, not from what
  it radiates.

## The look harness

Robin, 2026-10-08: more harnesses for how fire, smoke, steam and heat look and spread, appeal over accuracy. The cases
now see the air as the viewer draws it: `crates/harness/src/case/air_look.rs` mirrors `airview.wgsl` (a test holds the
constants together), paints the air over every case picture, and gives measures: `flame_m2`, `flame_height_m`,
`flame_width_m`, `flame_top_m`, `smoke_share`, `fog_share`, `warm_air_m2`, `warm_air_top_m`. Look targets are in
`data/cases/17-look-air.toml`, kind `look`. First reading: the steam passes; the fire is a straight column of 1100 C
sooty air three cells wide from the pool to the top of the box, without flicker, and lit at one end it doesn't spread
and goes out at 15 s.

## CPU backport

None: the CPU path has no heat (ADR 0035). Once it does, both parts are local per cell and port as written; totals
exact in heat units. Row in `docs/backport.md`.
