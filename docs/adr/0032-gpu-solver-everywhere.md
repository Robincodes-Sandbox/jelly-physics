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

## Step 1: the browser build, liquid only (2026-10-07)

**Shape.** A third viewer build, `crates/webgpu` (`jp-webgpu`), into `public/viewer/gpu/` through wasm-bindgen's
glue, because wgpu's web backend calls the browser through it. Its dependencies are pinned to the versions wgpu
=30.0.1 already resolves to: wasm-bindgen =0.2.129, wasm-bindgen-futures =0.4.79, web-sys =0.3.106. `gpu.js` asks
for an adapter; the path select and `?gpu=0` choose. The CPU wasm runs instead when there is no adapter, when the
scene has bodies or a script, or when the device is lost mid-run, and the status line says why.

**The live path** (`crates/gpu/src/live.rs`, `live/`).
- The particle count lives on the GPU. The pour offers candidates from the CPU. Each claims a slot through atomics
  only while its cell holds less than a cell at rest.
- Leavers below the world or past the grid's edge are compacted on the GPU. Which stayer fills which hole depends on
  thread order, so the live view is not a reference.
- `Live::headless` runs the same path without a surface, natively, for measuring:
  `cargo run --release -p jp-harness --example livepour`.

**Fixes found by comparing with the CPU.**
- *FLIP's old field* was copied before the walls zeroed their faces. It carried gravity into the walls, and a
  column at rest sank. Now it is copied after, as on the CPU.
- *Four correction iterations, as the CPU uses.* At three, water packed two to a pixel stalled short of its level.
  Test: `tests/gpu_level.rs`.
- *Galerkin coarsening.*
  - The GPU multigrid rediscretised each coarse level ("matter if any child", restriction × 0.5). At the free
    surface and the walls that is a different operator from the fine one, so it preconditioned badly. Measured
    with `GpuMatter::pressure_residuals` on 194 px of deep water: after 6 PCG iterations the relative residual was
    0.2 to 0.5, and 32 iterations were needed.
  - The levels now aggregate the fine operator (R A P with piecewise-constant transfers, as `multigrid.rs` does),
    with per-cell coefficients (diag, ax, ay, matter) and prolongation × 1.6.
  - The residual reaches the f32 floor, 2e-4, in 6 to 8 iterations; the CPU reaches 4e-6 in 14. Deep water now
    holds its level: 194.0 px on both paths, v99 0.02 m/s against the CPU's 0.01.
  - `pcg_iterations` = 8.
- *At most 1/120 s a substep, on both paths* (`matter.max_substep_s`, PHYSICS_VERSION 7).
  - The density correction is a fraction of the overfill a substep, capped at a quarter cell. At one substep a
    tick it does half the work a second.
  - The heavy pour (three 64 px nozzles in turn for 30 s, then 20 s of rest): the GPU at one substep packed to 1.9
    particles a pixel and churned (v50 1.3 m/s). The CPU forced to one substep (cfl 8) packed to 2.2 to 2.5.
  - The CPU had looked better only because water spilling out of its box kept falling at 8 m/s. That pushed it to
    two substeps, while the GPU deletes spillers at its grid edge and so took one.
  - With the bound, both rest at 1.37 a pixel with v99 1.5 m/s and v50 0.7 m/s. Slosh keeps 0.94 of its amplitude a
    period on both, against 0.68 before.
  - Cost on the CPU, quiet machine (`cost/`, one thread): 108 G instructions against 67 G, and water-pour at 0.94
    ms a tick against 0.45. Every cost case that passed still passes.
  - Cases:
    - `liquid/oil-rises` needed 10 s rather than 6. Its overturn grows from round-off on a flat interface, and with
      two substeps it starts 1.5 s later.
    - `settle/gate`'s front moved from 50.75 to 49.99 px, against a band of 50 to 70 and a theory of about 60. It
      shows WRONG; it is the grain friction shortfall ADR 0030 stage 1 fixes.
    - The heap flicker diagnostics went to PASS.

**Measuring like for like.** `jp twin` runs the same water on both paths from one world.
- It records surfaces, velocity fields and energies, and tracks every particle by index: the separation of each
  particle between paths, and dye pictures coloured by starting position.
- At 10 s the median separation is 4e-6 px for still water, 0.6 px for the slosh and 0.46 px for packed water.
- The drop and the dam break separate exponentially (e-folding 4.7 s and 1.5 s). The separation starts at the
  surface and at the front, from below 0.2 px at 1 s. That is chaos, not a bias.

**Cost** (M5, `jp bench --gpu`, two substeps a tick): 3.3 ms a substep at 50k particles, 5.8 ms at 230k and 36 ms at
2M, with 745 to 947 dispatches a substep. The multigrid's sweeps are most of it, so fusing kernels comes before
anything else.

**Limits.**
- The pressure and multigrid kernels bind 10 storage buffers. WebGPU's default is 8. The device asks for the
  adapter's own limits; where they are lower, the pipelines fail and the viewer falls back to the CPU.
- The GPU deletes water at the rim of a full box that the CPU keeps (about 2% of a full tank). This is the grid's
  edge margin.

**Side by side (https://pixel-game-4.projects.localhost/compare/).** Robin asked to watch both paths at once, on
the same tick, even if the slower path holds the other back. The page has one button for each start (the five twin
setups, the empty sandbox and the dam break at the play pixel). Each start is built by `jp_harness::twin::start`
in both wasm builds and runs its first tick on the CPU, as `jp twin` does, so both panes begin from the same bits.
Each frame both paths run the same number of ticks. While the GPU's particle copy has been waited on for more than
three frames, neither ticks. Building the page found two differences in what the viewer showed, apart from the
physics:
- The viewer's GPU pour is its own nozzle: a quarter of sqrt(2gH) downward (about 1.8 m/s in the sandbox, against
  the CPU's 0.9), plus the pointer's velocity, into cells holding fewer than four particles. The page pours on the
  GPU by the CPU's rule (`live::Rows`, the same rows at the same place and speed, every cell). Pours then give equal
  counts on both panes.
- The GPU draws with its own shader. It builds a density field at two pixels a cell or coarser, bilinear and
  thresholded, in darker colours, with the grid's margin letterboxed in. The CPU renderer splats and smooths over
  one pixel. By default the page reads the GPU's particles back and draws them with the CPU renderer. The CPU pane
  then shows its own picture of the same tick, so what differs is the physics alone. The GPU's own shader stays as
  an option.

**Every difference between the paths, liquid only (2026-10-07).** Robin: "it has to behave the same"; flinging the
pointer left and right threw blobs sideways on the GPU and not on the CPU. Both matter steps were read side by side.

Fixed:
- *The pour.* The GPU's nozzle poured at a quarter of sqrt(2gH) (1.8 m/s in the sandbox, against the CPU's 0.9),
  gave each new particle the pointer's velocity (capped at `vref`), and skipped cells holding four particles. The
  pointer's velocity was the flinging. The viewer now pours on the GPU by the CPU's rule (`Command::Pour`: one row
  a tick at 60 rows/s, the brush wide, straight down, every cell), and the nozzle is gone.
- *Free faces (ADR 0020).* After the projection the CPU marks faces with matter on neither side and no terrain as
  unknown, so extrapolation fills them from the water nearby. The GPU kept their own scatter plus gravity, so spray
  and thin sheets near a surface carried their own momentum. `update.wgsl`'s `free` now does the same. `jp twin`,
  before and after: still water's surface 0.45 px from the CPU's, now 2.5e-5 px; slosh tracers 0.60 px median
  apart at 10 s, now 0.14; packed 0.46, now 0.27, and its rest band WRONG (0.051 m/s), now ok (0.012); the drop's
  fronts 5.6 and 5.9 m/s against the CPU's 2.5 and 3.6, now 3.8 and 5.2; the drop's tracers 3.7 px apart, now 2.4.

Still different:
- *Pressure iterations.* The CPU runs PCG to 1e-5 relative (up to 400); the GPU runs 8, which reaches the f32 floor
  in still and slow water but not in a splash: at 24 the drop's fronts are 2.9 and 4.3 m/s, closer to the CPU's.
- *Substeps.* The CPU sizes each substep from the fastest particle at that moment (1/60 s is 0.0084 then 0.0083);
  the GPU splits a tick equally by the fastest speed of a tick or two before, read back without waiting. A sudden
  speed-up gets one tick of too few substeps.
- *The grid.* The CPU fits its grid to the particles every substep; the GPU's is the box with a margin, and it
  deletes what leaves it (about 2 % of a full tank, at the rim).
- *Arithmetic.* The CPU sums in a fixed order in software maths; the GPU sums by fixed-point atomics in hardware.
  Rounding differs at 1e-7, and splashing water is chaotic: tracers part with an e-folding of 1.5 s in the dam break
  and 4.5 s in the drop, from 0.03 to 0.08 px at 1 s. Matching shapes, levels and speeds is possible; matching where
  each drop lands seconds after a splash is not, between any two implementations.
- *Settling.* The viewer's CPU settles resting water (ADR 0019, exact by test); the GPU never does.
- *Sealed pockets.* The CPU zero-means the pressure in water sealed from air; the GPU does not. Only water sealed in
  rock.
- *Tools.* The GPU's right-drag pushes water; the CPU's erases.
- *The picture.* Ported (2026-10-07, below): the GPU draws what the CPU renderer draws, pixel for pixel.

## The CPU's picture on the GPU (2026-10-07)

Robin: "the gpu renderer still doesn't look like a pixel match for original cpu. that's the look I'm going for too -
ignore flashy render pipelines for now, just show me the pixels". This replaces the earlier rendering plan. The GPU
view now runs `jp_render::render`'s rules over the scene's view rectangle, at one world pixel per pixel, reading the
particle buffer in place (`view.wgsl`):

1. A bilinear splat at the same coordinates, summed with integer atomics in 2^-20 units. A flag records every pixel
   a splat reached, standing in for the CPU's per-pixel material.
2. The 3 x 3 box sum against the threshold.
3. One thread per column, from the top. Depth restarts at each gap. Nothing is drawn above the column's first
   reached pixel, as on the CPU. The colour is a depth ramp, and the terrain is drawn over it.
4. Drops, where a particle sits outside the surface.

The colours are tables built by `jp_render`'s own functions (`liquid_rgb`, `spray_rgb`, `pixel_rgb`, which
`render` itself now calls). `jp_harness::look::gpu_look` builds them, because jp-gpu sits below jp-render (ADR
0002). `draw.wgsl` only fits the image to the screen, nearest pixel. The surface uses the non-sRGB format, so the
bytes arrive as written.

`tests/gpu_picture.rs` runs each of the page's seven starts for a second on the GPU, pouring for half of it. It
reads the particles back, draws them with `jp_render::render`, and compares the result with the GPU's own picture.
All seven differ in 0 pixels. The test allows one in 2000, for float ties at the threshold. The foam, blur and
depth-march shader is gone. Effects come back later, on top of this picture, not instead of it.

## Open

- Strata (`jp report`) runs its PCG to the 400-iteration cap at 0.1 and 0.2 m and loses particles at one of
  them. It did so before the substep bound too; which scale fails moves with it. It is a CPU fault in mixed
  densities, so it comes before step 2.
- A GPU budget case at the viewer's tank size, timed. It needs a timer that the run-twice hash ignores.
