# Bodyvisc: bodies in the viscous solve

Ticket pixel-game-4#209, branch `bodyvisc`. From the audit `docs/audits/2026-11-06-one-physical-system.md` (#208):
`classify` marks body cells SOLID and the viscous solve held those faces at zero, so a body felt no viscous stress.
The aim is that a body caught by tar or honey is held by shear, as Codex's flight-side capture law (`objects`) hands
it over.

## What is built

- **A body is a moving wall to the viscous rows** (`shaders/visc_wall.wgsl`, `viscosity.wgsl` `row`). At a body's
  face the wall holds v + w x r: across the wall the face's own value, along it the ghost 2U - u (twice the pull).
  The body's velocity and spin sit in a row of 8 floats at fv's tail (`body_row`).
- **The body's row is solved with the faces** (`shaders/bodyvisc.wgsl`, `crates/gpu/src/bodyvisc.rs`). Each link l
  (a solved face f beside wall face g of body b) carries a = dt s mu pull and j = (e, r x e). After each colour of
  each sweep, `vbody` solves (M + sum a j j^T) X = M X0 + sum a u_f j directly (Cramer, 3x3), so the sweeps are block
  Gauss-Seidel on one symmetric positive system: energy can only fall. `vclose` books M (X - X0) / dt into the
  force sums, and couple.wgsl's kick then applies it as ADR 0042 applies the pressure.
- **Bodies stiffened as the faces beside them are** (`stiffen`, ADR 0047 extended). The projection weighs a viscous
  face 1 / (rho + 4 k mu). A body was left at 1 / M, so in honey the pressure, scaled up by the stiffening, pushed the
  body up through the liquid it should sink in (on master a brick disc rises through 73 Pa s honey at 0.090 m/s).
  Each body now gets E, the mean over its wet entry cells of (rho + 4 k mu) / rho, in `Body.pad` (0 for 1): couple.wgsl
  divides the body's weight by E, the force kernel divides p by E and leaves the hydrostatic term. Inside one liquid
  every weight then scales alike and the push is what it would be unstiffened. Dividing by 1.0 is exact, so without
  a viscous liquid the path is bit for bit as before.
- **The rigid step makes the push over its substeps** (`Bodies::kick`, `scene/src/bodies.rs`). Found here, applies to
  every body: rapier steps 8 substeps a tick (`solver_iterations`), with gravity spread over them, while the matter's
  push was a change of velocity at the step's start. A body held at steady push P = m g then rises
  g dt (n - 1) / 2n = 0.0715 m/s against what its velocity says, and the GPU sees the velocity, not the motion. In
  tar the end-of-tick velocity read -0.0073 m/s while the block climbed at +0.064; in honey the disc read -0.160
  while it sank at 0.089. The push is now `add_force` for the coming step (F = m dv / dt, tau = I dw / dt), the late
  part's displacement kept, and the contact record takes the in-step push out. After it, velocity and motion agree
  (tar -0.0074 and -0.0074, disc -0.1076 and -0.1079).
- **The late move stops at the ground** (`crates/bodies/src/late.rs`, pixel-game-4#219). The late part's move was a
  `set_translation` through the ground: the objects 1b trace's grenade, at rest on the pool floor, was kicked
  -0.4 and -0.3 m/s six frames late into the 8 px floor and removed as outflow. The move is swept with a shape cast
  against the fixed colliders and stops a contact slop short of the first face. A hit on a face with ground behind
  it (a seam between ground rectangles) stops it only if the whole move would also end deeper in the ground. Without
  that rule a box kicked along the floor across the 256 px seam stopped at 0.0597 of 0.1 m. Test:
  `rigid.rs` `a_late_push_into_the_ground_stops_at_the_ground`.

## Cost

`jp budget plankhoney --kernels`, a by-name workload made for the measurement and not committed: the plank
workload with honey poured over it in place of water, so a body is in a viscous liquid. GPU 84 to 91 % busy (four
other agents), so the figures are not a verdict. vbody a substep, at 16 sweeps (32 body rows):

| version | vbody ms a substep | a dispatch |
|---|---|---|
| nine-row workgroup array (9 KB), nine tree sums | 5.6 | 0.175 |
| one 256 row, nine sums | 0.617 | 0.019 |
| A summed once in vopen, three sums in vbody | 0.454 | 0.014 |

At 32 sweeps, which passes the tar case (1.02 of the law), against 16, two runs each (GPU 91 to 98 % busy):

| sweeps | vbody ms a substep | viscosity.sweep ms a substep | viscosity phase ms a frame (allocation 0.60) |
|---|---|---|---|
| 16 | 0.495, 0.434 | 0.419, 0.438 | 1.75, 1.87 |
| 32 | 0.917, 0.987 | 0.902, 0.797 | 3.21, 3.60 |

Both scale with the sweeps; the body rows are about half the phase. The viscosity phase is over its allocation at
16 already, with a body in honey; without one vbody does not run.

The 9 KB array was the cost by itself: stiffen, which uses two rows of it, took 0.160 ms with its entries loop
removed, and 0.007 with a 512-float array of its own. The rest is the walk over the links. Caching them would need a
link buffer, and the stage is at ten storage buffers.

## Cases (`crates/harness/tests/gpu_bodyvisc.rs`)

Laws in the doc comments. Native, Metal, waiting every tick; four other agents on the GPU, but the runs are
deterministic (two runs of the disc gave the same series to the last digit).

| case | law | master | now |
|---|---|---|---|
| disc in honey 146 Pa s between walls, sink 3 to 6 s | Faxén 0.0413 m/s, Re 0.10 | (rises) | 0.0654, 1.58: WRONG, ignored |
| the same at 73 Pa s, 4 to 8 s | Faxén 0.0826 | rises at 0.090 | 0.0732, 0.89 |
| disc in water, fastest sink | master 1.462 +- 0.0715 | 1.462 | 1.432 |
| block between tar films 2 cells thick | film shear 1.86e-3 m/s | 2.2e-4 | 5.5e-3, 2.95: WRONG, ignored |
| the same at 32 / 64 / 128 sweeps (diagnostic) | | | 1.89e-3 / 1.77e-3 / 1.77e-3 |
| disc dropped into honey, energy | rise at most 2 % of the fall | | rise 0.000 J, fall 25.8 J |

### Why the Stokes disc is WRONG

The speed hardly follows the viscosity: 0.073 m/s at 73 Pa s, 0.065 at 146, where the law halves it. More sweeps
make it faster, not slower (146 Pa s: 0.065 at 16, 0.076 at 64), so it is not convergence. Measured split of the
vertical push (diagnostic, the viscous part routed to the spare force word): total 11 to 19 N against a 12.6 N
weight, viscous -1 to -6 N, downward. Stokes flow round a cylinder puts about half the drag in shear, upward. So the
liquid along the disc's sides is moving down faster than the disc. With the viscous push not booked at all the disc
sinks at 0.042, Faxén's number, which is a coincidence of the pressure side, not a result. The earlier match at
73 Pa s (1.02) was two errors cancelling: the rapier lift above (0.0715) and drag at half the law.

Suspects, not yet measured: the cells the disc leaves above it are empty for a substep and honey falls into them
(the stamp moves a whole body's cells; the projection sees air there), so the liquid next to the top and sides is
falling; and the slip/overfill passes acting on cells beside a body. Next: record the face velocities along the
disc's sides and above it against the body's v for a few ticks, and the fill of the cells it vacates.

### Why the tar block is WRONG

ADR 0047's finding 3, unchanged by this branch: red-black Gauss-Seidel at tar's k nu (about 900 a substep) leaves a
fixed share of each substep's gravity kick. The coupling itself is right: at 32 sweeps the block slides at 1.02 of
the film-shear law. Solving the body's row after each colour (rather than each pair) took 16 sweeps from 4.0 to 2.95
times the law and the honey disc from 1.33 to 1.01 at 73 Pa s.

## Decisions for Robin

1. The rapier lift fix touches every body (water too: the water disc's fastest sink 1.462 to 1.432). Keep it?
2. Tar needs more sweeps or a better solver (ADR 0047 Next). 32 sweeps passes the tar case and doubles the viscosity phase with a body in it, 1.8 to 3.4 ms a frame (Cost).
3. Stiffening bodies (extending ADR 0047) is a fix to master's buoyancy in any viscous liquid.
4. The audit's "0.1 m/s in honey" is Re about 37, not Stokes: not a Stokes check.

## Limits

- `crates/gpu/src/lib.rs` was 624 lines before this branch, already past the 600 hard limit; it is 631 now, the
  bodyvisc attach and its bind. It wants splitting on its own branch.
- Entries cap at 4096 a body (ADR 0042); `vbody` reads at most 16 rounds of 256. A body with more entry cells has
  the rest left out of its viscous row.
- No CPU path: the CPU projection has no bodies in it yet (ADR 0042 backport).
- `crates/bodies/src/lib.rs` is 441 lines (435 on master), the sweep in its own `late.rs`.
- ADR draft: `docs/adr/draft-bodies-in-the-viscous-solve.md`.

## Status

- [x] cases written, master numbers (commit 81b5e51)
- [x] moving-wall coupling, body row, stiffening
- [x] rapier lift fix
- [x] late move swept against the ground (#219)
- [x] workgroup reduction cost found and cut
- [x] gate green at 0973d0a (194 passed, 5 ignored); `jp cases thick --gpu` the same PASS/WRONG set as
  `docs/perf/post-astra/cases-gpu.txt`
- [x] wasm (4256103): GPU 3,599,435 to 3,636,253 bytes (+36,818), single-thread +92, threaded -1,370
- [x] branch viewers published; viewer-check passes on the GPU and CPU paths at 4256103; game-check WRONG only the
  known walk, fire-recoil, blast-ground and pool, mass ok
