# 0001 Language and platform

2026-10-05. Accepted (Robin to confirm, ROBIN-TODO 4).

## Decision

Rust, one Cargo workspace. Native first (aarch64 macOS today); the web build is the same crates compiled to
`wasm32-unknown-unknown`. GPU rendering will use wgpu when the renderer outgrows the CPU (M1 or M4); M0 renders on the
CPU into an RGBA buffer that both the harness and the web viewer use.

## Reasons

- One language for simulation, harness, tools and both platforms: no data layout copied by hand across a boundary.
- No garbage collector; data-oriented layouts give predictable cost.
- Rust never contracts `a * b + c` into a fused multiply-add on its own, and has no fast-math by default, so `f32`
  results are reproducible on a given build and target. Transcendentals will come from a pure-software library
  (0004).
- wgpu covers Metal, Vulkan, DX12, WebGPU and WebGL2 when we need it.
- The toolchain and the wasm target are already installed; a pure-Rust dependency set needs no C toolchain.

## Alternatives

- C++: stronger physics libraries, but a second toolchain and a harder web build.
- Zig: young ecosystem.
- Bevy, Godot: their frame loops and ECS shapes fight a fixed-step, headless, deterministic simulation.

## Consequences

- The web build is a plain `cdylib` with C-ABI exports read from JS through the module's memory; no bindgen layer
  until the viewer needs one.
- The M0 renderer is CPU-only. That is deliberate: it lets the harness render exactly what the viewer shows
  (brief 9: the harness must see what Robin sees).
