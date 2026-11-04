# Instability hunt: find, explain and pin down instabilities

Robin, 2026-11-04: "design a testing system that will specifically look for these sorts of instabilities and figure out
why they're happening and sort of mitigate them and test all the scenarios where they can happen." The sorts are the
ones in voice note 2026-11-04-182907: lava churning with pockets that open and sink back (#161), liquid rising out of
sand and churning the pile (#160), runaway pauses (#126), settled matter that keeps moving (#140). Ticket
pixel-game-4#162. The first targets are #160 and #161, on branch `pockets`.

The cases in data/cases check what we already thought of. These bugs show up when Robin mixes things in the viewer in
ways no case does, and #126 never reproduced in a case at all. So the hunt has four parts: detectors that say what is
wrong, a scenario matrix that goes looking, attribution that says which part of the solve did it, and a shrinker that
turns each find into a small case that stays in the suite.

## 1. Detectors

Per tick from the harness readback, each as a measure series in crates/harness/src/measures.rs, so any case can use it
as an `expect`:

| detector | fires when | catches |
|---|---|---|
| energy without input | matter kinetic energy rises while no tool acts and nothing falls freely (KE gain greater than the potential energy lost) | churn, pockets, runaways |
| speed bound | a particle passes the scene's physical bound: sqrt(2 g H) for the world's height, the hose speed, a blast's speed; well below the viewer's runaway guard | #126 before the guard trips |
| voids | empty cells enclosed by matter (flood fill from open air and terrain), counted, with births and deaths per second | the pockets of #161 |
| churn at rest | share of a pile's interior particles above 0.05 m/s after its settle time, per material (the #140 measure) | jitter, #160's churning pile |
| inversion | a denser material lying above a lighter liquid it should sink through, held longer than its settling time | lava ending at the pool's surface (#126 note) |
| ringing | a cell's pressure or velocity flipping sign substep to substep (energy at the substep's Nyquist rate) | numerical oscillation, as distinct from real motion |
| drift | per-material mass and the heat ledger moving with no source | phase-change and boundary leaks (#116, #158) |

A detector records when it first fired, where (cell box), the peak and the particle ids involved.

## 2. Scenario matrix

Generated, not hand-written: `tools/hunt` builds scenes from axes and runs them through the harness one at a time
(the GPU discipline applies).

- **Arrangement**, for a pair A and B: A poured onto a settled B, into it (a hose buried in B), under it (A placed then
  B poured on), dropped as a block into a deep B, and both at once.
- **Materials**: every row, grouped by family (thin liquids, thick liquids, grains, hot matter, gases' sources, bodies).
  The quick tier takes one or two of each family plus the known troublemakers (lava, oil, water, sand, soil, snow,
  liquid nitrogen): about 60 scenes. The full tier takes every pair.
- **Conditions**: ambient and hot (one side at its melt or boil point), shallow and deep, normal and high detail, the
  tool as a pour or the pressure hose.
- **Length**: the pour, then a rest long enough for every detector's settle time (10 to 20 s).

Each run writes a row: scene, detectors that fired, peaks, first tick. The report is a table sorted by severity, with
a per-cell map (voids, kinetic energy density, pressure, vapour, speed) at the first firing for each finding, as PNGs
in ~/Movies/jelly-hunt/.

## 3. Attribution: which part of the solve did it

For a scene that fires, rerun it with the hunt's debug mode:

- **Per-stage energy.** After each stage of a substep (scatter, pressure projection, friction rows, heat and phase,
  vapour, body coupling, gather), read back the kinetic energy and top speed in the detector's cell box. The stage
  where the energy jumps is the one adding it. Debug mode only; the normal path is untouched.
- **Knock-outs.** Rerun with one mechanism off at a time (vapour, phase change, heat, friction, mixing slip, body
  coupling). A symptom that vanishes names its mechanism.
- **Step size.** Rerun at half the substep. A symptom that shrinks with the step is numerical (stiffness, a CFL
  breach); one that stays is in the model.
- **Particle trace.** A ring buffer of the last 60 ticks for the involved particles (position, velocity, material,
  temperature, vapour held, phase), dumped when a detector fires.

The finding is written as "energy added by stage S in cells with feature F, gone when M is off, independent of dt".
That is what a fix needs.

## 4. Shrinker and the cases it leaves

A finding shrinks automatically: smaller world, fewer particles, shorter time, one material removed at a time, while
the detector still fires. The smallest is written out as a data/cases toml with the detector as its `expect`, WRONG
until fixed. So every instability found becomes a regression case, and the quick tier plus these cases run before a
branch merges.

## 5. Replaying the viewer

Some only happen in the browser (#126). The viewer gains a recorder: `jpDebug.record()` logs the seed, the scene, the
detail level and every tool input with its tick; `jpDebug.save()` writes it as JSON. The harness replays it as a case.
Robin's sessions that show a bug can be replayed, shrunk and kept.

## Mitigation rules

- Fix the cause in the stage attribution names, with real physics values. Never loosen loop ceilings, the substep cap
  or the runaway guard.
- A backstop is allowed only as a physical limit stated with its source (a vapour expansion bounded by the latent heat
  the contact can deliver, say), measured by the case, and named in the code as a limit, not a fudge.
- Each fix lands with its shrunk case going from WRONG to pass, the quick tier no worse, and the gate green.

## Stages

- **H0** detectors as measures, and the per-cell map dump. The `pockets` worker builds this for #160/#161 first.
- **H1** per-stage energy readback in debug mode, and the particle trace.
- **H2** `tools/hunt` with the quick tier and the report.
- **H3** knock-outs and the half-step rerun, automatic for each finding.
- **H4** the shrinker and the case writer.
- **H5** the viewer recorder and replay.
- **H6** the full tier, run when a physics branch is about to merge.

Cost: the quick tier is about 60 scenes of 15 s simulated time each, one GPU job at a time; roughly 15 to 20 minutes on
this Mac. The full tier is hours and runs on demand.
