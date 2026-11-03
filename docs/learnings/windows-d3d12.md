# Slow on Windows: indirect dispatch on Dawn's D3D12 backend

pixel-game-4#63, 2026-11-03. Robin's PC: RTX 5060 Ti (Blackwell), Ryzen 2600, Chrome 156, so Dawn on D3D12. An
empty sandbox at 1.5 cm ran at 14 fps, 70 ms a frame, GPU-bound, with the main thread idle.

## The cause

`dispatchWorkgroupsIndirect` costs ~50-55 us each on the PC, whatever the arguments, including zero workgroups. A
direct dispatch costs 1-6 us. An empty scene issues 1315 dispatches a frame (2 substeps), and 1114 of them were
indirect over the solve's active-tile lists. Every one of those had arguments (0, 1, 1): nothing to do, and still
~55 us each.

All measured through the diag channel (`~/Projects/.jelly-diag`), timed submit to `onSubmittedWorkDone`, as the
difference between 201 and 1 dispatches in one pass:

| | PC (D3D12) | M5 Mac (Metal) |
|---|---|---|
| trivial kernel, indirect, args 0 / 1 / 1440 | 53.5 / 55.1 / 55.1 us | 15.1 / 13.6 / 14.5 us |
| trivial kernel, direct, 1 workgroup | 6.4 us | 1.4 us |
| the engine's own direct kernels with the engine's bind groups (dot2, roll, reset, bottom, coarsen) | 1-14 us | |
| one captured frame replayed as recorded | 64.6 ms | 12.0 ms |
| the same frame, each indirect dispatch made direct with the arguments it read | 6.1 ms | 2.2 ms |
| the same frame, each made direct over every tile of its level (all the work a full scene does) | 9.6 ms | |

The 64.6 ms replay matches the live 70 ms frame.

Ruled out with numbers:

- Device limits. The engine requests every adapter limit (`crates/gpu/src/lib.rs`, `required_limits:
  adapter.limits()`). One device per raised limit, all 21 of them, and the default device: indirect costs 47-67 us
  on every one.
- Device features: only `timestamp-query` is requested, no f16 or subgroups.
- Bind group size, buffer size, workgroup memory, atomics, workgroup size 256: the engine's direct kernels have all
  of these and cost 1-14 us. Its pipelines bound to fresh 4 KB or 8 MB buffers cost the same as with its own.

The earlier per-kernel replay (~100-140 us for every kernel, 1x1x1 included) overstated direct kernels. It divided
(submit minus an empty submit) by 20 dispatches, so a fixed ~2 ms of latency per non-empty submit became ~100 us
"per dispatch". With 201 against 1 dispatches the fixed part cancels.

Why indirect costs so much there is inferred, not measured: Dawn validates indirect dispatch arguments against
`maxComputeWorkgroupsPerDimension` by running its own small compute dispatch that copies them into a scratch buffer,
and that buffer then changes state from UAV to indirect argument for `ExecuteIndirect`. A state transition on D3D12
drains the queue, so each indirect dispatch serialises the GPU. Metal pays a smaller version of the same.

## Why the solve issues ~1000 dispatches with no fluid

`Solver::record` (`crates/gpu/src/solve.rs`) records the solve once, with fixed iteration counts, so no tick waits on
the GPU to test a residual. It always runs, whatever is in the box:

- Two solves a substep: pressure (`pcg_iterations` 8) and the correction (`correction_iterations` 4), from
  `data/settings.toml`.
- Each is start, a V-cycle, a dot and a direction, then per iteration apply, dot, step_x, a V-cycle, dot, direction
  and roll. A dot is two dispatches (dot1, dot2).
- A V-cycle at this size has 6 levels (`coarsest_cells` 64): 7 dispatches on each of the 5 finer levels (first,
  sweep, residual, restrict, prolong, sweep, sweep), then `bottom`. That is 36.
- 14 V-cycles a substep, 28 a frame: 980 V-cycle dispatches, plus 52 dot1, 24 apply, 24 step_x, 28 direction and
  6 start, all over the active tiles. 1114.

The tile lists made the empty work zero workgroups, but the dispatches stayed, and on D3D12 the dispatch was the
cost.

## The fix, ranked by payoff

1. Dispatch the solve direct, one workgroup per tile of the level, rather than indirect over the active count.
   `reset` fills the tile list with NONE, `mark` appends the active tiles as before, and the workgroups past the
   count read NONE and return (`tile_cell` returns NONE for it). The same tiles do the same work in the same order,
   so the solution is unchanged (the GPU bench hash is the same, 2da1a63bb5941b30). Branch `win-perf`, viewer at
   https://192.168.0.251/b/win-perf/. Measured:
   - PC, replaying master's frame with the dispatches made direct: 64.6 ms to 6.1-9.6 ms.
   - PC, live with the branch build: 120 fps, vsync-bound at 8.3 ms, sim/real 0.99, against 14 fps and 70 ms on
     master.
   - Mac, the branch's own frame replayed: 3.85 ms with no indirect dispatches left, against 12.0 ms on master.
2. Fewer levels. The two coarsest levels are a single tile each (13 x 7 and 7 x 4 cells at 1.5 cm). Stopping at
   the 2-tile level drops 14 dispatches a V-cycle, 392 a frame (~35 %), for a larger bottom solve in one workgroup.
   Needs the residual probes (`probe.rs`) to show convergence holds.
3. Skip both solves when the box holds no MATTER cells, known on the CPU a frame late from the particle count the
   viewer already reads back. The empty scene's whole ~1100 dispatches go, but only while it is empty.
4. The two bodies kernels (`couple`, `shared`) are still indirect, 2-4 a frame: ~0.2 ms. Not worth changing unless
   they multiply.

What to remember: on WebGPU an indirect dispatch is not free even when it has nothing to do. Use it for big,
variable sizes, a few times a frame; never as a per-kernel early-out in a loop of hundreds.
