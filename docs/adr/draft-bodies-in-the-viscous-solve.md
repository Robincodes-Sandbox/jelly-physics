# Draft: bodies in the viscous solve

Status: draft, 2026-11-06, branch `bodyvisc` (pixel-game-4#209). Extends ADR 0042 (bodies in the projection) and
ADR 0047 (stiff liquids in the projection). GPU first (ADR 0035). Plan and numbers: `docs/plans/bodyvisc.md`.

## Context

`classify` marks body cells solid, and the viscous rows held a solid face at zero, so a body felt no viscous stress:
tar and honey could not hold a body by shear, and the flight-side capture law (`objects`, Codex) had nothing to
hand over to. The audit `docs/audits/2026-11-06-one-physical-system.md` (#208) asked for one contact law; this is
its viscous half.

## Decision

1. **A body is a moving wall to the viscous rows** (`visc_wall.wgsl`). At a body's face the wall holds the body's
   velocity there, v + w x r: across the wall the face's own value, along it the ghost 2U - u, as ground holds 0.
2. **The body's velocity is an unknown of the viscous solve, as it is of the pressure solve (ADR 0042).** After each
   colour of each red-black sweep, `vbody` solves the body's 3x3 row (M + sum a j j^T) X = M X0 + sum a u_f j
   directly. The sweeps are then block Gauss-Seidel on one symmetric positive definite system, matter and bodies
   together, so the viscous step can only take energy out. Its impulse M (X - X0) / dt goes into the same force
   sums as the pressure's, and couple.wgsl's kick applies it.
3. **A body is stiffened as the viscous faces beside it are (ADR 0047 extended).** The projection weighs a viscous
   face 1 / (rho + 4 k mu); a body was left at 1 / M, so in honey the stiffened pressure pushed a sinking body up
   (on master a brick disc rose through 73 Pa s honey at 0.090 m/s). Each body gets E, the mean (rho + 4 k mu) / rho
   over its wet entry cells. Its weight in the projection is divided by E, and the force kernel divides p by E. With
   no viscous liquid E is 1 and the path is unchanged bit for bit.
4. **The matter's push is made over the rigid step as a force (amends ADR 0042's CPU application).** Rapier steps 8
   substeps a tick with gravity spread over them. A velocity change at the step's start lifts a held body by
   g dt (n - 1) / 2n, 0.0715 m/s, against what its velocity says. `Bodies::kick` now applies F = m dv / dt and
   tau = I dw / dt for the coming step. The late part's move is swept against the ground and stops short of it
   (pixel-game-4#219).

## Consequences

- Water is unchanged within the sawtooth term (the disc's fastest sink 1.432 against master's 1.462 +- 0.0715).
  A disc dropped into honey adds no energy.
- Tar holds a body only as well as the sweeps converge (ADR 0047 Next). At 16 sweeps the block slides at 2.95 times
  the film-shear law; at 32 sweeps it is 1.02.
- Open: a disc settling in honey hardly follows the viscosity (0.073 m/s at 73 Pa s, 0.065 at 146, where Stokes
  halves it). See the plan for what has been measured and what is suspected.
- Cost: one single-workgroup dispatch a body row a colour, 32 a substep at 16 sweeps, only while a body and a viscous
  liquid share the box. On Metal a 9 KB workgroup array cost 0.15 ms a dispatch however little the kernel did with
  it, so the reductions use one 256-float row.
- CPU backport: the CPU projection has no bodies in it yet (ADR 0042's backport); this follows it there.
