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

Before: the stations-only tank fell 0.6 m to the rock in 0.7 s. Series: docs/plans/footing/x{25,10}-footprint-whole.txt.

## Open
- Parked creep 1.5 to 2 mm/s, steady, with the sand still (vmax 0.00) and the hull's velocity reading it: the coupled
  solve lets the body through the locked block at that rate. Next: the same in the bearing plate cases; the
  projection's residual over the locked pocket.
- Driving sinks past the band: the traction law's reaction under the footprint shoves the layer the lock holds.
- `the_tank_is_bit_for_bit_the_tank_it_was` fails: the masks changed. Re-pin only with the pose-hash proof.
- Not done: the default flip (step 4), gate, footing-check in the viewer (written: tools/footing-check.mjs, start
  `sandbed`), build-web, branch viewers, stills, ADR text.
- Machines (#285, spec None) get neither the footprint nor matter_mass; traction's loose.rs will conflict with
  `loose_ground` here.
