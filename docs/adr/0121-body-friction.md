# 0121 Body friction: a body's faces take part in the grains' friction solve

2026-11-08, bodyfriction, pixel-game-4#313 (plan `docs/plans/bodyfriction.md`). Builds on ADR 0038 (grain friction),
ADR 0042 (bodies in the pressure solve) and ADR 0119 (the bearing lock, `matter.body_friction`'s first form).

## Context

friction.wgsl `faces` gives every face touching a SOLID cell mobility 0. A face between two of a body's cells keeps
the 0 grid.wgsl `forces` gave it, so a corner row under a body holds the sand against a still wall, not against the
body. Grain friction then never pushes tangentially on a body: a block launched across sand is stopped only by
ploughing, and a footing resists no turning. ADR 0119's `react` added the rows' kept impulses on body/open faces to
the body's force a substep late. It left out the faces inside the body, where the corner rows' shear acts, and the rows
still treated the body as immovable, so they only ever had to stop the sand.

## Decision

`matter.body_friction` (GPU only) now means:

- **Body faces are boundary values with the body's mobility.** Before the friction ops, grip.wgsl `open` copies each
  body's centre, velocity, spin and mobilities h^2 s / M and h^2 s / I into the friction rows; `mark` tags each face
  between a body's cell and an open cell, or between two of the same body's cells, with the body's slot. In the sweeps,
  such a face reads the body's velocity at its centre (`velf`), and a row's stiffness gains n_b j W j^T for its first
  body, j = sum over its body faces of c (t, r x t). n_b is the body's count of faces against matter: mass splitting
  (Tonge, Benevolenski and Voroshilov 2012), so the rows of a colour acting on one body together never overshoot it.
- **The body moves inside the solve.** Each row adds j dp into its body's sum (gsum, integer atomics, deterministic).
  The first 256 lanes of every sweep dispatch fold the previous colour's sum into the next colour's velocity, so a row
  sees the body as the rows of two colours back left it. The warm start's impulses go into the body first (`begin`).
- **The impulse goes back through the same path as the normal push.** After the friction (and the lock's `after`),
  grip.wgsl `push` sums every tagged face's final impulse, the four rows round it as `apply` does, into the body's
  force sums as -lambda h^2 s / dt with its torque, then couple.wgsl `kick` and bodies.wgsl `faces` run. The sand's
  faces got exactly -c lambda h^2 s of momentum from the same lambdas, so momentum is exact to the force sums' fixed
  point, as the pressure's is. ADR 0119's `react` is gone.
- **What stays held:** faces against terrain, faces between two bodies and between a body and terrain keep mobility 0
  and their velocity (zero). A row touching two bodies couples to the first; the second's faces are held at its
  velocity, and `push` still gives it its share. Rapier owns body against ground and body against body.
- **The lock:** the bearing lock's held faces are free faces to the friction (its `back` restores their weights first)
  and `after` zeroes them, so under a locked footing the body's friction reaction goes into the earth, as against
  terrain. Nothing in the lock changed.
- **Bounded:** in-solve body velocity clamped to 30 m/s (couple.wgsl MAX_SPEED); each atomic add clamped; non-finite
  mobilities read as 0. The fold is a fixed 256-lane step; no loop takes its count from data.
- **Off costs nothing:** the list that runs without it is its own module, the hooks empty (friction_grip_off.wgsl).
  Left in behind a uniform test they made the rows 24% slower on sand.

## Not covered: pixel-game-4#311

#311 is the normal half of the same gap on another path: bodies.wgsl `push` puts grains found inside a body back out
at the body's velocity and `faces` holds them there, and neither change of momentum reaches the body. This ADR covers
only the friction rows' impulses. #311 fits the same way: `push` adds m (v_body - v_particle) / dt for each particle it
moves into the body's force sums (integer atomics, before `tick_close`), so that path is exact too. It stays a ticket of
its own.

## CPU backport

The CPU friction (jp-matter granular.rs) has no body coupling, and the CPU projection has none either (ADR 0042's
backport). Backport after that one: the same tags from `find_entries`' stamp, the body's velocity carried through the
rows' Gauss-Seidel (no colours, so no fold or splitting needed), and the impulse into `harness/src/bodies.rs`'s push.
Row in `docs/backport.md`.

## Measured

`tanksand_footing` x2.5, a 40 x 9 px steel plate launched at 2 m/s along the sand, lock off: it stops after 0.332 m
against Coulomb's v^2 / (2 g tan(phi)) = 0.314 m, from 1.914 m (6.10 times) before. The eccentric plate's turn
(-431 mrad against -407) and the parked tank's creep (7.5 mm over the last 5 s against 7.0) do not change: they are the
normal stress's, not the friction's. With the lock on the slide stops at 0.43 of Coulomb (open). The whole table and
the series are in `docs/plans/bodyfriction.md`; `crates/harness/tests/gpu_body_friction.rs` holds the slide.
