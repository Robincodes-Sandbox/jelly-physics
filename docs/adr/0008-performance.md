# 0008 Performance: where the time goes and the order of work

2026-10-05. Accepted as a plan; each step lands with its timing and an unchanged verdict.

## Measured

Dam break at 0.1 m, 9,216 particles, native single-threaded on the M-series laptop, macOS `sample` over 5 s:

| part | share of a tick |
|---|---|
| pressure solve, PCG with MIC(0) | 55 % |
| of which the MIC(0) triangular sweeps | 38 % |
| particle to grid, grid to particle | 15 % |
| `World::material_at` per pixel in classify | 5 % |
| extrapolation, solid enforcement over the whole box | 5 % |
| overfill solve | 2 % |

7.9 ms/tick after the first round (matter-only PCG, word-wise hash, chain-shortened sweeps). PCG takes 17 to 30
iterations at this size. The MIC(0) sweeps are serial: every cell waits for the one before it, so they neither
vectorise nor thread, and their iteration count grows with the domain.

## Order of work

1. **Multigrid preconditioner for the PCG** (aggregation of 2 x 2 cells, Galerkin coarse operators so variable
   density and irregular boundaries need nothing special, symmetric Jacobi smoothing). Iterations stay roughly flat
   as scenes grow, and every sweep is data-parallel: wasm simd128 and native threads both apply.
2. **Grid per active region** instead of one bounding box: transfers, extrapolation and enforcement visit cells near
   matter only. The dam's box is 7 parts air to 1 part matter.
3. **Classify from chunks**, not one `material_at` lookup per pixel.
4. **Sleeping**, exact (brief 4.3), with its parity test.
5. **Threads on native** over a fixed partition of rows with fixed-order reductions, a 1-against-N hash test. wasm
   threads later; they need COOP/COEP headers on the host.

## Step 1 done, 2026-10-05

MIC(0) is gone; the PCG is preconditioned by the V-cycle in `crates/matter/src/multigrid.rs` and runs over
contiguous runs of matter cells, which LLVM vectorises. Settings chosen by iteration count (timings on a loaded
machine vary 30 %): 2 Jacobi sweeps, weight 0.8, coarse correction 1.6.

`jp bench <scale> 180`, the dam break with every length multiplied, 0.1 m:

| particles | MIC(0) | multigrid |
|---|---|---|
| 9,216 | 5.8 ms, 24 iterations | 2.5 ms, 10 |
| 50,176 | 80 ms, 54 | 20 ms, 14 |
| 230,400 | | 112 ms, 18 |

Verdicts unchanged across both scenes and all three sizes; native and wasm hashes still agree. The solve is no
longer most of the tick at 9k; transfers (P2G, G2P), `material_at` and the bounding-box passes are next.

## Rules that hold throughout

Determinism (ADR 0004): no reduction order may depend on thread count; f32 only; native and wasm hashes equal.
No solver state lives outside the hashed world: a warm start across ticks would, so it is not used.
