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

## Series (master's served viewer, https://pixel-game-4.projects.localhost/, x10 tankfield)

kg of the slice; lost = 1 - held/out, the band misses above 0.20; broken = the pins parted (`machines().broken`).

| run | LAND | dug | out | held | lost | broken | shear: tick into drive-in, load N |
|---|---|---|---|---|---|---|---|
| m1 | 0 | - | - | - | - | 1 | 200, 31 775 |
| m2 | 0 | 266 | 92 | 93 | -0.01 | 0 | |
| m3 | 0 | 281 | 130 | 124 | 0.04 | 0 | |
| m4 | 0 | 261 | 151 | 138 | 0.09 | 0 | |
| m5 | 0 | - | - | - | - | 1 | 163, 34 132 |
| l1 | 2 | - | - | - | - | 1 | 152, 36 178 |
| l2 | 2 | - | - | - | - | 1 | 163, 58 648 |
| r1 | 2 | 263 | 113 | 103 | 0.10 | 0 | |
| r2 | 2 | 239 | 124 | 124 | 0.00 | 0 | |
| r3 | 2 | 218 | 76 | 70 | 0.07 | 0 | |
| s1 | 6 | - | - | - | - | 1 | 152, 89 577 |
| s2 | 6 | - | - | - | - | 1 | 155, 41 169 |

Where the pins hold, the carry share lost on the flat is 0.00 to 0.10 (6 runs, mean 0.05), against 0.19 +-0.11 on
the wall-clock check (#321). The other misses where the pins hold are #311's boom lever (every run) and once the
dump (32 of 113 kg left, as ADR 0120 measured before). The stepper's guard: body at most 16 m/s, matter 5.5 (x10,
limits 300 and 2000).

## Determinism

Every run starts at tick 0 and gets its orders on the same ticks, and the per-tick traces are identical up to tick
513 to 523 (the bucket meeting the sand); then they part by a few N and N m and drift. Waiting 2 or 6 frames a tick
for the GPU's copies moves the first difference by ten ticks at most, so readback lateness is not the cause: the
divergence is in the engine once the bucket is in the matter (impulses2.md saw native runs part at the same moment,
where readback waits). One build still gives a spread; the wall-clock part of it is gone. Making it one series is an
engine job (find what in the bucket-matter coupling is order- or timing-dependent), not the check's.

## The shear (#322)

- **Where:** always on the drive in, not the curl: 152 to 200 ticks after full throttle, with 54 to 66 grains in the
  box. The pins (index 0 of `weld_n`, the only weld record) part at `strength_n` 150 kN x the slice's 0.185, 27.75 kN.
- **What loads them:** between events the pins carry 1 to 5 kN (mean 3 to 5 kN while pushing into the pile, about the
  slice's 7.5 kN of tractive effort less the tyres' share). The breaks are single ticks of 31 to 90 kN, the tick before
  1.5 to 3 kN; held runs see single-tick peaks of 12 to 26 kN. No stall comes with them: the machine moves on at the
  same speed.
- **The cause:** the cutting edge reaches the pit's rock floor (starts.js PIT_FLOOR, under the sand, falling 1 px in
  4 eastward, a 14 degree stair). The bucket's floor is nosed down 18 to 21 degrees by then (boom at DIG -30 and the
  chassis pitching), steeper than the rock, so the edge closes on it: in r1 to r3 the lowest corner is within 1 px of
  the rock from tick 143 and the peaks (12 to 25 kN) come at 0.7 to 0.8 px. Each 15 cm stair riser struck at about
  1 m/s is a rigid contact resolved in one substep, so the load is the momentum change over the substep, not anything
  a pin's material sets. Whether a run shears is which riser the edge meets and how squarely: 6 of 12 here (2/5 at
  LAND 0, 2/5 at LAND 2, 2/2 at LAND 6), and the earlier 7/7 against 0/3 is this same coin, not dig depth (sheared
  runs held 54 to 66 grains, held runs 65 to 70 at the deepest).
- **Not changed:** the pins' strength, the bucket, the terrain, the check's dig pose.

## Options (for Robin)

1. Judge the pins on load held over a physical time (the pin and coupler's response, a few ticks) rather than one
   substep's impulse: a real pin's peak stress is set by the linkage's compliance; the sim's is set by its substep.
   Engine change (bodies machine_drive.rs `weld_loads`), applies to every weld.
2. Dig with the floor level as ADR 0120 says an operator does (the check orders boom -30 and the floor ends at -20):
   the edge would ride the rock ramp instead of striking it. A change to the case's driving, so a decision.
3. A smooth rock ramp (a sloped collider rather than pixel stairs) under the pit: terrain change.
4. Leave it: a loader rammed nose-down into rock at full throttle can break its coupler. Then the case's dig must not
   do that, which is option 2.
