# 0175 · Erase the material selected at the cut

17 December 2026 · #503, #499, #500 · before implementation

## Reproduction

The [settling lab](http://127.0.0.1:8796/b/feat-game-engine/lab/) records
a rock shelf at x 46..114, y 42..46. At tick 59 there are 704 sand grains
and none inside that rectangle. Clearing precisely the shelf at 60 leaves
701. The three are missing throughout the rest of the run. This repeats
without drawing. The GPU currently removes ground immediately, integrates
through the gap, then applies the same rectangle to the new particle
positions in pour.wgsl. That turns one cut into a sink for the next tick.

## Contract

The ordinary eraser selects loose particles by their centres inside the
union of its half-open rectangles at the edit boundary, before gravity,
pressure, displacement and thermal exchange. Grains falling into the
opening afterwards survive. A moving particle selected at the boundary
cannot escape by crossing the rectangle before the end of the step.
Retain the live batch order for concurrent placements, then erase, then
integrate. The CPU already edits before integration.

Only run the additional work on ordinary eraser ticks. Use the existing
bounded edit list and the GPU's packed-prefix removal algorithm, moving
particle state, heat and depth routes together. Reuse its departure mark
so classification and compaction agree. Copy the reduced count into
the solver parameters before the first substep. No per-substep dispatch,
new storage, host readback or sync. The same algorithm serves an empty
opening and a brush through several materials.

Material-filtered extractions for port drains and explosive consumption
are end-of-step actions. Preserve their timing, material predicate and
budget accounting. Keep kicks, stains, compaction, out-of-bounds loss and
depth routing at their original point. A held or paused edit must still
respect the existing controls.

## Evidence required

Keep the original failing capture. Run the actual WebGPU shelf again,
the native count check, moving selection, round-brush, waking, impulse
and simultaneous edit tests. Compare waited frame costs with and without
continuous brush edits at matched loads. Report angle of repose separately
under #501 and retain its band.

## CPU backport

None. This corrects the order of live GPU edit commands to match the
existing pre-step CPU selection. No file format or solver-law change.
