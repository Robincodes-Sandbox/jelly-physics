# Budget

The running record of what a frame costs and who owns which part of it (ADR 0040). The numbers live in
`data/budget.toml`; `jp budget` measures against them and fails over. When Robin asks about the budget, the answer is
this file's template, refreshed from a fresh `jp budget` run.

## Template

```
Budget, <date>, <commit>, <quiet | busy: load L, GPU U %>
Target   <device>, 60 fps: 16.7 ms frame, GPU lane <gpu_ms> ms, <dispatches> dispatches
Worst    <pour>: <total> ms of <gpu_ms> (<percent> % of the frame), <dispatches> dispatches
Phase    alloc   worst   left    (pour)
...
Reserve  <ms> unallocated
Changes  <what moved since last time, and what paid for it>
Next     <the line nearest its ceiling, and the planned saving>
```

## Now

```
Budget, 2026-10-07, 7503437 + budget and viscosity, busy: load 4.9, GPU 54 % (another project's run)
Target   Apple M5 10-core GPU, 60 fps: 16.7 ms frame, GPU lane 10.0 ms, 2200 dispatches
Worst    sand pour into water: 6.69 ms of 10.0 (40 % of the frame), 1828 dispatches (mix)
Phase             alloc   worst   left   (pour)
pressure solve     2.90    2.68   0.22   water
overfill solve     1.70    1.47   0.23   water
friction           2.60    2.37   0.23   sand
viscosity          0.50    0.42   0.08   honey
gather             0.35    0.29   0.06   water
view               0.25    0.17   0.08   water
scatter            0.20    0.11   0.09   mix
grid               0.20    0.12   0.08   water
extrapolate        0.10    0.04   0.06   sand
Reserve  1.20 ms unallocated; 3.31 ms of the GPU lane unused at the worst pour
Changes  first budget
Next     friction is 220 dispatches a substep (55 sweeps x 4 colours): tiling the sweeps in workgroup memory
         (ADR 0038) is the planned saving, in milliseconds and in dispatches
```

## The frame

| | ms | why |
|---|---|---|
| frame | 16.7 | 60 frames a second |
| GPU lane | 10.0 | the solver and the picture's kernels |
| left to the browser | 6.7 | compositing, the final draw, script, the odd stall; a margin for a slower tab |

The CPU lane runs beside the GPU's: recording a frame's dispatches costs the browser a few microseconds each, so the
count is budgeted too (2200 a frame). `tick waited` in `jp budget`'s table is a tick's wall time native, recording,
submission and the wait included; it is not the budget, the timestamps are.

## How it is measured

- Four reference pours in the sandbox at 1.5 cm on the live GPU path at the viewer's canvas (1225 x 672): water into
  110 px of water; sand, honey, and sand then honey into 60 px of water. Each pours 3 s (mix 2 + 2) through the
  64 px nozzle and rests 2 s.
- Each second, one substep is timed by phase (each phase one pass between two GPU timestamps) and by kernel (each
  dispatch its own pass, a guide only), five times, the least kept: another process on the GPU only adds time.
- A frame is the substeps a tick that second times the substep, plus the picture. The worst second of each pour is
  set against the allocations; the total against the GPU lane.
- A run on a busy machine (GPU over 15 %, load over 2) prints and records, but is not a verdict.
- Every run appends to `tests/history/budget.jsonl`.

Known limits: two substeps a tick in every reference pour (the 1/120 s cap); a violent splash that raises the
substep count multiplies every substep line. The pours do not yet include bodies, heat or a full box.

## Changes

| date | commit | change |
|---|---|---|
| 2026-10-07 | first budget | allocations set at the measured worst plus about 10 %; reserve 1.2 ms |
| 2026-10-07 | bodies (ADR 0041) | `bodies` 0.3 ms from the reserve, now 0.9: three light kernels a substep, dispatched only while a body exists, so the reference pours are unchanged; estimated from the kernels' sizes until `jp budget` has a pour with a body |
| 2026-10-07 | grain yield disc (ADR 0044) | `friction` 0.4 ms from the reserve, now 3.0; reserve 0.5. The sweep reads the other stress component at each row: 2.43 to 2.79 ms in the sand pour (busy machine, load 8 to 10) |
| 2026-10-07 | heat (ADR 0045) | `heat` 0.1 ms from the reserve, now 0.4. Once a tick, skipped until anything is off 20 C; `jp budget lava` added as its reference pour: 0.03 ms (busy machine) |
| 2026-10-08 | air and fire (ADR 0052) | `air` 0.15 ms from the reserve, now 0.15. The air grid runs in the heat pass once a tick (about 45 dispatches: 24 pressure sweeps, 4 carry substeps); its cost is the grid's, not the content's, so the lava pour measures it: 0.10 ms on a busy GPU. Its drawing is one more view kernel, inside `view` |
| 2026-11-03 | contiguous matter (ADR 0073) | inside `view`'s 0.25 ms, no allocation moved: one more view kernel (`seal`) and a four-way look for empty pixels in `drops`. Both walks stop when nothing is met below or above, which is most of the air. A/B against master on a busy GPU (load 33): 0.19 to 0.22 ms on master, 0.21 to 0.24 on the branch across the seven workloads. `island`'s view reads 6 to 7 ms over its 0.25 on master and branch alike (the flats look, not this change) |
| 2026-11-03 | contiguous matter amended (#49) | inside `view`'s 0.25 ms, no allocation moved: the fill's four walks also stop at the sealed liquid, and `column` looks 2 px around for a material only on a liquid pixel without one. A/B against master's shader on a busy GPU (load 31, BUSY): master 0.22 to 0.24 ms across water, sand, mix, lava; branch 0.22 to 0.25, the difference inside the run-to-run spread. No headroom left on the worst workload: the next view cost needs a line made cheaper first |
| 2026-11-03 | heat-fire (ADR 0074) | `heat` 0.10 -> 0.12 and `view` 0.25 -> 0.27, both from the reserve, now 0.01. `gas_move` (heat pass) and `gas_draw` (view) each run one thread over 65536 fire and smoke slots, most of them empty: 0.014 ms each by `jp budget lava --kernels` (load 10, GPU 96 %, so an upper bound). Both run only while heat is on, so the water, sand, honey and mix pours are unchanged; `view.overlay` is 0.003 ms with no overlay. A/B with master at load 6.6, GPU 76 %: lava view 0.23 master, 0.25 branch; heat 0.08 master, 0.10 branch. The ring could shrink only by capping a big fire, which already gives its oldest smoke way at 65536 |
| 2026-11-03 | sun lighting (ADR 0076) | inside `view`'s 0.27 ms, no allocation moved: `column` split into 32-row segments (0.147 -> 0.054 ms, same pixels) paid for five sun kernels (0.066 ms). `jp budget water --kernels` with the light on: view 0.21 (GPU 75 to 82 %, BUSY, not a verdict) |
| 2026-11-03 | edge smoothing (ADR 0079) | outside the compute lines: the draw's fragment pass. +0.08 to +0.22 ms a frame on the M5 (aabench, wall clock, BUSY), most at low quality on 2560x1440; expected about 0.02 to 0.05 ms on the 5060 Ti, not measured there. `smooth` toggle beside quality |
| 2026-11-04 | solve dispatches (#98) | inside `pressure` and `overfill`, no allocation moved, x bit-identical: the solves stop at their last `step_x` (the V-cycle, r.z dot, direction and roll after it were never read), and `apply` and the last level-0 sweep write the d.q and r.z tile partials themselves, same tree and order. `jp budget` dispatches a frame at two substeps: water 1317 -> 1109, sand 1773 -> 1565, honey 1391 -> 1183, mix 1847 -> 1639, lava 1435 -> 1227, plank 1347 -> 1155, island 1987 -> 1751 |
