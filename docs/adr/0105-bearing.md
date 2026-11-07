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

## Amendment, 7 Nov: fix 3, the kept friction stress in the projection (`matter.bearing_early`, `matter.bearing_rounds`)

Both off by default. The cheapest form of the coupled solve the plan names, after Narain et al. 2010's alternation
of the incompressibility and the friction constraints, with the bodies' degrees of freedom in both through the
existing coupling (ADR 0042) rather than one Drucker-Prager solve as in Daviet & Bertails-Descoubes 2016.

`bearing_early`, each substep:

1. Before the right-hand side: the friction's gather, column, compaction, corners and faces, then `begin` and `apply`,
   so the kept impulses (last substep's stress) are on the faces before the projection, clamped to bounds from the
   last substep's pressure.
2. The projection, as before (warm started, the bodies coupled), now solving with the kept stress in it.
3. Column, compaction and corners again from the new pressure, then the sweeps, the jam and `keep`.

`bearing_rounds = n` implies step 1 and adds, after step 3's sweeps, n times: the divergence the friction left as a
right-hand side, a cold PCG into a third solution x[2] with the bodies' hooks, its gradient on the velocity, its
push on bodies, then the sweeps again. x[0] keeps the first projection's pressure: adding the increments to it (the
first version) flattened the sand heap from 30 to 25 degrees, because the next bounds then read a pressure the
friction had built.

Step 1 is what bears the load: the stress persists from substep to substep and the projection answers it. Rounds
run only after the projection (the first attempt) left the plate at 50 kPa sinking 0.88 m in 2 s with none and 0.12
m with 8, since `begin` clamped the built stress back to the liquid's pressure each substep.

Results (`docs/plans/bearing.md`, fix 3 second pass), `bearing_early` alone at about the cost of off:
`bearing/plate` PASS (y span from 2.3 s 0.20 px, mean speed from 4 s 0.94 mm/s against 1, marginal: the plate
creeps about 0.45 mm/s under a jitter), `bearing/plate-x10` PASS (span 0, 0.23 mm/s). Also WRONG->PASS:
`granular/soil-poured-on-snow`, `flats/gravel-on-dry-soil`, `flats/water-on-sleeping-island` settle on (#244).
PASS->WRONG: `dense-foam/foam-heap` (aspect 2.07 against 0.6-1.4), `dense-foam/foam-floats-water` (top 26.2
against 14-24), `flats/hose-underwater` (its fullest water pixel 22 against 20; 19 off; the 99th percentile
unchanged). Sand repose 28.9 (29.98 off, both under the band's 30), gravel 35 either way. Rounds 2 add nothing the
plates need and cost twice the tick; without the sum a collapsing column runs out to 78 (band 60-72).

Third pass: step 1 carries only each kept impulse's frictional share, f / (f + c cos phi) of it with f = sin(phi)
max(p - u, W, 0); the cohesion's share goes on after the projection, as with step 1 off, so the projection's
pressure no longer answers cohesion that the next bound then adds again. Cohesionless rows are untouched. The foam
heap's aspect falls from 2.07 to 1.53 (band 0.6-1.4); the floating foam's top stays at 26 (band 14-24). The hose
flip is one sample of the jet, pure water, no grains near. Sand repose and the plate's speed move by degrees and
1 mm/s with a last-bit change, so their margins are noise.

Fourth pass, read from five-run ensembles (each run one or two last bits off in two settings, `docs/plans/bearing.md`):
the plates' improvement and a sand heap 2.8 degrees flatter (27.4-28.9 against 30.0-32.5) are real; the foam and hose
flips are not, their ranges overlapping off's. The x1 plate stops below 1 mm/s in one run of five. The tank at x10
sinks onto the pit floor either way, in about 15 s with step 1 against 3 s without.

Foam stiffens because of step 1: its kept cohesive stress goes into the projection, the pressure answers it, and
the next bounds read that pressure (sin 45 of it) on top of the cohesion. Without cohesion the kept stress is itself
bounded by sin(phi) of the pressure, so the loop gains less than one. Splitting the kept impulse (the cohesion's
share after the projection) over-corrected the heap to 13.6 degrees and left the floating foam's top at 25.1, so it
was reverted. The tank was not re-run: it stood stuck with its throttle on, sinking 5-13 cm/s.

Fifth pass: a tank parked on the sand at x10 sinks too, in about 27 s with step 1 and 6 s without, so the tracks'
shear is not the cause. Bearing does not carry from the plate to the tank. The tank is the lighter load against
q_ult (87 kPa on a 4.9 m strip, against the plate's 50 kPa on 0.6 m), but it stands on seven sprung stations of a few
pixels each, held on loose ground by the matter's push alone. The sand heap with step 1 has a rounder crest and a
longer toe. Its extra outflow is everywhere at about 2 s, then widest at the toe and the lower flank, where every grain
flows during the pour; it stops at once when the pour ends.

Sixth pass: a flat steel skid the tank's shoe length and weight (33 x 8 px, 93 kPa) parked on the same sand holds with
step 1, 1.5 cm and still, the push equal to its weight. The tank's own push does carry its weight, but on the hull.
Each of the seven stations takes 0.05-0.2 of its share on 2-8 wet faces, from the first second and at every depth.
The stations' masks are too small to be a footing; they punch into the sand under the hull. A fix is a footprint that
tiles the shoe line (`vehicle.rs`, the tank's lane), with step 1 on (docs/plans/bearing.md, sixth pass).

Seventh pass: a read-back of the friction rows during the sand heap's pour rules out the toe. The toe and flank rows
hold a few percent of the kept impulse, and the pressure backs it in full. The unbacked rows are in the deep core.
With step 1 the deep flank's pressure rises past the weight above (rows with p - u < W, 0-5 percent against up to 63
off): the kept deviator comes back from the projection as pressure, which drives the outer layer outward while the
pour runs. A confinement gate would not touch that, so it was not built. Step 1 stays default off. The two candidates
for a fix, the early impulse's divergence out of the projection's source, or only the shear rows early, are in
docs/plans/bearing.md.

Eighth pass: only the shear (corner) rows early, the cell rows after, fails. The plates lose almost all their gain
(plate 209-261 mm/s against 225-281 off) and sand stays out of band (mean 28.0 degrees). The bearing gain is the
cell rows' normal deviator returned as pressure, the same pressure that spreads the heap, so splitting by row type
cannot keep one and lose the other. Not committed; the patch and the ensembles are in docs/plans/bearing.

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
