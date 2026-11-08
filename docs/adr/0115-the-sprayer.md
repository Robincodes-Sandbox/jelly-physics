# ADR 0115: the sprayer

Status: proposed (pixel-game-4#191), 7 Nov 2026. Branch `sprayer`, from `weaponscale` (ADR 0110).

## Context

#191: a lava sprayer that puts out a narrow stream at a set force and width while the trigger is held, on the tank
and in the weapons tool. The held stream already existed: a `stream` row in data/mounts.toml, `GpuView::vehicle_hold`
each tick, `emit_held` to `Live::stream` (rows of `width` particles, v / s rows a second, the fraction carried, mass
exact, refusals counted), then the gun's recoil. What it lacked was a width the player sets, a readout of what it
delivers, an account of what it put out, and a turret row. Measuring it found one fault: the stream reached about 60%
of the drag-free range, and a different share at each scale.

The cause was the projection. A stream's nearest row started a pixel out from the muzzle, inside the grid cell next
to the host's body. Bodies are stamped as moving terrain whose faces carry the body's velocity (ADR 0041, 0042); a
turret at rest gives faces at zero, and the pressure solve against them took the fresh row back to 61% of its speed
for lava and 79% for water within a tick or two. The same row started in open air (`GpuView::spray`, #29) kept 100%.

## Decision

- **The nearest row starts two solver cells clear of the muzzle** (`STREAM_CLEAR_CELLS`, jp-gpu emit.rs;
  `Live::stream_clear_m` = 2h, h = 2s). An open cell then lies between the body's last cell and the matter, so the
  projection meets a free surface behind the stream instead of faces at rest. Every stream row (the hoses too) goes by
  it; the arc preview starts at the same place (artillery.rs). Measured: a 3 m/s nozzle on a wall puts out lava at
  3.002 m/s and water at 3.000 (harness gpu_emit.rs `a_stream_leaves_a_wall_at_its_speed`, 2% band).
- **The width is a setting per host and slot**, 1 px to the row's `width_max_px` (new, optional, data/mounts.toml;
  without it the row's `width_px` alone), and never past the solver's `STREAM_WIDTH_MAX`. Set through
  `GpuView::vehicle_stream_width`; the viewer steps it with [ and ] or the pad's d-pad left and right.
- **What it delivers is jp-play's arithmetic** (sprayer.rs `spray`): v / s rows a second of `width` particles of
  rho (1 + d) s^3 each, so flow = kg x width x v / s and the jet's force = flow x v. At world scale k by ADR 0110:
  width the same px (k in metres), speed sqrt(k), flow k^2.5, force k^3, reach the same px. The readout shows width
  px and cm, kg/s and N beside the power.
- **Books per host** (webgpu sprayer.rs): ticks held, particles and kg put out, refused, and the kg the setting owed,
  read by `vehicle_streamed`. Nothing is owed while the solver is paused.
- **A "lava sprayer" turret row** (key 0, the tenth), the weapons tool's entry: lava at 6 m/s x1, 3 px, up to 8.
- **Lava's heat is the material's.** It spawns hot (heat.spawns_hot) and melts and boils what it lands on by the
  existing rules; nothing in the sprayer touches temperature.

## Consequences

- A stream appears about four pixels from the muzzle rather than one. At the drawn scale this reads as the nozzle's
  mouth; the clearance is in solver cells, so it is the same in pixels at every scale.
- The reach follows the drag-free law from where the stream starts: within 1.5% at x1, x2.5 and x10
  (tools/sprayer-check.mjs). The x1 and x10 reaches agree to about a pixel at 10, 20 and 30 px drops.
- `GpuView::spray` (#29) stays the probe for free flight; the weapon keeps `Live::stream`, the emitter with books
  and recoil. No second emitter.
- #211 (spray parcels skating) is about grains in `GpuView::spray`; the sprayer neither uses that path nor shows it.
