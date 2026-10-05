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
- New dependencies, pinned, recorded here. `wgpu` 30.0.1: the Rust graphics standard and the one ADR 0006 already
  named for the native renderer; Metal, Vulkan, DX12 and WebGPU from one WGSL source. `pollster` 1.0.1: blocks on
  wgpu's adapter and device futures, the smallest executor there is, from the wgpu authors' own examples.
  `bytemuck` 1.25.2: casts the plain structs the shaders share to bytes without `unsafe` in our code; wgpu
  already depends on it.
- `jp-gpu` sits beside `jp-matter` (ADR 0002 rank 3). `jp-harness` takes it behind a default `gpu` feature;
  `jp-web` turns the feature off, so the wasm stays the CPU reference with no wgpu in it.

## Order

Robin, 2026-10-05: the GPU spike goes first; the CPU items below follow where the GPU path needs them.

1. CPU work that shapes the kernels: exact sleeping by tile with its parity test; grains without the elastic
   substep bound; a warm-started pressure solve.
2. GPU spike: P2G, grid update, a Jacobi or multigrid pressure solve, G2P and advect for liquids only, on wgpu,
   native first. Target 2M particles at 60 Hz on the RTX 5060 Ti; measured on the M5 as well.
3. Then grains, viscosity and slip on the GPU, the viewer on WebGPU, and a native window.

## Spike results (M5, Metal, 2026-10-05)

Liquid of one density in a fixed box: P2G by fixed-point atomics, classify, faces, the divergence and overfill
solves (MG-preconditioned CG, 12 and 6 iterations), three extrapolation layers, G2P with swept advection.

- The dam break at 0.1 m on the GPU path is judged by the same bands as the CPU reference and lands on the same
  verdicts: mass exact, front speed 1.71 sqrt(gH) (CPU 1.79), gate depth 0.5645 H (CPU 0.5643; WRONG on both),
  back wall 0.5365 H (same), roughness 0.058 H (CPU 0.082; WRONG on both).
- `jp bench --gpu 15`: 2.07M particles, 3612 x 912 cells, 178 ms a substep. By GPU timestamps: scatter 2.4,
  grid 2.3, divergence solve 106.6, overfill solve 55.3, extrapolate 4.6, gather 3.7 ms. The particle work is
  13 ms; the solves are 91% and bandwidth-bound, 0.7 ms a pass over the whole box of which 84% is air.
- Step 2, same day: every multigrid level and the CG work only on active 16 x 16 tiles, dispatched indirectly
  from a per-substep tile list; dots key their partials by tile number, so the list's scheduling order changes
  nothing and the run-twice hash holds. The divergence solve warm-starts from the last substep's potential. Per
  kernel, a fine-level pass then costs about 0.18 ms over 520k active cells, half the M5's bandwidth; the sum of
  kernels matches the wall time, so dispatch overhead is not the cost, the pass count is.
- Iterations by the bands (dam break, 0.1 m): 12/6 and 6/3 give the same verdicts; at 4/2 the back-wall band
  goes WRONG (0.72 H). Settings now 6/3: 68 ms a substep at 2.07M on the M5 (from 178).
- Next: fuse passes (dots into their producers, residual into restriction, prolong into the sweep), pack the cell
  kind, then measure on the 5060 Ti (about three times the M5's bandwidth).
