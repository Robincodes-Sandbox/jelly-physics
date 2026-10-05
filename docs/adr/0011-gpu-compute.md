# 0011 The solver moves to GPU compute; determinism becomes per device

Status: accepted, Robin 2026-10-05.

## Context

Strata at 0.1 m is 21k particles and about 18 ms a tick on one M5 core. Robin wants roughly a hundred times that,
fully simulating. `jp bench` puts the CPU solver at about 180 ns per particle-substep, linear: 2M particles is
close to a second a tick single-threaded. Every CPU lever together (fewer substeps, warm start, threads, sleeping)
is worth perhaps 20 to 50 times with everything awake. That falls short, and leaves nothing for the web.

## Decision

1. **The hot loop runs as GPU compute through wgpu**, one codebase: Metal, Vulkan or DX12 natively, WebGPU in the
   browser. P2G, classify, viscosity, gravity, the pressure solve, G2P, deformation, slip and advection become WGSL
   kernels over the same MAC grid and particle layout.
2. **The CPU solver stays as the reference.** Tests, measure probes and the report run against it. The GPU path is
   judged by the same bands from the same series; a band that passes on the CPU and fails on the GPU is a GPU bug.
3. **Determinism is per device.** Scatter (P2G) accumulates in fixed-point integer atomics, so the order threads
   land in cannot change a sum, and every reduction has a fixed tree. Same device, driver and build: same hash, run
   after run. WGSL permits inexact division and square root and lets compilers contract to FMA, so two machines, or
   native and browser on one machine, may differ in the last bits. Cross-machine hash parity is given up.
4. **ADR 0006 still holds in substance:** one simulation, one set of mechanics on web and native; native differs in
   budget and rendering only. What changes is that "same mechanics" is checked by bands, not by bit-equal hashes.

## Consequences

- ADR 0004 is amended: the CPU reference keeps every rule (dmath, fixed order, native = wasm hash, 1-against-N
  threads). The GPU path keeps fixed order where it can, integer atomics where it cannot, and a run-twice hash test
  per device. Replays recorded on one machine replay exactly on that machine only; a replay that must travel
  carries commands, not state, and is judged by bands.
- The viewer needs WebGPU (current Chrome, Edge and Safari; Firefox behind a flag). The CPU wasm stays as the
  fallback for the small scenes.
- `jp` gains a `--gpu` path; the report records the adapter name beside every GPU result.
- Sleeping and active tiles are designed once for both paths: the GPU dispatches only active tiles.
- wgpu is a new dependency, pinned, recorded here. It is the Rust graphics standard and the one ADR 0006 already
  named for the native renderer.

## Order

1. CPU work that shapes the kernels: exact sleeping by tile with its parity test; grains without the elastic
   substep bound; a warm-started pressure solve.
2. GPU spike: P2G, grid update, a Jacobi or multigrid pressure solve, G2P and advect for liquids only, on wgpu,
   native first. Target 2M particles at 60 Hz on the RTX 5060 Ti; measured on the M5 as well.
3. Then grains, viscosity and slip on the GPU, the viewer on WebGPU, and a native window.
