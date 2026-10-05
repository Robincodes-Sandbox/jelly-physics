# 0013 The live view: drawn on the GPU from the particle buffer, windowed by winit

Status: accepted, 2026-10-05.

## Context

The GPU solver (ADR 0011) runs 2M particles at interactive rates, but the only way to see it was a film written
after the run. A playground needs a window, a pointer and a picture made where the particles already are, without
copying them back to the CPU.

## Decision

1. `jp_gpu::Live` owns a `GpuMatter` and a wgpu surface. Each frame: one compute pass (tick, brush, the substeps,
   then a splat of every particle into a fixed-point density and speed field), one fullscreen render pass that
   shades world pixels from that field, one present. Nothing is read back but the max-speed word that sets the
   substep count, and that read is asynchronous, a frame late: a browser cannot block on the GPU, and the same
   code is to run there (ADR 0006, 0011).
2. The field cell is at least 2 pixels: at 1 the particle lattice shows as moire. Liquid is drawn where the
   blurred field passes half a particle a pixel; depth shading is the distance up to the first air, marched with
   the same test, so a splash overhead casts nothing on the water beneath.
3. Scales come from the box, not constants: `vref = sqrt(2 g H)` caps the speed the pointer hands to the water
   and sets where foam starts. The pour is a nozzle that emits rows a pixel apart along its own outflow, so it
   adds liquid at rest spacing at any frame rate; stacking discs in one place overfilled and the correction blew
   them into a ball.
4. **winit `=0.30.13`** opens the native window and delivers input. It is the window layer wgpu's own examples use,
   maintained by the rust-windowing organisation, released steadily since 2015, MIT/Apache. It is optional,
   behind the harness's `gpu` feature with `jp-gpu`, so the wasm and the CPU reference never build it. The web
   build will take the canvas from `web-sys` instead; `Live::new` takes any `wgpu::SurfaceTarget`.

## Consequences

- `jp live [scale]` runs the dam break at that scale in a window: drag pours, right-drag or shift-drag pushes,
  space pauses, R resets. `--check <dir>` drives the pointer from a script and writes stills and a line of
  numbers a second, so a change to the view is judged from data, not from a person at the window.
- At scale 4 (147k particles, a box about 195 m by 38 m at 0.1 m pixels) on the M5: 14 ms a frame at rest,
  27 ms with 7 substeps after a hard push. The world is large, so a hand-speed drag is tens of metres a second;
  a human-scale box is a separate choice.
- Thin underfilled channels after impact show as pale columns under the breaker. That is the solver's holes
  (ADR 0012, WRONG at 0.1 m), left visible on purpose.
- The max speed after a push reaches 75-90 m/s against vref 27: splash jets off the walls. Unmeasured whether
  that is energy the solver creates; it needs an energy band on a pushed scene.
