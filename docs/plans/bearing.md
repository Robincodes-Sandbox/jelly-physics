# bearing: sand bears a load like a liquid (#240)

Branch `bearing` from master f40da48, worktree `~/Projects/pixel-game-4-bearing`. Hand-over for whoever picks it up.

## Status

- Step 1 (measurement): done with the `plate` example. No case in `data/cases` yet. See "Case" below.
- Step 2 (cause): narrowed by the tests below. The cause is in the design, not a bug in a sweep.
- Step 3 (fix): in progress. Fix 1 (body weight into the friction column) and an experimental fix 2 (the
  grains' friction impulses pushing back on bodies) are in, each behind a setting (`matter.body_load`,
  `matter.body_friction`). ADR 0105 (0104 is mounts' on origin/mounts). Results under "Fix results".

## The measurement

`cargo build --release -p jp-harness --features gpu --example plate`, then
`./target/release/examples/plate <out>`. The env knobs are documented at the top of
`crates/harness/examples/plate.rs`. The setup:

- a rock plate, 40 x 4 px (B = 40 px), mass exact from the mask;
- a 100 px sand bed, settled first;
- a wrench of q·B − m·g applied every tick, clamped at 0, so at x10 the plate's self weight of 15.3 kPa is the
  smallest load it can apply;
- the pressure stepped up after each hold.

Outputs: `plate.csv` at 10 Hz and `steps.csv`. All the CSVs are under `docs/plans/bearing/`.

Theory, for sand φ 33°, ρ 1600, γ 15.7 kN/m³ (`data/materials.toml`), with a strip footing on the surface (no
embedment, so the q·Nq term is 0):

- Terzaghi: q_ult = 0.5 γ B Nγ. The Nγ values are Vesic 35.2, Meyerhof 26.2 and Hansen 24.4.
  - 1.5 cm, B 0.6 m: 115–166 kPa.
  - x10, B 6 m: 1.15–1.66 MPa, so the plate should not fail anywhere in the 10–200 kPa range.
- Bekker, dry sand (n 1.1, kc 0.99, kφ 1528), z = (p/(kc/b + kφ))^(1/n): 1.0 cm at 10 kPa, 4.5 cm at 50,
  8.4 cm at 100, 11.4 cm at 140. For the tank at 81–92 kPa, about 7.8 cm.
- The model is incompressible apart from compaction (ADR 0102), so below q_ult the sinkage should be small and
  should stop.

### GPU at 1.5 cm (`gpu1/`)

At 10 kPa, a fourteenth of q_ult, the plate sank at a steady 0.92–0.99 m/s and reached the floor (1.50 m, 100 px)
by t = 1.52 s. The matter's push rose to the load (9.6–9.8 kPa) and held there while the plate kept moving. That
is a drag at terminal velocity, not bearing.

Result: WRONG. Expected 1 cm and stopping; measured 150 cm and still moving.

### GPU at x10, pixel 0.15 m (`gpu10/`)

| q (kPa) | sinkage at end of step (m) | rate over the second half of the step (m/s) |
|---|---|---|
| 15.3 (self weight) | 0.20 | 0.0147, falling slowly |
| 25 | 1.29 | 0.111 |
| 50 | 5.16 | 0.438 |
| 75 | 11.66 | 0.646 |
| 100 | reached the floor (15 m) | |

The plate never stops at any load. The rate grows with the load the way a drag's does. Expected: no failure up to
1.15 MPa and centimetres of sinkage. Result: WRONG.

### CPU path (`cpu1/`, `cpu1ep/`)

The plate falls freely at a = F/m, about 64 m/s², with both the frictional and the elastoplastic models. The CPU
path has no body–matter coupling at all: ADR 0029 is parked and `crates/bodies` only collides with anchored
terrain. So the CPU path cannot answer "is it the GPU solver" with a body.

The earlier finding in `docs/learnings/grains.md` is the CPU comparison that exists: CPU elastoplastic held a gravel
block on soil.

## Why: the tests (1.5 cm, 10 kPa, 0.6 s hold)

The rate is over the hold's second half.

| run | rate (m/s) | reading |
|---|---|---|
| master | 0.90 | |
| friction off (`SWEEPS=0`), a pure liquid | 1.23 | friction slows a liquid's sink by only 27% |
| jam off (`JAM=0`) | 0.90 | the jam (ADR 0103) is not the cause |
| 220 sweeps, 4x the default | 0.90 | Gauss–Seidel convergence is not the cause |

The rows under the plate, from `PROBE=1` (`probe1/rows-10.csv`), with the plate sinking at 0.9 m/s:

- W, the weight from `column`, is 471 Pa one cell below the plate. That is 3 cm of sand: the plate's 11.5 kPa is
  not in it, because `column` resets at the body's SOLID cells.
- p, the projection's pressure, is 4.26 kPa directly under the plate, against an 11.5 kPa load and against 5.2 kPa
  hydrostatic at the same height beside the plate. The liquid projection lets the plate sink, so the pressure under
  it is a liquid's pressure, not the load.
- The bound is sin φ · p = 2321 Pa, and s is 2320 Pa. The rows under the plate are at yield. They converge, and
  they converge to a bound set by a liquid's pressure.
- The friction rows' stress never reaches the body. `faces()` holds any face with SOLID on either side (fw = 0),
  and the body's velocity is an unknown only of the pressure solve (ADR 0042). The push is the projection's
  pressure only.

### Cause

The grains' strength is sin φ times a mean stress taken from a solve that treats them as a liquid ("the projection
never sees the friction", ADR 0044 item 3). Under a body that liquid solve lets the body sink, so its pressure
never rises to the load. The confining strength that bearing capacity comes from never builds.

The two measures that could carry the load both miss it:

- W stops at the body;
- the friction rows cannot push on the body.

What is left is a drag. Each substep the projection gives the body a velocity as if the bed were liquid. The friction
then takes kinetic energy out of the grains but cannot slow the body. The plate settles at the speed where that loss
balances the load. That explains why the rate grows with the load and why a larger plate (more added mass, x10)
moves slower but never stops.

Not tested yet: the warm start losing stress between substeps, and dilatancy. Neither can explain a rate that does
not change with 4x the sweeps when the rows are already at yield. The deadband is not tested either.

## Fix: the design (fixes 1 and 2 are now in, see "Fix results")

Following the literature, ordered by cost:

1. **The body's contact stress in W** (cheap; Terzaghi's surcharge). `column` should carry the weight of a
   body's pixels, ρ s³ g per pixel with the mass exact from the stamp, through the body's cells instead of resetting
   there. The grains under a body then have bound sin φ·(q + γz).
   - This gives pressure-dependent strength under the load. It is a column estimate with no lateral spreading, so
     it overstates the strength directly under the body and leaves the edges weak.
   - An applied wrench (the plate's load) is not on the GPU, so the plate case would have to load with mass, a
     thicker or denser plate, rather than a wrench.
2. **Friction rows push on bodies.** At a body face, use the row's normal or shear stress times h as an impulse on
   the body, through the same j vectors as couple.wgsl. Accumulate it in fixed point per colour, like `forces`, and
   apply it to the body's velocity between colours. This is ADR 0029 item 2.3, "sum the projection's pressure
   impulse and the friction rows' impulses on those faces".
   - On its own it cannot give bearing at the surface, where the liquid p is about 0. It is needed so that the
     stress from item 1 reaches the body.
   - Watch for Jacobi overshoot: 40 rows push on one body in each colour. Divide by the number of rows touching
     the body, or use the body's effective mass in each row's denominator.
3. **A coupled solve** (the real fix). Pressure and friction in one solve with the bodies' degrees of freedom:
   - Daviet and Bertails-Descoubes 2016, a semi-implicit MPM with one Drucker–Prager solve;
   - Narain et al. 2010, unilateral incompressibility plus friction with two-way solids;
   - the cheap version is to alternate projection and friction within a substep, with the body in both.

   This is the "global stress solve" that `docs/learnings/grains.md` already says holding a bed under load needs.

Verify the fix with the plate at 1.5 cm and x10 against the bands below, then tanksand, then the granular, rest,
settle, snow, impact, blast and flats suites, with the change on and off, against master and #244.

## Case

`data/cases/33-bearing.toml`: `bearing/plate` (1.5 cm, steel 40 x 43 px, 49.7 kPa) and `bearing/plate-x10` (x10,
steel 40 x 9 px, 104 kPa), run by `jp cases bearing --gpu`. They run on a new coupled runner, `case/coupled.rs`
(`coupled = true`): the live path with `Coupling`, fills placed on the GPU, body measures only. Bands from the
theory, not to be widened:

- 1.5 cm, 50 kPa (below q_ult at 115 kPa): sinkage under 10 cm (`y span` from 2.3 s), rate under 1 mm/s over the
  last second.
- x10, 100 kPa: sinkage under 1 m (`y span` from 7 s), rate under 1 mm/s over the last two seconds.

Both are WRONG, on and off (`bearing/suites/bearing-*.txt`). With both off the 1.5 cm plate reaches the floor at
4.0 s, so its rate band passes there, on the floor; the sinkage band fails.

## Fix results

Plate loaded by mass, `MASS=1 PLATE=steel`; records `m50-*` (1.5 cm) and `x10m-*` (x10).

| run | 1.5 cm, 49.7 kPa | x10, 104 kPa, 9.5 s hold |
|---|---|---|
| both off | floor (1.5 m) in about 2.3 s, about 1.0 m/s (`m50-bl0`) | 1.40 m, 0.126 m/s (`x10m-off`) |
| fix 1 only | floor, about 1.0 m/s (`m50-bl1`) | 1.43 m, 0.130 m/s (`x10m-f1`) |
| fixes 1 and 2 | 1.06 m in 3 s, 0.16-0.5 m/s (`m50-f`); case 0.89 m, 0.32 m/s | 0.65 m, 0.056 m/s (`x10m-on`) |

Probes (`m50-probe`, `m50-fp`): with fix 1 W under the plate is 50.1 kPa (471 Pa before), but p is 59 kPa and s is
at yield on it, and the plate is at 0.85 m/s: the bound rose, the push on the body did not. With fix 2 at 1 s,
p 35 kPa and s 19 kPa = sin phi p under the plate (active state at yield), W 11 kPa at the edge.

Tank (`suites/tanksand-*.txt`): sinkage 2.98 m on, 3.00 m off; Bekker about 7.8 cm.

Suites (`suites/`): rest, granular, settle, snow, impact, blast and flats have the same verdicts on and off except
`flats/block-in-air-look` (PASS on, WRONG off), on #244's list. No case there has a body on the GPU path, so off is
master's path; the #244 cases read master's values.

## Fix 3: rounds (in progress, 7 Nov)

`matter.bearing_rounds` (0 off, the default). With rounds on, the friction's gather, bounds and kept impulses run
before the right-hand side (bounds from the last substep's whole pressure), the projection solves with the kept
stress in it, the sweeps follow, then each round: rhs of what the friction left (no pour), a cold PCG into x[2] with
the bodies' hooks, gradient, the increment's push on bodies, x0 += x2, column, corners, sweeps; the jam and keep last.
`jp cases bearing --gpu --set matter.bearing_rounds=2` sets it without a rebuild; `ROUNDS=n` in the examples.

Plate example, 1.5 cm, 50 kPa, 2 s hold (`rounds/m50-after-r*` the first version, `rounds/m50-r*` the second): rounds after the projection only: 0
0.88 m at 0.44 m/s, 2 0.31 m at 0.14, 4 0.20 m at 0.079, 8 0.12 m at 0.050 (too slow: begin clamped the kept
stress to the liquid's pressure each substep). With the kept impulses before the projection: 1 2.0 cm, 2 1.7 cm at
0.17 mm/s, 8 1.2 cm at 0.02 mm/s.

Cases: rounds 1 plate WRONG on speed only (0.0107 m/s mean: a jitter of 0.03 px about a fixed y), x10 PASS;
rounds 2 and 4 both PASS. Rounds 2: plate y span from 2.3 s 0.07 cm, speed mean from 4 s 0.97 mm/s (marginal);
x10 span 0.01 cm, 0.38 mm/s.

Tank (`suites/tanksand-r2.txt`, trace `rounds/tanksand-r2-trace.txt`): sinkage 2.99 m (2.98 at rounds 0); Bekker
about 7.8 cm. Not fixed. The trace: it sinks 1.4 m while driving into the pit (3.9-7.9 s), then stands stuck at
vx 0.01-0.03 m/s in phase 1 with the throttle on, sinking 5-13 cm/s to the pit floor by 28 s. A track turning on the
spot shears the bed under the shoes to yield, which the plate's vertical load never does; unexplored.

Heap (`granular/sand-repose`, GPU, phi 33, band 30-36): 29.98 at rounds 0, 27.88 at 1, 24.73 at 2, 27.60 at 4.
Gravel 35.19, 35.94, 35.74, 35.62. The rounds flatten the sand heap by 2-5 degrees: a regression, cause not found.
Suspects: `begin` now clamps to the last substep's bounds, so a cell that has just become grain starts with no kept
stress; the jam's (1 - u) with the rows nearer yield. #238 is the CPU path and this change is GPU only.

Suites at rounds 2 (`suites/*-r2.txt`) against rounds 0 (`suites/*-on.txt`, the same op lists; sand-repose
re-run at rounds 0 on this branch reads 29.9824 as recorded):

- WRONG->PASS: `granular/soil-poured-on-snow` (in granular and snow), `impact/gravel-into-pool` (#244),
  `flats/gravel-on-dry-soil`, `flats/water-on-sleeping-island` (#244).
- PASS->WRONG: `dense-foam/foam-heap` (aspect 2.56 against 0.6-1.4: stands as a column),
  `dense-foam/foam-floats-water` (top 25.5 against 14-24), `flats/front-sea-after-gravel`,
  `flats/gravel-on-sleeping-island` (settle on), `flats/hose-underwater`, `flats/block-in-air-look` (#244).
- No flips in rest, settle, blast. sand-repose stays WRONG and lower (24.7).

So the rounds give bearing but are not ready to turn on: dense foam stiffens into columns and the sand heap
flattens. Before turning them on: find why foam (cohesive) stands and sand (cohesionless) flattens, the
heap at rounds 1 and 2, and the cost (ms/tick roughly 1.3x at 1 round, 1.6x at 2, from noisy shared-GPU runs).

## Fix 3, second pass (7 Nov): the confinement is step 1, `matter.bearing_early`

Two things checked and ruled out for the flattened sand heap, both bit-identical at rounds 1 and 2 (27.88, 24.73): re-running
`compact` after the round's `column` (the column resets the jam's support flags that compact clears), and keeping the
pour's divergence in a later round's right-hand side (right in principle; cases run with no pour source, so no effect).
The pour now stays in every round: it is a target divergence, so with nothing changed the round's rhs is zero.

Then the variants, at rounds 2 unless noted (sand-repose band 30-36 / column-collapse-runout 60-72 / foam-heap aspect
0.6-1.4 / foam-floats-water top 14-24; rounds 0: 29.98 / 64.0 / pass / pass):

| variant | sand repose | runout | foam aspect | foam top | plate, x10 |
|---|---|---|---|---|---|
| round increments summed into x[0] (the first pass) | 24.7 | 66.7 | 2.56 | 25.5 | PASS, PASS |
| only their compressive part summed | 26.7 | 62.2 | 1.80 | 25.2 | |
| not summed (x[0] the projection's pressure) | 32.3 | 78.4 | NaN | 25.8 | PASS, PASS |
| kept impulses early, no rounds | 28.9 | 64.6 | 2.07 | 26.2 | PASS, PASS |

The last row is step 1 alone at rounds-0 cost (about 12 ms/tick against 20-25 with rounds), and passes both bearing
cases: the confinement comes from the kept stress being in what the projection solves, carried from substep to
substep, not from the rounds. So it is its own setting, `matter.bearing_early` (off). The rounds keep the not-summed
form, which flattens nothing but lets a collapsing column run out too far. Also a bug fixed on the way: with the
bounds left out of a round, the first sweeps after the projection had read the last substep's bounds; they now run
`column`, `compact`, `corners` first, as with no rounds.

Foam stiffens in every variant, step 1 alone included, so its cause is step 1: the kept cohesive stress goes into the
projection, whose pressure answers it, and the next bounds read that pressure (sin 45 of it) on top of the cohesion.
Without cohesion the kept stress is itself bounded by sin(phi) of the pressure, so the loop gains less than one.

Suites with `bearing_early = true` (`suites/*-early.txt`) against off (`suites/*-on.txt`):

- WRONG->PASS: `bearing/plate`, `bearing/plate-x10`, `granular/soil-poured-on-snow` (granular and snow),
  `flats/gravel-on-dry-soil`, `flats/water-on-sleeping-island` settle on (#244).
- PASS->WRONG: `dense-foam/foam-heap` (aspect 2.07 against 0.6-1.4), `dense-foam/foam-floats-water` (top 26.2
  against 14-24), `flats/hose-underwater` (pack_max 22 against at most 20; 19 off, 21 at rounds 2).
- No flips in rest, settle, impact, blast. sand-repose stays WRONG at 28.9 (29.98 off; on #244's list); gravel-repose
  PASS; column-collapse 64.6 (64.0 off).

Tried for foam and reverted: the kept impulses split, the part within the bound less the cohesion before the
projection and the rest after (`rounds/early-cohesion-split.txt`). Sand unchanged to the digit; the foam heap then
spread to 13.6 degrees (band 18-65) and the floating foam's top was still 25.1. Not the fix.

The jam's (1 - u), the other heap suspect: with it removed (the jam at full strength however near yield) the heaps
freeze steep, sand 44.4 and gravel 42.2 off, 43.2 and 71.6 early (`rounds/jam-no-1-u.txt`). So (1 - u) is what lets a
heap reach its angle, and the jam is not why the sand heap stands under 30. Reverted.

`flats/hose-underwater`: the measure is the single fullest water pixel; the 99th-percentile pack is unchanged early
(no change reported against history), and the fullest pixel reads 19 off, 21 at rounds 2, 22 early. It shares the
early step (both forms over 20, off under it): the kept grain stress on the faces before the projection, by the island
the jet drives into. The band was not widened; it stays a flip.

Plate margin (`bearing_early`, no rounds): plate y span from 2.3 s 0.20 px, mean speed from 4 s 0.94 mm/s against at
most 1 (instantaneous 0.3-2.3 mm/s about a creep of about 0.45 mm/s); x10 span 0, 0.23 mm/s. Rounds 1 with a jitter fix
is not the cheaper default any more: early alone passes both at rounds-0 cost. The x1 speed margin is thin; a smoother
plate reading or less jitter would widen it, not tried.

### Third pass: cohesion counted twice, the hose traced

Dense foam (c 300 Pa, phi 45, 100 kg/m3). Two directions:

- The bounds leave out the pressure the kept cohesive impulse raised. Not cheap: the projection is one global solve,
  so that pressure is only had from a second solve of the cohesive share's divergence, a PCG a substep, the price of
  rounds 1 (about twice the tick), which is what `bearing_early` avoids. Not tried.
- The early step carries only the frictional share and the cohesion's goes on after the projection, as with early
  off. Done as a proportional share: each row's kept impulse times f / (f + c cos phi), f = sin(phi) max(p - u, W, 0),
  before the projection, the rest after it, both from the same laws so they sum to the whole. The split tried before
  clamped instead: everything up to the frictional cap went early, so a row under its cap, most of a standing heap,
  sent its cohesive stress into the projection all the same, and only a row at its cap moved anything. Rows with no
  cohesion are untouched, bit for bit.

Results (`rounds/early-cohesion-share.txt`, early on): foam-heap aspect 1.53 (2.07 before, 0.6-1.4, off passes),
foam-floats-water top 25.96 (26.2 before, at most 24). Sand repose 28.88, gravel 36.07, column-collapse PASS, plate
and x10 PASS, all as before. Snow suite (`suites/snow-early2.txt`): the same flips as early (both foam cases WRONG,
soil-poured-on-snow PASS). So the share closes about two thirds of the heap's gap and does nothing for the floating
foam: the floating foam's height is not the cohesion. Kept, behind `bearing_early`.

A warning on margins: a first version wrote the share as a * f / all, which for cohesionless rows is a times one but
not to the last bit. That alone moved sand repose from 28.88 to 26.14 and put the plate at 2.0 mm/s, WRONG
(`rounds/early-cohesion-share-ulp.txt`). Sand repose and the plate's mean speed move by several degrees and 1 mm/s with
rounding: the 28.9 against 29.98 is inside that, and so is the plate's 0.94 against 1.

`flats/hose-underwater` traced (`rounds/hose-fullest-pixel.txt`, the fullest water pixel at each sample): the 22 is
one sample, pure water in a 5x5 of pure water, moving 15 m/s, in the jet; the next fullest early is 19, as off, whose
fullest are 19 three times, also in the jet. No grains at or near it, so early does not pack grains at the island's
face; it is the jet's own packing, an extreme of one sample, moved by the changed flow. Not fixed; no band widened.

Tank not re-run: the foam did not close.

### Fourth pass: the tank, and ensembles

Tank, `tanksand` (x10, 15 cm pixels, pit 3 m deep at x 9-51 m; this branch has no x2.5 scale and no toy tank, so x10
is the nearest), throttle 0.5 for 30 s after 3 s on rock, `TANK_SECS=33 TANK_TRACE=1` (`tank/x10-early-*.txt`).
Shoes against the rock surface, every 2 s from entering the pit at 4.3 s:

| t s | 6 | 8 | 10 | 12 | 14 | 16 | 18 | 20 | 24 | 32 |
|---|---|---|---|---|---|---|---|---|---|---|
| off, m | -1.59 | -2.43 floor | -2.39 | -2.39 | -2.41 | -2.38 | -2.41 | -2.37 | -2.40 | -2.81 |
| early, m | -1.32 | -1.48 | -1.62 | -1.69 | -1.80 | -2.04 | -2.53 | -2.69 floor | -2.48 | -2.20 |

Off, it drops 1.6 m within 2 s and stands on the pit's rock floor by 8 s, then drives along it at 0.43-0.46 m/s.
Early, it drops 1.3 m in the first 2 s as well, then stands stuck (x 15.28 to 15.39 m over 10 s, throttle on) and sinks
on at 5-6 cm/s, faster from 14 s, onto the floor by 20 s, and then drives along it. So early slows the sinking from
about 3 s to the floor to about 15 s, but does not hold the tank: neither bears it. Untouched sand top 5.100 m both
ways, which is exactly the fill's top, (WALL + TOP) x 0.15 = 5.1 m; the rut's floor behind it 2.86 m off, 1.99 m
early. The 3.74 m read earlier is the one that does not fit, not the 5.10.

Ensembles (`ensemble/`, `summary.txt`; runner `bearing-ens2.sh`, reducer `ens-analyse.py`, which reduces the
`--print` series as `case/run.rs` does). The harness has no seed, and `--set` takes only section.key, so not gravity.
A first try perturbed `gpu.pressure_anchor` by one and two last bits: all five runs came out identical, bit for bit,
since 5e-7 on a diagonal near 4 is under the diagonal's own last bit. That at least shows the runs deterministic. The
ensemble used instead: `matter.jam_speed_m_s` and `matter.flip_relax_s` together, each at -2, -1, 0, +1, +2 f32 last
bits (0.15 and 0.05 as stored), five runs a side, early on and off. Ranges are min..max over the five; a flip counts
only where the ranges do not overlap.

| case, measure (band) | off: mean, range, in band | early: mean, range, in band | |
|---|---|---|---|
| plate speed mm/s (at most 1) | 256, 225..281, 0/5 | 1.29, 0.94..2.36, 1/5 | separate |
| plate y span px (at most 6.67) | 60.7, 54.7..63.1, 0/5 | 0.200, 0.197..0.205, 5/5 | separate |
| plate-x10 speed mm/s | 56.4, 55.6..57.3, 0/5 | 0.22, 0.215..0.226, 5/5 | separate |
| sand repose (30-36) | 30.86, 29.95..32.47, 3/5 | 28.05, 27.44..28.88, 0/5 | separate |
| gravel repose (33-42) | 33.23, 30.85..35.19, 3/5 | 36.16, 35.04..37.99, 5/5 | overlap |
| foam-heap aspect (0.6-1.4) | 1.298, 1.292..1.306, 5/5 | 1.472, 1.291..1.55, 1/5 | overlap |
| foam-floats top px (14-24) | 22.95, 22.08..23.75, 5/5 | 23.74, 20.65..26.01, 2/5 | overlap |
| foam-floats bottom px (6-9.5) | 8.50, 8.46..8.58 | 8.19, 8.13..8.29 | separate, both in band |
| foam-floats water level (6.5-8.5) | 7.54, 7.47..7.63 | 7.71, 7.69..7.73 | separate, both in band |
| hose-underwater fullest pixel (at most 20) | 17.8, 16..19, 5/5 | 18.6, 16..22, 4/5 | overlap |

Read by that rule: early is a real change for both plates (by two orders of magnitude, though the x1 plate passes its
1 mm/s only 1 run in 5: it bears, it does not quite stop) and a real regression for the sand heap, 2.8 degrees flatter,
every early run under the band. Gravel, both foam cases and the hose do not flip: their early ranges overlap off's. The
single-run flips reported before for foam and the hose were each one draw from a spread that wide. The foam heap is
the closest to real: one early run in five passes, at 1.29, against off's 1.29-1.31.

Floating foam with early, from the same runs: its underside sits lower (8.19 against 8.50, separate) and the water a
little higher (7.71 against 7.54), so nothing holds it up, no air under it and no extra pressure: it floats deeper, if
anything. Its top's mean is 0.8 px higher with a range twice as wide, a pile left taller and narrower: the same
stiffness as the heap's aspect, not buoyancy.

Tank: left alone. It stands stuck with the throttle on and sinks 5-13 cm/s; shear under the turning tracks is the
suspect; the untouched sand top reading 5.10 against 3.74 before is unexplained.

### Fifth pass: the parked tank, and where the sand heap spreads

Parked tank (`TANK_AT=175 tanksand 0`, x10, spawned over the pit's middle on sand placed the same tick, throttle 0
for 33 s; `bearing/tank/x10-parked-early-{0,1}.txt`). It sinks parked too, so the tracks' shear is not the cause:

| shoes below the surface | 3 s | 6 s | 9 s | 12 s | 15 s | 18 s | 27 s |
|---|---|---|---|---|---|---|---|
| early off | 2.05 | 2.99 (floor) | 3.01 | | | | |
| early on | 0.84 | 1.16 | 1.72 | 2.05 | 2.50 | 2.76 | 2.99 (floor) |

Early on, parked, takes about 27 s to reach the floor, against about 20 s driving: driving is not worse. The belt reads
0 throughout. One confound: the sand had no time to settle before the tank landed, where the driving runs met sand
3 s old; the first metre (1.3 m driving, 1.16 m parked by 6 s) is alike, so it does not change the reading.

Bearing does not carry over from the plate to the tank. What differs:
- Pressure: the slice carries s/(2b) of the tank, 63.9 kN over 4.9 m of shoe at 0.15 m depth, 87 kPa, against the
  plate's 50 kPa. Against q_ult it is the lighter load: a 4.9 m strip on phi 33 sand gives 0.5 gamma B N_gamma of
  about 1.4 MPa, so the tank is at about 6 percent of q_ult and the plate at about 30. On theory the tank is the easy
  case.
- Contact: the plate is one 40 x 43 px block. The tank stands on seven sprung stations at 0.70 m pitch, each a
  wheel of 2.3 px radius at x10 and a shoe 0.10 m thick, under one pixel. Each station's mask is a few pixels, so
  the matter pushes on seven small bodies, not on one wide one.
- Support: the matter's push on the stations (`loose_n`) reads 2-15 kN of the 63.9 kN while the tank sinks. On loose
  ground the stations are held by the push alone, which has no shear (vehicle.rs header, ADR 0041/0042). The push
  is outside this ticket's scope.
- Moving terrain: not the cause, since parked sinks as well.

Sand heap (`heaptrace granular/sand-repose {0,1}`, `bearing/heap/sand-early-{0,1}.txt`; 6 px bands out from the spout
at x 70, every 0.5 s). At 7 s the tops by band are 22.0 20.6 19.8 16.6 12.9 8.9 4.7 1.3 off, against 22.7 21.3
18.9 15.6 13.0 9.3 4.3 2.0 early. With early on the crest stands higher and rounder, the mid-flank lower, and the toe
runs out a band further (10-11 grains at 42-48 px, against 3-5). So it is a rounded cap over a long toe, not a heap
that slumped.

Where the outflow differs:
- 1.0-1.5 s: alike in every band.
- 2.0-2.5 s: early runs faster in every band, crest included (+51 and +63 mm/s outward in band 0, against +5 and -2).
- 2.5-5.0 s: the gap is widest at the toe and the lower flank. At 3.5 s bands 4 and 5 move outward at +145 and
  +164 mm/s early, against +25 and +10 off. In the outer bands every grain moves with early on (65 of 65), and about
  half with it off (34 of 59). Off, the flank builds by stick and slip on a base that stands; early, the whole outer
  layer flows while the pour feeds it.
- After the pour (5.0 s on): early stops at once, with no grain over 2 cm/s anywhere by 6.0 s, against 16-23 still
  moving off.

So the extra outflow starts everywhere at about 2 s and then concentrates at the toe and the lower flank. That fits
the guess that the kept stress goes into the projection where the pressure is near zero and cannot be resisted, and
it does not fit a crest failure. It is not yet a proof: these bands mix depth with distance, and no per-face reading of
the early impulse at the toe was taken. No fix came out of it, so no code changed beyond the two examples.

### Sixth pass: the skid, the load per station, what a fix needs

Skid (`SKID=8 TANK_AT=175 tanksand 0`, `bearing/tank/x10-skid8-early-{0,1}.txt`). The seven stations are replaced by
one steel body the length of the shoe line, 33 x 8 px (4.95 x 1.2 m), 6994 kg against the slice's 6514. There is no
mass override, and 8 px is the nearest depth: 93 kPa against the tank's 87. It is parked on the same fresh sand for
30 s.
- Early on, it holds like the plate. It settles 1.5 cm in the first 2 s and does not move again: vy 0.000, cos 1.000.
  The push is 68,614-68,617 N against a weight of 68,615 N, on 17 wet faces.
- Early off, it creeps and slows: 8.8 cm by 2 s, 15 cm by 20 s, 19.5 cm by 28 s, vy from -21 to -6 mm/s. The push
  equals the weight here too. It is nothing like the tank's 3 m in 6 s.

The sand bears 87-93 kPa over a 4.9 m flat footing at x10. The contact is confirmed: the tank sinks because of how
it touches the sand, not because of the load.

Per station (`STATIONS=1 TANK_AT=175 tanksand 0`, `bearing/tank/x10-stations-early-{0,1}.txt`). The record is the
matter's push on each body in the coupling's `applied`, read from the example. No engine code was touched, so there
was nothing to revert. It is in units of a seventh of the slice's weight (9.13 kN), with depth under the surface and
wet faces.

| | per station (each of 7) | hull | all bodies together, of the weight |
|---|---|---|---|
| early on, 1-16 s, sinking | -0.4 to +0.5, mostly 0.05-0.2; 2-8 wet faces | 4.9-8.1 sevenths; 16-36 wet faces | 0.81-1.29 |
| early off, 1-4 s, sinking | -0.05 to +0.5, mostly 0.1-0.35; 2-6 wet faces | 4.7-5.2; 18-32 wet faces | 0.89-0.96 |

- **The push is not short.** All bodies together carry the weight (0.8-1.3 of it) while the tank sinks. The `loose_n`
  2-15 kN read last pass counted the stations only; the rest of the weight is on the hull.
- **The stations carry almost none of it, every one of them.** No particular station drops its load. Each takes
  0.05-0.2 of its share from the first second, with stray spikes to 0.5. That does not fall as a station sinks: it
  is as low at -0.6 m as at -2.5 m.
- **Why.** A station's mask has 2-8 wet faces. Its drawing is a wheel of 2.3 px radius and a shoe of 0.10 m, under
  the 0.15 m pixel. The mask takes the material at each pixel's centre, so the shoe drops out where no centre falls
  in it. To carry 9.13 kN on 2-4 faces of 0.15 x 0.15 m would need 400-200 kPa per face. That is a punch, not a
  footing.
- **What follows.** The stations push down into the sand ahead of the hull. The hull meets the sand by 1 s, at
  -0.6 m early and -1 m off, and takes the weight. It then sinks at 5-20 cm/s while the stations keep cutting the
  sand under it. The skid, with the same weight on one flat face, does not move.
- **The rear goes first.** The first-listed station leads by up to 1 m (-2.86 against -1.89 m at 14 s early), so the
  tank sinks rear first, nose up.

What a fix would need. The fix itself is not built here.

1. **A footprint that tiles the shoe line.** The ground must see one continuous flat face about 4.9 m long, as the
   skid does, not seven punches. Three ways, nearest first:
   - (a) Draw the stations' masks as tiles the full pitch wide (0.70 m, 4.7 px at x10) and at least a pixel deep at
     every scale, so their bottoms join.
   - (b) Add a belt body per track run, on loose ground only. It is a thin flat mask under the stations, which carry
     their springs onto it. This is the same thing as (a), with one body and not seven.
   - (c) Let the matter's `push` give small bodies shear, or spread a station's load over the faces it covers.
   (a) and (b) are in `vehicle.rs`, in the `Drawing` mask and the station layout. Neither touches `push`.
2. **Mass and the slice's share as they are.** The skid shows the load is fine.
3. **Step 1 (`matter.bearing_early`) on.** With it off, the skid creeps about 20 cm in 30 s and is still moving at
   6 mm/s. That is far better than the plate off (55-63 px, about 0.9 m at 1.5 cm), but it does not stop, so a fixed
   footprint without step 1 would hold the tank up without bringing it to rest.
4. **Checks.**
   - Parked: the skid's numbers, under 10 cm and stopped.
   - Driving: the tanksand run.
   - On rock: the tank courses (#223) unchanged, since rock contacts go through rapier, not the masks.

Where a fix should land:
- (a) or (b) is a change to the tank's drawing in `vehicle.rs`. That is outside this branch's lane, and it does not
  conflict with wisp's `push`. It belongs on its own branch off master, in the tank's lane (#223). It needs
  `bearing_early` first, so either `bearing` merges, or the branch starts from `bearing`.
- (c) waits for wisp to merge and then goes on a branch from master after it. It would change every small body in
  the sandbox, not only the tank, so it is the larger change. Keep it in reserve: (a) is the narrow one.

### Seventh pass: the toe hypothesis ruled out

The test was whether the kept stress goes into the projection at the toe, where the pressure cannot back it. A
temporary probe read the friction rows back during the sand heap's pour, every 0.5 s from 1.5 to 5 s, early on and
off. The probe is a `GpuMatter::rows_probe` reading the cell and corner laws and impulses, and a `rowprobe` example.
It has been reverted; the patch is in `bearing/heap/rowprobe.patch` and the output in `bearing/heap/rows-early-{0,1}.txt`.

The grid cell is 2 px. Rows are binned by distance from the spout and by depth:
- crest: under 12 px from the spout
- flank: 12-30 px
- toe: 30 px and out
- surface: the top cell of the column; deep: below it

For each bin the probe reports:
- the share of all |kept impulse| that sits there
- the fraction of rows whose projected pressure is below the weight above (p - u < W), where the bound comes from W
  and not from the pressure
- the |kept|-weighted pressure-backed share, max(p - u, 0) / W where W is larger, else 1

With early on, during the pour (2.5-4.5 s):

| region | cell rows: share of kept, rows p<W, backed | corner rows: share of kept, rows p<W, backed |
|---|---|---|
| crest, deep | 0.85-0.90, 0.20-0.33, 0.94-0.96 | 0.45-0.55, 0.04-0.10, 1.00 |
| flank, deep | 0.02-0.13, 0.00-0.02, 1.00 | 0.36-0.46, 0.00, 1.00 |
| flank, surface | 0.02-0.04, 0.00-0.18, 0.96-1.00 | 0.02-0.04, 0.00-0.06, 1.00 |
| toe, surface and deep | 0.00-0.02, 0.00-0.25, 0.99-1.00 | 0.01-0.03, 0.00-0.29, 0.99-1.00 |

Ruled out. At the toe and on the flank the kept impulse is a few percent of the whole, and the pressure there backs
it in full (0.96-1.00). The rows the pressure does not back sit in the deep crest under the spout, and even there
the weighted share is 0.94 or more. A gate that sends a row's impulse early only where the pressure covers it would
change almost nothing at the toe. So I did not build it, and ran no ensembles for it.

What the probe does show is the projection answering the kept stress:
- On the deep flank, rows with p - u < W are 0-5 percent early on, against 0-63 percent off.
- With early off, the rows' bounds there often come from the weight above.
- With early on, the pressure itself rises past the weight: the deep core's kept deviator goes into the projection
  and comes back as pressure.
- Pressure has no direction. Near the free surface it drives the outer layer outward. That fits last pass's outer
  bands, where every grain moved during the pour, and the heap freezing at once when the feed stops.
- It is the same loop as the foam's (third pass), here without cohesion. The loop gain is below one, so it settles,
  but the flow it drives while the pour runs lowers the angle.

What a fix would have to do instead: keep the kept deviator from becoming isotropic pressure. Two ways:
- Take the early impulse's divergence out of the projection's source, so the projection sees only the velocity the
  kept stress does not explain.
- Apply only the kept shear (corner rows) early and the normal deviator (cell rows) after. The cell rows' kept
  impulse is almost all in the deep crest. The corner rows' is split about evenly between the deep crest and the
  deep flank.

Neither has been tried. Either is a change to the projection's coupling and needs its own ensembles on sand,
gravel, plate and plate-x10. This branch stops here: `bearing_early` stays default off.

### Eighth pass: only the shear rows early, which fails

The cheaper of last pass's two candidates: with step 1 on, only the corner (shear) rows' kept impulses go on before
the projection, and the cell (normal) rows' go on after it, as with step 1 off. Built behind its own setting,
`matter.bearing_early_shear`, default off, as one branch in `kept()` on cfg.c (unused by the friction otherwise).
Rows the setting does not touch stay bit-identical. Five runs each, with the same last-bit perturbations of
`jam_speed_m_s` and `flip_relax_s` (`ensemble/bearing-ens3.sh`, `ensemble/summary-shear.txt`):

| case, measure | band | off | early | shear only |
|---|---|---|---|---|
| plate, speed (mm/s) | <= 1 | 225-281 | 0.94-2.36 | 209-261 |
| plate, y span (px) | <= 6.67 | 54.7-63.1 | 0.197-0.205 | 39.8-44.6 |
| plate-x10, speed (mm/s) | <= 1 | 55.6-57.3 | 0.215-0.226 | 38.0-47.2 |
| sand, repose (deg) | 30-36 | 29.95-32.47 (3/5) | 27.44-28.88 (0/5) | 25.07-33.27 (1/5), mean 28.04 |
| gravel, repose (deg) | 33-42 | 30.85-35.19 (3/5) | 35.04-37.99 (5/5) | 26.07-36.28 (2/5) |
| foam-heap, aspect | 0.6-1.4 | 1.292-1.306 (5/5) | 1.291-1.55 (1/5) | 1.26-1.42 (4/5) |
| foam-heap, vmax (m/s) | <= 0.5 | 0.037-0.043 | 0.035-0.122 | 0.063-0.739 (4/5) |

It fails both tests:
- The plates lose almost all of their gain. Plate speed is back in off's range. Plate-x10 keeps about a quarter of
  the gain and is still 40 times over its band.
- Sand does not come back. The mean stays at 28.0 degrees, and the spread is three times off's.
- Gravel loses step 1's gain and spreads wider than off.
- The foam heap's aspect improves on step 1, but one run's vmax goes to 0.74 m/s: the foam is not settling.

So the bearing gain is in the cell rows. The plate is held by the normal deviator, pushed into the projection and
back as pressure under the footing. That is the same pressure that spreads the heap's flank during the pour (seventh
pass). Shear alone early does not confine, and it unbalances the rows: the shear goes in against a pressure that has
not seen the normal stress, so the sand and gravel spread wider either way.

That also counts against the other candidate, though it was not tried. Taking the early impulse's divergence out of
the projection's source would take away the same pressure the plate stands on. Bearing and the heap regression look
like one mechanism. A fix would have to tell a footing's confinement apart from a free heap's, by where the load
comes from rather than by row type: for example, early only in cells under or next to a body's face (`body_load`'s
column already marks them). That is a design change, not a tweak, and it is not on this branch.

The code is not committed. `ensemble/shear-early.patch` is its diff (8 lines), for reproduction. `bearing_early`
stays default off.

### Ninth pass: early only under a body

The idea: the early step only in rows in a column that `body_load` carries a body's weight through, or at corners
next to such a cell. Everywhere else the rows behave as with early off.

First version, `ensemble/under-early.patch` (not committed). Setting `matter.bearing_early_under`, cfg.c 1.
`column` writes a per-cell mark (1 where `carried > 0`) after the bodies' load in `fr`, which grows by nc. In
`kept()`, an unmarked row's impulse goes on all after the projection.

One smoke run, run 2 of the ensemble (unperturbed):

| case | band | off | early | under |
|---|---|---|---|---|
| plate, speed | <= 1 mm/s | 225-281 | 0.94-2.36 | 51 |
| plate, y span | <= 6.67 px | 54.7-63.1 | 0.20 | 12.7 |
| plate-x10, speed | <= 1 mm/s | 55.6-57.3 | 0.22 | 1.4 |
| sand, repose | 30-36 | 29.95-32.47 | 27.44-28.88 | 29.36 |

Sand with no body is not equal to off, though no row is marked. The reason is the schedule, not the split. With
early on, `begin` scales and clamps the rows before the projection, against bounds from the old pressure. `column`
and `compact` run again after the projection. The second `compact` no longer clears the jam's support flag, because
grain r was already lowered. So "unmarked rows as off" needs off's schedule after the projection, unchanged.

The design to build next (not written):
- With `bearing_early_under`, keep the off list after the projection exactly as it is.
- Before the projection add only two ops. A per-row `share` kernel stores E[r] in a new `fr` region (nc + nn): for
  a row marked by last substep's `column`, the frictional share of acc[r] dt/last under last substep's law; 0
  otherwise. Then `apply` with b 1 puts on E.
- The post-projection `apply` puts on acc[r] - E[r] after `begin`'s scale and clamp. The substep's total is then off's
  total by construction, and with no body anywhere E is all 0. That gives off bit for bit: `vel - w * 0` is `vel`.
- Then the five-run ensembles (plate, plate-x10, sand, gravel, foam-heap), and the skid and tank parks at x10.

How far the mark reaches: from the body's face straight down its own columns, through every contiguous grain cell,
to the first cell that is not matter (air, a solid, the floor) or a liquid cell. A liquid cell sets `carried` back to
0, because the body is taken to float. It does not spread sideways. A buried or sinking body is still marked: the
host writes its mass per area into its cells wherever they are, and `column` carries it down from there. Grains on
top of a buried body are not marked. In this first version, a body's edge pixels in a matter cell mark it as well.

Built (second version, committed, default off). With `bearing_early` and `bearing_early_under` both on and
`bearing_rounds` 0, cfg.c is 1 for the friction:
- After the projection the friction is the off list, unchanged: gather, `column`, `compact`, `corners`, `faces`,
  `begin`, `apply`, the sweeps, the jam, `keep`. Only `apply` differs: a row puts on acc[r] - E[r], after `begin`'s
  scale and clamp. Where E[r] is 0 it returns acc[r] itself, not acc[r] - 0.
- Before the projection, three ops: `faces` (so E does not land on a face that turned solid; its values are what the
  off list's `faces` writes again after the projection, since nothing it reads changes in between), `share`, and
  `apply` with b 1. `share` writes E[r] into `fr` after the marks (nc + nn more f32s): for a row `borne` by last
  substep's marks, the frictional share (as `kept` b 1 takes it) of acc[r] dt/last, clamped to the last substep's
  bound as `begin` clamps; 0 elsewhere. `apply` with b 1 returns from a face whose sum is 0 without writing it.
- `column` writes the mark every substep for every cell, so it is 0 wherever no body's weight is carried.
- `heaptrace` takes `UNDER=1` and `HASH=1` (a hash of every particle's bits each half second); `tanksand` takes
  `UNDER=1`.

Bit for bit with no body (`ensemble/under-hash/`): sand-repose, gravel-repose and foam-heap, off against under
(`bearing_early` and `bearing_early_under` on), 14 samples each over 7 s: every hash equal. Off run twice is equal too
(the GPU path is deterministic here), and full early differs from the first sample. So with no body the setting is
off, exactly.

Five-run ensembles (`ensemble/bearing-ens4.sh`, `ensemble/eunder-a*.txt`, `ensemble/summary-under.txt`), the same
last-bit perturbations of `jam_speed_m_s` and `flip_relax_s` as passes 7-8:

| case, measure | band | off | early | shear only | under |
|---|---|---|---|---|---|
| plate, speed (mm/s) | <= 1 | 225-281 | 0.94-2.36 | 209-261 | 60.0-87.3 (0/5) |
| plate, y span (px) | <= 6.67 | 54.7-63.1 | 0.197-0.205 | 39.8-44.6 | 14.65-15.8 (0/5) |
| plate-x10, speed (mm/s) | <= 1 | 55.6-57.3 | 0.215-0.226 | 38.0-47.2 | 0.40-0.76 (5/5) |
| plate-x10, y span (px) | <= 6.67 | 4.26-4.29 | 0 | 2.31-2.35 | 0.141-0.144 (5/5) |
| sand, repose (deg) | 30-36 | 29.95-32.47 (3/5) | 27.44-28.88 (0/5) | 25.07-33.27 (1/5) | 29.95-32.47 (3/5) |
| gravel, repose (deg) | 33-42 | 30.85-35.19 (3/5) | 35.04-37.99 (5/5) | 26.07-36.28 (2/5) | 30.85-35.19 (3/5) |
| foam-heap, aspect | 0.6-1.4 | 1.292-1.306 (5/5) | 1.291-1.55 (1/5) | 1.26-1.42 (4/5) | 1.292-1.306 (5/5) |
| foam-heap, vmax (m/s) | <= 0.5 | 0.037-0.043 | 0.035-0.122 | 0.063-0.739 (4/5) | 0.037-0.043 (5/5) |

In every one of the five runs the three heaps are off's in every printed column but the timing: there is no body,
so E is 0. The sand repose stays in 30-36 exactly as often as off does (3/5, mean 30.86), because it is off.

Parks at x10, early and under both on (`tank/x10-skid8-under.txt`, `tank/x10-parked-under.txt`,
`tank/x10-stations-under.txt`; one run each, `SKID=8 TANK_AT=175 tanksand 0`, then `TANK_AT=175 TANK_SECS=33
TANK_TRACE=1 STATIONS=1 tanksand 0`):
- Skid: settles 1.7 cm by 2 s and 1.8 cm by 5 s, then does not move (vy 0.000, cos 1.000, push 68,614-68,615 N on 17
  wet faces) to 30 s. Early: 1.5 cm, the same. Off: 20 cm and still creeping at 7 mm/s.
- Parked tank, shoes below the surface:

| | 3 s | 6 s | 9 s | 12 s | 15 s | 18 s | 33 s |
|---|---|---|---|---|---|---|---|
| off | 2.05 | 2.99 (floor) | 3.01 | | | | 3.00 |
| early | 0.84 | 1.16 | 1.72 | 2.05 | 2.50 | 2.76 | 3.01 (floor at 30 s) |
| under | 1.05 | 1.77 | 2.13 | 2.56 | 2.98 (floor) | 2.96 | 2.95 |

- The stations carry what they did in the sixth pass, 0.0-0.45 of their share each, mostly 0.1-0.25, on 2-7 wet
  faces; the hull takes 5.4-5.9 sevenths. The tank still stands on seven punches.
- The tank run's tick read 25 ms against 8-9.5 before; another agent's browser checks shared the GPU then. The plate
  cases' ms/tick in the ensembles (8.4-11.4 under, 8.1-18.2 off, 8.2-14.1 early) show no cost of note.

What it shows:
- It passes the plate band at x10 (5/5) and keeps sand repose in 30-36 as off does (3/5, every number off's). It does
  not pass the plate band at x1: 60-87 mm/s and 15 px against 1 mm/s and 6.67 px. It takes off's 60 px to 15, about
  three quarters of the gain.
- The two plates differ in what holds them. At x1 the plate is at a third of q_ult (115-166 kPa against 50) on a bed
  2.5 B deep; at x10 it is at a tenth of q_ult on a bed 2.5 B deep too, but loaded far below its failure. A footing
  near a third of q_ult leans on the Prandtl zones beside it: the wedge under it pushes the sand out sideways, and
  the passive zones beside the footing, which rise, hold it in. `column`'s mark runs straight down the footing's own
  columns, so those zones run as off. At x10 the load is low enough that what the column under the footing carries
  is most of it. The skid (93 kPa on 4.9 m) is in the x10 regime, and holds.
- The heap regression is gone by construction, and so is any effect on a free heap: what is not in a body's column is
  off. So under is the first form of step 1 that keeps heaps, gravel and foam as they were.
- The tank is not fixed by it. It sinks slower than off (floor at 15 s against 6 s) but faster than with early
  everywhere (30 s): its load goes through seven narrow punches, which fail sideways like the x1 plate, only worse.
  That is the sixth pass's footprint problem, which no setting of step 1 alone fixes.

What next (not built):
1. Widen the mark to where a footing's failure reaches: for a body bearing at the column's top, mark the grain cells
   within about B on either side of its footprint and down to about B under it (B the footprint's width in cells),
   so the Prandtl zones' rows go early too. A heap with no body near it stays off by construction, and the
   bit-for-bit proof above still applies. This is the one change that could take the x1 plate into its band. Check:
   plate at x1 into band, plate-x10 kept, heaps identical to off, and a heap with a plate on it (no case yet) for what
   the wider mark does to a slope beside a body.
2. The tank's footprint (sixth pass (a) or (b)) in `vehicle.rs` on its own branch; with it, the tank should stand on
   a flat face as the skid does, and the skid holds with under.
3. `bearing_early_under` stays default off. The decision to turn it on (with `bearing_early`) is Robin's: as it stands
   it is a free win at x10 and for heavy flat bodies, at no cost to heaps, but the plate at x1 still fails.

Gate green at f1a3dcc (238 tests). Viewer built and committed at f2e2949, published at
https://pixel-game-4.projects.localhost/b/bearing/ (the three wasm files equal origin/bearing's; viewer-check clean).

### Tenth pass: the mark widened to the failure zones beside a footing

Status: done. Built at 1383ca4, R 1; checks, recommendation (leave it off), gate and publish below. Next is the
schedule, not the extent (see the recommendation).

Why. Pass 9's mark runs straight down a body's own columns. The x1 plate (50 kPa, B 20 cells, at a third of q_ult)
fails with it (60-87 mm/s, 15 px), because a footing that close to failure is held by the zones beside it, which ran
as off. Bearing-capacity theory says where those zones are.

The shape: Prandtl's mechanism for a strip footing of width B on a frictional soil (angle phi), the one behind
Terzaghi's N_q and N_gamma. On each side of the footing, from its edge O at the base:
- the active wedge under the footing, its sides at 45 + phi/2 to the horizontal, meeting at depth (B/2) tan(45 +
  phi/2) under the centre. It is under the footing, so pass 9's column already marks it.
- the radial shear fan, centred on O, bounded by a log spiral r = r0 exp(theta tan phi) with r0 = (B/2) / cos(45 +
  phi/2), swept through 90 degrees from the wedge's side to a ray at 45 - phi/2 below the horizontal, where r = r1 =
  r0 exp((pi/2) tan phi).
- the passive (Rankine) zone, an isosceles triangle on the surface: O, the fan's end ray at 45 - phi/2, and the
  surface out to 2 r1 cos(45 - phi/2) from O.

In footprint widths B, beyond each edge (`python` from the formulas above):

| phi | fan's end, out x down | deepest point of the spiral, depth at x out | passive zone's reach at the surface |
|---|---|---|---|
| 30 | 2.14 x 1.24 | 1.59 at 0.92 | 4.29 |
| 33 (sand) | 2.55 x 1.39 | 1.76 at 1.14 | 5.11 |
| 35 | 2.89 x 1.50 | 1.90 at 1.33 | 5.77 |
| 38 (gravel) | 3.50 x 1.71 | 2.15 at 1.68 | 7.00 |

The full mechanism at phi 33 reaches 5.1 B out from each edge, which for the x1 plate (B 20 cells, 90 cells to the
walls) is the whole bed beside it down to 1.76 B. That is close to early everywhere in the plate's box, which is
known to hold the plate. The brief, and pass 9's next step, ask for about a footprint's width. The fan and the near
part of the passive zone are where the strain concentrates and where the deepest slip runs (deepest at about 1.1 B
out); farther out the passive zone moves as a block under a stress that falls to the surcharge at its toe.

The extent rule (`matter.bearing_under_reach`, R, in footprint widths):
- A footing is a run of adjacent columns whose pass-9 column mark reaches a grain cell; its base is the topmost
  marked grain cell of the column at the run's edge, and B the run's width in cells.
- A grain cell beside a footing (in a column with no column mark of its own) is marked when its centre lies inside
  the Prandtl mechanism above, taken from that edge, at or below the base, with phi from the base cell's own law
  (sin phi of the grains there, clamped to 20-45 degrees), and no more than R B out from the edge. The nearest footing
  on each side counts.
- Pass 9's column marks stay as they were, the column under the footing to the floor included. R 0 is pass 9.
- Cells above the base (sand heaped beside a sunken body, the surcharge) are not marked: in Terzaghi's form they are
  the surcharge q, not part of the mechanism.

R 1 is the brief's footprint's width: the fan's deep part and the passive zone's root. R 2.6 adds the whole fan at
sand's phi; R 6 or more the whole mechanism. The plan is R 1 first, then the wider ones only if R 1 fails the x1
plate, and the smallest R that holds it is the one to keep.

With no body anywhere no column is marked, so no footing is found and nothing is widened: E stays 0 and the substep
is off's, as in pass 9. That is checked again with HASH=1 below.

Built (1383ca4). `matter.bearing_under_reach` (default 0) is R; it acts only with `bearing_early` and
`bearing_early_under` on. With R > 0 three ops go first in the before-the-projection list, after `share`'s marks of
last substep: `foot` (per column, the topmost grain cell `column` marked, or -1), `edges` (per column with no foot,
the nearest footing on each side: its edge column and width, -1 if none) and `widen` (per grain cell in a column with
no foot: marked if inside the mechanism from either edge, the test as the rule says). Then `faces`, `share`, `apply`
as in pass 9. `fr` grows by 5 nx. R 0 runs pass 9's list, op for op. `cfg.d` carries R's bits. `plate.rs` takes
`UNDER=1`, `REACH=r` and `TERRACE=h,e`; `tanksand` takes `REACH=r`; `ensemble/bearing-ens5.sh R` is ens4 with R.

Smoke runs, x1 plate (`jp cases bearing/plate`, one unperturbed run each; band: speed <= 1 mm/s from 4 s, y span
<= 6.67 px from 2.3 s), and the plate-x10 that the same prefix runs:

| setting | x1 speed (mm/s) | x1 y span (px) | x10 speed (mm/s) |
|---|---|---|---|
| under, R 0 (pass 9) | 76 | 15.8 | in band |
| R 1 | 29.3 | in band (120 to 114.9 by 8 s, still creeping) | 2.6 |
| R 2.6 (the whole fan) | 19.4 | in band (119.7 to 116.2) | |
| R 6 (the whole mechanism, nearly the bed) | 17.0 | in band (119.8 to 116.5) | 1.7 |
| every grain cell marked, under's schedule (a debug switch, removed) | 4.4 | in band (holds at 120.4) | in band |
| early everywhere | in band (about 1) | in band (holds at 120.45) | in band |

Grain speed maps at 4 s (`FIELD=1`, a temporary print in the coupled runner, removed; mean speed on a 20 x 10 px
lattice):
- R 0: the plate's own columns move at 47-106 mm/s down to 70 px, and the sand beside it near the surface moves.
- R 1: 6-18 mm/s through the plate's columns down to about 30 px, little to the sides.
- R 6: 3-16 mm/s spread over the whole bed, out to the walls. A wider mark spreads the motion; it does not stop it.
- every cell marked: 5-10 mm/s in the top 10 px under the plate, 1-2 below, 0 elsewhere. Early everywhere: 2-5 in
  the top 10 px, 0 below.

So the extent takes the y span into band at R 1 (the plate sinks 5 px instead of 15), but no extent takes the speed
there: marking every grain cell under pass 9's schedule still leaves 4.4 mm/s against early's 1. The rest of the gap
looks like the schedule, not the mark: early everywhere differs from under's list in more than the split (`compact`
twice, the jam's support and `begin`'s clamp before the projection). That is a guess, not checked. And at x10 a wider mark costs the band in these
single runs (2.6 and 1.7 mm/s against pass 9's 0.40-0.76): the ensembles below say whether that holds. R 1 is kept,
as the rule says: the wider ones buy little at x1 and cost as much at x10.

#### Checks

Bit for bit with no body (`ensemble/reach-hash/`, `heaptrace` `HASH=1`, 14 samples over 7 s): sand-repose,
gravel-repose and foam-heap, off against early + under + R 1 (`UNDER=1 heaptrace <case> 1
matter.bearing_under_reach=1.0`): every hash equal. Off run twice on sand-repose: equal, and equal to pass 9's
`under-hash/hash-sand-off0.txt`. So with no body R 1 is still off, exactly.

A plate beside a slope (`terrace/`; `MASS=1 STEPS=50 PLATE=steel B=40 DEPTH=100 SETTLE=4 HOLD=6 TERRACE=30,30
plate`, one run each): the x1 plate (40 px, 50 kPa) on a 30 px sand terrace over the 100 px bed, which slumps during
the 4 s settle to a slope from about x 210 to 290, so the plate (x 180-220) lands on the crest. Sinkage at the plate's
centre (px) / tilt (rad, negative toward the slope):

| | 1 s | 2 s | 3 s | 4 s | 5 s | 6 s |
|---|---|---|---|---|---|---|
| off | 29.4 / -0.22 | 41.6 / -0.34 | 44.6 / -0.40 | 47.4 / -0.42 | 49.5 / -0.44 | 51.6 / -0.51 |
| under, R 0 | 9.3 / -0.19 | 9.1 / -0.45 | 9.5 / -0.58 | 11.6 / -0.66 | 16.4 / -0.73 | 20.5 / -0.75 |
| under, R 1 | 4.5 / -0.19 | 7.4 / -0.41 | 8.5 / -0.62 | 10.0 / -0.68 | 11.7 / -0.76 | 12.7 / -0.84 |
| early | 1.1 / -0.12 | 1.0 / -0.16 | -0.2 / -0.30 | -2.4 / -0.71 | -6.4 / -0.88 | -6.6 / -0.88 |

What it shows:
- The slope as the plate lands is the same in off, R 0 and R 1 to the printed 0.1 px (no body yet, so off), and
  early's differs, as the hash checks say.
- In every setting the plate tips over the crest toward the slope, 0.5 rad with off and 0.75-0.88 with the others.
  A footing on a crest fails on its slope side (its passive zone there is cut off), and none of the settings changes
  that. The stiffer the sand under it, the more it rotates instead of sinking: off sinks 52 px straight into the
  terrace, early hardly sinks (its centre rises 6.6 px as it rolls), R 1 is between.
- R 1 against R 0: 12.7 px of sinkage against 20.5, the same roll. The slope beyond the plate (x 260-400) ends
  within a few px of off's in both (under R 1 126.0-101.4, off 125.0-102.2, early 119.3-100.3), and the far terrace
  (x 0-150) heaves less than off's (130.6-132.9 against 132.1-136.3, early 130.1-130.4). Where the plate rolls into
  the slope, R 0 and R 1 dig a deeper notch at x 210-240 (81-88 px against off's 115). That is the plate lying in it.
- So the wider mark does nothing odd to a slope beside a body in this run: the sand it marks stays where off's does
  or moves less. It is one run with a plate that topples, so not a slope stability test. A case for that would need
  a plate set back from the crest by more than its own width.

Parks at x10, early + under + R 1 (`tank/x10-skid8-reach1.txt`, `tank/x10-parked-reach1.txt`,
`tank/x10-stations-reach1.txt`; one run each, `UNDER=1 EARLY=1 REACH=1.0 SKID=8 TANK_AT=175 tanksand 0`, then the
same with `TANK_SECS=33 TANK_TRACE=1 STATIONS=1` and no skid):
- Skid: settles 1.5 cm by 1 s, then does not move (vy 0.000, cos 1.000, push 68,614-68,617 N on 17 wet faces) to
  30 s. Early everywhere: 1.5 cm. Under R 0: 1.7-1.8 cm. Off: 20 cm and creeping.
- Parked tank, shoes below the surface (m):

| | 3 s | 6 s | 9 s | 12 s | 15 s | 18 s | 21 s | 24 s | 27 s | 30 s | 33 s |
|---|---|---|---|---|---|---|---|---|---|---|---|
| off | 2.05 | 2.99 (floor) | 3.01 | | | | | | | | 3.00 |
| early | 0.84 | 1.16 | 1.72 | 2.05 | 2.50 | 2.76 | 2.84 | 2.94 | 2.99 | 3.01 (floor) | |
| under, R 0 | 1.05 | 1.77 | 2.13 | 2.56 | 2.98 (floor) | 2.96 | 2.95 | 2.95 | 2.95 | 2.95 | |
| under, R 1 | 0.64 | 0.81 | 0.86 | 0.92 | 1.07 | 1.27 | 1.51 | 1.96 | 2.47 | 2.83 | 2.98 (floor) |

- R 1 is the slowest of the four to the floor: it holds the tank under 1 m for 12 s and reaches the floor at 33 s,
  against early everywhere's 30 s and R 0's 15 s. It is still not a fix: the tank sinks 2.3 m more in the next 20 s.
  The seven road-wheel punches are each a narrow footing, and R 1 widens each by its own width, so the fan between
  neighbouring stations now runs early; what remains is the sixth pass's footprint problem.
- Stations: -0.39 to +0.49 of their share each, the middle 80% 0.0-0.2 (median 0.1), on 0-7 wet faces, mostly 2-4;
  the hull 2.95-9.02 sevenths, the middle 80% 4.2-6.5 (median 6.0). Much as in pass 9: seven punches.
  Tick 14.2 ms (coupling 1.65 ms) against pass 9's 25 ms (the GPU shared then).

Five-run ensembles (`ensemble/bearing-ens5.sh 1.0`, `ensemble/ereach1.0-a*.txt`, `ensemble/summary-reach.txt`), the
same last-bit perturbations as passes 7-9:

| case, measure | band | off | early | under (R 0) | under, R 1 |
|---|---|---|---|---|---|
| plate, speed (mm/s) | <= 1 | 225-281 (0/5) | 0.94-2.36 (1/5) | 60.0-87.3 (0/5) | 19.8-29.3 (0/5) |
| plate, y span (px) | <= 6.67 | 54.7-63.1 (0/5) | 0.197-0.205 (5/5) | 14.65-15.8 (0/5) | 4.44-4.84 (5/5) |
| plate-x10, speed (mm/s) | <= 1 | 55.6-57.3 (0/5) | 0.215-0.226 (5/5) | 0.40-0.76 (5/5) | 2.53-2.63 (0/5) |
| plate-x10, y span (px) | <= 6.67 | 4.26-4.29 (5/5) | 0 (5/5) | 0.141-0.144 (5/5) | 0.167-0.168 (5/5) |
| sand, repose (deg) | 30-36 | 29.95-32.47 (3/5) | 27.44-28.88 (0/5) | 29.95-32.47 (3/5) | 29.95-32.47 (3/5) |
| gravel, repose (deg) | 33-42 | 30.85-35.19 (3/5) | 35.04-37.99 (5/5) | 30.85-35.19 (3/5) | 30.85-35.19 (3/5) |
| foam-heap, aspect | 0.6-1.4 | 1.292-1.306 (5/5) | 1.291-1.55 (1/5) | 1.292-1.306 (5/5) | 1.292-1.306 (5/5) |
| foam-heap, vmax (m/s) | <= 0.5 | 0.037-0.043 | 0.035-0.122 | 0.037-0.043 | 0.037-0.043 |

The heaps are off's in every printed number in all five runs. The plates' ms/tick read 8.5-16.1 against pass 9's
8.4-11.4; the GPU was shared for some of these runs, so no cost is claimed either way.

What it shows:
- R 1 takes the x1 plate's sinkage into band (4.4-4.8 px against 6.67, from pass 9's 15) but not its speed: it
  still creeps at 20-29 mm/s at 4-5 s, against 1. A wider mark does not help that (R 2.6 19 mm/s, R 6 17, every cell
  4.4, smoke runs above), so the x1 creep is in under's schedule, not in where the mark ends.
- R 1 costs plate-x10 its speed band: 2.5-2.6 mm/s in all five runs against pass 9's 0.40-0.76 and early's 0.22. Its
  sinkage stays tiny (0.17 px). R 6 did the same in one run (1.7 mm/s), every cell marked did not. One possible cause,
  not checked: the widened region's edge is a boundary between rows put on before the projection and rows put on
  after it, in sand that is moving, and its place follows the base row, which moves with the plate a substep behind.
  In pass 9 that boundary is a vertical line under the plate's edge.
- The parked tank sinks slowest with R 1 (under 1 m for 12 s, floor at 33 s), and the skid holds at 1.5 cm. Neither
  is a fix for the tank.
- Heaps with no body: off, bit for bit, as built.

Recommendation: leave `bearing_early`, `bearing_early_under` and `bearing_under_reach` off (the defaults: false,
false, 0). The tenth pass does not earn a default. R 1 swaps one plate failure for another: x1's sinkage passes,
x10's speed fails, and x1's speed still fails at R 1 or wider. Pass 9 (under, R 0) stays the best form of step 1
for turning on: it passes x10, the skid and every heap, and fails only the x1 plate. The next thing worth
measuring is not the mark's extent but the schedule: why early everywhere quiets the x1 plate (1 mm/s) when under's
schedule with every grain cell marked leaves 4.4. That is a list of op-order differences (`compact` twice, the jam's
support, `begin`'s clamp before the projection) to try one at a time with the mark at R 0. The tank still needs its
footprint (`vehicle.rs`, sixth pass) on its own branch.

Gate and publish. The first gate failed on `bounded_loops`: `edges` scanned with `while`, which the loop-ceiling rule
forbids. Rewritten as `for` loops bounded by `P.nx` (10f12cb); ensemble run a0's plate and plate-x10 series with R 1
are equal line for line before and after, so every number above stands. Gate green at 10f12cb (238 passed, 5
ignored). Viewer built and committed at 125abe8, published with `tools/branch-viewers.sh bearing` at
https://pixel-game-4.projects.localhost/b/bearing/ ; the three wasm files equal origin/bearing's (cmp); viewer-check
exit 0, no page errors.

### Eleventh pass: which schedule difference quiets the x1 plate

Status: in progress. Restart from here: the experiment switches are a temporary build (`JP_BX`, below), not
committed; `ensemble/bearing-bx.sh name flags [q ...]` runs bearing/plate (x1 and x10) with early + under on and
`ensemble/bx-analyse.py` reads the plate measures from its outputs (`ensemble/bx/`).

Why. Pass 10 found that marking every grain cell under under's schedule leaves the x1 plate at 4.4 mm/s against
early everywhere's ~1, so the gap is in the schedule. This pass lists the differences and tries them one at a time.

The two schedules, with sand (cohesion 0, so a row's frictional share is all of its kept impulse, and a compression
line). friction_ops is: zero gsum, gather, column, compact, corners, faces, begin, apply, the sweeps, jam, keep.
- Early everywhere (`bearing_early`): before the projection zero, gather, column, compact, corners, faces, begin,
  apply b 1 (the frictional share). After it apply b 2 (the cohesion's share, 0 for sand), column, compact,
  corners, the sweeps, jam, keep.
- Under (`bearing_early_under`, R 0): before the projection faces, share, apply b 1 (E). After it the whole of
  friction_ops with `apply` putting on acc - E.

The differences, op by op:
- D1, begin's scale and clamp. Early scales and clamps the kept impulses once, before the projection, against the
  bound from this substep's grains and the last substep's pressure, and the sweeps start from that. Under's `share`
  makes E from the same clamp against last substep's bound, but after the projection `begin` clamps again against the
  new pressure's bound, and the sweeps start from that; `apply` puts on the difference.
- D2, faces. Early computes them once; under before and again after the projection. Nothing the projection changes is
  read (kind, the cells' mass), so the values are the same. No experiment.
- D3, share's inputs. Early's early share is begin's value against this substep's `gather`, `column` and `corners`:
  laws and bounds from this substep's particles and the last projection's pressure. Under's E uses the laws and bounds
  last substep's `column` left: the same pressure, last substep's particles.
- D4, apply b 1. The same sum over the four rows; under's skips a face whose sum is 0 (the same result).
- D5, the post-projection apply. Early puts on the cohesion share (0 for sand) before `column`; under puts on acc - E
  after `begin`'s second clamp, so it is non-zero only where that clamp bit. Part of D1.
- D6, column and compact after the projection. Both run them there, on the same particles, so the laws and bounds
  the sweeps see are the same. Early also ran them before the projection (D3 and D7).
- D7, the jam's support flag. `column` sets it on every supported matter cell; `compact` clears it in a cell whose
  grains compacted this substep (ADR 0103: a cell still compacting is not jammed); `jam` reads it. Under runs column,
  compact once, so a compacting cell is not jammed. Early runs column, compact, then column again: the second column
  sets every flag again and the second compact clears none, because the first already lowered the grains' r. So with
  early everywhere a compacting cell is jammed, against the rule.
- D8, the bodies' friction push (`react`, between the solve and the gradient). Early's reads acc after `begin` (scaled
  and clamped); under's reads the last substep's acc as the sweeps left it. Equal with a steady dt and no clamp.
- D9, gather and the pore cells. Early gathers once, under once after the projection; the same particles, the same
  sums. No experiment.

The switches (`JP_BX`, comma-separated, only with early + under; cfg.e bits to `friction.wgsl`):
- `all`: `column` marks every grain cell (the configuration of pass 10's 4.4 mm/s; not necessarily the same code).
- `jam2` (D7): `column` again after `compact`, after the projection, as early does.
- `noclamp` (D1, D5, D8): `share` also writes begin's value into acc for every row, before the projection, and
  `begin` is taken out after it: the clamp is the one against the old bound, as early's, and react reads it.
- `pre` (D3): zero, gather, column, corners before the projection, ahead of faces and share, so E is from this
  substep's laws and bounds. `prec` the same with compact, which also gives D7's flags.

Status (paused 7 Nov at Robin's request; the agent was cut off when the Mac slept): the differences and switches
above are written, and the early and every-cell-marked baselines are in ac3068a. The switch patch is
`ensemble/bx.patch` (not applied; the engine on this branch is d6d982d's). Only `all,jam2` had started: three of five
runs in `ensemble/bx/all-jam2-a*.txt`, plate-x10 PASS in each, the x1 plate lines not reached. Restart: apply
bx.patch, run each switch (`all`, `all,jam2`, `all,noclamp`, `all,pre`, `all,prec`) on the x1 plate, table the speeds
here, then build the one that carries the gap into under's schedule with no-body hashes still equal to off.

## Next (before fix 3)

The coupled pressure-friction solve (fix 3, ADR 0105 Not done). The cheapest version to try first: alternate the
projection and the friction two or three times within a substep, with the body's velocity an unknown in both, and
the friction's stress fed into the next projection's right-hand side. Measure with `bearing/plate` first.
