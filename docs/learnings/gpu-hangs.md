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

Then, same day:

- `crates/gpu/tests/bounded_loops.rs` scans every shader: no `while` or `loop`, and every `for` bounded by literals,
  UPPERCASE constants or the box's sizes, or on a reviewed list with the reason.
- Body face speeds are capped at 30 m/s before they reach the GPU, the stamp clamped to the box.
- The viewer's guard pauses and says why: two frames in a row over 0.5 s, a body past 30 m/s, matter past 30 m/s for
  half a second or past 200 m/s at once. A single fast reading is not a runaway: water squeezed from under a
  landing plank leaves at 60 to 70 m/s for a few ticks, and the first guard (one reading over 30) paused on it.
- `tools/body-probe.mjs` drives the viewer on Metal (`channel: 'chromium'` and `--use-angle=metal`; the old
  headless mode has only SwiftShader, and the viewer then quietly runs the CPU path) and records every frame.

## 2026-10-08: "crashing when blasting" was the guard

Robin: the viewer hung often when blasting with the hose. Nothing hung: the hose's full jet is 28.8 m/s by design
(ADR 0051), splashes run to 40, and the runaway guard paused anything over 30 m/s for half a second. The picture
froze with "paused: runaway" in the status line. Headless, the same blast ran a flat 2.6 ms a tick for 12 s.

When a new feature makes speeds on purpose, the guard's limit moves with it, derived from the feature's own ceiling
(`SPLASH` times the hose's top speed). Probe it in Chromium on Metal before calling it a GPU problem: read the status
line for "paused".

A jet against a wall runs faster than the guard's margin assumed (inspection round 2, bug 25): the 64 px hose fired
down beside the left wall puts water down the wall face at 40 to 77 m/s for most of a second, 40 ticks past the
guard's 52.6, substeps up to 11 of 64; sideways into the right wall, 58 m/s. Bounded, finite, no hang, and the guard
paused nothing because no run of 0.5 s stayed past 52.6. That margin is thin: the fix is the wall jet itself, not a
higher guard. `TRACE=<m/s>` on the inspect example writes every tick's ten fastest particles, which is how it was found.

2026-10-10, both fixed. The jet: particles the pour placed inside the rock sat there through the tick's substeps and
pulled the FLIP increment beside them; the pour now drops them (`pour.wgsl`). Then a rarer kick of the whole domain to
90 m/s and more, one run in seven: CG breaking down on a pocket of awake water sealed by sleeping cells, singular
(ADR 0060, bug 28). A speed that jumps everywhere at once in one tick is the solver, not the matter: run the case with
`SOLVER=<file>` (`case/solver_log.rs`) for breakdowns per solve and the sealed pockets at each.

Also: `dmath::sin` and `dmath::cos` are for material angles, |x| <= 90 degrees; `cos` is never negative. Anything that
turns all the way round uses `dmath::sin_cos`.

## Still to do

- Clean handling of device loss.
