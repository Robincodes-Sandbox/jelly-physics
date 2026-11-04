# Perf and stability sweep, 4 Nov 2026

For Codex (gpt-6-astra). You are in the worktree `~/Projects/pixel-game-4-perfstab`, on branch `perf-stability`,
cut from master f0bf926. Work only here. Finish with a report, `docs/review/2026-11-04-perf-stability.md`, and the
branch pushed.

There are two jobs. Do the first one's measuring before you change anything for either.

1. **Performance.** Find the big wins still left in the engine: whole milliseconds and hundreds of dispatches a
   frame, not 2 % trims. Rank them by evidence, and prototype the best one to three.
2. **Stability.** Find out why matter builds up energy until it explodes. Above all: things touching static objects
   (placed blocks, terrain, walls), and lava, which since the heat-pairs merge escalates until the tab crashes.

## Read first, and only this

- `CLAUDE.md`: the Commands table and the Rules section. Don't read anything else from the Start here list.
- `STATE.md`: the top 60 lines.
- `docs/BUDGET.md` and `data/budget.toml`: how a frame is measured and allocated.
- `docs/learnings/gpu-hangs.md`, `docs/learnings/speed.md` and `docs/learnings/settle.md`.
- `.claude/skills/engine-design/SKILL.md`: the design rules. A fix that breaks one needs an ADR saying why.
- These ADRs, each when its area comes up:
  - 0007 tick order
  - 0026 CFL
  - 0028 friction red-black
  - 0040 frame budget
  - 0041 and 0042 bodies as terrain and in the pressure solve
  - 0047 stiff liquids in the projection
  - 0058 contacts and skins
  - 0060 pressure anchor
  - 0064 and 0066 impacts
  - 0070 friction bound
  - 0082 heat pairs
- `docs/branches.md`, the `blasts` section: the #89 measurements, quoted below.

**Never read, open, search, port from or run** `~/Projects/pixel-game`, `pixel-game-2` or `pixel-game-3`.

## Safety: this machine is Robin's, and a GPU hang freezes all of macOS

A GPU job that runs too long locks the whole Mac, cursor included, and only a restart frees it. That happened on
7 Oct, when a body launched at 84 m/s.

- Run one GPU job at a time. Never run two `jp`, `cargo run --example` or browser checks together.
- Every exploratory run gets a speed guard, `VMAX_STOP=<m/s>` (inspect) or the harness's own guard, and a
  wall-clock limit. macOS has no `timeout`, so use `perl -e 'alarm shift; exec @ARGV' 300 <cmd>`.
- Before a timing run, check whether the GPU is busy: `ioreg -r -c IOAccelerator -d 1 -w0 | grep Utilization`.
  Record that utilisation and `uptime` load beside every number. On a busy machine, compare A and B interleaved
  (A B A B) and keep the minimum of each.
- Never loosen a shader loop's fixed ceiling or a substep cap to make a case pass. Every value handed to the GPU must
  be finite and bounded.
- No installs of any kind: no cargo add, no npm, no brew. The toolchain is already here:
  `export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"`.

## Job 1: performance

What is known (master, Apple M5, 1225 x 672 canvas, 1.5 cm pixels):

- The budget is 10 ms of GPU and 2200 dispatches a frame. Pressure solve, friction and overfill own most of it.
  `jp budget` reads OVER on a loaded machine, so get a fresh quiet reading first.
- One substep costs about 750 dispatches; the MGPCG pressure solve at 8 iterations is the bulk.
- Friction runs 55 sweeps x 4 red-black colours, which is 220 dispatches a substep.
- **Substeps follow the fastest particle.** Under the hose (`jp budget blasts --pixel 0.0075`, about 440k
  particles), substeps go from 3.0 to 7.7 a frame, dispatches from about 2300 to 5813, and GPU time from 18 to 38 ms.
  One or a few fast particles make the whole world pay for extra substeps.
- `jp budget island` view is 6 to 7 ms against its 0.25 ms allocation (pixel-game-4#48).

Questions to answer, each with numbers from `jp budget --kernels`, `jp bench --gpu`, `viewbench` and `livepour`:

- Where does a frame's time actually go? Give a table of the top kernels by ms and by dispatch count for each budget
  workload.
- Can the dispatch count fall by a lot? Candidates:
  - fusing the PCG's per-iteration kernels
  - workgroup-memory tiling of the friction sweeps (ADR 0038 planned it)
  - indirect dispatch sized to the occupied tiles instead of the whole grid
  - fewer passes per substep where neighbours can merge
- Can the substep count be decoupled from the single fastest particle? Candidates:
  - a percentile or mass-weighted speed
  - local or adaptive substeps
  - clamping only stray outliers while keeping mass and momentum accounted
  - fixing the energy creation in job 2, which may make these speeds go away on its own

  Say which of these is physically honest under the brief's rules.
- Is the pressure solve converged at 8 iterations, and what does each extra or saved iteration buy? Look at
  warm-starting from the last substep, the coarse correction, and whether MGPCG is cheaper than plain multigrid
  V-cycles here.
- Is the view (picture) doing work at the full grid that could be done only where things changed?
- Anything else your profiling turns up. Rank by measured or reliably estimated gain.

Prototype the top one to three on this branch. Each prototype needs:
- before and after on the same machine state
- `tools/gate.sh` green
- `./target/release/jp cases --gpu`, with every check's value compared against a master build. Statuses alone hide
  regressions. Build master in a detached /tmp worktree with its own `CARGO_TARGET_DIR`.

After any `jp cases` run, `git checkout tests/history/cases.jsonl`.

## Job 2: stability and energy

Robin, 4 Nov:
- *"material often becomes unstable with energy buildup or explosions"*
- *"static objects that often cause explosions when e.g. touching"*
- *"especially lava now causes significant buildup and crash when things start escalating"*

Earlier, he said *"pressure seems to make things crash"*.

What is known:

- **Impacts create energy (#89).** A 14.4 m/s jet into a pool sends the fastest particle to a median of 23.8 m/s per
  tick, and a maximum of 50.9. Jet plus fall explains about 16.6. It is not:
  - FLIP blending: pure APIC still reaches 48.1
  - the pool: an empty box gives 39 to 47
  - the overhead band
  - the CFL number: at cfl=1, speeds still run 3 to 8 times the jet

  Suspects: the impact and wall handling, or the unconverged pressure solve (8 PCG iterations).
  - Scenarios: `x-k1-hose-blast` and `x-k1-hose-bursts` in `examples/inspect/plan.rs`.
  - Use `TRACE=<m/s>` to write each tick's ten fastest particles to `trace.csv`.
- **Static objects.** Drawn or dropped blocks explode (pixel-game-4#52, "remove drop (it explodes)"). Cohesive debris
  heaped in a crater blew up on the GPU friction step: 2145 m/s, substeps at the cap.
  - An earlier blow-up came from a lone broken pixel leaving its 2x2 grid cell solid (`ground.rs` `cell`). That one
    is fixed, but it shows the class: solid-cell flags and the particles disagreeing.
  - Faces to bodies and terrain go through ADR 0041, 0042 and 0058.
- **Lava since heat-pairs (f0bf926, ADR 0082).** Heat now moves strongly between materials:
  - Lava boils water within a second.
  - Vapour leaves from the particles holding it, but vapour from under lava rises into the lava.
  - Lava sits at the 1200 C clamp. `look/lava-water` hottest_c reads 1200.0 from 1150 C lava, so energy is created
    somewhere.

  Thermal expansion (`water.expansion_per_k` and the like) and vapour generation feed the pressure solve. Escalating
  temperature, then expansion, then pressure, then speed, then substeps is the obvious loop to rule in or out.

Questions:

- Write an energy account per phase per tick: kinetic, potential, heat, and work done by pressure. Which phase adds
  energy in the impact, in the block-on-ground contact and in lava-under-water? A small harness addition that prints
  per-phase deltas is fine and useful to keep.
- For each of the three, give the root cause with the trace that shows it: kernel, line and the condition that
  triggers it.
- Reproduce Robin's lava escalation headless on the live GPU path, for example lava poured into a water pool, lava
  onto a placed block, or lava under water for 60 s. Use a speed guard. Record:
  - the temperature, pressure and speed series
  - the substeps
  - the point where it runs away
- For each cause, give the fix that removes the cause rather than capping the symptom. Implement the clear ones on
  this branch, and add a case per cause that reads WRONG on master and PASS here.
  - A speed or temperature cap is acceptable only as a guard against a hang, never as the fix. Say so in the
    report if you add one.
  - A mechanism change gets an ADR in `docs/adr/`, numbered after the highest there.

## Rules for the work

- Commit and push to `origin perf-stability` at each verified step. Write descriptive messages, with no AI
  attribution or tool names in commits, ever.
- Don't touch master or any other branch or worktree. Don't touch `~/Projects/.jelly-diag`,
  `/opt/homebrew/etc/Caddyfile` or anything outside this worktree, except /tmp scratch.
- Files: soft limit 400 lines, hard limit 600. No `unwrap` in non-test code. No printing from libraries.
- If you change the sim, rebuild the web viewer with `tools/build-web.sh` and run
  `node tools/viewer-check.mjs https://pixel-game-4.projects.localhost/b/perf-stability/` after
  `tools/branch-viewers.sh --build perf-stability`. Run the branch viewer script from
  `~/Projects/pixel-game-4`, because Caddy serves that repo's `public/b/`. It writes only gitignored files there.
  - Set `NODE_EXTRA_CA_CERTS="$HOME/Library/Application Support/Caddy/pki/authorities/local/root.crt"`.
  - Run it once with `?gpu=0` too.
- Don't stop at a diagnosis you can test. Do stop and report if a fix needs a design decision Robin should make.

## The report

Write it to `docs/review/2026-11-04-perf-stability.md`, in plain prose and tables, with the numbers and the machine
state for each.

1. **Wins, ranked.** Use a table with these columns:
   - idea
   - ms saved a frame (measured or estimated, and say which)
   - dispatches saved
   - risk to behaviour
   - evidence (command and output)
   - status (prototyped / measured / idea)
2. **Stability causes.** For each cause give the mechanism, the trace that proves it, the fix, its case, and its
   status.
3. **What changed on the branch,** commit by commit.
4. **Before and after** for the budget workloads, and the per-check case comparison against master.
5. **What is left,** and anything waiting on Robin.
