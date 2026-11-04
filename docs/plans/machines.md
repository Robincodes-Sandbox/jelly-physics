# Machines: motors, axles, welds, limbs

Robin, 2026-11-04: "introduce the idea of machines and e.g. basic robots, things with limbs or propellors etc. Initially
the idea of a motor/axel that spins, you can attach e.g. solid objects to it, the motor, arms etc act exactly like they
would in real life, shear forces, torque etc, motor burning out and so on". Ticket pixel-game-4#123.

## What is already there

- Rigid bodies are rapier2d 0.35 on the CPU (ADR 0017), drawn into the matter as moving terrain (ADR 0041) and in the
  pressure solve as unknowns (ADR 0042), so a body pushes water and water pushes back, energy-safe.
- rapier has revolute and fixed joints with motors (velocity or position target, max force), and multibody joints
  (reduced coordinates) for chains. None are used yet.
- Bodies break by rounds only (ADR 0064). Breaking under load is #122, and its strength properties are shared with
  machines.
- The character crate has a skeleton and IK (ADR 0065, 0069), for later use with limbs.

## The catch

ADR 0042 moves each body on the GPU through the tick as a free body: `kick` adds the pressure push as F/M and tau/I,
and the CPU gets the push a tick late. A body pinned to an axle is not free. Inside a tick the water would push the
paddle off its axle, and rapier would pull it back at the next tick. That is the kind of fight that adds energy.

The fix for one rotor on a world pin is clean. Its mobility is rotation about the pivot only: in K = sum j W j^T use r
from the pivot and W = rho h^2 s (0, 0, 1/I_pivot), with I_pivot = I_cm + M d^2. `kick` turns the body about the pivot
and adds the motor torque each substep, computed on the GPU from that substep's angular velocity. Chains (an arm on an
arm) need articulated mobility. At first they take the late push only, the same as contacts, and the GPU treats the
links as pinned to where the CPU left them.

## The physics

Every number comes from a table with a source, in `data/machines.toml`, the same as the materials.

- **DC motor** (permanent magnet): I = (V - k omega) / R and torque = k I. That gives the straight line from stall
  torque at standstill to zero torque at no-load speed. One k serves as both torque and back-EMF constant in SI.
- **Heat:** the winding takes I^2 R into its own heat capacity and passes it to the case through a thermal
  resistance. The case is a body in the heat system, so a motor under water runs cooler (check that bodies carry a
  temperature; if not, that is part of M1). Copper's resistance rises 0.39 % per kelvin, so a hot motor is weaker.
- **Burnout:** past the insulation class (B 130, F 155, H 180 C), the winding opens and the motor stops for good. A
  stalled motor puts all of V^2/R into heat, so stalling it in sand burns it out in seconds. That falls out of the
  model and is not scripted.
- **Shaft:** torsional shear 16 T / (pi d^3) against the shaft's shear strength; past it the shaft snaps.
- **Arm:** bending at the root, 6 M / (w t^2) for a rectangular section (w is the depth into the screen), against
  tensile strength. This is the same beam rule as #122.
- **Weld:** the joint's reaction force over its area against the weaker side's strength. Read it from the rapier
  joint's impulse each step (check the 0.35 API). The weld breaks into two bodies.

## Stages

- **M1: a motor on a world pin.** One body, a revolute joint to the world, the DC curve, winding heat and burnout,
  and the pinned mobility in the GPU coupling. Cases, from recorded values:
  - A free motor reaches its no-load speed.
  - A paddle in water settles where torque meets drag, and the water stirs.
  - A motor stalled in sand burns out within the datasheet's stall time.
  - A hot motor runs slower.
  - Energy: a coasting rotor in water never speeds up.
- **M2: welds and snapping.** Fixed joints between bodies; shaft, weld and arm loads against strength; a break leaves
  two bodies or debris. Shares the strength data with #122.
- **M3: a motor between two bodies.** The reaction torque turns the frame. Wheels on ground make a vehicle; a paddle
  wheel on a hull makes a boat.
- **M4: limbs.** Multibody chains with servos (position target, max torque, the same heat model), and a simple crawler.
  IK from the character crate sets the targets.
- **M5: propellers in air.** The air grid (ADR 0052) is not coupled to bodies, so a fan or rotor in air gives no thrust
  yet. That needs momentum from a body into the air and back. Water propellers work from M1/M3.

## Tools

- A pin tool: click a body to put a motor axle there. The motor goes to the body behind it, or to the world.
- A weld tool: drag from one body to another.
- A motor's panel: size class from the table, voltage, on/off/reverse. Its speed, current and winding temperature are
  shown live, so burnout is something you watch coming.

## Open (defaults in brackets)

- Power: an ideal supply or a battery that runs down [ideal supply in M1, battery later].
- Control: keys, a switch in the world, or a program [panel and keys first].
- Gears and belts: ratios trade speed for torque and are cheap in rapier, but no stage is set for them yet.
