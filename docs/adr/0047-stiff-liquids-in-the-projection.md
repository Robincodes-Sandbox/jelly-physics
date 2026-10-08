# 0047 Stiff liquids in the projection, and the Stokes cap on the GPU slip

Status: accepted, 2026-10-07, in part: the projection and the slip are built; the viscosity solve's convergence at
tar's stiffness is not (Next). Amends ADR 0039 and 0046. GPU first (ADR 0035).

## Context

Robin: gravel dropped on tar sinks quickly where it should pile on the surface; tar dropped on a puddle lets the water
come up through it; tar reads far too liquid overall. Cases written first (`data/cases/12-thick.toml`):

- `thick/gravel-on-tar`: tar 10 px deep, gravel poured on it. A 1.5 cm stone sinks through 1e5 Pa s at Stokes'
  g d^2 drho / 18 mu, about 2 um/s. Before: the gravel's mean height fell from 15.8 to 8.6 px in 6 s while tar's top
  rose from 10 to 18.
- `thick/water-under-tar`: water under tar, at rest. Before the Stokes cap water rose through.
- `thick/tar-on-puddle`: tar poured on a puddle 4 px deep.

Three findings, each from a measured series:

1. **The GPU slip had Newton drag only.** A particle in a mixed cell moves at its terminal speed relative to the
   cell. The CPU's `slip.rs` takes min(Newton, Stokes); the GPU took Newton, so water rose through tar at
   centimetres a second whatever tar's viscosity.
2. **The projection did not see viscosity.** Gravel sank at the same rate with tar at 1e4, 1e5 and 1e6 Pa s, and
   with the slip off. With the overfill correction off it sank further (to 5 px): the grid flow carried it in. The
   projection treats every face alike, so a heavy pile's projected flow pushes into tar's faces; the viscosity after
   it (ADR 0046) stops the tar faces but not the gravel faces beside them, and grains pack into tar cells. The
   correction then pushes the tar up and over.
3. **The viscosity solve does not converge at tar's stiffness.** With the two fixed above, the tar pile on the
   puddle flattens from about 12 px to a pancake in 6 s; lubrication theory gives about 0.07 px/s. Its mean height
   at 6 s with 16, 64 and 256 red-black sweeps: 5.1, 7.5, 11.1 px. At 1.5 cm tar couples k nu about 450 a substep;
   Gauss-Seidel's slowest mode over a pile N cells across decays like 1 - pi^2 / N^2 a sweep, so a fixed sweep count
   leaves a fixed fraction of each substep's gravity kick, a creep that no longer depends on the viscosity.

## Decision

**Stokes cap on the GPU slip** (finding 1): `viscosity_mu.wgsl` `slip_mu` writes each cell's mass-weighted
viscosity over its density into the second half of `slipc`; g2p's `slip` takes min(Newton, g d^2 drho / 18 nu) where
it is set. `mix.wgsl` zeroes it each substep, so it is 0 with no viscous liquid in the box.

**Viscous faces weigh in the projection** (finding 2): before the projection, each face the viscosity will solve
has its weight in the pressure matrix and the gradient changed from 1 / rho to 1 / (rho + 4 k mu), the diagonal of
its own viscous row. This is the diagonal approximation of the coupled Stokes solve's Schur complement. Inside one
liquid of uniform viscosity the factor is uniform and only scales the pressure, so the projected velocity and the
slump results of ADR 0046 do not move. At an interface the stiff side resists and the thin side goes round it.
The overfill correction uses the same weights, so it also moves water before tar. The factor is uniform per face
rather than its true diagonal (which counts neighbours) so that a free surface does not make the weight vary.

- `viscosity.wgsl` `stiff`, after `mix.wgsl`'s `weights`; the gather and `slip_mu` move before it, ahead of the
  projection. The sweeps stay after it. `sweep` takes 4 k mu back off to get rho. `face_mu` is shared by `stiff`
  and `faces`, so the two agree exactly.
- `viscosity::ops` returns the two parts; `GpuMatter` encodes them at `viscous_pre_at` and `viscous_at`.

**The solve's convergence** (finding 3) is the Next below: not built.

## Results

`jp cases thick --gpu`:

| case | before | after |
|---|---|---|
| gravel-on-tar, gravel mean height at 6 s | 8.6 px, WRONG | 12.9, PASS (band 9.5 to 20) |
| gravel-on-tar, tar's top at 6 s | 18.1 | 11.3 |
| water-under-tar | WRONG | PASS (Stokes cap) |
| honey-slump 7.4 and 740 Pa s | 54.0, 23.5 | unchanged, PASS |
| tar-on-puddle, water mean height at 6 s | not run | 8.0 px, WRONG (band 1.5 to 3.0): the pile spreads, finding 3 |
| honey-pour spray | 0.025 | 0.025, WRONG: no cohesion, a separate matter |

The lava cases stay WRONG for their own reasons (ADR 0045's skin): look/lava-air's crossing moved 120 to 140 s and
look/lava-water's coldest 1104 to 1113 C, a stiffer pool spreading less. Cases without a viscous liquid run no
viscous op and are unaffected.

**Cost.** One more dispatch over the faces a substep, when viscous. `jp budget honey lava` on a busy machine (GPU
76 % from another project): viscosity 0.55 ms. 0.1 ms moved from the reserve to viscosity in `data/budget.toml`.

## Next: a viscosity solve that converges at any stiffness

Red-black Gauss-Seidel's work to converge grows with the square of the liquid's width, and tar at 1.5 cm needs
hundreds of sweeps over a 20 cm pile. Candidates, in order of preference:

1. **Multigrid on each velocity component**, V-cycles with red-black smoothing on aggregated face lattices, as the
   pressure solve's multigrid (ADR 0011). Converges in a few cycles at any k nu; the coefficients vary by the
   viscosity ratio (1e8 between water and tar's cold point), which aggregation multigrid tolerates as the pressure
   solve tolerates density ratios.
2. **Conjugate gradient** on the SPD viscous rows with a fixed iteration count, reusing the pressure solve's
   reductions. Converges in about N iterations, each with two reductions.
3. **Rigid limit.** Where k nu is beyond a threshold, a connected stiff region moves as a body. Exact in the limit
   and cheap, but it is a second mechanism for one material and would need its own ADR.

The tar-on-puddle case is the band for it: tar's mean height stays above the puddle, water stays a puddle.

Built as candidate 2 with candidate 1 as its preconditioner: the pressure solve's MGPCG on the viscous rows, ADR 0048
stage B. tar-on-puddle passes.

## CPU backport

The CPU already has the Stokes cap (`slip.rs`). The face weighting ports as one pass over the faces before the CPU's
pressure solve, its viscosity order (ADR 0046's row) first. Row in `docs/backport.md`.
