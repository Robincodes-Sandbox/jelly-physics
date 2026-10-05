# 0004 Determinism discipline

2026-10-05. Accepted for M0; the liquid spike tests threads and native against wasm.

- `f32` in the simulation. Only `+ - * /`, `sqrt` (correctly rounded by IEEE 754) and `floor`. No `mul_add`, no
  platform `sin`/`exp`/`pow`: when a solver needs them, `jp-base::dmath` wraps `libm` (pure Rust) with an ADR.
- Every loop runs in a fixed order: chunks in a `BTreeMap` by key, particles by index, grid cells row-major. No
  `HashMap` iteration in the simulation.
- Random numbers are a hash of (seed, tick, entity id, purpose) (`jp-base::rng`), never a stream.
- The state hash (`jp-base::hash`, FNV-1a 64 over the raw bits) covers every particle field and every chunk field;
  the harness records it every tick.
- `PHYSICS_VERSION` in `jp-sim` is bumped with any behaviour change and stamped on reports and replays.
- M0 is single-threaded. Threads come with fixed tiles in the liquid spike, with a 1-against-N hash test.
- Native against wasm: the harness compares the hash after a fixed number of ticks of the same scene, run natively
  and in the wasm build under Node (`tools/wasm-hash.mjs`).
