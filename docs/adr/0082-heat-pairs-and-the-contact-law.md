# 0082 Heat pairs and the contact law

Status: accepted on branch `heat-pairs`, 2026-11-03. Builds the heat half of ADR 0058's skin. GPU only (ADR 0035).

## Context

Robin: "I want to see temperature interactions both hot and cold between materials". Ticket pixel-game-4#80: "pouring
lava into crude oil, there's like no transference of temperature at all". Ticket #79 is the umbrella.

The grid passes heat between two 1.5 cm cells as two half cells in series. That is right once the layer each body has
changed is thicker than half a cell, and far too slow before then. ADR 0058's table gives those times: 39 s for lava,
125 s for water, 198 s for oil. At lava/crude the grid's face carries about 18 W/m2 K. The contact law gives 232 at 1 s
and 73 at 10 s.

## The matrix

The cases are `pairs/` in `data/cases/27-heat-pairs.toml`. Each is a 60 by 40 px box, 10 s long, with a one-second pour
from an 8 px spout at 30 rows/s, or a block for ice. They are records with no expects yet. Ti is the contact
temperature (e1 T1 + e2 T2) / (e1 + e2). The effusivities e = sqrt(k rho c) come from the rows in `data/materials.toml`:
lava 2205, water 1585, ice 2058, crude 506, oil 499, snow 355 W s^0.5/m2 K.

| pair | Ti | what should happen, and how fast | source | master, 10 s | branch, 10 s |
|---|---|---|---|---|---|
| lava into water | 677 C | Ti is far past 100 C: the water boils at the contact, a vapour film forms, steam rises, and the lava skins over within seconds. The contact law gives about 520 W/m2 K at 1 s. A film-boiling limit would be about 300 (Bromley). | Carslaw and Jaeger 1959; Bromley 1950 (from memory) | water max 34.1 C, 6.6 kJ into the water, no steam | water at 100 C within 1 s, 339 kJ into the water (51x), 1.2 g of steam reaches the air, lava mean 1019 C |
| lava into crude | 939 C | Ti is past crude's light-end boil (about 300 C) and its autoignition (about 250 to 350 C). It should boil at the contact and burn where the vapour meets air. | as above; crude row's source | crude max 37.7 C, 4.2 kJ in, no fuel, no fire | crude 300 C (its boil) from 3 s, 230 kJ in (55x), alight by 10 s (2754 fire px); lava mean 1062 C |
| lava into oil | 940 C | as crude | as above | oil max 38.0 C, 3.7 kJ in, no fuel | 244 kJ in (66x), 1.7 g of fuel boiled, 4532 fire px at 10 s |
| lava on ice | 592 C | The ice melts at the contact, about 2 mm/s at 1 s, slowing as 1/sqrt(t). The melt flashes to steam. Field work (Edwards et al. 2015, from memory) finds a steam and water layer insulating the ice, so the melting slows further. | Carslaw and Jaeger; Edwards et al. 2015 | 480 px of ice, none melted | 80 px melted to water, 7 g of steam, lava mean 1051 C |
| lava on snow | 990 C | Snow melts and the melt flashes. Snow's low effusivity keeps it slower per area than ice. | as above | snow max 19.7 C | snow heats but never melts: it has no melt pair (Next) |
| LN2 on water | -97 C (but film) | Leidenfrost film boiling: about 150 W/m2 K, so the nitrogen skates and boils off. The water skins with ice over minutes, not seconds. | ADR 0077; cryogenics handbooks | 7.8 g boiled, water min 19.3 C | 75 g boiled, none of the 240 px of nitrogen gone yet, water min 8.7 C; no ice yet (the liquids-three case finds 80 px by 152 s, master 19) |
| LN2 on lava | film | As above. The lava's skin quenches, and the nitrogen is gone in seconds. | ADR 0077 | 91 g boiled, lava min 1118 C | 677 g boiled, 2 of 240 px of nitrogen left at 10 s, lava mean 1120 C |
| ice into water at 80 C | 39 C | Conduction alone melts 0.9 mm in 10 s (2 dT e_eff sqrt(t/pi) = 271 kJ/m2). Natural convection, about 500 to 1000 W/m2 K, melts about 0.2 mm/s. A 12 by 8 px block takes minutes, so in 10 s it warms to 0 C and starts melting. | Carslaw and Jaeger; natural convection correlations (from memory) | ice -4.1 C, water min 79.5 C | the block is dropped in at 0.5 s; water min 53 C at 10 s, ice at 0 C, none melted yet, which is right at 10 s |
| water at 80 C onto snow | 64 C | Water percolates into the snow. Each kg of water at 80 C melts about 1 kg of snow (80 x 4186 J against 334 kJ), within seconds where it soaks in. | latent heat of fusion 334 kJ/kg | snow max -4.3 C | snow warms, never melts (no melt pair) |
| lava on wood | 1050 C | Wood chars and pyrolyses past about 300 C, and ignites. | ADR 0058 | not runnable: wood is a terrain tile with no thermal state | not runnable |
| steel at 600 C under water | 380 C | Film boiling, then nucleate boiling as the steel cools past about 300 C (the quench curve). | Bromley 1950; Nukiyama 1934 | not runnable: steel is a terrain tile | not runnable |

`pairs/tool-boils-water` is the conservation check for the boiling plateau alone. Its balance stays within 0.04 J on
both master and the branch.

## Decision

- **The contact law at every face between matter cells.** g = max(grid, h s e_a e_b / (e_a + e_b) / sqrt(pi t)),
  under the existing cap of a quarter of what would equalise the pair. The tick uses the mean of 1/sqrt(pi t) over the
  tick, 2 (sqrt(a + dt) - sqrt(a)) / (dt sqrt(pi)), so a fresh contact's first tick is finite. A cell's effusivity is
  the capacity-weighted mean of its particles', summed in gather as a tenth cell word. A film-boiling liquid
  (`film_w_m2_k > 0`) counts as zero, so the film's conductance still sets its faces.
- **Only between two bodies.** The skin applies where the two cells' effusivities differ by more than 3%. Within
  one body the grid's conduction stands. A uniform oil pool under a flame took 6 times the grid's conductance
  without this, so its surface stayed below its boil and `air/pool-fire` boiled 1.8 g against at least 2.5 g.
- **The age is per cell, not per particle.** ADR 0058 planned one f32 per particle, reset on relative motion. Here it
  lives in two spare `dtemp` slots, read from one copy and written to the other on alternate ticks, with the cell's
  effusivity beside it. A contact is new where matter arrives: the cell's effusivity moved more than 3% since last
  tick, or it filled after lying empty. An empty cell keeps the effusivity it last held, so a boiling surface that
  empties and refills with the same liquid makes no new contact. Heating, from the tool or a flame, makes none, and
  matter there from the start starts old. No new buffer: the heat module is at ten storage buffers. No new dispatch.
  The second bind group is chosen per tick.
- **Rising vapour leaves from the particles holding it.** Vapour still rises as on master, a share u dt / h of the
  cell's held vapour heat a tick. It used to leave through the cell's change of temperature, which every particle in
  the cell takes, so lava or cold water sharing a cell with boiling water lost the vapour's heat: `look/lava-water`
  reached -72 C. Conduct now writes the share that rose to a spare `dtemp` slot, and each particle holding vapour gives
  up that share of its own. The arriving side is unchanged.
- **Tried and dropped.** Blocking vapour from rising into hotter matter kept heat out of lava over boiling water, but
  it trapped vapour under a tool-heated surface, so `look/steam`'s fog never cleared, and it let water superheat to
  424 C. Blocking only into hotter matter holding no vapour fixed the fog but left crude superheating to 809 C and
  unlit. A contact term between particles sharing a cell moved the pairs under 2% and slowed `look/lava-air`'s surface
  from 100 s to 140 s, and cut `air/pool-fire-keeps-burning`'s flame five-fold.

## Rough

- **Vapour from under lava rises into it.** As on master, the held vapour of water boiling under lava rises into the
  lava and heats it, so less heat stays in the water than the contact delivers. `look/lava-water`'s hottest reaches the
  1200 C clamp on both. Vapour passing through hotter matter to the first cooler cell or the surface would fix it: a
  short column walk in conduct, no new dispatch.
- **No film boiling for water or crude.** Ti is far past their boiling points, so the real contact is a vapour film at
  about 300 W/m2 K, not the 520 the contact law gives at 1 s. A liquid could take a film coefficient whenever the cell
  beside it is past its boiling point plus the Leidenfrost excess. That would be a property of the liquid, not of the
  pair.
- **Boil-off accounting drifts by about 40 to 110 J/g of vapour,** on master too, at the same rate per kg. Not yet
  found.
- **Solids carry no heat.** Wood, steel, concrete and rock as terrain are adiabatic, so two of the pairs can't run.
  Terrain heat is its own piece of work.

## Next

- **Snow melts to water.** Snow has no melt pair, and `phase.rs` only allows two-way pairs, but water already freezes
  to ice. The patch: a row may name `melted` for a liquid that freezes to another row. It takes the liquid's curve in
  its own units with no way back, and snow spawns at -5 C. The catch is that the pixel is the unit of matter: snow at
  300 kg/m3 becomes water at 1000, so a bank melts to as many pixels of water, 3.3 times the mass. The energy is kept,
  the mass is not.
- **Lava sets to basalt.** It must be granular, like ice. Solid-family rows exist only as terrain tiles
  (`sim/src/lib.rs:268`, `gpu/src/lib.rs:168`), so a particle cannot freeze into one, although `phase::check`
  allows it.
- Vapour through hotter matter, film boiling for water and crude, and terrain heat for wood and steel, as above.
- Expects for the `pairs/` cases once the above land.
