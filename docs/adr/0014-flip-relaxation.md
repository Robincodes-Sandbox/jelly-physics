# 0014 Liquids keep their own motion: FLIP relaxed to the grid over 0.05 s

Status: accepted, 2026-10-05.

## Context

Robin's verdict on the live view: the water reads as a heavy blob with no splash. Two causes. The renderer hides a
lone particle (ADR 0013's field needs half a particle a pixel), and the APIC transfer replaces each particle's
velocity with the grid's every substep, which averages away everything smaller than a cell: a sheet thrown off the
far wall stays a smooth ribbon, never breaks into drops.

FLIP keeps the particle's velocity and adds the grid's change. Pure FLIP is noisy; the usual fix is a fixed blend
(0.95-0.99 FLIP per substep). A per-substep fraction makes the damping depend on how many substeps a tick takes,
which is a number of the solver, not of the water.

## Decision

1. Liquids take `v = a (v + u_new(x) - u_old(x)) + (1 - a) u_new(x)`, with `u_old` the grid straight after P2G,
   extrapolated three layers like `u_new`. The affine part stays APIC's. Grains and elastic matter keep pure APIC:
   their friction and stress are applied on the grid and must stay applied.
2. `a = t / (t + dt)` with `flip_relax_s = 0.05`: a particle's departure from the grid decays over 0.05 s, whatever
   the substep. Implicit Euler, so no platform `exp` in the reference.
3. 0.05 s is measured: at 0.2 s and 1 s still water keeps 8 and 11 mm/s of noise after 4 s (the rest test's limit
   is 5); at 0.05 s it decays.

## Consequences

- Dam break at a 1.5 cm pixel against APIC: holes 0.0126 to 0.0057, roughness 0.0523 (WRONG) to 0.0469, back wall
  0.65 to 0.59, front speed unchanged; gate depth stays WRONG at 0.59 H. At 0.05 m the back wall passes (0.75 to
  0.58). The sheet off the far wall breaks into drops.
- 15 to 45% more time a tick: the extra extrapolated copy and gather, and more substeps because the flow keeps its
  speed (1.5 cm: 3.4 to 4.9 ms).
- The GPU solver is still pure APIC. Porting the same rule is a copy of the post-P2G field and one more gather in
  G2P; until then the two paths differ in behaviour, not only in hash.
- `jp film <scene> <s> <seconds> <out.mp4> <relax s,...>` stacks runs at several relaxation times; 0 is APIC.
