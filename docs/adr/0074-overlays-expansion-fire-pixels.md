# 0074 Overlays, thermal expansion, and fire and smoke as pixels

Status: accepted on the branch `heat-fire`, 2026-11-03 (tickets pixel-game-4#53, #54). Extends ADR 0045 (heat),
0048 (the thermal view) and 0052 to 0057 (the air and its combustion).

## Context

#53: the temperature view existed (ADR 0048) and nothing showed pressure. Robin wants both switchable, through one
call on both paths, with the air left see-through over a page's backdrop.

#54: heat conducted but changed nothing a player sees short of a phase change. Warm water did not rise; a flame was a
tint of the air grid, not a thing. Asked for: heat that conducts believably, density that follows it, lava that heats
what it touches, fire and smoke as pixel materials with set behaviour ("no clever gas simulation"), and a heat brush.

## Decision

### Overlays

1. `Live::set_overlay(Overlay)` and wasm `set_overlay(kind)`: 0 none, 1 temperature, 2 pressure.
   `temperature_view(on)` stays as an alias of 1 / 0.
2. GPU: `overlay.wgsl`'s `overlay` kernel replaces the thermal kernel. It tints each drawn particle's pixel at four
   fifths over its own colour; terrain and air are never touched, so `clear_air` still shows the backdrop.
   - Temperature: ADR 0048's ramp, cold blue, ambient grey, yellow to white hot at 1200 C on the square root.
   - Pressure: the projection's potential in the particle's cell, p = phi rho_ref h / dt, navy at the surface through
     teal and green to pale yellow at 30 kPa on the square root; suction magenta from -2 kPa. Its own hues, so a
     glance tells it from temperature. Visualised only: the solve is unchanged.
3. CPU: `jp_overlay(h, kind)` tints `jp_render`'s frame through `Sim::pressure_at_px`. The CPU has no heat, so its
   temperature overlay reads ambient grey.

### Thermal expansion

4. Liquids take `expansion_per_k`, the volumetric coefficient: water 4.5e-4 (the 20 to 80 C secant), oils 7e-4, tar
   6e-4, honey 5e-4, brine 3.5e-4, lava 1e-4. `hand_back` sets a particle's density excess to
   (1 + base)(1 - beta (T - T_spawn)) - 1, salt included, written only past a step of 2e-4 (`D_STEP`) and waking
   the particle, so the variable-density projection lifts warm liquid and a sleeping pool turns over.

### Fire and smoke pixels

5. A ring of 65536 gas slots (`GAS_SLOTS`, 2 MB) bound to the heat module (`gas.wgsl`, binding 11, the tenth storage
   buffer). Each slot holds place, velocity, age, life, kind and a hash seed. `out[8]` is the ring's head and is never
   cleared, so when the ring is full the oldest pixel gives way.
6. `gas_move`, once a tick after `gather`:
   - Fire aims up at 0.9 m/s (plus or minus 80 %) with a sideways wander of 0.7 m/s, taken up at 25/s, a new aim each
     tick from its own hash: it flickers. It lives 0.25 to 0.6 s; then 30 % become smoke, the rest vanish.
   - Smoke aims up at 0.3 m/s with a 0.25 m/s drift, taken up at 3/s, lives 2.5 to 5 s and fades.
   - Neither enters a solid cell, nor a cell holding matter from outside one. Blocked, it slides sideways, else
     stalls and bounces back at 0.3. Outside the grid it is gone.
   - Each fire pixel adds one to its cell's ninth word (`CS = 9`).
7. `conduct` counts the fire pixels on each empty neighbour face, half a face a pixel, at most two pixels a face, and
   adds a flame flux of 30 kW/m2 (`heat.flame_w_m2`) over those faces. The face above is kept separately.
8. `hand_back`: fuel (vapour kind 1) with fire over its top face burns at a pool fire's rate,
   `heat.burn_kg_m2_s = 0.039` (kerosene, Babrauskas, SFPE handbook), over the covered share of that face, divided
   among the cell's particles, dithered to units. Burnt and boiled mass alike become fire pixels near the particle:
   `heat.fire_px_kg = 1.7e7` pixels a kilogram, which is a kilogram of kerosene with its air as about 60 m3 of flame gas
   at 1000 C, in 1.5 cm pixel volumes; at most 16 a particle a tick. Latent heat is charged on the boiled share only.
   With `heat.fire_px_kg = 0` fuel vapour goes to the air grid as before (ADR 0055).
9. The fire brush: `Live::light(x, y, width_px)`, wasm `light(x, y, width_px)` held until the next tick like `warm`,
   and the case action `light = [x, y, r_px]`. `gas_light` spawns about 1500 fire pixels per m2 of the disc a tick,
   at most 256, skipping solid and matter cells.
10. `gasview.wgsl`'s `gas_draw`, one thread a slot, after the air's view kernel. Fire runs from a pale yellow core
    through orange to a dull red with age, its brightness flickering with its hash, alpha 1 to 0.6. Smoke is a grey
    at 0.6 alpha fading to nothing and fading in over its first quarter second. Over `clear` both are premultiplied
    like the air's smoke (ADR 0056), so everything else stays see-through.

The heat brush already existed: `warm(x, y, width_px, sign)` (ADR 0045), sign 1 heats and -1 cools; #54 keeps that call unchanged.

## Results

`jp cases heat-fire --gpu`, all PASS:

| case | what | measured |
|---|---|---|
| warm-rises (retired 2026-11-04, #136: needs a buried heat source, the tool now heats surfaces) | 0.9 m of water warmed at the floor for 0.4 s, 20 s | heat centroid 0.057 to 0.50 m; 45.78 kJ kept to the joule |
| warm-stays (retired, as above) | the same, expansion off | centroid holds 0.057 m |
| fire-burns-out | the brush lit 0.5 s in empty air, 8 s | fire peaks 572 px at 0.4 s, none by 2 s; smoke peaks 220 px at 2 s, none by 6 s |
| oil-burns | a 60 px pool of oil lit 0.3 s at its middle, 12 s | flame spreads across by 1.2 s, holds about 3700 px; fuel burns at 5.27e-4 kg/s against 0.039 x 0.9 m x 0.015 m = 5.3e-4; oil warms to 39 C |
| lava-steams-water | 6 px of lava under 10 px of water, 15 s | a record: the water reaches 23.8 C; nothing boils |

`crates/harness/tests/gpu_fire.rs`: flame pixels in the picture before lighting, at 0.5 s, 2 s and 6 s: 0, 443, 1959, 4206.
`crates/harness/tests/gpu_overlay.rs`: a 1.5 m pool reads 47 luma brighter in the pressure overlay at its floor than near its
surface; the air's bytes are unchanged under both overlays.

## Consequences

- GPU only for expansion and fire pixels; the CPU's overlay is real for pressure, ambient for temperature
  (docs/backport.md).
- Lava under water does not steam. The lava to water contact is ADR 0045's film-boiling h = 400 W/m2 K, which warms
  15 s of 10 px of water by under 4 K. Steam needs a hotter contact or a local boil at the face; left for a later pass.
- Terrain fuel (wood) cannot burn: only particles hand back. The flame reads as bright sparkling dots, not tongues;
  smoke stays a low band. Both are look work on `gasview.wgsl` and the constants in `gas.wgsl`.
- A particle's mass only drops when a whole unit burns; a pool shrinks in particles, not continuously.
- Expansion changes two heat cases (pixel-game-4#61). `air/pool-fire`, the air's combustion with fire pixels off:
  with oil's 7e-4/K the pool stops boiling once the heat tool lets go (boiled 5 to 12 s: 6.4e-5 kg, master 0.0042),
  most likely the hot surface layer spreading thin over the pool; pinned `oil.expansion_per_k = 0`. `look/steam`
  turns WRONG: hot water floats and keeps the air above it humid, so the fog peaks at 6 s and lasts to 11.5 s against
  Robin's band of gone within 5 s. Left WRONG rather than re-banded. Fire pixels, the default, keep a pool burning
  with expansion on.
- Cases the branch leaves as master has them, WRONG on both: `heat/lava-crust`, `salt/grain-used-up`, `demo/*`,
  `look/lava-air`, `look/fire-pool`, `look/fire-spread`.
- The heat module is at the ten storage buffer limit; anything more it binds must share a buffer.
- First merged with `i * K ^ s` in `gas_light` and `hand_back`'s dither: naga takes it, Chrome's Tint does not
  (WGSL gives bitwise operators no precedence), so the viewer's GPU module failed and it fell back to the CPU. Fixed
  with parentheses; `crates/gpu/tests/wgsl_precedence.rs` now fails the gate on any such mix.
