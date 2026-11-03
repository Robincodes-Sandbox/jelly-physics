# 0083 The heat look: flames and sparks, rising smoke, bubbles, a lighter far backdrop, and glow

Status: accepted on the branch `heat-look`, 2026-11-03 (tickets pixel-game-4#83, #84, #85, #92). Look only: the heat
physics (heat.wgsl, materials.toml) is untouched, apart from the fire brush's spawn ceiling in heat.rs.

## Context

Robin's voice note of 3 Nov on the heat build: the fire brush is good but should look "a lot more realistic", "more
kind of flames ... still particle-like"; smoke is too thin to see and should rise; the background should be "light in
the distance, but you can see the darkness of the structures"; the white dots and squares on boiling water "need to
look a lot better" and it should be "more bubbling". Then lava "should be glowing. It should light up around it."

## Decisions

### Flames and smoke (gas.wgsl, gasview.wgsl)

- Each fire particle's aim is mixed (SHARED 0.75) with a shared field: a 3D value noise sampled at the particle's
  position less the rise so far, so neighbours move together in tongues instead of each jittering alone. The rise
  grows with age (FIRE_LIFT), so a flame narrows and speeds as it climbs. Smoke uses the same field, slower and wider.
- The ring's last slot holds a clock for the noise's time axis, advanced by one thread of gas_move.
- 1.2% of fire spawns are sparks (kind 3): faster, straighter, longer lived, drawn as a bright point fading to ember,
  marking no cells and not counted as smoke.
- Fire colour is a five-stop ramp by age (white-yellow core to deep red), alpha falling with age squared. A few
  newborn particles draw blue at the base. Fire and sparks draw a second, dimmer pixel behind their motion, a streak.
- Smoke: half of what burns out becomes smoke (was 0.3), it rises at 0.45 m/s (was 0.3), and it is darker and more
  opaque at birth, fading over its life.
- The fire brush's light ceiling (heat.rs `LIGHT_MAX`) goes from 256 to 768 pixels a tick, so a large brush fills its
  disc. Still a direct dispatch, sized by the constant.

### Boiling (airview.wgsl, overlay.wgsl)

- The white squares were airview's fog drawn from steam in air cells that a pool had closed over. With the canvas
  clear (the viewer), fog is no longer drawn over matter. Stills (air_look.rs) don't clear, so nothing changes there;
  the shader comment says so.
- Bubbles: a liquid holding vapour (heat.wgsl's past-boil share, ADR 0057) draws bubbles in the overlay pass, mode 0. A
  lattice of 6 px cells slides up each column at `bubble_rise` times 0.7 to 1.3, the clock driving it; a cell holds a
  bubble by its hash against the share; one pixel, a small ring or a large ring, the rim lightened and its upper left
  catching the light. Heated from below, it fizzes at the floor first and rolls to the surface at the full boil.

### Backdrop (public/viewer/backdrop.js)

A pale band of haze in the distance (LOOK.haze 0.36 over LOOK.base 0.11), the far pillars and dam darker against it,
the floor falling to near black. Structures read as silhouettes on light, as asked.

### Glow (overlay.wgsl, look.rs)

- Matter glows by temperature from the Draper point: `smoothstep(525, 1150, t C)` on a ramp from dull red to
  yellow-white, mixed over the material's colour with its grain kept. Matter spawned hot (lava) that has cooled draws
  darker, a crust.
- Light: `glow_sum` sums the glow of each 8 x 8 px tile (one thread a pixel, four tiles a workgroup, summed in
  workgroup memory) into the view density buffer, free since `column`. `glow_blur` gives each tile the Gaussian
  (sigma 13 px, 7 x 7 tiles) of its neighbours' glow. The overlay reads the four nearest tiles bilinearly and adds warm
  light: over the backdrop as added premultiplied light, over matter as a tint.
- `glow_sum` also sets a tile's top bit when anything in it glows, was spawned hot or boils; the overlay leaves tiles
  with neither that bit nor any light untouched, so a cold scene pays for two small passes and a read a pixel.

## Cost

`jp budget --kernels`, M-series Metal: glow_sum 0.033 ms, glow_blur 0.012 ms, overlay 0.010 ms (master 0.003). View
phase 0.26 to 0.28 ms against master 0.21; view budget 0.27. Two new direct dispatches a frame, no indirect ones. The
first version (one thread a tile, a 49-tile gather a pixel) cost 0.62 ms of view and was replaced. Viewer 120 fps,
8.3 ms a frame headless, the same as master.

## Rejected

- Gathering 49 tiles a pixel: 0.045 ms of overlay alone, and the gather was not the main cost.
- One thread a tile summing its 64 pixels: 0.28 ms. Too few threads to hide the reads.
- Drawing the boil as fog over the water: the white squares Robin didn't like.

## Rough

- Fire held still fills the brush's disc with speckle; it reads as flames above the disc and as embers inside it.
- Fire doesn't light anything; only matter does. Lighting from the gas ring would need its own tiles.
- The bubble count's mapping from the vapour share (0.15 + 5 sqrt(share)) is a judgement by eye.
