# Fire, oxygen and depth (#154): hand-over

Kept current as the work goes. Branch `steam-detail`. Robin, 4 Nov 2026: the world is effectively 3D for oxygen and
gases, and 2D for flow, pressure and containment.

## Model (to go in an ADR once it settles)

The world is a 3D box as deep as it is tall; the 2D sim decides flow, pressure and containment; gas amounts are per
column of that depth. Setting `air.depth_m` (0 = the world's height). `air.dilute_gas` chooses whether slice-sourced gas
is also diluted into the column (off: oxygen only).

## Findings

- Starvation: before, a 64 px oil pool had a core oxygen deficit of 0.955 (edge 0.852). The air's entrainment removed
  only heat, soot and steam; fuel and oxygen stayed, so a wide fire starved. Height did not fall with width, it stayed
  at 0.32 to 0.5 of Heskestad because the slice's heat release (about 27 kW) is about 45x below a round pool's.
- Oxygen scaled by depth (`dilute_gas = false`) removes the starvation and keeps look/steam in band (fog 0.07 against
  0.02 to 0.2). It lets a burning pool boil about 9x Babrauskas (air/pool-fire boiled 0.0406 against 0.0025 to 0.0046).
- Full dilution of all gases collapses look/steam fog to 0.0012: steam is diluted before it can condense. Wrong model.
- Sand heating: 23.5 K/s measured (heat-tool/sand-torch, 1.177 K per 0.05 s), not 50. Not a bug. The heat cell is 2 px
  (lib.rs:260 `h = 2s`), so a surface cell holds 4 pixels (about 18 J/K) behind a face of h*s: 450 W / 18 J/K = 25 K/s.
  The flux is applied exactly; the heated surface layer is 3 cm.

## Results with the cap (depth on, oxygen only, kbeta 3.5; /tmp/reg3.txt)

Width sweep, mean flame height against Heskestad for a round pool: oil-16 0.40 m (ratio 0.37), oil-64 0.38 m (0.12),
tar-16 0.12 m (0.11), tar-64 0.40 m (0.13); 1 and 4 px do not sustain a flame. O2 deficit at the core 0.04-0.06 (starvation
gone). Height does not rise with width: the slice's heat release (117-266 kW at 16-64 px) is far under the round pool's
1214 kW at 64 px, so heat release has to scale with width in 3D (D^2) while the slice gives D.
air/pool-fire boiled 0.0022 (band 0.0025-0.0046, just under), pool-fire-keeps-burning 0.0071 (band up to 0.0046, over),
look/fire-pool smoke 0.3232 (band 0.25, over), look/fire-spread width 0.33 (band 0.5-1.8, pre-existing red), look/steam
PASS (fog 0.0702), heat-fire/* PASS, fire-width/* PASS (no expectations yet).

## Results with plume entrainment (alpha 0.1, w = sqrt(g d); /tmp/reg4.txt)

air/pool-fire PASS (boiled 0.0035) but hottest_c max is still 1999.98 (the clamp: a defect, not a result);
pool-fire-keeps-burning PASS (0.0035); look/steam PASS (fog 0.106); heat-fire/* PASS; look/fire-pool WRONG (height mean
0.785 against 0.12-0.45, smoke 0.4679 against 0.25); look/fire-spread WRONG (width 0.27, pre-existing). Width sweep
height against Heskestad: oil-16 0.179 m (0.17), oil-64 0.936 m (0.31), tar-16 0.16 m (0.15), tar-64 2.2 m. O2 core
deficit rose to 0.38-0.58: entrainment replenishes less than the depth scaling did. Next in the plan: use the cell's upward
air velocity max(vel.y, 0) for w in air.wgsl instead of sqrt(g d), and compare.

## Done

- Depth model, `max` tool setting (1e7 W/m2, from memory: welding handbooks, Rykalin), viewer button.
- Babrauskas cap: `heat.burn_kbeta_per_m` (3.5 kerosene); pool burn and boil scaled by 1 - exp(-k beta D), D the run of
  same-effusivity cells in the surface row (heat.wgsl `pool_width`).

## Left

1. Depth entrainment, coordinator's design: each air column has an effective depth d from the source's size, growing at
   alpha w (alpha 0.1), capped at depth_m; ambient O2 in, heat, steam, soot out through the front and back faces at
   2 alpha w / d. Replaces the "fuel and O2 stay" exception at air.wgsl ~309. A stateless version: d = the width of the
   run of hot cells in the row (a round plume is as deep as it is wide), capped at depth_m. Not built.
2. Igniter: replace the 1e7 W/m2 override in look/fire-pool, look/fire-spread, fire-width/* with a case action.
3. Width-sweep expectations; Heskestad ratio per D including tar.
4. Soot radiation (air.wgsl ~357) thin slab vs thick flame emissivity, measured on look/fire-pool.
5. Buried hot source case action; restore warm-rises / warm-stays.
6. New cases (next worker): sealed cavity fire dies, cavity with a small opening burns slowly, sealed box mass
   conserved +-0.1% over 30 s, open-topped bucket, enclosed boil (fog share open against enclosed).
7. Smoke and fire pixels (gas.wgsl) fading slower when enclosed.

## #156: what sets the spread rate today

Fire spreads across a surface at a constant rate because every cell a flame touches gets the same flux
`flame_w_m2` (heat.wgsl:360, `qf`, 3e4 W/m2 times the share of faces the fire covers) and a burning cell then boils
fuel at the same `burn_rate` (heat.wgsl:422), whatever the fuel, the surface or the wind. The front moves one heat cell
each time a neighbour has absorbed enough to reach its boiling point, so its speed is set by that constant flux and
the cell's heat capacity, not by the flame's size, the fuel's flash point or the flame's tilt. The flame's contact
count `touch` (heat.wgsl:255) is the only thing that varies it. Realistic spread needs flux that depends on flame
height and distance, and a flash point.
