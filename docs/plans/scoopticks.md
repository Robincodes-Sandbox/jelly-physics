# scoopticks: scoop-check on sim ticks, and the bucket's pin shear (pixel-game-4#323, #322)

Branch `scoopticks` from origin/master 4f80e105. Tools only: `tools/scoop-check.mjs`.

## What changed

- **Tick-driven phases (#323).** The check pauses the viewer on the first frame its view exists (tick 0 in every
  run) and steps it a tick at a time as the `.` key does (frames.js), so every order lands on a fixed tick. Phases are
  given in simulated seconds (ticks at 60 Hz); stops (dug in, out of the pit, on, past repose) are tested every tick on
  a cheap reading; the grains are read every 6 ticks (0.1 s). Paused, the viewer's stall and runaway guard is off, so
  the stepper carries its own at the viewer's limits (two ticks over 0.5 s; body over 300 m/s, matter over 2000, or
  over 300 for 0.5 s at x10) and the report prints the run's highest speeds.
- After each tick the stepper waits LAND frames (env `LAND`, default 2) so the GPU's copies back have landed.
- **The shear (#322).** A row whose bucket is gone is kept (bucket false, inside 0) instead of dropped. Every tick's
  pin load (`machines().weld_n`, the heaviest and its index), floor, tilt, servos and `broken` go to `series.trace`.
  `pins_hold` reads `broken` over the whole series; the carry checks miss when the bucket is gone; and the shear is
  its own line: the tick and phase it parted on, the load that parted it, the heaviest load before, the grains held.

## Findings

See the sections below; numbers from `/tmp/scoopticks/*.json` (series with per-tick trace).
