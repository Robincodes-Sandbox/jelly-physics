# 0016 The sandbox page, and the world's bottom edge

Status: accepted, 2026-10-05.

## Context

Robin needs something to play with that never opens a native window (the GPU live window steals focus), at the
1.5 cm play pixel (ADR 0015). Playing means holes get cut in floors; with no edge, water falling through one falls
forever and the matter grid, sized to the particles, stretches after it: 11 to 55 ms a tick within a second.

## Decision

1. `public/index.html` is the sandbox: one pane at 1.5 cm on the CPU reference in wasm, scenes sandbox (default),
   dam break, sand pour, strata. The palette comes from the material table. Left-drag pours loose matter, one
   row a tick at 60 rows/s (0.9 m/s out of the brush), or paints fixed matter; right- or shift-drag erases. Paint
   and erase are stamped along the path since the last tick, half a brush apart. The brush is 4, 8 or 16 px.
2. The pointer goes through the same commands the scenes use (`Pour` for one tick, `Fill`, `Erase`), queued in the
   wasm shell and applied with the next tick. The shell's `jp_step` no longer stops at the scene's duration.
3. The world's bottom edge is y = 0. A particle below it after the matter step has left the world: removed, its
   mass added to `Sim::outflow_kg`, which is hashed. Mass is conserved as particles plus outflow. Every judged
   scene has its floor at y = 0, so none loses anything.

## Consequences

- Test `edge.rs`: a 40 by 20 px pool drained through a hole loses over half its mass to outflow, none goes below
  y = 0, and particles plus outflow match the start to 1e-9.
- All hashes change by the outflow word: dam break 0.1 m 60 ticks is `31294697f8083d87`, native and wasm.
- In the browser 2000 particles in the sandbox cost 10 to 12 ms a tick, near the 16.7 ms of real time; the
  matter grid spans every particle. Grids per active region (STATE, scale) are what makes a full sandbox play.
- The three-size comparison moves out of the viewer into the report.
