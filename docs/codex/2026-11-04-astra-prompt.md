You're reviewing Jelly, a 2D MLS-MPM pixel sandbox in Rust with WebGPU compute shaders. Work in `~/Projects/pixel-game-4-perfstab` (branch `perf-stability`, cut from master f0bf926).

Your job is a lean expert read, not a test campaign. Find the primary weak points in two areas:

- (1) performance: the big wins still left, whole milliseconds and hundreds of dispatches a frame
- (2) stability: why matter builds up energy and explodes

For each one, name the technique that fixes it.

Read the code and reason about it. Run something only when one short command settles a question that reading can't. Don't run case suites, the gate or browser checks, and don't try to land fixes. If GPU commands fail because your sandbox hides Metal, carry on from the code.

Safety, if you do run anything on the GPU:
- run one job at a time
- bound it with `perl -e 'alarm shift; exec @ARGV' 120 <cmd>`

A runaway GPU job freezes all of macOS. Install nothing. Never read or open `~/Projects/pixel-game`, `pixel-game-2` or `pixel-game-3`.

Where things are:
- frame loop and substep sizing: `crates/gpu/src/lib.rs`, around `size_substeps` at line 457
- pressure solve: `crates/gpu/src/solve.rs`, `shaders/cg.wgsl` and `shaders/mg.wgsl`
- friction: `crates/gpu/src/friction.rs` and `shaders/friction.wgsl`
- transfers: `shaders/p2g.wgsl`, `g2p.wgsl` and `grid.wgsl`
- terrain and static solids: `crates/gpu/src/ground.rs` and `shaders/ground.wgsl`
- bodies: `crates/gpu/src/bodies.rs`, `shaders/bodies.wgsl` and `couple.wgsl`
- heat, vapour and thermal expansion: `crates/gpu/src/heat.rs` and `shaders/heat.wgsl` (expansion is near line 390)
- picture: `shaders/view.wgsl`, `light.wgsl` and `overlay.wgsl`
- settings: `data/settings.toml`
- frame budget: `data/budget.toml` and `docs/BUDGET.md`
- decisions: `docs/adr/`. Most relevant are 0026 CFL, 0028 friction red-black, 0041 and 0042 bodies, 0047 stiff liquids in the projection, 0058 contacts and skins, 0060 pressure anchor, 0064 and 0066 impacts, 0070 friction bound, and 0082 heat pairs.
- `docs/learnings/gpu-hangs.md` and `speed.md`

What's already measured (Apple M5, 1225 x 672 canvas, 1.5 cm pixels):

- Budget: 10 ms of GPU and 2200 dispatches a frame. The allocations are:

  | phase | ms |
  |---|---|
  | pressure solve | 2.9 |
  | friction | 3.0 |
  | overfill solve | 1.7 |
  | viscosity | 0.6 |
  | gather | 0.35 |
  | view | 0.27 |

  Reserve is 0.01 ms, so there's no headroom.
- One substep costs about 750 dispatches, mostly the MGPCG pressure solve at 8 iterations (fixed count, no residual check, so nothing waits on the GPU). Friction is 55 Gauss-Seidel sweeps x 4 red-black colours, 220 dispatches a substep. The dispatch count matters on its own: recording each one costs the browser CPU time.
- Substeps come from the single fastest particle: `n = ceil(dt * vmax / (cfl * h))`, with cfl = 4 and max_substeps = 64.
  Under a hose at full pressure (about 440k particles), substeps rise from 3.0 to 7.7 a frame, dispatches from about 2300 to 5813, and GPU time from 18 to 38 ms. So a few fast particles make the whole world pay.
- Island view: 6 to 7 ms against its 0.25 ms allocation.

Energy creation:
- A 14.4 m/s jet into a pool sends the fastest particle to a median of 23.8 m/s per tick, and a maximum of 50.9. Jet plus fall accounts for about 16.6.
- It isn't FLIP: pure APIC still reaches 48.1. It isn't the pool: an empty box gives 39 to 47. It isn't the CFL: at cfl = 1, speeds still run 3 to 8 times the jet.
- The suspects are impact and wall handling, or the unconverged 8-iteration pressure solve.

What Robin sees:
- Material often goes unstable and builds up energy until it explodes. Pressure seems to set it off.
- Static objects (placed blocks, terrain, walls) often explode when something touches them, and dropped blocks explode.
- Earlier blow-ups:
  - Cohesive debris heaped in a crater blew up on the GPU friction step: 2145 m/s, substeps at the cap.
  - A lone broken pixel left its 2x2 grid cell marked solid. That one is fixed, but it belongs to a class: the solid-cell flags and the particles disagreeing.
- Lava escalates until the tab crashes, and it's worse since the heat-pairs merge (ADR 0082):
  - Heat now moves strongly between materials, and lava boils water within a second.
  - Vapour rising from under lava goes up into it.
  - Lava sits at the 1200 C clamp, and a case reads 1200 C from 1150 C lava, so energy is created somewhere.
  - Thermal expansion and vapour feed the pressure solve. Rule the loop in or out: heat, then expansion, then a divergence source, then pressure, then speed, then more substeps.

Questions to answer:

1. Performance. Where are the structural costs? Consider at least these, and say for each whether it applies here and what it would buy:
   - fusing the PCG's per-iteration kernels (dot products, axpy, the preconditioner) into fewer dispatches
   - warm-starting pressure from the last substep
   - multigrid V-cycles against MGPCG
   - workgroup-memory tiling of the friction sweeps, or a Jacobi/Chebyshev variant with fewer, wider passes
   - indirect dispatch sized to occupied tiles
   - merging adjacent passes
   - a picture that only updates what changed
   - decoupling the substep count from one particle: a mass-weighted or percentile speed, local or adaptive substeps, clamping outliers with mass and momentum accounted

   Be honest about which of these break the engine's rules: physical constants in SI, mass exact, energy accounted, deterministic per device.
2. Stability. For each of the three cases (impacts, contact with static solids, lava), give the most likely mechanism with the file and line, and the condition that triggers it. Candidates:
   - boundary velocity projection, or not projecting against moving and static solids consistently
   - p2g/g2p near solid cells
   - solid-cell flags out of step with particles
   - an unconverged pressure that leaves divergence, which the next step turns into speed
   - stiff or friction terms with no implicit treatment, overshooting at a contact
   - expansion or vapour sources with no bound per substep
   - heat transfer with no limit on its flux

   Say what would prove each one cheaply, for example a per-phase kinetic energy print.
3. For each weak point, name the technique: the method, a paper or common practice in MPM/FLIP engines, and roughly how it would fit this code.

Write the answer to `docs/review/2026-11-04-astra.md` and commit it to `perf-stability`. Never put AI attribution or tool names in commits. Put the commit hash in your reply.

Format:
- Two ranked tables, one for performance and one for stability. Columns: weak point, where in the code, evidence (what you read or ran), technique, expected gain or effect, risk, effort.
- Then a short paragraph per item saying how to do it.
- Then the order you'd do them in, and why.

Keep it tight. A short list of real causes beats a long survey.
