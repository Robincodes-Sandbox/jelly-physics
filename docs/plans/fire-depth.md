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

## Plume speed, the 2000 C, soot radiation (fire-worker-2, 4 Nov 2026)

Runs: /tmp/reg5.txt, reg6, reg7, /tmp/rad-before.txt, rad-after.txt; `python3 /tmp/sumfw.py <file> 6` for the sweep,
`/tmp/radsum.py` for air/pool-fire. Heskestad ratio below is mean height 6-14 s over 0.235 Q^0.4 - 1.02 D, Q = 0.039 kg/m2 s
x pi D^2 / 4 x 43 MJ/kg (no Babrauskas factor, as in reg4).

Step 1, w for the entrainment (air.wgsl `carry`; copy 0 of `vel` is current there, `carry` runs after `project`):

| run | w | oil-16 | oil-64 | tar-16 | tar-64 | O2 core | look/steam fog | steam-clears |
|---|---|---|---|---|---|---|---|---|
| reg4 | sqrt(g d) | 0.17 | 0.31 | 0.15 | 0.73 | 0.38-0.75 | 0.106 PASS | PASS |
| reg5 | max(v.y, 0), the cell's | 0.21 | 0.46 | 0.33 | 0.78 | 0.49-0.80 | 0.459 WRONG | never clears, WRONG |
| reg6 | run's mean of max(v.y, 0) + depth diffusion pi^2 D / d^2 | 0.22 | 0.46 | 0.20 | 0.94 | 0.40-0.90 | 0.451 WRONG | WRONG |
| reg7 | sqrt(g d), thick-flame soot (below) | 0.31 | 0.69 | 0.22 | 1.00 (box top) | 0.42-0.95 | 0.106 PASS | PASS |

The real plume speed leaves slow or still fog undiluted: as fog spreads across the box its hot run, so its column depth,
grows with it, and nothing thins it. In 3D a cloud spreading in x spreads in depth too; the slice keeps its concentration.
Kept sqrt(g d) (a flame's Froude velocity scale, which overstates a warm steam plume's by about sqrt(T / dT), 3x) until
the depth growth itself dilutes: rate (1/d) dd/dt along the flow, d from the run. Not built. The scan is now `hot_run`.

Step 2, what reaches 2000 C (a temporary print of the hottest air cell each 0.05 s, reg6): the air in the first row over
the pool, 1.95 to 2.85 s, while the 1e7 W/m2 tool is on. Its oxygen is all used (deficit 1.00, soot 3.5e-3 kg/m3): a
stoichiometric burn of the vapour the tool boils, adiabatic in one tick. With the tool gone the hottest cell is 1300-1640 C.
Two model defects behind it: (a) `combust` takes all of a cell's oxygen in a tick when fuel is plentiful, b = min(fuel x
burn dt, o2 / s); the eddy-dissipation form is burn dt x min(fuel, o2 / s) (Magnussen and Hjertager 1977). (b) Air's cp is
constant (1005), so a stoichiometric cell rises about 2900 K; with cp(T) (air 1.007 kJ/kg K at 300 K, 1.141 at 1000 K,
1.338 at 2000 K, Incropera table A.4, from memory; about linear, beta 1.9e-4 /K) it is about 2350 K; kerosene's adiabatic
flame is about 2000 K over ambient (from memory). (b) touches temp() in air.wgsl, air_temp in heat.wgsl, airview.wgsl and
air.rs's read-back. Neither built. Also seen: the oxygen deficit reaches 1.8-2.0 in the surface row: the used oxygen piles
up where the not-quite-divergence-free flow converges at the plume's base (more used than there was).

Soot radiation, air/pool-fire, new measure `flame_core_c` (mean air C in the middle third of the flame's width, its lowest
40 %, McCaffrey's continuous zone):

| | radiant fraction | core, K over ambient, 4-12 s | hottest 4-12 s | at the guard | clamped J |
|---|---|---|---|---|---|
| thin slab, a pixel (before) | 0.636 | 653 | 1330 | 1.95-2.85 s (7 samples) | 22843 |
| thick, (1 - exp(-2 kappa L)) s / L, L the column (after) | 0.285 | 999 | 2000 | 1.95-11.1 s (58 samples) | 31794 |

Kerosene pool fires radiate 0.3-0.4 of their heat (Koseki 1989, from memory); McCaffrey 1979 has 800-900 K on the
continuous flame's centreline. Thick is the physics and now nearly matches the radiant fraction; it puts the core 100-200 K
hot and the guard binds again, so (a) and (b) are next. reg7's other reds: pool-fire-keeps-burning boiled 0.0056 against
the Babrauskas band's 0.0046 (the hotter flame feeds the pool more), look/fire-pool height 0.90 and smoke 0.303 (band 0.25),
look/fire-spread width 0.30.

Eddy dissipation built (combust: b = burn dt x min(fuel, o2 / s), Magnussen and Hjertager 1977; /tmp/rad-edm.txt, reg8):
air/pool-fire radiant 0.309, core 1028 K over ambient, hottest after the tool 1908 C, guard only while the tool is on
(1.95-2.1 s, 4 samples, 10140 J clamped, from 31794). Sweep ratio oil-16 1.53 (46.6 kW), oil-64 0.79, tar-16 0.32,
tar-64 0.80; O2 core 0.37-0.58. look/fire-pool smoke back in band; height 0.92 WRONG; look/fire-spread width 0.21 WRONG.
New red: pool-fire-keeps-burning boiled 0.0241 against Babrauskas's 0.0046 (reg7 0.0056): fuel lingers unburned, the flame
covers more of the convecting pool (flame 0.256 m2) and heats it. Next: why the Babrauskas cap does not hold that pool's
boil (heat.wgsl `pool_width`, burn and boil scaled by 1 - exp(-k beta D)); then cp(T); core still 130-230 K over McCaffrey.
If judged worse, revert the two lines in `combust`.

## Why the Babrauskas cap did not hold the boil (fire-worker-3, 4 Nov 2026)

Diagnosis by tallying where air/pool-fire-keeps-burning's boil happened (a temporary category split in heat.wgsl,
/tmp/fw3-diag-b.log and the task outputs): of the 0.0241 kg boiled 5-12 s, about 0.020 was boiled by cells the cap had
already held that tick or that were outside the flame's footprint, boiled later from heat the cap left in the liquid.
The cap limited the boil to m'' but kept the heat it refused in the pool; the pool convects, carries that heat out from
under the flame and boils it there, uncapped. Babrauskas's m'' is already net of the fuel-rich core's absorption of the
flame's feedback (vapour blockage), so the heat past what the rate boils belongs in the gas.

Fix (heat.wgsl `hand_back`): when the cap binds, the heat past the boil goes to the air cell over the face, with the
vapour, and counts as heat to air (out[0]), so the balance holds. Eddy dissipation kept: the comparison showed the boil
was the cap's leak, not combustion.

| | before (reg8) | after (reg9) | band |
|---|---|---|---|
| keeps-burning boiled 5-12 s, kg | 0.0241 WRONG | 0.0032 PASS | 2.4e-4 to 4.6e-3 (Babrauskas) |
| keeps-burning flame at 12 s, m2 | 0.256 | 0.231 | |
| air/pool-fire boiled, kg | 0.0035 PASS | 0.0035 PASS | 0.0025 to 0.0046 |
| air/pool-fire balance_j | | -0.074 to 0 | |
| heat-fire/* | PASS | PASS | |

Known, not fixed: the cap test `(word >> 24u) > 0u` is also true for an escape word (ESCAPE = 0x80000000), so the cap is
loose for escaping vapour; about 0.0009 kg in keeps-burning.

## Igniter, look/fire-pool, width-sweep bands (fire-worker-3, in progress)

- Igniter built: case action `pilot = [x, y, width]` (px). Holds the air in its brush at `heat.pilot_c` = 900 C
  (McCaffrey 1979: continuous flame zone 800-900 K over ambient) through air.wgsl `absorb` (tool words 8-11, heat added
  tallied as the tool's), and puts the heat tool's high setting (1e6 W/m2, a propane torch) on the surface under it.
  look/fire-pool, look/fire-spread and fire-width/* use it; the 1e7 W/m2 `set` override is gone from all of them.
- look/fire-pool is now a centred 8 px (0.12 m) pool in a brick tray (Heskestad L 0.38 m, in the look band).
- Pilot run (/tmp/fw3-d1.txt, temporary case diag/pilot): the oil surface heats about 35 K/s under 1e6 W/m2 and reaches
  its 250 C boil at 7.6 s; a 3 s pilot never lights it (look/fire-pool and look/fire-spread show nothing at all, /tmp/fw3-p1.txt).
  Once boiling, it burns at the Babrauskas rate (boiled 2.4e-5 kg/s = 0.0134 kg/m2 s x 0.12 m x the 1.5 cm slice) and
  keeps burning after the pilot, but the flame is not seen (flame_m2 0 in all but one sample).
- Why that flame is not seen (/tmp/fw3-d2.txt, 7.8-11 s): it burns 1.0 kW (the Babrauskas boil x 43 MJ/kg), the air
  over it is 1250-1400 C, but the box holds only 8e-7 kg of soot (0.042 kg/kg of 2.4e-5 kg/s, about 0.8 s' residence).
  The air's gas is per column of the box's 0.9 m depth, so that soot is about 8e-6 kg/m3 there, 7e-6 kg/m2 through the
  depth: an opacity of 1 - exp(-8600 x 7e-6) = 0.06 against the 0.36 the drawing needs at that heat. The slice's pool
  is one pixel (1.5 cm) deep, so its column holds one pixel's worth of fuel and soot; a round 0.12 m pool's column holds
  8x that (D / pixel), which would be opacity 0.38, seen. The cause is the one in the findings above: in the slice heat
  release and soot scale with D, in 3D with D^2. Fix to build: a pool's sources into the air (vapour, and the heat that
  goes with it) scaled by min(D, depth) / pixel, D from heat.wgsl `pool_width`, with the scaled-in fuel tallied as the
  column's so the balances hold (a round plume is as deep as it is wide; Left 1's stateless version). Not built.
- Igniter hold lengthened to the boil: oil 10 s (250 C at 7.6 s), tar 16 s (400 C, about 14 s scaled); seconds and
  windows moved with it (fire-pool 12-20 s, fire-spread 12-28 s, oil sweep 12-22 s, tar 18-28 s). No band moved.
- fire-width/*: height bands from Heskestad (0.8-1.2 L for a round pool of the same width, Babrauskas Q; capped at the
  2.9 m of box over the pool); 1 px pools have none (L 0.03 m, one air cell).

## Done

- Depth model, `max` tool setting (1e7 W/m2, from memory: welding handbooks, Rykalin), viewer button.
- Thick-flame soot emissivity over the plume's depth; `flame_core_c` measure.
- Babrauskas cap: `heat.burn_kbeta_per_m` (3.5 kerosene); pool burn and boil scaled by 1 - exp(-k beta D), D the run of
  same-effusivity cells in the surface row (heat.wgsl `pool_width`).

## Left

1. Depth entrainment, coordinator's design: each air column has an effective depth d from the source's size, growing at
   alpha w (alpha 0.1), capped at depth_m; ambient O2 in, heat, steam, soot out through the front and back faces at
   2 alpha w / d. Replaces the "fuel and O2 stay" exception at air.wgsl ~309. A stateless version: d = the width of the
   run of hot cells in the row (a round plume is as deep as it is wide), capped at depth_m. Not built.
2. Igniter: replace the 1e7 W/m2 override in look/fire-pool, look/fire-spread, fire-width/* with a case action.
3. Width-sweep expectations: height in a Heskestad ratio band per D (Babrauskas Q), capped by the box's 3 m. reg8's
   exponent of height against width, 16 to 64 px: oil 0.27 (box-capped), tar 1.41; Heskestad's own over that range 0.75.
3a. look/fire-pool: keep the band (Robin 2026-10-08), change the scene to a centred pool 0.1-0.15 m wide (Heskestad about
   0.3-0.45 m); same for smoke and look/fire-spread (find what real physics gives, then fix scene or code).
3b. Then tools/gate.sh, viewer-check and layout-check on the branch viewer, fire stills to ~/Movies/jelly-steam/, the
   heat tool's max button.
4. Combustion's oxygen limit as eddy dissipation, then cp(T) of the air (above); the guard must not bind in air/pool-fire.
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

## Sol: checkpoint, 2026-11-04

Source step76fa3e9 and thermodynamics/face-transport/cache checkpointaee6cfd are pushed.
Closing at Robin's request, 2026-11-04.
Overall physics verdict remains WRONG. Left4 is incomplete; #167 and #168 must be resolved before Left5-7.

### Implemented

- Pool fuel/associated heat scales by max(1,min(pool_width,scene depth)/pixel). Slice depletion stays unchanged;
  exact integer off-slice source is tallied separately. Fuel balance closes exactly. ADR0092.
- Symmetric column gas/pool heat exchange stops rejected feedback returning multiplied after only one slice was
  removed. Gas-side stability bound uses the same factor. No raised ceiling. ADR0093.
- Air cp(T)=cp0(1+beta dT), beta1.6e-4 /K. Integrated NIST/JANAF dry-air enthalpy fit within1%; one inverse in
  solver, heat, view, pilot and native readback. Native reference-energy/inversion test passes. Guard stays2000 C.
- Fuel entrains with all other gases; surface flux samples the exposed face. Pressure transport uses the same
  nearest-neighbour face gradient and boundary divergence as the Poisson matrix. ADR0094.
- Width pilots are resolved on the heat grid: 1/4-px pools get8-px beams,16-px pools get16,64 keep24. Original
  chemistry fixtures and5..12 s windows retained. No existing source/appearance band widened.
- Plume width is cached at immutable pre-transport and post-burn phase boundaries, replacing repeated scans and
  removing the old combustion/radiation neighbour-read race. Two dispatches added; same buffers/loop bounds. ADR0095.

### Recorded before / after

Fresh baselinece3d81c and final series/expectations: docs/measurements/fire-depth.json. Heights m unless noted.

| case | before | after |
|---|---:|---:|
| air/pool-fire, slice boil5..12s, g |3.528|3.479; old chemistry/mass/energy laws PASS; new zero-guard law WRONG1.365MJ|
| air/pool-fire-keeps-burning, slice boil5..12s, g |3.227 PASS|3.191 PASS|
| heat-fire/fire-burns-out |PASS|PASS|
| heat-fire/oil-burns |PASS|PASS|
| heat-fire/lava-steams-water |PASS|PASS|
| heat-fire/deep-pool-holds-its-burn |PASS|PASS|
| heat-fire/steam-clears |PASS|PASS|
| fire-width/oil-1 |PASS (no height law)|PASS (no height law)|
| fire-width/oil-4 |0 WRONG|0 WRONG|
| fire-width/oil-16 |0 WRONG|1.792 WRONG [0.651,0.977]|
| fire-width/oil-64 |0.834 WRONG|3.052 WRONG [2.39,2.90]|
| fire-width/tar-1 |PASS (no height law)|PASS (no height law)|
| fire-width/tar-4 |0 WRONG|0 WRONG|
| fire-width/tar-16 |0 WRONG|2.025 WRONG [0.651,0.977]|
| fire-width/tar-64 |2.059 WRONG|3.036 WRONG [2.39,2.90]|
| look/fire-pool, mean height |0 WRONG|0.561 WRONG [0.12,0.45]; min flame0.0216m2, height span0.36m, smoke0.0345|
| look/fire-spread, max width |0.12 WRONG|0.21 WRONG [0.5,1.8]|
| look/steam, fog / clears |0.10595 /2.45s PASS|0.10536 /2.45s PASS|
| air/pilot-inert (new) |not present|912.1167 C WRONG [20,901]; fuel0, guard0|

Six heat-tool probes also ran (low/medium/high water, medium/high40s water, sand torch); recorded safety checks
pass. Native case frames exported by tools/fire-stills.py to public/viewer/fire-depth/ and copied to
~/Movies/jelly-steam/fire-depth-2026-11-04/. Pool/spread strips attached to #154. Gallery is part of the viewer build.

### Why the remaining bands stay WRONG

- #167: air::Scale still gives one slice of caloric mass and, with entrainment on, one slice of oxygen, while
  sources represent a deep column. Source ledger closes but the guard clips1.365MJ. cp(T) and symmetric feedback
  fix local errors, not that missing gas state. Need effective depth with consistent capacity, concentrations,
  oxygen and depth-growth dilution; full instant dilution previously erased steam. Move the model, not the guard.
- #168: an inert900 C pilot peaks at912.12 C with zero fuel and zero clamp. The face-operator mismatch is corrected,
  but the fixed pressure solve retains compressive error. Keep the901 C maximum-principle band; fix convergence.
- Four-pixel pools reach only197.45 C (oil) /273.96 C (tar), below their250/400 C boiling points. Extend the finite
  igniter until actual ignition is recorded before interpreting the height law; do not fit a height band to zero.
  Babrauskas is a large-pool correlation (D>=0.2m); these0.06m bands are explicitly extrapolated. Tar also borrows
  kerosene constants. Re-source the small-pool/fuel law after depth is correct, rather than widen these bands.
- Sixteen-pixel heights exceed Heskestad's0.814m prediction; fix #167 before changing the source-based height band.
- Sixty-four-pixel results3.052/3.036m nearly equal Heskestad's2.99m (NIST TN1926), but exceed the scene's2.9m
  ceiling band. Move the scene height/measurement datum to test a full flame above the pool; keep Heskestad's law.
- Small-pool mean height0.561m exceeds Robin's0.45m maximum. Keep that appearance target; correct column
  capacity/oxygen before considering a different scene. The pre-cache0.405m result was not retained: final immutable
  geometry snapshots remove an order-dependent neighbour read and measure0.561m.
- Spread needs #156's flux/flash-point model. Keep the0.5..1.8m target; a column-source change does not supply it.

### Verification and next

Full gate:148 passed,0 failed,2 existing ignored; fmt/native+wasm clippy green. Full single/GPU/threaded web build
complete. Every GPU run used gpuwait and a600s alarm. Histories restored after case runs. No loop, substep or
runaway ceiling loosened. Final lava budget: BUSY(load11.4,GPU83%), total4.54/10ms, air0.47/0.15ms,
heat0.18/0.12, view0.31/0.27 OVER. Pre-cache busy air0.74 ->0.47ms; timings are not a quiet verdict.
Inherited cell1 air-cost debt is #124; allocations unchanged.

Central viewer rebuilt fromaee6cfd with the mandated branch-viewers --build step. Generated branch notes refreshed
from this worktree. Gallery HTTP fetch verified:
https://pixel-game-4.projects.localhost/b/steam-detail/viewer/fire-depth/index.html
Final viewer-check was queued behind another worker: its waiting shell PID21739 contains the literal viewer-check
command and matches gpuwait itself (the known STATE.md trap); a separate worker gate also ran. My queued wrapper
was stopped without launching Chromium. Final viewer/layout checks remain PENDING, not PASS. Re-run each with
gpuwait +600s bound once the shared queue clears. Earlier pre-final checks do not verify this commit.
Stills refreshed in ~/Movies/jelly-steam/fire-depth-2026-11-04/ and attached to#154.

Next: #167, #168, then Left5 buried-source action/warm-rises/stays, Left6 containment cases, Left7 enclosed pixel
smoke/fire lifetimes, in that order. The default viewer still uses the separate fire-pixel path; the gallery shows
the air-combustion cases. No claim that default pixel flames acquired this depth model.
