# 0113 Machines: parts in data, joined by welds and axles, driven through an intent

2026-11-07, machines, pixel-game-4#272 (under #123, plan `docs/plans/machines.md`). Builds on ADR 0104 (hosts and
mounts) and ADR 0107 (the toy scale).

Robin, 4 Nov: "introduce the idea of machines [...] a motor/axel that spins, you can attach e.g. solid objects to it,
the motor, arms etc act exactly like they would in real life". Then: "whatever can be done easily and cheaply without
breaking internal physics, start with very basic machines". The ticket: motors on axles, welds and a simple drivable
machine beyond the tank, its behaviour in data, the tank unchanged.

## Decision

- **Parts** (crates/bodies/src/machine.rs): a part is a pixel body (vehicle.rs `add_part`), its mass the slice's share
  of the machine's (`s / depth_m`), exact. Three joints join parts:
  - `weld`: a rapier fixed joint, held until it carries more than its strength or the pixels under it are struck;
  - `axle`: a revolute joint within limits, with an optional motor, either a position servo (`Servo`, a frequency and
    damping ratio on the load's own inertia, so its gains are physical) or a velocity motor whose speed and torque cap
    the drive sets each tick;
  - `slider`: a prismatic joint with a position spring (the tank's road-wheel stations).
- **The tank and the turret go on the same parts.** Their gun trunnions are `axle` with the `LAYER` servo and the
  tank's stations are `slider`. Their drawings and figures stay in code with their sources, so the tank is not data.
  Their motion is frozen as hashes of every body's pose over a scripted run (`machine_tests.rs`, TANK and TURRET).
  Both hashes were taken before the move and are unchanged after it, bit for bit.
- **A machine is data** (data/machines.toml, read by jp-play `machines.rs`, checked on load). It has parts of rects,
  discs and convex polygons of the material table's materials, joints `wheel`, `arm` or `weld`, and a drive. Every
  figure is the whole machine's, in units (m, kg, N, W, degrees), with its estimate noted. `MachineSpec::at_scale` takes
  it by the toy factor with the tank's laws (ADR 0107).
- **A machine is a host.** `add_machine` builds it as a `Vehicle` with no tank spec: the first part is the hull, the
  arm is laid by the vehicle's `Lay` as a gun is, and the other parts are its stations. `vehicles()`,
  `remove_vehicle`, the control selector and the mount all take it unchanged. Its loadout is empty.
- **The intent is the seam.** `Intent { throttle, lay, lay_to }` goes through `Bodies::command`, which tanks and turrets
  also take. The player's controller fills it from keys, the pad and the pointer; a CPU driver (#273) fills the same
  struct.
- **The wheel drive** (machine_drive.rs) follows the tank's `drive_law`. The engine's power goes through the driveline
  toward the throttle's speed, at most the lowest gear's pull, less rolling resistance; off the throttle the brakes
  hold. The pull is shared among the wheels in proportion to each one's contact load, as locked axles share it, and
  becomes each axle motor's speed and torque cap.
- **Tyres on pixel stairs** (machine_tyre.rs): the ground's colliders are cuboids, so a grade is a flight of steps, and
  a wheel meeting a step's lip gets a horizontal normal. A wheel would need mu > 0.94 to climb a 15 cm step. A contact
  hook gives a tyre's lip contact the line through the ground's column heights at x - r and x + r under the wheel,
  which is what a tyre wider than a step rides on.
- **Weld loads** are read from the joint's impulse over the solver substep (`dt / num_solver_iterations`). Rapier
  0.35 keeps the last substep's impulse; this was checked against a static bucket's weight.

The first machine is the **Loader**, a compact wheel loader: 5.5 t, 55 kW, 20 km/h, four-wheel drive, and a bucket
welded on a boom with a 40 kN breakout. It is light, slow and wheeled where the tank is heavy, fast and tracked, and its
bucket lifts and pushes the ground the guns break.

## Measured

In jp-play `machines_tests.rs` (native, x10):
- part masses are exact;
- 5.55 m/s on the flat against 5.56 governed, and the brakes stop it;
- over a 25% grade at 1.05 m/s with the boom at 35 deg;
- the boom ordered to 30 deg is within a degree at 1.9 s and holds 29.19 deg, in both facings; ordered past its limit
  it stops near 45;
- the bucket's weld carries about 825 N at rest, breaks when struck at its pins, and a 100 N weld breaks under its own
  load.

In the viewer (tools/machine-check.mjs, x10): the same speed, the 25% grade climbed in 17 s at 1.0 m/s, and the boom
within a degree at 1.95 s. The bucket shears off when the Loader runs into the end wall at 5.5 m/s. Tank 1 settles at
the same pose as on the train branch and tops out at the same speed. tank-check and mount-check pass with the Loader on
the tankfield.

## Known limits

- A 30% grade is marginal for the Loader: it gets most of the way up and slides back. The wheels are rigid discs with
  no tyre compliance or suspension, so a full-speed hit at the foot of a grade bounces it.
- Wheels get no loose-ground traction (the tank's tracks have it), so the sand pit is driven as rigid ground or not
  at all.
- A part that breaks off stays in its machine's collision group, so it does not collide with the machine it left.
- Welds break on force alone. Bending moment at the weld is not counted.
- The boom sags about 0.8 deg under its servo's stiffness.
- The tank's figures and drawing are not in data yet. Only its joints went through the shared parts.
