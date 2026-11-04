# 0087 Vapour rises to the first matter that can take it, and the temperature guard is tallied

Status: accepted on branch `astra-vapour`, 2026-11-04. Amends ADR 0057's vapour rise. GPU only (ADR 0035).
Ticket pixel-game-4#106; review `docs/review/2026-11-04-astra.md` S5.

## Context

ADR 0057 sends a share of each cell's held vapour heat to the cell above every tick, whatever is there. Under lava,
water at its boiling point sends its vapour into the lava, where it arrives as a change of temperature: steam at
100 C heats lava at 1150 C. ADR 0082's contact law delivers heat to that water far faster than the grid did, so the
loop runs faster: lava heats the water, the water's vapour heats the lava back, and the lava climbs to the guard at
1200 C, where the hand-back's clamp quietly removes the excess. ADR 0082's Rough named it and the fix: "vapour passing
through hotter matter to the first cooler cell or the surface".

ADR 0082 also tried and dropped blocking vapour from rising into hotter matter: vapour trapped under a tool-heated
surface never cleared `look/steam`'s fog and water superheated to 424 C. Blocking keeps it in; this lets it through.

## Decision

- **Condense only where it can.** In `conduct`, a cell holding vapour walks up its column, at most `RISE_MAX` (64)
  cells. The first occupied cell no hotter than the one the vapour left (0.5 K margin) takes the share, `round(held u
  dt / h)` heat units, added atomically to that cell's new word 10; the hand-back adds it to the cell's change of
  temperature as before. With nothing hotter above, the receiver is the cell straight above, so a pool of water and
  everything ADR 0057 measured is unchanged.
- **It condenses at the temperature it left.** Arriving vapour is an exchange with matter at the source's
  temperature, not a heater: besides the heat, the receiver gets the share of its contents that exchange would mix,
  `q / (C (Ts - Tc))`, in 2^-20ths in word 11, added to conduction's share in the hand-back's shrink toward the cell's
  mean. The heat adds as before; the shrink moves nothing in total. A particle at the source's temperature gains
  nothing, so lava sharing a cell with condensing water is not heated past the lava the vapour came from. Without
  it, 14-18 lava particles at any moment in `x-k1-lava-sea-60` stood over 1150 C, up to 1200, about half in cells with water.
- **Pass through hotter matter, leave at its surface.** Hotter cells are passed over. Where the walk reaches an empty,
  non-solid cell past at least one of them, and the source cell has no open face of its own, the share leaves as
  vapour into the air cell over the column: the hand-back boils that share of each particle's held vapour off in
  whole mass units, exactly as an open surface does (ADR 0052), into that air cell's inbox; fuel vapour as fire
  pixels spawns there, not inside the lava. What does not make a whole unit stays held.
- **Otherwise it stays held.** Under the box's top, under a solid, past 64 cells, or with the air off, nothing moves
  and the vapour stays in the particles. Nothing is subtracted that is not delivered.
- **Tally the guard.** The hand-back's clamp to the coldest and hottest anything may be now counts what it takes,
  signed, in `out[9]` (hot end, removed) and `out[10]` (cold end, added), read and cleared with the tick's tallies.
  Cases get `heat_clamp_hot_j`, `heat_clamp_cold_j` and `vapour_held_j`; `inspect` with `HEAT=1` writes `heat.csv`.

Nothing names a material: the test is the cells' temperatures, as ADR 0057 asked.

## Measured

Against the same mechanism without this change (perf-stability plus the tally, 3ad86d0), `--gpu`, live GPU path for
`inspect` with `HEAT=1`.

`x-k1-lava-sea-60` (lava poured 8 s into a flat of water, 60 s). The box (matter enthalpy + everything sent out + the
tally) holds to a few ppm on both, so nothing is created: the energy was being pumped round, not made.

| | before | after |
|---|---|---|
| lava hottest, 5 s / 30 s / 60 s | 1200 / 1200 / 1200 C | 1150.0 / 1149.9 / 1149.9 C |
| lava mean at 60 s | 942.9 C | 926.5 C |
| removed by the hot guard, 60 s | 7.03 MJ | 0 |
| heat out (air, surroundings, latent), 60 s | 7.07 MJ | 32.6 MJ |
| steam boiled off, 60 s | 2.94 kg | 10.9 kg |
| box at 10 s / 60 s | 237.2458 / 237.2458 MJ | 237.2459 / 237.2471 MJ |
| fastest, substeps | 12.8 m/s, 2 | 12.1 m/s, 2 |

Before, the hot guard destroyed as much heat as left the box. `x-k1-draw-lava-sea-60` (64 px stroke, water poured
over it): lava hottest 1200 C throughout and 3.0 MJ removed by the guard before; 1143 C at 10 s, 1094 C at 60 s and
nothing removed after. The lava now quenches: mean 340 C at 10 s and 144 C at 60 s, against 990 and 690 C, with
28.9 MJ leaving as steam against 3.5 MJ. Both runs peak at 29 m/s and 5 substeps when the stroke lands (1.25 s);
nothing escalates mechanically on either.

Cases, 35 in `heat/ phase/ air/ heat-fire/ pairs/ look/`, deterministic on rerun: 22 identical; `look/lava-water`
WRONG to PASS (hottest 1200 to 1149.7 C) and the new `pairs/lava-over-water` WRONG to PASS (1200 to 1147.6 C). The
rest move inside their bands: `air/pool-fire` balance min -0.038 to -0.081 J (band 1 J of 50 kJ), `heat-fire/
steam-clears` fog settle 4.45 to 4.40 s and steam left 4.4e-5 to 5.8e-5 kg, `heat-fire/oil-burns` fire 3636 to 3693,
`heat-fire/deep-pool-holds-its-burn` fire min 3564 to 3576. `heat/lava-crust`, `look/lava-air`, `look/fire-pool`
and `look/fire-spread` are WRONG on both, unchanged in what they fail on.

Thermal expansion (ADR 0074) is not part of it: lava's 1e-4/K over the 50 K the guard held moves its density 0.5 %,
and speeds and substeps stay flat in both runs once the pour has landed.

## Rough

- The box still steps when particles leave the world (about -250 kJ in the drawn scenario's first 20 s, on both
  builds): a departing particle's heat is not all tallied. Not this change.
- A 64-cell walk per vapour-holding cell is the cost ceiling; pools are rarely that deep under hotter matter.
