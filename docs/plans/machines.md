# Machines: motors, axles, attachments, limbs

Robin, 2026-11-04: "introduce the idea of machines and e.g. basic robots, things with limbs or propellors etc. Initially
the idea of a motor/axel that spins, you can attach e.g. solid objects to it, the motor, arms etc act exactly like they
would in real life, shear forces, torque etc, motor burning out and so on". Then: "whatever can be done easily and
cheaply without breaking internal physics, start with very basic machines". Ticket pixel-game-4#123. The design is
BRIEF 8.2; this file is the order of work.

## The constraint

ADR 0042 moves each body on the GPU through the tick as a free body. `kick` adds the pressure push as F/M and tau/I,
and the CPU's rapier step gets the push a tick late. A rapier joint alone would let the water push a paddle off its axle
inside the tick, with rapier pulling it back at the next one. That is a fight that can add energy. So the first
machines use only what a body record already carries (`com`, `im`, `ii`, `wm`, `wi` in bodies.wgsl and couple.wgsl),
and joints between two moving bodies wait.

## Stages

**M0: a driven axle.** The cheapest machine and nothing new for the solve.

- A pin tool: click a body to put an axle at that point, fixed to the world. The body becomes kinematic
  (`im = ii = wm = wi = 0`). The CPU sets its spin each tick and rapier moves it as a kinematic body.
- Its spin comes from the motor curve against the load: the pressure torque about the axle, from the per-body sums
  bodies.wgsl already makes (moved from the centre of mass to the pivot: tau_p = tau_c + d x F). Quasi-static, so
  omega = (V - R tau_load / k) / k, eased towards that a share per tick so a load that rises with speed cannot make it
  ring (the easing is a numerical constant, said so in the code).
- The winding heat and burnout as in BRIEF 8.2. A burnt-out M0 motor seizes (omega 0); free-wheeling waits for M1.
- Attachments: drawing a solid onto the rotor merges it into the mask.
- Panel: on/off/reverse, voltage, size class, with live speed, current, torque and winding temperature.
- Cases (recorded values, not stills):
  - unloaded, it turns at no-load speed;
  - a paddle in water turns slower than in air, and the water gets kinetic energy;
  - a paddle buried in sand stalls, heats at stall current and burns out within the datasheet's stall time;
  - a hot motor's no-load speed drops by the copper coefficient.

**M1: a free axle.** A pinned dynamic body, with its reference point moved to the pivot: `com` = pivot, `im = 0`,
`ii = 1 / I_pivot`, the coupling entries' r from the pivot, and `fall` replaced by gravity's torque about the pivot. The
CPU side is a rapier revolute joint to the world, with the late push applied as torque only.

- This gives water wheels in a current, pendulums, seesaws and doors, all solved implicitly with the water.
- The M0 motor drives an M1 axle as a torque per substep with inertia, the motor curve taken on the GPU from that
  substep's spin. A burnt-out motor runs free.
- Cases: a pendulum's period in air against 2 pi sqrt(I_pivot / (M g d)); a coasting rotor in water never speeds up
  (energy); an undershot wheel in a current turns.

**M2: stress and breaking.** For the one rotor body: shaft shear, root bending from the face pressures outboard of a
section, and spin stress. Each is set against the strength table, and a break goes through the fracture path. Shares
`tensile_strength_pa` with #122. A paddle spun up past its spin stress flies apart.

**M3: joints between moving bodies.** A motor on a cart, hinges, pistons, springs and pulleys. Coupling takes the late
push, measured before it is trusted. Wheels make a vehicle; a paddle wheel on a hull makes a boat.

**M4: limbs.** Multibody chains of servos (a position target, max torque, and the same heat model), and a simple
crawler. IK from the character crate sets the targets.

**M5: propellers in air.** Needs bodies coupled to the air grid (BRIEF 6.3). In water, propellers work from M0.

## Open (defaults in brackets)

- Power: an ideal supply or a battery that runs down [ideal supply first].
- Control: keys, a switch in the world, or a program [panel and keys first].
- The anchor: an axle fixed to the world regardless of the ground under it, or needing ground pixels [world first].
- Gears and belts: cheap in rapier as ratios, after M3.

## Status (7 Nov 2026, branch `machines`, pixel-game-4#272, ADR 0113)

A first cut, not in the stage order above. The tank showed that rapier joints between pixel bodies hold up on the GPU
path when the bodies are the vehicle's own. So the parts the tank was built from became general, and the first
machine is a vehicle described in data, not a pinned rotor in water.

- **Done, part of M3:** a weld, an axle (limits, a position servo or a velocity motor) and a slider in
  crates/bodies/src/machine.rs. The tank and the turret use them, and are unchanged bit for bit. Machines are described
  in data/machines.toml and driven through `Intent`. The Loader (wheels, a laid boom, a welded bucket) is on the
  tankfield and in the machine yard (`?start=machineyard`). The bucket's weld breaks under load or when struck.
- **Done, part of M2:** breaking at welds, on force only.
- **Not started:** M0 and M1 as written (axles pinned to the world, motor heat and burnout, coupling to the water), M4
  limbs, M5 propellers.

### Next

1. Loose-ground traction for wheels, as the tracks have it, so the Loader can work the sand pit.
2. A pin tool: put a powered axle in the world, M0, on the same `axle` part.
3. Tyre compliance, or a sprung axle on a `slider`, so a 30% grade and a hard landing are driveable.
4. The bucket as a tool: scoop and carry loose matter, not just push it.
5. The tank's figures into data/machines.toml, once the tracks are a joint kind.
6. A second machine that tests the parts differently, e.g. a buggy on sprung wheels or a crane on a long arm.
