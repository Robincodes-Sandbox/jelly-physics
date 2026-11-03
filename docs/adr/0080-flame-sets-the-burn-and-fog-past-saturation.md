# 0080 The flame sets a pool's burn, and only steam past saturation is fog

Status: accepted on the branch `pool-fire`, 2026-11-03 (ticket pixel-game-4#61).

## Context

Thermal expansion (ADR 0074) changed two heat looks. Both were found merging heat-fire; recorded here from per-tick
series, expansion on against `expansion_per_k = 0`.

**The air-path pool fire died** (`heat.fire_px_kg = 0`, the ADR 0055 combustion). Oil 60 x 6 px warmed 3 s at its
middle. Without expansion the oil does not move (matter speed 0.002 m/s), the spot under the flame stays past 250 C,
boils on and feeds the flame: boiled 0.0554 to 0.0596 kg from 5 to 12 s, air at 1300 C throughout. With oil's 7e-4/K
the warm skin floats and spreads sideways (speed 0.03 to 0.1 m/s; columns 12 to 42 px out reach 250 C), cold oil comes
up under the flame (the top region's minimum falls to 47 C, its mean from 222 to 130 C), no spot stays past the
boiling point, boiling stops by 4.5 s (boiled flat at 0.0415 kg) and the air is back to 55 C by 7.5 s. The same at
7e-5/K and 2e-4/K, out by 5.5 to 6.5 s. Ruled out by experiment: the hand-back's share relaxation pulling the hot skin
into the cell (no share shrink for fuel: no change). The particles above the original surface are the pool swelling,
not stray matter over the faces. The air path's flame lived only on a stagnant hot spot boiling through.

The fire-pixel path (the default) was fine: fuel under fire pixels burns at the pool fire's rate whatever its
temperature (ADR 0074). A 20 px pool lit 0.3 s burns 5.26e-4 kg/s for 30 s with expansion on and off alike.

**Steam fog lingered.** Water 60 x 10 warmed 4 s. Without expansion the fog peaks at 10 % of the box at 6 s and is
gone by 9 s. With water's 4.5e-4/K the warm water floats, the boiling stops sooner (0.0743 against 0.0876 kg), but the
air over it stays at 40 to 60 C and keeps circulating, 2 to 3e-4 kg of steam stays in it and the fog holds at 10 to 12 %
until 11.5 s. Nothing removes steam from the air but the box's open edges, and the view drew all steam below 100 C as
fog.

## Decision

**Air path: the flame over a fuel face burns it at the pool fire's rate.** `heat.wgsl` `conduct`: with no fire pixels,
a top face open to the air counts as covered (`above = 2`) when fuel burned last tick in the air cell over it or one of
the two above (`BURN`, copy 0). `hand_back` then burns it at `burn_kg_m2_s` exactly as under fire pixels, the units into
the air's fuel inbox, so the flame feeds itself and goes out when the oxygen or the fuel does. Three cells, 18 cm,
because the air burns where it is past ignition, which over a fresh surface is a cell or two up.

**Both paths: what boils counts towards the burn.** `units = max(boiled, burn)` in place of their sum: the pool fire's
rate is its vapour supply however it comes off, so a surface past its boiling point under a flame is not burned twice.

**Fog is steam past saturation.** `airview.wgsl` and `air_look.rs` draw fog from `max(steam - rho_s(T), 0)`, rho_s the
Magnus saturation vapour pressure (Alduchov and Eskridge 1996) over R_v T: 17 g/m3 at 20 C, 51 at 40 C, 0.6 kg/m3 at
100 C. Below it, steam is vapour, still carried and still counted in `air_steam_kg`, unseen. The 100 C fade stays.

## Not covered

**The air path's flame does not spread over the pool.** It covers 6 to 18 cm of the 0.9 m, and narrows over 30 s (flame
area 0.17 to 0.01 m2), because the air has no flame propagation: fuel beside the flame enters cold air drawn in at the
flame's base and is carried into the flame rather than lighting where it is. So the air path cannot hold 5.3e-4 kg/s
with the oil convecting; `air/pool-fire`, the chemistry case, stays pinned at expansion 0, and
`air/pool-fire-keeps-burning` holds what it does do. The fire-pixel path, which spreads, holds 5.3e-4.

**Liquid nitrogen's fog.** Its vapour rides in the steam slot (ADR 0077) as cold, dense nitrogen, 100+ times saturation
at any temperature the box reaches, so the saturation rule leaves it drawn. What shows over a real pour is the room's
moisture condensing in the cold, which goes when the gas warms past the room's dew point: a temperature rule, which
needs nitrogen in its own slot (the module is at its ten storage buffers, ADR 0074). Follow-up.

## Measurements

GPU, 3 Nov 2026.

| case | before | after |
|---|---|---|
| air/pool-fire-keeps-burning (air path, expansion on): boiled 5..12 s | 1.6e-4 kg, out by 7.5 s | 9.9e-4 kg, flame lit at 12 s |
| air/pool-fire (air path, expansion 0): boiled 5..12 s | 4.2e-3 | 4.5e-3 (band 2.47e-3 to 4.59e-3) |
| heat-fire/deep-pool-holds-its-burn (fire pixels, expansion on): 5..30 s | 5.26e-4 kg/s | 5.26e-4 kg/s |
| heat-fire/oil-burns: burnt at 12 s | PASS | PASS |
| look/steam (expansion on): fog under 0.5 % from 4 s | 7.5 s after (11.5 s) | 5.65 s after (9.65 s); Robin's band is 5 s, still WRONG |
| heat-fire/steam-clears: the same, band 6.5 s, steam still in the air | | 5.65 s, 2e-4 kg left in the air |
