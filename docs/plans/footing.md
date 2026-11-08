# Footing: a tank stands on sand (pixel-game-4#240, #258)

## Design
- The bearing lock (ADR 0119, `matter.bearing_lock`, off by default) is ported: cells under a footing within
  Terzaghi's capacity are held, the coupled solve stops a body on them as on terrain.
- The footprint (crates/bodies/src/footprint.rs): the track's bottom run is drawn into the hull's mask as one strip
  along the shoe line, with no collider, so rapier's tank on rock is unchanged. Stations draw only their wheels above
  2 s + droop (the lower parts are on the hull at rest), so no grid cell under the footprint is shared with a light
  station.
- The matter sees a tank's hull as the whole tank (`Bodies::matter_mass`): mass, inertia and velocity about the whole
  tank's centre. Its push moves every part alike (`parts_push`, crates/scene/src/bodies.rs), so no rapier joint has to
  carry the support: carried through joints, the parts' lag was corrected by moving positions, and the tank sank
  6 mm/s with the hull's velocity reading zero. A CPU test of a tank held this way drifts 0.02 mm/s.
- `loose_ground` takes the hull's load on its footprint, stations only where rapier does not reach their wheels.

## Status (8 Nov), `tanksand_footing`, lock and grain friction on, throttle 0.5
| | parked 20 s: sink, creep | driving 10 s: sink, speed | Bekker + 1 px |
|---|---|---|---|
| x2.5 | 3.2 cm, 1.5 mm/s steady | 17 cm, 0.21 m/s | 5.9 cm |
| x10 | 2.5 cm, 1.9 mm/s steady | 26 cm, 0.32 m/s (5 m/s dash on entry) | 22.4 cm |

After the reaction fix (69fd99c2): x2.5 parked 3.1 cm, 7.7 mm over the last 5 s; driving 1.0-2.8 cm, 0.1-0.75 m/s,
nose up. x10 parked 2.4 cm, 9.5 mm over the last 5 s; driving 3.8 cm at 7.6 m/s by 26 s (then the bed's end).
Parked creep stays: its cause is pixel-game-4#313 (below).

Before: the stations-only tank fell 0.6 m to the rock in 0.7 s. Series: docs/plans/footing/x{25,10}-footprint-whole.txt.

## Parked creep: measured, not fixed (8 Nov, second run)
- `tanksand_footing` PLATE=40,9 (the x2.5 bearing case's plate, same bed): x2.5 sinks 1.74 cm by 20 s, 0.28 mm/s over
  the last 5 s in 1.4 mm steps; x10 1.45 cm and dead still. So the creep is the tank's, not the lock's in general.
- The tank pitches nose up steadily, 0 to +11.8 mrad in 20 s, and its whole centre falls 1.5 mm/s, all of it carried by
  velocity (late moves 0; the 10 Hz hull vy samples alias a tick-to-tick wobble and read ~0). push_w averages 0.99997
  of the weight, so the matter carries it; feet grows 18 to 23 columns, cells 126 to 150 late in the park.
- The whole tank's centre sits 0.031 m ahead of the footprint's middle and 0.303 m above it.
- PLATE=40,9 ECCENTRIC=0.2,10 (20 % of its weight pushed down 10 px right of its middle): the plate turns -444 mrad in
  8 s. The locked block does not resist a moment.
- Tried and reverted: splitting each footing's block into two pockets (lock.wgsl hold slot 1|2, faces between halves
  held). Eccentric plate -466 mrad, tank parked 3.27 cm at 20 s with pitch still rising: no effect. Not yet checked:
  whether the granular pressure is clamped at zero (no tension) so the rising end lifts free, or whether the friction
  pass moves faces inside the block after the projection.
- The lock is not what rocks it: PLATE=40,9 ECCENTRIC=0.2,10 PARK=8 with LOCK=0 FRICTION=1 turns -413 mrad, with the
  lock -435 (plate-ecc-lock0|1.txt). The resultant sits 1.7 px off centre, well inside the kern (w/6 = 6.7 px), so real
  sand would barely tilt it. The coupled solve plus the friction pass give a body on grains no moment resistance: the
  grains flow from under the loaded end to the other like a liquid under a lid. That is the open cause of the parked
  pitch and creep, and of the x2.5 tank's nose-up stutter while driving.
- Cause (pixel-game-4#313): friction.wgsl `faces` gives every face touching a SOLID cell mobility 0, so the stress rows
  stop shear between grains but never push on a body. A body on grains is held by the projection's isotropic pressure
  alone. Fix direction: friction rows at body faces carry the body's mobility (couple.wgsl's j W j^T) and their
  impulses go into its push. A solver change of its own (ADR-sized); the default flip waits on it.

## Driving sink: found and fixed (8 Nov)
- Cause: `loose_ground`'s reaction (the tracks' traction, opposite, as a dv on a 2 px layer under the shoes) kicks the
  held layer past FREE, so it comes loose under the tank and is dug out. Under the lock the earth takes that shear
  through the held faces as it takes the weight, so scene/bodies.rs `loose_ground` drops the reaction when
  `matter.bearing_lock` is on (vehicle.rs untouched, for the traction branch).
- 10 s drive, throttle 0.5, before -> after (tank-x*-held.txt; *-noreact.txt is the same path, a second run):
  x2.5 17 cm at 0.21 m/s -> 1.0-2.8 cm, 0.1-0.75 m/s, nose up 40-75 mrad (the moment problem above).
  x10 26 cm at 0.32 m/s with a 5 m/s dash on entry -> 3.8 cm at 7.6 m/s by 26 s, accelerating smoothly from 0.6 m/s;
  then it reaches the far end of the bed (36-38 m), so the summary line's 27.7 cm is the wall.
- The GPU runs are not repeatable bit for bit: two runs of the same code part after ~0.7 s of driving.
- Series: /tmp/footing/*.txt while running; copied to docs/plans/footing/ when final.

## Open
- Parked creep and the x2.5 pitch: no moment resistance on grains (above). The default flip waits on it.
- Not done: the default flip (step 4), gate, footing-check in the viewer (written: tools/footing-check.mjs, start
  `sandbed`), build-web, branch viewers, stills, ADR text.
- Machines (#285, spec None) get neither the footprint nor matter_mass; traction's loose.rs will conflict with
  `loose_ground` here.
