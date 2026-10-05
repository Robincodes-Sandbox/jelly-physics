# 0004 Determinism discipline

2026-10-05. Accepted for M0; the liquid spike tests threads and native against wasm.

- `f32` in the simulation. Only `+ - * /`, `sqrt` (correctly rounded by IEEE 754) and `floor`. No `mul_add`, no
  platform `sin`/`exp`/`pow`: when a solver needs them, `jp-base::dmath` wraps `libm` (pure Rust) with an ADR.
- Every loop runs in a fixed order: chunks in a `BTreeMap` by key, particles by index, grid cells row-major. No
  `HashMap` iteration in the simulation.
- Random numbers are a hash of (seed, tick, entity id, purpose) (`jp-base::rng`), never a stream.
- The state hash (`jp-base::hash`, one multiply-xorshift round per 64-bit word of raw bits (FNV-1a per byte until 2026-10-05: a quarter of a harness tick)) covers every particle field and every chunk field;
  the harness records it every tick.
- `PHYSICS_VERSION` in `jp-sim` is bumped with any behaviour change and stamped on reports and replays.
- M0 is single-threaded. Threads come with fixed tiles in the liquid spike, with a 1-against-N hash test.
- Native against wasm: the harness compares the hash after a fixed number of ticks of the same scene, run natively
  and in the wasm build under Node (`tools/wasm-hash.mjs`).

## Addendum, 2026-10-05: signed zero

The first native-against-wasm comparison diverged once grains touched the floor: `f32::max` and `min` lower
differently on wasm and can return -0 where aarch64 returns +0. The physics is unaffected, so the state hash treats
both zeros as one. NaN is not canonicalised: a NaN in the state is a bug, and a hash mismatch should show it.
Checked equal for 300 to 720 ticks of both scenes at 0.05, 0.1 and 0.2 m (`jp hash` against `tools/wasm-hash.mjs`).

## Amendment, 2026-10-05: the GPU path (ADR 0011)

Everything above binds the CPU reference solver. The GPU path is deterministic per device only: integer atomics for
scatter, fixed reduction trees, a run-twice hash test on the device. Native against wasm parity is checked on the
CPU reference; the GPU path is judged by bands.
