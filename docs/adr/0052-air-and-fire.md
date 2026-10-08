# 0052 The air, and fire, smoke and steam on it

Status: proposed, 2026-10-08, on branch `reactions`. GPU path (ADR 0035). ADR 0048 stage E, and the air grid ADR 0030
planned.

## Context

Robin, 2026-10-08: fire, smoke and steam first, "to get all this running as a truly interactive sandbox". Until now
the air was a boundary condition: an open face lost heat to 20 C by convection and radiation (ADR 0045), and nothing
the matter gave off had anywhere to go. Fire needs somewhere for fuel vapour to mix with oxygen and burn, for the heat
to rise and draw air in, and for soot and steam to be carried and seen.

## Decision

**A coarse air grid over the matter**, C x C matter cells an air cell (`air.cell`, 2: 4 px at 1.5 cm), run once a
tick at the end of the heat pass (`air.rs`, `shaders/air.wgsl`). Stable fluids (Stam 1999) on a collocated grid:

- Velocity in two copies. Buoyancy g (1 - T0 / T) from the cell's temperature; vorticity confinement (Fedkiw, Stam
  and Jensen 2001, `air.confinement` 0.3) so plumes curl instead of smearing; semi-Lagrangian advection; central
  divergence.
- Pressure by Jacobi, a fixed even count (`air.sweeps` 24), warm-started from the last tick. The sides and top are
  open, p = 0; the floor and blocked cells are walls. Then the projection.
- The speed is capped at the advection's Courant limit, 0.25 x 4 substeps x the cell side a tick (3.6 m/s at 1.5 cm,
  60 Hz); the cap follows the tick.

**Quantities in integers, each zero at the ambient**: heat above the ambient (heat.wgsl's heat units), fuel vapour,
the oxygen deficit, soot and steam, in mass units of an air cell's mass / 1e5. The deficit, not the oxygen, because
donor-cell transport of a field that is not zero outside leaks it at an imperfectly divergence-free velocity: a still
box lost 6 % of its oxygen in a few seconds before the change.

- Transport is donor-cell, four substeps a tick at Courant 0.25 or less. Each face moves floor(q k) from the donor,
  read identically from both sides, so conservation is exact in the integers. Past the open sides and top the air
  holds none.
- A cell is blocked only when all its matter cells hold matter, so the air beside a surface, where the matter puts its
  vapour and heat, is always open. A blocked cell hands what it holds to its first open neighbour (above, left, right,
  below) in the next carry, so matter flowing over air cannot freeze a pocket of hot gas in place.

**The matter feeds it through heat.wgsl's open faces.** Convection is now with the air cell's own temperature, both
ways. Radiation goes to the surroundings at the ambient, and comes back from the air cell where that is hotter (a
flame heats what is under it). Each part is rounded to whole heat units, and the air receives exactly what the cell
gave up, through an inbox the air takes in first each tick. The pass's tally (`heat_to_air_j`) is now everything the
matter gave the air and the surroundings, so the matter's heat plus the tally is kept whatever the air does.

**Boiling** (`boil_c`, `vapour_latent_j_kg`, `vapour` on a liquid row): a particle at an open surface past its boiling
point turns the heat past it into vapour, whole mass units of it, h falling by L per kg gone. The state's spare word
counts the units gone; when the particle's mass is gone it leaves the solver. Water boils to steam at 100 C (2.257
MJ/kg, steam tables). Oil, crude and tar give fuel vapour at 250, 300 and 400 C, with latent heats from memory (the
rows say so).

**Combustion** where the air cell is past `air.ignite_c` (260 C, hydrocarbon autoignition 210 to 280 C):

- b = min(fuel, max(floor(fuel x burn_s x dt), 1), floor(o2 / 3.43)): mixing-limited at `burn_s` a second, never more
  than the oxygen allows (CnH2n + 1.5n O2: 48/14 kg of O2 a kg).
- The heat is 43 MJ/kg (kerosene's lower heating value) less the 35 % a sooty flame radiates away (Tewarson, 0.3 to
  0.4). Soot 0.042 kg/kg (kerosene's yield) and water 1.29 kg/kg (18/14) go into their fields.
- The air is clamped at `air.max_c`, 2000 C, a guard: no open flame is hotter.

**The heat tool in the air** drives the open air under the brush half way to the tool's hottest (or coldest) at its
centre each tick. It stands for a flame or a cold plate: a tool that only added its power to the air was blown away
by the plume it made and never lit anything.

**Drawn after the matter** (`shaders/airview.wgsl`, the view's last kernel, bilinear between cell centres):

- Soot is absorbing: alpha = 1 - exp(-k rho_soot d), k = 8.6 m2/g for flame soot at 633 nm (Mulholland and Croarkin
  2000), d = 0.1 m (a look constant: the depth the box is seen through). Its colour runs from cool smoke grey to a
  glow ramp by temperature, so a hot sooty cell is the flame and a cool one the smoke.
- Steam shows only as fog once it is below 100 C: 10 um droplets, 150 m2/kg, faded in over the last 20 C. Hot
  steam is clear, as it is.

**Off switch.** `air.cell = 0` is no air: the open faces see the ambient as before, nothing boils, the air's kernels
are not encoded. The fixed-ambient law cases (heat/newton, heat/lava-crust, phase/freeze-top) run so, since their laws
hold the air at Ta.

## Measured

`cargo run --release -p jp-harness --features gpu --example firestrip <lava|oil|water> [s]`, the sandbox at 1.5 cm,
the heat tool held on a 40 px pool for the first third. Frames in `public/fire/`.

- **Oil, 15 s.** Lights in under a second and burns on after the tool stops at 5 s: 1 to 3 g/s, the air's hottest
  1850 to 2000 C, the plume at the speed cap. The flame stands as a column while the tool holds, then leans and curls
  and lies along the surface. 94 oil particles boil away (about 270 g) against 26 g burned: most of the fuel vapour
  leaves through the top unburned.
- **Water, 15 s.** About 18 particles (61 g) boil off while the tool holds, steam peaking at 53 g; the column is clear
  where hot and fogged at its cooler edges, and the air is back to 28 C within 4 s of the tool stopping.
- **Lava, 8 s.** The air over it reaches 130 to 150 C and the plume 2.4 m/s; nothing burns or is drawn.
- No non-finite velocity in any run. `jp budget lava`: the air 0.10 ms a frame (busy GPU), allocated 0.15 from the
  reserve; the drawing sits inside `view`.

## Known gaps, bands to write

- No air case yet. Next: steam mass against the water lost; the burned fuel against oxygen used (3.43) and soot and
  water made; a plume's rise against the plume laws (Morton, Taylor and Turner); energy closed with the air's outflow
  tallied.
- The oil pool burns several times faster per area than real pool fires (0.04 to 0.06 kg/m2 s for large ones): the
  air at the surface is near the 2000 C guard, so its feedback is too strong. Averaged flame temperatures are nearer
  1000 to 1200 C. Likely causes: no radiative loss from the gas itself, and the 1.5 cm-deep slab holding heat a real
  plume would entrain away.
- A boiling particle keeps its full mass and capacity in the matter until its last unit goes; the latent heat that
  leaves with vapour is not tallied.
- The clamp at 2000 C is in combustion only; heat carried into a cell can pass it a little (2056 C seen).
- Fire starts only from the heat tool or something hot; wood does not burn yet (charring is ADR 0048's reaction row).

## CPU backport

Large, and deliberately later. The air grid is self-contained (its own buffers, a fixed number of passes), so a CPU
port is a straight translation of `air.wgsl` into a loop per kernel over a small grid, a quarter of the matter's
cells. It needs the CPU heat pass first (ADR 0045 has none on the CPU), then the open-face exchange and the boiling
in the hand-back. The integer transport ports exactly; the velocity solve in f32 matches only to rounding.
