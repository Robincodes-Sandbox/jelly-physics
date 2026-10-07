# 0042 Bodies in the pressure solve: one projection for matter and bodies, so energy never rises

Status: accepted, 2026-10-07. Replaces ADR 0041's coupling (the faces imposing the body's velocity, then added mass,
the reaction given back and the inelastic limit). The terrain stamp, the force sums, the push-out and the guards stay.

## Context

Robin: wood dropped on a thin puddle, "its like the water explodes all over the place", "from a small height too, it
should make barely a splash"; "conservation of energy is a given", "it can go down obvs, but ... it should never go
up"; wood dropped on wood "the whole thing explodes".

Under ADR 0041 the `faces` kernel gave a body's boundary faces the body's velocity, and the projection then moved
the matter out of the way whatever that cost: inside the solve the body had infinite mass. A plank of length L
closing a film h thick squeezes it out at about v L / (2 h), ten times the plank's speed or more, and the energy of
that jet came from nowhere. The stopgaps only damped what came back to the body late; the jet itself stayed.

## Decision

- **The body's velocity is an unknown of the projection** (Batty, Bertails and Bridson 2007; Robinson-Mosher,
  Shinar, Gretarsson, Su and Fedkiw 2008). The operator becomes A + K, with K = sum over bodies of j W j^T: j at a
  cell beside a body is the sum over its faces with the body of (n, r x n), with n from the cell into the body and r
  from the centre of mass to the face; W = rho_ref h^2 s (1/M, 1/M, 1/I). The result is an orthogonal projection in
  the kinetic energy of matter and bodies together, so a solve cannot add energy, and a light body gives way where a
  heavy one pushes. PCG keeps the multigrid preconditioner of A alone; K enters through two hooks in
  `solve.rs`: r -= K x after the first residual, q += K d after each operator apply (`couple.wgsl`, `couple`).
- **The body keeps its own velocity on the GPU through the tick.** For each substep:
  1. `fall` adds gravity, then `faces` sets the faces from it.
  2. The solve runs with the hooks.
  3. `force` sums the pressure as before, `kick` adds this substep's push to the velocity, and `faces` runs again,
     so the gradient sees the body as it now moves.
  4. `push` runs after the gather.

  At the start of a tick, `tick_open` takes the CPU's velocity and adds back the pushes from the ticks the CPU has
  not yet applied (a ring of 8); `tick_close` writes this tick's push into the ring.
- **Entries are built on the CPU when a body moves**, in slot order and by cell, so the solve is deterministic.
  There are at most 4096 a body and 65,536 in all. A cell two bodies share is applied in a second pass
  (`couple_shared`). A cell three bodies share is dropped.
- **The CPU's rigid step gets the same push, late** (`harness/src/bodies.rs`): as dv = F dt / M and dw = tau dt / I,
  with the displacement and turn it would have made since (`Bodies::kick`). It is reconciled against contacts: each
  rapier step records the contact's change of velocity (the change less gravity), and a late push is reduced, per
  component and of the same sign, by the contact pushes that came after it. A contact pushes only as hard as it must.
  A plank stopped by the floor before the water's late push arrives must not be pushed again.
- **Energy is measured only in tests.** Nothing tracks it at run time.

## Measured

`crates/harness/tests/gpu_bodies.rs`, the sandbox at 1.5 cm, waiting every tick. Energy is the kinetic and
potential energy of matter and bodies, J per metre of depth. Matter at tick t is paired with the body's record at
t + 1, since rapier gets tick t's push in the next coupling.

| case | before (ADR 0041) | now | band |
|---|---|---|---|
| a 100 by 16 plank onto a 3 px puddle from 13 px: matter KE at most | 73.1 J | 0.39 J, fastest particle 3.4 m/s | energy rise at most 2 % of the fall (5.05 J): 0.00 |
| the same from 160 px | | 0.72 J, rise 0.11 J against a 63.5 J fall | 2 % |
| a 40 by 12 block into a 110 px pool | | rise 0.00 J against a 4.78 J fall | 2 % |
| wood floats | 116.0 against 114.5 | 116.2 against 114.4 | within a cell (2) |
| the same, push 3 ticks late | 114.3 against 115.5 | 115.8 against 114.5, bob 1.4 | 2, bob 3 |
| a plank onto a 4 px puddle from 60 px, waiting every 3 ticks | rebound 1.4 px | 0.0 | 3 |
| a pour onto floating wood | 1.8 m/s | 1.03 m/s | 2 m/s |
| wood stops bobbing | 1.7 px | WRONG: 2.1 px in the last two of 8 s | 2 |

In the viewer (`tools/body-probe.mjs`, Metal): a plank onto a thin puddle throws water at 3.7 m/s at most, against
60 to 71 m/s before, and holds 120 fps. Wood dropped on wood, dry or wet, lands at 6 m/s and settles, with water at
most 1.2 m/s. `jp budget plank`: `bodies` 0.21 ms a frame against its 0.3.

## Open

- **Heave is underdamped** (the WRONG row). A dropped block heaves at about 1 s, against 1.2 s from its buoyancy
  and added mass, and the energy only falls. But a cycle takes a quarter of the swing, where radiated waves should
  take half or more (a plate this wide and shallow, damping ratio about 0.1). The stopgaps' damping hid it. Next:
  measure the radiated wave against the swing, and look at what the transfer (FLIP share) and the 2-pixel cells
  keep of short waves.
- A body on the ground under liquid still stays down (ADR 0041 Open): there are no entries on faces against the
  ground.
- Bodies against each other go through rapier only. A cell three bodies share is dropped from the coupling.

## CPU backport

The CPU projection is a PCG as well. Add K the same way: the same entries from the same stamp (the CPU code is
already in `live/bodies.rs`, `find_entries`), the two hooks in its iteration, and the body's velocity carried
through the substeps as here. With the CPU path the lag is one tick, and `harness/src/bodies.rs` serves as is.
Row in `docs/backport.md`.
