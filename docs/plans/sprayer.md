# sprayer (pixel-game-4#191)

Branch `sprayer` from `weaponscale`, worktree ~/Projects/pixel-game-4-sprayer. Decision: docs/adr/0115. Merges after
weaponscale (ADR 0110).

## The ask

A lava sprayer: a narrow stream of lava at a set force and width while the trigger is held, as a tank weapon and in
the weapons tool. Flow, speed and width are the x1 values by ADR 0110's laws, so it reads the same at x1, x2.5, x10.

## Design

- The matter is the existing held stream (`Live::stream`, artillery.rs `emit_held`, recoil). No new emitter.
- Width per host and slot (webgpu sprayer.rs), range from the row (`width_max_px`, mounts.rs), arithmetic in jp-play
  sprayer.rs (flow k^2.5, force k^3, reach the same px). Books per host for the check.
- Fix at the cause: the stream's first row starts two solver cells clear of the muzzle (emit.rs
  `STREAM_CLEAR_CELLS`), so the projection no longer drags it against the body's faces at rest.
- Controls: power as before (- =), width [ ] and the pad's d-pad left and right, readout `w 3 px 11 cm  108 kg/s
  1025 N` beside the power. Digit 0 picks the tenth row, the turret's lava sprayer.

## Status

- [x] jp-play sprayer.rs with three unit tests; mounts.rs `width_max_px` and its check; data rows.
- [x] webgpu sprayer.rs (width, rate, books) with a unit test; artillery.rs hooks.
- [x] Stream clearance, harness test `a_stream_leaves_a_wall_at_its_speed` (lava 3.002, water 3.000 of 3 m/s).
- [x] Viewer: sprayer.js, control.js keys and readout, mount.js `setWidth`, gamepad.js d-pad, index.html keys line.
- [x] tools/sprayer-check.mjs passes at x1, x2.5, x10. Stills in ~/Movies/jelly-sprayer/.
- [x] ADR 0115.

## Numbers (tools/sprayer-check.mjs, held 3 s, power 1, width 3)

| | x1 | x2.5 | x10 |
|---|---|---|---|
| speed m/s | 6.000 | 9.487 | 18.97 |
| flow kg/s | 10.94 | 108.1 | 3458 |
| force N | 65.6 | 1025 | 65610 |
| put out / owed kg | 33.160 / 33.170 | 327.62 / 327.78 | 10470.3 / 10489.1 |
| particles, world = books | 3639 | 2301 | 1149 |
| reach at 10 / 20 / 30 px drop | 75.4 / 104.7 / 126.4 | 75.4 / 104.4 / 126.5 | 74.2 / 103.2 / 125.3 |

The shortfall in kg is under one row (27.3 kg at x10) plus the tick it was let go. None refused.

## Next

- The width as a field of the controller's intent once cpu-loop's Intent lands (#273), so a machine player can set it.
- The HUD's slot number shows 10 for key 0.
- Lava on snow at x1: about 2300 snow particles go but water rises only to 125; it looks like the melt boils on to
  steam at lava's heat (last run: x1 snow 2549 to 500, water 113; x2.5 snow 2856 to 557, water 279). Only x2.5 is checked (snow melts to water).
