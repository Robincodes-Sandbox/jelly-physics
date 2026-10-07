# 0032 The GPU solver as the default, the CPU as the fallback

Status: proposed, 2026-10-06, branch `gpu-solver`. Extends ADR 0011 from the liquid spike to the whole matter step,
in the viewer as well as natively.

## Context

Robin, 2026-10-06: "speed is an absolute priority". He accepts that determinism is per device, WebGPU's reach, and
porting every family. The CPU is kept as the fallback where there is no GPU.

The first profile (ADR 0031) puts a nearly full sandbox tank at 32 ms a tick on the CPU: about 120k water and gravel
particles. The GPU spike already runs 94k water particles at 3.9 ms a tick on the M5 (`jp bench --gpu 3.2`), with 350
dispatches a substep. The GPU path today:

- one liquid density;
- no grains, viscosity, slip or settling;
- native only;
- `GpuMatter::new` blocks through pollster, and reading particles back is synchronous. A browser allows neither.

## Decision

1. **One switch and one fallback.** The viewer asks for a WebGPU adapter. Without one, or if the device is lost, it
   runs the CPU wasm as today, and the status line names the path. Natively, `--gpu` becomes the default for
   `jp live` and the benches. Tests, bands and the report stay on the CPU reference.
2. **The state lives on the GPU.** A tick reads nothing back. Drawing reads straight from the particle buffers
   (`draw.wgsl` and `view.wgsl` exist). Saves, metrics and settling read back asynchronously, never in the frame's
   path.
3. **Port in the order the profile ranks the cost**, each step judged by the CPU bands from the same series:
   1. the browser build on WebGPU, liquid only, against the CPU fallback;
   2. mixed densities and viscosity;
   3. grains with friction: a Jacobi or coloured form of the PGS rows, swept to the band, not to the CPU's 55
      sweeps. Before it, ADR 0030's stage 1 friction fix lands on the CPU, so the port takes the corrected rows;
   4. slip;
   5. settle and wake by active tiles, the GPU dispatching only those (ADR 0011's consequence);
   6. bodies coupling (ADR 0029) when it resumes.
4. **Fewer passes before faster passes.** At tank sizes, dispatch count rather than bandwidth limits the cost.
   Fuse kernels where a pass only feeds the next one, as ADR 0011's next step already lists.

5. **Measured like for like first** (Robin, 2026-10-07: "measure metrics first so we can compare like for like").
   `jp compare` runs a fixed set of workloads on each path with the same metrics and appends them to
   `tests/history/compare.jsonl`. The baseline is the commit before any port step. Every step is judged against it.
6. **Before materials** (amended 2026-10-07, Robin agreed). Materials (ADR 0030) follow the port and are written
   for both paths, each stage with a band on GPU against CPU. Mostly they keep matter moving: steam, smoke and fire,
   and the gas grid every tick. That load suits the GPU. Before stage 2, look at writing the kernels once (rust-gpu)
   rather than twice.

## Rendering

Robin, 2026-10-06: "use this pixel data as the basis for rendering out a more solid real-feeling world". Rendering
reads the solver's GPU buffers in place, with no copies:

- particles;
- the grid's mass, velocity and pressure;
- later, enthalpy and moisture.

So the solver keeps what a renderer will want in its buffers: a density field per cell and a velocity per
particle. It writes a material and pixel texture of the world each tick. Effects share the frame's GPU budget with
the solver. The CPU fallback keeps the plain pixel render; it is there to keep things working, not to match.

## Open

- The browser build's shape. wgpu needs wasm-bindgen and an async entry point. It could be a third viewer build,
  or folded into the threaded one.
- A GPU budget case at the viewer's tank size, timed. It needs a timer that the run-twice hash ignores.
