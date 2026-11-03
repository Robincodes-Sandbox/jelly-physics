# 0081 The fast oobleck crater: the case pour's head start, and the CPU's stiff faces

Status: accepted on the branch `viscous-overfill`, 2026-11-03 (ticket pixel-game-4#72). Follows ADR 0077, which left
`liquids-three/oobleck-crater-fast` WRONG at CPU 8, GPU 9 against 60 .. 120 and blamed the overfill correction
(ADR 0032). Ports ADR 0047's face weighting to the CPU projection.

## Context

ADR 0077's evidence: oobleck made Newtonian at 1e4 Pa s is dug nearly as far as the shear-thickening one, and with
`matter.density_correction = 0` the pool keeps 64 (CPU) and 56 (GPU). The reading was that the correction pushes a
stiff liquid aside as freely as water, so the fix belonged in the correction.

Measured again, the pool "keeps" its oobleck with the correction off only because the jet's water piles up in it. In
the 8 by 15 px region under the jet at 0.3 s, the CPU had 320 water particles and 90 oobleck, the GPU 369 to 427 water
and about 92 oobleck: 3.4 to 4.3 particles a pixel where 1 is full. The correction is doing its job; something was
putting water inside the pool.

That something is the case pour. `run_pours` (`crates/sim/src/command.rs`) emits a tick's owed rows at once, each
started as far below the spout as it would have travelled since it was owed. At 400 rows/s and 60 ticks a second that
is 6.7 rows a tick, so from a spout 2 px over the surface the jet is born up to 4 px inside the pool, every tick. The
correction then has particles overlapping oobleck in packed cells and makes room by pushing both apart, and the
oobleck goes. The viewer's hose (`crates/gpu/src/live/pour.rs`) walks its rows back upstream of the nozzle instead,
so it never had this.

Two more things were tried and measured before this was found:

- Holding a viscous cell's particles against the correction (per particle, before or after the quarter-cell cap):
  8 to 23 with the 2 px spout, and no change with the 10 px one. Rejected; it treats a symptom of the spawn.
- Smaller substeps (0.001 s) with the 2 px spout: 15 to 21. The overlap is per tick, not per substep.

## Decision

1. **The fast case's spout is 10 px over the pool** (`[28, 25, 4]`, was `[28, 17, 4]`), more than a tick's 6.7 rows,
   so every row starts in the air. The slow case keeps its 2 px: at 1 m/s that is 1.1 rows a tick. The `about` says
   why. With this alone the GPU gives 65, PASS; the CPU 53, still WRONG.
2. **The CPU projection weights viscous faces as the GPU does** (ADR 0047). `stiffen` in `crates/matter/src/project.rs`
   adds 4 k mu (k = dt / h^2) to a face's 1 / rho weight, so it is 1 / (rho + 4 k mu), the diagonal of its own viscous
   row, in the matrix and in both gradients: the pressure and the overfill correction alike, since they share the
   matrix. The face's viscosity is `viscosity.wgsl`'s `stiff`: the mean of its matter cells, zero against a wall or
   where it has no weight, and zero below `viscosity_min_pa_s` (0.01). Inside one liquid the factor is uniform and
   only rescales the pressure; at a stiff/thin interface the thin side gives way. CPU 63, PASS.

The correction itself is unchanged on both paths, and the GPU code is not touched.

## Results

(`jp cases liquids-three/` and `--gpu`, 3 Nov 2026.)

| case | band | master CPU | master GPU | branch CPU | branch GPU |
|---|---|---|---|---|---|
| oobleck-crater-fast 1e4 | 60 .. 120 | 8 WRONG | 9 WRONG | 63 | 65 |
| oobleck-crater-fast control 3 Pa s | 0 .. 50 | 0 | 0 | 0 | 0 |
| oobleck-crater-slow 1e4, min | 60 .. 120 | 68 | 87 | 91 | 87 |
| oobleck-crater-slow 1e4, at 3 s | 100 .. 125 | 119 | 118 | 109 | 118 |
| oobleck-crater-slow control, min | 0 .. 50 | 18 | 39 | 38 | 39 |
| mercury-floats-gravel, nitrogen-on-water | | PASS | PASS | PASS | PASS |

The CPU's slow numbers now sit with the GPU's (91 and 87, 38 and 39), as they should with the same face weights.
Every other verdict in `thick`, `settle`, `liquid/` and `cost/robin-floor` is the same as master's on both paths (the
settle WRONGs are master's own); `thick` and the flats cases run on the GPU only and are untouched. CPU hash tests
for scenes without a liquid of 0.01 Pa s or more are unchanged: `stiffen` returns before it touches a face.

Cost: CPU only, one pass over the faces in a substep that has a viscous matter cell, and nothing otherwise. No GPU
dispatch, nothing indirect.

## CPU backport

This closes the face weighting half of ADR 0047's row in `docs/backport.md`: the CPU now has the cap and the stiff
faces. The Stokes cap stays as it was.

## Consequences

- `run_pours` still gives a jet a head start of up to a tick's travel. Any case whose spout is closer to a surface
  than that spawns rows inside matter. A follow-up could walk the rows back upstream as the hose does; that would move
  every pour case's numbers, so it is left as its own ticket.
- 63 against a floor of 60 on the CPU is close; a small change to the CPU's viscous path could tip it.
- The CPU friction step now sees the rescaled pressure in viscous cells, as the GPU's already did.
