# 0105 Bodies load the grains: the body's weight in the friction column, and the grains' push on bodies

2026-11-06, bearing, pixel-game-4#240. Amends ADR 0070 (the friction bound's overburden W) and ADR 0102 (closes its
Not done "a body standing on snow compacts nothing"). Measurement and tests: `docs/plans/bearing.md`.

## The problem

On the GPU path a footing sinks through sand like a body through a liquid. A plate at a fourteenth of Terzaghi's
q_ult sank at 0.9 m/s and reached the floor; at x10 the sink rate grew with the load the way a drag's does and never
stopped. The grains under the plate are at yield (s = sin phi times the bound's stress), and they converge there, so
it is not the sweeps, the jam or convergence.

The cause is in the design. The grains' strength is sin phi times a mean stress, and the friction rows take that
stress from two places, both of which missed the body:

1. W, the column's weight (ADR 0070), started again at a body's SOLID cells, so the grains under a plate carried
   3 cm of sand's weight, not the plate's.
2. p, the projection's pressure, is a liquid's: the projection lets the body sink, so the pressure under it never
   rises to the load. And the friction rows' stress never reached the body: faces next to SOLID are held, and the
   body's velocity is an unknown of the pressure solve only (ADR 0042).

## What changes

**Fix 1, the body's weight in W** (`matter.body_load`, on). Each body pixel's mass, its slice share of the body's
exact mass, is kept per box pixel by the stamp (`ground.rs kg`) and uploaded per cell row as kg/m2 into the friction
buffer (`friction.wgsl load_at`). `column` adds it where a cell is a body's and carries it through the body's cells
instead of starting again, so the grains under a body see sigma_v = q + gamma z, Terzaghi's surcharge. The body's
share is dropped at the first liquid cell below it, so a floating body does not load the bed under the water through
the column. The same W is the compaction law's sigma' (ADR 0102), so a body standing on snow should now compact it;
that is not measured here.

The column has no lateral spreading. The load stays in the columns under the body, a strip of stress B wide at every
depth, where Boussinesq or the 2:1 rule would spread it. So it overstates the stress under the body below about B/2
and puts none beside it. It is not spread: with fix 1 alone the plate's sinkage did not change, so no step at the edge
could show in the data. Known gap, below.

**Fix 2, the grains push on bodies** (`matter.body_friction`, on). Taken as an experiment after fix 1 alone measured
no change; it was planned as a follow-up. A `react` kernel in the bodies module reads the friction rows' accumulated
impulses (`friction.rs Kept::acc`) at every face between a body's cell and a matter cell. It adds the face's net
friction impulse, lambda h / dt times the face's area, to the body's force and torque, with the same fixed-point
atomics as the projection's push (ADR 0029 item 2.3). It runs with the `solved` ops, so the CPU's rigid step takes it
with the pressure push (`Coupling::tick`). The bodies module now has 9 storage buffers of WebGPU's 10.

## Results

Plate loaded by its own mass (steel, B = 40 px), the `plate` example and the `bearing` cases
(`data/cases/33-bearing.toml`, run with `jp cases bearing --gpu`). Records in `docs/plans/bearing/`.

| run | 1.5 cm, 49.7 kPa (band: under 10 cm, under 1 mm/s) | x10, 104 kPa (band: under 1 m, under 1 mm/s) |
|---|---|---|
| both off (master) | reached the floor, 1.5 m, at about 1.0 m/s | 1.40 m in 9.5 s, 0.126 m/s and still sinking |
| fix 1 only | reached the floor, about 1.0 m/s | 1.43 m, 0.130 m/s |
| both on | 1.06 m in 3 s, 0.16-0.5 m/s; case: 0.89 m, 0.32 m/s | 0.65 m, 0.056 m/s |
| theory | Bekker about 6 cm, then stops | centimetres, then stops |

Every row is WRONG. Fix 1 alone changes nothing measurable: the bound under the plate rises (W 50.1 kPa against
471 Pa before), but the rows were already at yield on the projection's p, and the plate's push still comes from p
alone. With fix 2 the friction reaches the body and the sink rate roughly halves at both scales. At x10 the case's
sinkage band passes (4.3 px, 0.65 m) only because the hold is short; the rate band fails by 56x.

The tank (`tanksand`, 81-92 kPa under the shoes, Bekker about 7.8 cm): 2.98 m on, 3.00 m off. No change.

The suites rest, granular, settle, snow, impact, blast and flats on the GPU give the same verdicts on and off (61 PASS
and 39 WRONG on, 60 and 40 off, counted per suite) apart from `flats/block-in-air-look`, PASS on and WRONG off, which
#244 lists as flipping between runs at one commit. These cases have no bodies on the GPU path (the batch path runs no
coupling), so `body` is 0 in every column and `react` finds no body face: off is master's code path, and the WRONGs on
the list in #244 read master's values (`granular/sand-repose` 29.98, `impact/gravel-into-pool` 43.51, `flats/water-on-
sleeping-island` settle on, span 3).

## Why it is not enough

With both fixes the rows under the plate are in the active state at yield: s = sin phi times p, sigma_yy about
p + s. That is a failing footing's state, as it should be for a body that is moving; what is missing is the passive
side. Bearing comes from the wedge beside the footing being pushed sideways and up, its confining stress rising until
it holds. Here the mean stress comes from the projection, which treats the grains as a liquid: it lets the body sink
at whatever speed keeps the bed incompressible, and the friction afterwards cannot raise p. So the confinement never
builds, and the plate settles at the speed where the friction's loss balances its weight.

## Amendment, 7 Nov: fix 3, rounds of projection and friction (`matter.bearing_rounds`)

Off by default (0) until proven. The cheapest form of the coupled solve the plan names, after Narain et al. 2010's
alternation of the incompressibility and the friction constraints, with the bodies' degrees of freedom in both
through the existing coupling (ADR 0042) rather than one Drucker-Prager solve as in Daviet & Bertails-Descoubes 2016.

With n rounds, each substep:

1. Before the right-hand side: the friction's gather, column, compaction, corners and faces, then `begin` and `apply`,
   so the kept impulses (last substep's stress) are on the faces before the projection, clamped to bounds from the
   last substep's whole pressure.
2. The projection, as before (warm started, the bodies coupled), now solving with the kept stress in it.
3. Column and corners again from the new pressure, then the sweeps.
4. n times: the divergence the friction left as a right-hand side (without the pour, which round 1 took), a cold
   PCG into a third solution x[2] with the bodies' hooks, its gradient, its push on bodies (`force` without the
   liquid-weight term, then `kick` and `faces`), x0 += x2, then column, corners and the sweeps. The impulses carry on.
5. The jam and `keep`, last.

Step 1 is what makes it work. The first version ran the rounds only after the projection: the plate at 1.5 cm and
50 kPa sank 0.88 m in 2 s with no rounds, 0.31 m with 2, 0.20 m with 4 and 0.12 m with 8, the rate falling only as
about n^-0.65, because `begin` clamped the stress the rounds built back to the liquid's pressure every substep. With
step 1 the stress persists across substeps and the alternation continues from one to the next.

Results at rounds 2 (n 1 for the cheapest): `bearing/plate` PASS (span 0.07 cm from 2.3 s, mean speed 0.97 mm/s,
marginal; at n 1 WRONG on speed only, a 0.03 px jitter about a fixed y), `bearing/plate-x10` PASS (0.01 cm, 0.38
mm/s; PASS at n 1). The plate example at 50 kPa sinks 1.7 cm (Bekker about 4.5 cm). The tank still reaches the pit
floor (2.99 m), sinking while stuck with its tracks turning. The sand heap flattens (repose 29.98 to 24.73) and
dense foam stands as a column; flips in `docs/plans/bearing.md`. So it stays off.

Mass is untouched: velocities and pressures only. No ceiling changes: each round uses the existing PCG iteration
count and sweep count; the substep cap and the runaway guard (`bounded`) are as they were.

## Not done

- **A coupled pressure-friction solve** (the real fix; fix 3 of the plan). Pressure and friction in one solve with
  the bodies' degrees of freedom: Daviet & Bertails-Descoubes 2016 (one Drucker-Prager solve, semi-implicit MPM),
  Narain et al. 2010 (unilateral incompressibility with friction, two-way solids). The cheap version alternates the
  projection and the friction within a substep, with the body in both, so the friction's stress raises p.
- **Spreading the body's load with depth** (Boussinesq or 2:1) in place of the plain column.
- **The CPU path**: it has no body-matter coupling (ADR 0029 parked), so neither fix has a CPU counterpart; a body
  there falls through loose matter. The batch GPU case path (`run.rs`) runs no coupling either; coupled cases run on
  the live path (`case/coupled.rs`).
- An applied wrench on a body is not seen by the column: only mass is.
