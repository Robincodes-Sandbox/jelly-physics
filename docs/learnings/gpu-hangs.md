# GPU hangs that take the machine down

## 2026-10-07: wood drawn as an object froze the Mac

Robin drew a small piece of wood in the GPU viewer. The cursor froze, and the machine needed a restart.

Reproduced headlessly (`tests/gpu_bodies.rs`, `wood_lands_on_a_puddle_without_bouncing`):

- A plank fell through a 4 px puddle and the floor stopped it.
- The water's push from that tick (4,867 N on a 1 kg plank) landed two ticks late and was applied anyway.
- The plank left at 84 m/s.

What made that a hang: g2p's collision walk took `u32(2 |dx| / s) + 1` half-pixel steps, so its count came from the
particle's speed with no ceiling. A runaway speed meant billions of iterations per particle in one dispatch. A long
GPU job on macOS stalls the window server as well, so the whole machine freezes.

Fixed:

- g2p cuts a move over `WALK`, 16 cells (four times the `cfl`) short and stops the particle; non-finite speeds reset.
- The coupling drops non-finite forces and limits a push that opposed the body's motion (ADR 0041).

## What to look for in any headless run

- A body or particle speed far beyond what the scene can produce (a fall from the top of the box is about 10 m/s).
- NaN or infinity anywhere in a series.
- Substeps at `max_substeps`.
- A GPU tick much slower than its neighbours.
- A shader loop whose count comes from data rather than a constant or the box size.

Any one of these is a blocker. Fix it before the web build, because Robin's browser will find it.

## Still to do

- A test that scans the shaders and fails on a loop that isn't on a reviewed list.
- A watchdog in the viewer: pause and say so when a frame's GPU work runs past about 200 ms.
- Clean handling of device loss.
