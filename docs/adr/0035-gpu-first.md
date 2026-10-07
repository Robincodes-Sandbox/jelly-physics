# 0035 GPU first; the CPU path frozen as fallback and oracle

Status: accepted, 2026-10-07.

## Context

Robin, 2026-10-07: "as we keep adding features to the GPU version, it's going to be harder to keep the CPU branch
aligned ... I think we just focus purely on a GPU solution". He also asked for detection of a system that cannot run
the toy, and for the CPU fallback to stay when there is no GPU.

The CPU path holds every family today, and the GPU path holds water and ground. The CPU path is also the oracle.
`tests/gpu_picture.rs`, `tests/gpu_ground.rs` and `jp twin` judge the GPU against it.

## Decision

- New features land on the GPU path only. This includes the rest of the materials, ADR 0034's tools and the accuracy
  proposals. The CPU path is not extended to match.
- The CPU path is kept as it is. It is the fallback when the GPU check fails, and it is the reference where a GPU
  port follows a CPU mechanism. Its tests stay green. A shared change, such as a material constant, still reaches
  both paths.
- A GPU family ported from a CPU mechanism is judged against the CPU twin where both exist, and by its physical
  bands always. A mechanism with no CPU twin is judged by bands alone. This is the brief's rule anyway: the laws are
  the tests.
- The fallback offers what the CPU path has, and no more.

## The GPU check (`public/viewer/gpu.js` `check()`)

The check runs before any wasm loads, and the viewer takes the CPU path with the reason when any of these hold:

- the browser has no WebGPU, or there is no adapter;
- the adapter is a software one (SwiftShader, WARP): the kernels would then run on the CPU, slower than the CPU path;
- the adapter allows fewer than 10 storage buffers in a stage. The `mg` and `cg` kernels bind 10, and WebGPU
  guarantees only 8;
- it allows fewer than 256 invocations a workgroup.

At run time, when sim/real stays under 0.8 for 3 s, the viewer takes one tick a frame instead of two. Simulated time
then slows while the pointer stays live, and the status line says "behind real time". A device lost mid-run still
goes to the CPU path.

Robin, same day: "Ultimately this is going to be a neat little game, I think it's fine we gate it behind a gpu
cap. Others can still play with the CPU sandbox". So the game is GPU only, behind the check above. The CPU sandbox
stays public. Features reach it as backports, chosen one by one:
- Cheap to backport: tools and gestures (they are viewer code), material constants, ground editing, saves.
- A port each: new mechanisms in the solver. The two paths are separate implementations, so a GPU-only mechanism
  is a CPU implementation of its own, with its own tests.

## Consequences

- The fallback falls behind the GPU path's feature set more with each port. That is accepted.
- What the GPU needs is measured, not assumed. On a weak GPU the toy runs slower than real time, and it says so.
- The determinism rule stands for the CPU path. The GPU path stays deterministic per device (ADR 0011).
