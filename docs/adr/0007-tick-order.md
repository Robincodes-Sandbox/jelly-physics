# 0007 The order of a tick

2026-10-05. Accepted.

## Decision

One tick of 1/60 s runs these stages in this order. A stage that has no solver yet is absent, not stubbed.

| stage | built | reads | writes |
|---|---|---|---|
| apply commands, in the order given | M0 | the command list | world, emitters |
| emitters (pours) | M0 | emitters | particles |
| mobilise | | world pixels, last tick's motion | particles, bodies |
| rigid step | | bodies, last tick's fluid forces | bodies |
| matter step, substeps by CFL | M0 | particles, world pixels, bodies as moving boundaries | particles, forces on bodies |
| air step | | air cells, particles, bodies | air cells |
| heat step | | everything with a temperature | temperatures, queued phase changes |
| phase changes | | the queue | moves matter between families, mass and energy exact |
| fracture and connectivity | | bodies, ground | bodies, particles |
| settle | | particles, bodies | world pixels, sleep flags |
| activity bookkeeping | | everything | chunk wake and sleep |
| snapshot and hash | M0 | everything | nothing in the simulation |

## Reasons

- This is brief 4.4's order. Its consequences, accepted: a body sees the fluid's force one tick late (rigid before
  matter, stable and standard); a fire sees this tick's spilled fuel (matter before air); phase changes happen after
  every transport step, so a solver never sees matter change family under it.
- Commands first, so a tool's effect is simulated in the tick it is sent. A replay is the initial state and the
  stamped commands, so this is also the point a replay re-enters.
- Emitters are commands that last: they run straight after commands so a pour started this tick emits this tick.
- Snapshot last: the renderer never sees a half-ticked world.

## Test

`crates/sim/tests/tick_order.rs`: a fill sent on a tick is in free fall at the end of it (vy = -g dt), which fails if
the solver ran before the commands. Each stage adds an ordering test when it is built.
