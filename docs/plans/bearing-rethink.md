# Bearing: the rethink (pixel-game-4#240)

Robin, 7 Nov 2026: "rethink bearing too obvs trying many things but no solid results yet". Eleven passes in
`docs/plans/bearing.md` tuned one mechanism, the friction's kept stress put before the projection. This file steps
back: what each pass ruled out, what the game needs, where pass 9 stands at the game scale, and a different approach.

## Status

- 7 Nov: steps 1 to 3 done (the table, the x2.5 numbers, the approaches). Recommendation: (b), the bearing lock.
- 7 Nov: first step built behind `matter.bearing_lock`, default off (`lock.wgsl`). It holds one-piece footings dead
  still at x1, x2.5 and x10 and is bit for bit with no body. It does not hold the tank: both tanks still go to the
  floor, as under pass 9. Results and the next steps below. Gate green at 9558264e; viewer wasm rebuilt (763a297f),
  published at https://pixel-game-4.projects.localhost/b/bearing/, viewer-check exit 0.

## Every pass so far

| pass | hypothesis | change | result | ruled out |
|---|---|---|---|---|
| 0, diagnosis | the friction is too weak | SWEEPS 0 to 220, JAM 0 | sink rate stays 0.90 m/s | friction sweeps and the jam as the cause; the projection is a liquid's |
| fix 1, `body_load` | the grains under a body don't feel its weight | body mass per area added to the column's weight | no change | missing confinement in the bound |
| fix 2, `body_friction` | the body doesn't feel the friction's reaction | friction impulses onto the body (`react`) | rate halves | nothing; kept, on |
| fix 3, `bearing_rounds` | one projection then one friction pass can't agree | the projection re-solved after the friction | plates pass at rounds 2; heap 24.7 to 27.9 degrees; foam stands in columns; 1.3 to 1.6x cost | rounds as affordable or heap-neutral |
| 2, `bearing_early` | the projection must see the kept stress | the kept impulses before the projection, everywhere | both plates pass; repose 28.9 (3 degrees flat); foam stiff | that confinement comes from the friction; it comes from the kept stress in the projection |
| 3, cohesion share | the cohesion's share stiffens foam | only the frictional share early | foam heap 2.07 to 1.53; floating foam the same | cohesion as foam's cause; margins move with ULP changes |
| 4, tank, ensembles | the plate gain is real | ensembles, the x10 tank | tank floor 15 to 20 s early vs 3 s off; plate gain and heap loss both real | noise as the explanation |
| 5, parked tank | the track's shear digs it in | tank parked, no throttle | sinks too | track shear |
| 6, skid | the tank's footprint is the problem | a one-piece steel skid | skid holds 1.5 cm early (off creeps 20 cm); stations carry 0.05 to 0.2 of their share | the law alone; stations behave as punches |
| 7, toe | failure starts at the footing's toe | toe-region diagnosis | kept deviator returns as pressure | the toe |
| 8, shear rows only | only the corner rows matter | early on shear rows only | fails | shear rows alone |
| 9, `bearing_early_under` | early only where a body bears keeps heaps exact | early on rows in a marked body column | x10 plate 5/5, skid 1.7 cm, heaps bit for bit off; x1 plate 60 to 87 mm/s and 15 px; tank floor at 15 s | that early-everywhere's heap cost is needed |
| 10, `bearing_under_reach` | the failure zone beside the footing must be marked | Prandtl's mechanism marked, R widths | R1: x1 sinkage in band (4.4 to 4.8 px), speed 20 to 29 mm/s; x10 speed fails 2.5 mm/s; every cell marked 4.4 mm/s | wider marks; even marking everything leaves a creep |
| 11, schedule | the early and after schedules differ somewhere else | D1 to D9 listed, switches in `ensemble/bx.patch` | paused | |

What the eleven passes share: every one adds friction stress to a solve that treats sand as an incompressible
liquid, and the friction can only push back on velocity that has already happened. A rate-dependent resistance gives
a creep, never a stop. Pass 10's "every cell marked, still 4.4 mm/s" is the clearest sign: no placement of the
existing stress makes a static bearing.

## What the game needs

- Scales (ADR 0107): x2.5 is the game (3.75 cm pixel); x10 is the 15 cm world; x1 is a test scale only. Game feel at
  x2.5 comes before realism (robin-feedback 6 to 7 Nov).
- Bodies on sand: the toy tank (MBT at b = 0.25, a 998 N slice on a 33 px shoe line, about 22 kPa), flat bodies
  (crates, plates, skids, debris), drawn steel blocks (compact, heavy), fixed turrets.
- Acceptable at x2.5: a body settles a pixel or two and stops; under about a pixel a minute (0.6 mm/s) after
  settling; no quicksand; heaps and repose unchanged with no body; mass exact; deterministic; inside the frame budget.
- Above the sand's capacity a body should sink until embedment holds it, which real sand does too.

### The x1 plate is a compact-body test, not a scale test

For a body of density rho_b, height h and width B on sand of unit weight gamma_s and bearing factor N_gamma,
q / q_ult = (rho_b g h) / (0.5 gamma_s B N_gamma) = 2 rho_b h / (rho_s B N_gamma). For steel on sand
(rho_b / rho_s about 4.9, N_gamma about 30) that is about 0.33 h / B, the same at every scale. The x1 plate
(40 x 43 steel) is a body at a third of its capacity at any pixel size, the same problem as a drawn steel block at
x2.5. Its failure says pass 9 cannot hold compact heavy bodies; it says nothing about x1 as a scale.

## Where pass 9 stands at x2.5

`tools`: `docs/plans/bearing/rethink/x25-cases.sh` (the two new cases in `data/cases/33-bearing.toml`) and
`x25-long.sh` (30 s holds), `tank-stiff.sh`; outputs beside them. The toy tank needs toyscale's `at_scale`, so it ran
from a trial merge of origin/toyscale in a temporary worktree (`tanksand-toy.patch`). One run each.

| body | off | pass 9 (under) | early everywhere |
|---|---|---|---|
| plate 40 x 9 steel, 26 kPa, case 9 s | span 7.3 px, 37 mm/s | span in band, 2.7 mm/s (slowing) | holds |
| same, 30 s hold | 17.4 px, still 8 mm/s | 0.83 px, stopped (0.2 mm/s) | |
| block 40 x 43 steel, 124 kPa, case 9 s | 45.9 px, 241 mm/s | 16.6 px, 110 mm/s | in band, 1.7 mm/s |
| same, 30 s hold | to the floor (96 px) | 43.7 px, still 33 mm/s | |
| skid 33 px, 1072 N, 30 s | 4.5 px then stops | 0.5 px, stopped | |
| toy tank parked, 998 N, 30 s | to the rock under the 20 px bed in 1.5 s | to the rock in about 3 s | |
| toy tank, suspension 20 Hz and damping 1 | to the rock in 1.5 s | to the rock in about 5 s | |

Read together:

1. Pass 9 already holds a flat one-piece footing at the tank's pressure (plate, skid).
2. The toy tank, at the skid's weight on the skid's length, goes straight through. A stiff suspension doesn't save it,
   so it is not the springs; while sinking the matter carries the whole weight (sum of pushes about 1) at 0.1 to
   0.3 m/s, mostly on the hull: the stations punch in within half a second and the hull rides down on the sand. A
   drag that matches the weight at speed is a liquid's resistance.
3. Compact heavy bodies sink at about 1 to 3 px/s under pass 9 and read as quicksand.

## Approaches

**(a) Pass 9 plus the #258 footprint.** Draw each track run's stations as tiles joining into one flat footprint, mass
unchanged.
- Cost: a day, in vehicle.rs. It conflicts with toyscale, which rewrites the station drawing (`kl` scaling).
- Risk: medium. The skid says one rigid footing holds; whether seven sprung tiles act as one is not known. The stiff
  run suggests the articulation is not the cause, but the punch is.
- Leaves: compact heavy bodies (the block, the x1 plate) sinking. It must pass the tank park at x2.5 and x10 inside
  2 px and stopped, with heaps bit for bit.

**(b) A bearing lock (contact law at body faces).** Rigid grains under a footing below failure, after Zhu and Bridson
(2005) and ADR 0103's jam:
- Each substep, the grain cells `column` marks under a body form footings: runs of columns with a body's base, width
  B, load q (the column's weight at the base), embedment D from the surface beside.
- Where q <= Terzaghi's q_ult = c N_c + gamma D N_q + 0.5 gamma B N_gamma at the cells' own phi, the footing's cells
  are locked: every face of a locked cell that isn't a body face is held at zero velocity, weight zero in the
  projection, and again after the friction.
- The body's faces onto locked cells stay in the coupled solve (ADR 0042), so the locked cells' divergence rows stop
  the body in the same solve. The body's momentum goes through the locked column to the ground, as it does through
  terrain.
- Above q_ult nothing locks and the body sinks as now until embedment's N_q term holds it. A cell moving fast before
  the projection (a blast, an avalanche) never locks.
- Grains never move by fiat, so mass is exact; with no body nothing is marked, so it is bit for bit off.
- Cost: a day for a first step (one new shader, a guard in `coefs`, the plumbing). Risks: CG conditioning with
  near-singular locked rows (the anchor case of ADR 0060 already lives with it); chatter at q near q_ult; locked sand
  not bulldozed by a driving track.
- It must pass: plate and block at x2.5, x10 and x1 inside band and stopped; the tank park at x2.5 and x10; heaps bit
  for bit (heaptrace HASH=1); no visible pop on landing; cost inside the budget.

**(c) The coupled pressure-friction solve (fix 3 grown up, ADR 0105).** One solve for pressure and the Coulomb
cone together, as Daviet and Bertails-Descoubes (2016) do with a semi-implicit MPM and a second-order cone
complementarity, or Narain, Golas and Lin (2010) with two-way solid coupling.
- Cost: weeks. It replaces the projection's PCG with a cone solver in WGSL inside the frame budget.
- Risk: high; every suite moves. Fix 3's rounds were its cheap version and cost heaps and 1.3 to 1.6x.
- It is the principled end state, not the next step.

**(d) From the literature.**
- Elastoplastic sand (Klar et al. 2016, Drucker-Prager on F = Fe Fp) gets bearing from elastic stiffness. It needs a
  stress-carrying MLS-MPM path and small steps; it isn't the GPU path's model.
- Chrono's SCM (Krenn and Hirzinger; Tasora et al.) puts a Bekker-Wong pressure-sinkage law on a height field with
  bulldozing. Here it collapses into (b) with a softer gate: a Bekker gate would let the footing settle z(p) before
  locking.
- Hybrid grains (Yue et al. 2018, DEM where it matters coupled to the continuum) would be a second particle model.
- Gemini's addition (agy, plan mode): a dilatancy term in the projection's right-hand side,
  div u = alpha |D_dev| tan(psi), under and beside the footing. My view: it adds a volume source and a density drift,
  and it doesn't stop isochoric flow, so it slows the sinking without stopping it. Noted, not chosen.

Gemini also picked (a) plus a yield-capped contact force at the footprint. Its pitfalls for a rigid region, kept:
judge yield on the body's contact load, not the liquid projection's pressure (the gate uses the column's carried
weight); cells leaving the lock must inherit a sensible velocity (they hold zero, the ground's); and binary switching
chatters without hysteresis (step 2 if it shows).

## Recommendation: (b), the bearing lock

- It is the only approach that turns a creep into a stop. The table's eleven passes all add rate-dependent stress;
  the lock is kinematic.
- It doesn't care how the body is put together: the stations, the hull, a drawn block and a plate all meet locked
  cells the same way. The tank's punch failure and the compact-body failure are covered by one mechanism.
- It is engine-only, so no conflict with toyscale's vehicle.rs. #258 stays worth doing for the look and for driving
  later, but it isn't on the critical path.
- Terzaghi's gate keeps the physics honest: a light footing holds, a heavy narrow punch still sinks until embedded.

First step (behind `matter.bearing_lock`, default off): the gate and the lock on footing columns only (no Prandtl
zone), the release on fast cells, no hysteresis. Measured at x2.5, x10 and x1 against off and pass 9.

## First step: results

Built: `crates/gpu/src/shaders/lock.wgsl` (foot, gate, cells, hold), a guard in `tiles.wgsl` `coefs` and
`update.wgsl` `gradient` for a held face (`wf` negated), and the plumbing in `crates/gpu/src/lib.rs` (`lock`, three op
lists: before the rhs, before the viscosity, after the friction). `GpuMatter::lock_reading()` reads back footing
columns, holding columns and locked cells. Knob `LOCK=1` in plate, tanksand and heaptrace. Scripts and outputs in
`docs/plans/bearing/rethink/` (`lock-runs.sh`, `punch.sh`, `lock-hash.sh`, `tank-quick.sh`); `-lockall` is the first
variant, `-lock` the kept one. One run each.

Two variants:

- **lockall**: every face of a locked cell held. Each locked cell became an island tied to the ground by the anchor
  alone, and with a vehicle on it the solve blew up: the toy tank thrown 2 m at 10.9 s (grain vmax 29.8 m/s at
  0.8 s), the x10 tank vmax 73 m/s and to the floor.
- **lock** (kept): only the faces between a locked and a free cell held, so the footing's block is one connected
  pocket whose boundary doesn't move. No blasts of that size; single bodies a little less still.

| | off | pass 9 (under) | lockall | lock (kept) |
|---|---|---|---|---|
| cases 33-bearing, x1 / x10 / x2.5 plate / x2.5 block | x2.5 both WRONG | x2.5 both WRONG | all PASS, 0.14 / 0.07 / 0.03 / 0.08 mm/s | all PASS, 0.18 / 0.13 / 0.24 / 0.19 mm/s |
| plate 26 kPa x2.5, 30 s | 17.4 px, 8 mm/s | 0.83 px, stopped | 0.17 px, stopped | 0.15 px, stopped |
| block 124 kPa x2.5, 30 s | to the floor | 43.7 px, 33 mm/s | 0.18 px, stopped | 0.67 px, creeping about 1 mm/s from 12 s, tilt 1.2 deg |
| skid x2.5, 30 s | 4.5 px | 1.9 cm | 2.0 cm | 1.4 cm |
| skid x10, 30 s | | 1.8 cm | 1.7 cm | 1.3 cm |
| toy tank parked x2.5 | rock in 1.5 s | rock in about 3 s, vmax 5.4 | thrown, vmax 29.8 | rock (shoes -0.75 m) by 3 s, vmax 13.7 |
| MBT parked x10 | | floor by about 18 s, vmax 5.2 | floor by 6.5 s, vmax 73 | floor (-3.0 m) by 12 s, vmax 26.9 |
| punch steel B 6 px x1, 50 kPa, 20 s | to the floor (91 px) by 6 s | | | sinks 4.5 cm (3 px) in 0.6 s and stops; topples at 2.4 s (6 x 43 px) and lies on the surface |
| sand heap, no body (heaptrace HASH=1) | | | | bit for bit with off |
| ms/tick (x2.5 cases; four cases for the locks) | 8.05 to 8.74 | 9.56 to 9.70 | 8.15 to 9.66 | 8.19 to 8.82 |

Read together:

1. The lock does what (b) promised for a one-piece footing. The block at 124 kPa, which every pass so far let
   through as quicksand, holds within a pixel at the game scale; Terzaghi's gate gives it about 412 kPa (B 1.5 m,
   N_gamma 35), so holding it is the right answer, not a fudge. With no body it is exactly off.
2. The edge-only lock lets the block creep and tilt slowly after 12 s. The free interior circulates inside the
   held boundary. Holding every face fixes that but blows up vehicles. A middle (hold every face of a locked cell
   whose neighbours are all locked or solid, and pin each locked cell's divergence row rather than the faces) is
   the next variant to try.
3. The gate passes the punch test: steel 6 px wide at 50 kPa, twice its surface capacity, sinks 3 px (Terzaghi with
   the embedment says about 4) and stops, where off goes to the floor. A column 43 px tall on a 6 px footing then
   falls over, which is the right thing for it to do.
4. The vehicle is not held, and the lock makes its contact rougher (vmax 13.7 against 5.4 at x2.5). The probe
   (`tank-x25-lockedge-probe.txt`) shows every footing column under the tank holding and up to 250 locked cells,
   yet the shoes go to the rock and the stations carry 0.1 to 0.3 of their share. So the gate is not the problem;
   what reaches the locked block is. Candidates, in the order I would test them:
   - the stations are sub-cell punches (the toy's shoe is 0.67 px tall, the wheel radius 2.3 px, the pitch
     4.7 px; the same for the MBT at x10), so the body faces the coupled solve sees are a few cells, and the column
     mark under them is patchy;
   - `loose_ground` in vehicle.rs puts horizontal impulses into the grains under the shoes every tick, including
     deadbeat braking at throttle 0, which moves exactly the cells the lock wants still and unlocks them;
   - the vehicle's coupling applies the matter's pushes as late kicks on CPU joints (Coupling.tick), so the stop
     the locked rows give the body inside the solve isn't the stop the vehicle feels.
   The lock with pass 9 under it (`tank-x25-lock-under.txt`, 15 s) is worse, not better: rock by 4 s, thrown at 9.9 s
   (vmax 28.7). The two don't stack.
5. That moves (a), the #258 footprint, from "worth doing later" to the complement for vehicles: a flat footprint of
   joined tiles gives the lock a footing it can hold, the way it holds the skid (1.4 cm at x2.5, better than pass
   9). The lock stays the mechanism for compact bodies.

Next, in order:

1. Vehicle diagnosis with the lock on: `loose_ground` off at throttle 0 (one run), then the stations' column marks
   from `lock_reading()` per column.
2. #258 footprint (a) on top of the lock, measured on the tank park at x2.5 and x10.
3. The middle hold variant for the block's creep; hysteresis on the gate if chatter shows.

