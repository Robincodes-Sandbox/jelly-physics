# 0041 Drawn solids as bodies on the GPU path: moving terrain, the rigid step on the CPU

Status: accepted, 2026-10-07. Builds ADR 0036 section 1 and section 3 in a first form, with one change: the rigid
step stays on the CPU, in rapier (`jp-bodies`, ADR 0017), and the matter's push reaches it a tick or more late.
Robin: a solid drawn "falls as a physical object", and an "in place" checkbox keeps it as ground.

Amended 2026-10-07 by ADR 0042: the coupling below (faces imposing the body's velocity, added mass, the reaction
given back, the inelastic limit) is replaced by the body's velocity solved in the projection. The rest stands.

## Context

The viewer's GPU path had ground and liquids, no objects. ADR 0036 planned bodies integrated on the GPU, with a
contact spike still open. Rapier already steps bodies on the CPU for the CPU path, with contacts, sleeping and the
masks of ADR 0017. A body is a handful of numbers, so its step costs nothing on the CPU; what matters is how the
matter's push gets back to it.

## Decision

- **A body is moving terrain.** Each tick the CPU stamps every body into the GPU's terrain: cells and half-pixels
  hold 0 open, 1 ground, slot + 2 a body (`ground.rs`, `live/bodies.rs`), its colours into the picture.
- **Three kernels a substep, only while a body exists** (`shaders/bodies.wgsl`): `faces` gives the faces between a
  body cell and an open one the body's velocity there, so the projection moves the matter out of its way; `force`
  sums the pressure on those faces (`p = phi rho h / dt` from the divergence solve, plus the half cell of
  hydrostatic head to the face) into force, torque and a count of wet faces, in fixed-point atomics; `push` moves a
  particle left inside a body to the nearest open pixel within 6, at the body's velocity there.
- **The push comes back late.** The sums go through a ring of four readback copies, and each tick's push is applied
  once, whenever it lands (`harness/src/bodies.rs`, shared by the tests and the web build). Three things keep a lagged
  push from ringing:
  - **Added mass.** A wet body carries a disc of liquid across its longest side, `added_mass_share` of it
    (materials), scaled by its wet faces over its boundary faces. Forces act on it, gravity does not.
  - **The reaction given back.** The push measured over a tick includes the liquid's reaction to the body's own
    change of speed in that tick; the coupling adds back the carried mass times that change, as far as the forces
    applied asked for it (not a stop against the ground, whose reaction the ground takes).
  - **An inelastic limit.** Where the push opposed the motion the liquid saw in the measured tick, its impulse is at
    most what still stops that motion in the body's motion now, plus twice the body's weight in water over a tick
    (and that times half the longest side for torque). The squeeze of a plank landing on a puddle is many times its
    stopping impulse and lands after the floor has stopped it: applied whole it threw the plank off at 84 m/s
    (`docs/learnings/gpu-hangs.md`). Liquid takes energy out of an impact, never gives it back.
- **Drawing.** In draw mode a solid stroke becomes one body on release (`GpuView::body`, `Sim::add_shape`); with
  "in place" (E) it is fixed ground as before.
- **Guards** (the learnings note): non-finite pushes are dropped; a body's face speed is capped at 30 m/s and spin at
  30 m/s at its rim before it reaches the GPU; the stamp rectangle is clamped to the box. The viewer pauses on two
  frames in a row over 0.5 s, a body past 30 m/s, matter past 30 m/s for half a second or past 200 m/s at once.
- **Shading.** A body's pixel carries alpha 0xfe in the terrain table, and `view.wgsl` counts it as liquid depth, so
  water under a floating plank is not drawn as a fresh surface. Fixed ground still restarts the depth, as the CPU
  renderer does.

## Measured

`crates/harness/tests/gpu_bodies.rs`, the sandbox at 1.5 cm, a 40 by 12 block unless said:

| case | result | band |
|---|---|---|
| wood floats | centre 116.0 px against Archimedes 114.5, bob 1.7 px | within a cell (2), bob 2 |
| the same, push 3 ticks late | 114.3 against 115.5, bob 2.0 | as above, bob 3 |
| brick | on the floor | on the floor |
| wood through air | on the floor | on the floor |
| a pour onto floating wood | fastest 1.8 m/s | 2 m/s |
| a 6 by 4 piece | bob 1.7 px | 2 |
| a plank onto a 4 px puddle from 60 px | rebound 1.4 px | 3 |
| a 100 by 16 plank onto a 3 px puddle from 160 px | 6.9 m/s, rebound 0 | its fall's speed, 3 px |
| wood on the floor, water filled over it | WRONG: stays at 10.6 px against 113.5 | within a cell |

`tools/body-probe.mjs` draws the same cases in the viewer on Metal, ten readings a second: bodies at most 7.8 m/s,
no guard trips.

## Open

- **A body on the ground under liquid stays down** (the WRONG row). No pressure reaches a face against the ground.
  A seep, the liquid at the nearer end of the contact reaching under at its pressure
  (`target/wip/bodies-seep.wgsl`, not committed), gave 15.9 N, the exact buoyancy, in the first tick. After that it
  averaged 8.1 N under noise of plus or minus 100 N: lifting a cell opens a gap the liquid must rush into, and that
  suction, read a tick late, pulls the body back. Next: damp the seep's own motion term, or let the coupling see a
  resting contact.
- **The splash** (solved by ADR 0042: 3.7 m/s at most in the viewer). Water squeezed out from under a landing plank leaves at up to ten times the plank's speed, as a
  flat plate slamming water does (60 to 71 m/s in the viewer, 29 m/s in the test) for about 0.4 s. The substeps rise
  to keep it under the CFL, and frames go from 8 ms to 45 to 90 ms: a hitch, not a hang. The body's faces drive the
  projection as if the body could not be slowed, so this jet's energy is not paid for by the body; the energy band
  for this coupling is still to write.
- Bodies against each other go through rapier's contacts only; their faces don't see each other in the matter.
- Grains as a body's surroundings: the faces hold the projection, not the friction (ADR 0036 section 1, step 2).

## CPU backport

The CPU path has rapier bodies already (ADR 0017), coupled to its own matter by ADR 0029's proposal, never built.
The GPU's coupling (`harness/src/bodies.rs`) is written against `Live` only through `body_forces` and `set_bodies`;
a CPU port would sum the same face pressures from the CPU projection and could reuse the coupling as is, the lag
then one tick. The kernels map to loops over cells and particles. Row in `docs/backport.md`.
