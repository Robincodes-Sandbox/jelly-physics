# 0006 A web engine; native adds rendering and budget, never mechanics

Status: accepted, Robin 2026-10-05.

## Decision

The engine is built for the web first. Native exists to go further, but only in two ways:

1. **Rendering and effects.** The renderer reads snapshots and never writes simulation state (ADR 0002: render is
   below harness, above sim). Native may use a richer renderer (wgpu, lighting, post effects) over the same
   snapshot. Nothing it draws can change what happens.
2. **Budget.** World size, particle caps, chunks awake: limits in data, larger on native. The same scene runs on
   both; native runs it faster or runs a larger one.

The simulation, the world store, the landscape, materials and every mechanism are one codebase with one set of
rules on both. The state hash is the contract: a scene that runs on both gives the same hash on both
(`jp hash` against `tools/wasm-hash.mjs`). A feature that only works natively is a renderer feature or it is not
built.

## Why

Robin: a game built on web must not stand on different foundations from one built on native. If native changed how
the landscape works, every design decision would fork.

## Consequences

- Performance work that changes results must change them on both (threads on native are allowed only with a fixed
  partition and fixed-order reductions, so the thread count cannot change the hash; ADR 0004).
- The dev loop is the browser: `tools/watch.sh` rebuilds the wasm on any change and the open page reloads.
  Native tooling is the headless harness (`jp`), which is also the test suite.
- A native window comes with the native renderer, not before. That renderer is wgpu + winit, which also compiles
  to WebGPU in a canvas, so rendering work done natively can still ship to the web at reduced effect settings.

## Amendment, 2026-10-05: GPU compute (ADR 0011)

The solver moves to wgpu compute, which runs natively and as WebGPU in the browser from one source. One set of
mechanics still holds; equal hashes across platforms no longer do. Bands are the contract between web and native.
