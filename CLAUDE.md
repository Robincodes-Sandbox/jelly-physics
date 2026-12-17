# Jelly Physics v4 (pixel-game-4)

A 2D physics toy where the pixel is the building block of everything and every material moves by its own physics:
liquids by pressure, sand and soil by friction, rock by strength, fire by buoyant turbulent flow and combustion, jelly
as an elastic continuum. Things are objects that stack, topple, roll and break down to pixels. Native is the game;
web is a showcase of the engine.

## Fresh start

v4 starts from `docs/BRIEF.md` and from physics. Nothing else.

- **Never read, open, search, port from or run** `~/Projects/pixel-game`, `~/Projects/pixel-game-2` or
  `~/Projects/pixel-game-3`, or their live builds. Their lessons are in the brief, part 3, as principles; their code,
  layouts, names, formats and decisions are not to influence v4.
- Choose every name, layout and format fresh, on the merits, and record the reasons in an ADR.

## Start here

1. `STATE.md`.
2. `docs/BRIEF.md`, in the read order its header gives.
3. The ADRs and specs for the area you touch, once they exist.

## Commands

Rust is installed (rustup via brew) but may not be on PATH. Prefix
`export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"`. Name any install command before running it.
There is no `timeout` command on macOS. Record the project's commands here as they come into being.

| command | does |
|---|---|
| `cargo test --release --workspace` | unit tests and measure probes |
| `cargo build --release -p jp-harness` | builds `./target/release/jp` |
| `jp report` | every scene at 0.05, 0.1, 0.2 m: bands, contact sheets, films into `public/report/` (needs ffmpeg); non-zero on an unlisted WRONG |
| `jp series <scene> <s> <every> [until_s]` | the recorded series as text, and the bands; scene 0 dam break, 1 sand pour, 2 strata, 3 sandbox (unjudged), 4 topple (rigid bodies, unjudged) |
| `jp hash <scene> <s> <ticks>` / `node tools/wasm-hash.mjs <scene> <s> <ticks>` | CPU reference hashes, native and wasm; must match. The GPU path matches only itself on one device |
| `jp frame <scene> <s> <seconds> <out.png>` | one rendered frame, for looking |
| `jp bench <scale> <ticks>` | the dam break with every length multiplied, timed: 1 is 9k particles, 2.33 is 50k, 5 is 230k |
| `jp bench bodies <n> <repeats>` | brief 10's sleeping-bodies budget: the sandbox in use alone and beside n sleeping bodies; non-zero over 10 percent |
| `jp bench sandbox <material,...> <seconds>` | the sandbox at 1.5 cm with a 40 px pour per material: particles, ms a tick, substeps, grid cells each second |
| `jp cases [filter ...] [--gpu] [--jobs n] [--set k=v] [--print [series,...]] [--dump <s> <file.csv>]` | the cases in `data/cases/` (ADR 0018; `--dump` on a flats case: every column, particles' top beside the look's words; look cases leave `public/cases/data/<slug>.raw` for `FRAME=<file> PROVAT=y:x0-x1 flatsprobe`): small worlds with expectations, run in parallel, written to `public/cases/` (open https://pixel-game-4.projects.localhost/cases/), history in `tests/history/cases.jsonl`; `--jobs 1` for timings; `--gpu` steps matter on the GPU, settling off, ids get `/gpu`; `gpu_only` cases (heat) run only with it; `flats` cases (`flats/`, ADR 0059) run one at a time on the live GPU path at the viewer's canvas with the 3D look, filming it and the flat cards, no `--dump` |
| `jp bench --gpu <scale> <ticks>` | the same on the GPU solver: adapter, ms per substep, per-phase GPU timestamps; 15 is 2M |
| `jp series <scene> <s> <every> --gpu` | the series and bands with the matter step on the GPU (liquid of one density only, for now) |
| `jp live [scale]` / `jp live [scale] --check <dir>` | the dam break in a window on the GPU: drag pours, right- or shift-drag pushes, space pauses, R resets; `--check` scripts the pointer, prints numbers each second, writes stills |
| `tools/build-web.sh [--single]` | the viewer builds (ADR 0024): `public/viewer/jp.wasm` (stable, simd128 via `.cargo/config.toml`) the threaded `public/viewer/mt/` (nightly, atomics, wasm-bindgen 0.2.129 CLI) and the WebGPU `public/viewer/gpu/` (ADR 0032); rebuild after any sim change |
| `node tools/viewer-bench.mjs [drags\|gravel\|heavy] [url] [--threads n]` | the viewer in headless Chromium with scripted pours: ms a tick and sim/real each second |
| `node tools/wasm-bench.mjs [file.wasm]` | the heavy pour replayed tick by tick under Node, hash at the end; run under `/usr/bin/time -l` for instructions |
| `RAYON_NUM_THREADS=1 /usr/bin/time -l jp cases cost/ --jobs 1` | the cost measure on a loaded machine: instructions retired; then `git checkout tests/history/cases.jsonl` |
| `jp state <file> [--run s] [--every n] [--csv out] [--frame out.png] [--save out]` | a viewer save (ADR 0031): what is in it; with `--run`, steps on with phases timed, metrics every n ticks, every tick to CSV. The viewer's `save` writes the file, `?metrics=1` records the same columns in the browser |
| `jp compare [filter ...] [--cpu-only] [--no-bands]` | ADR 0032 step 5: fixed workloads on cpu, cpu-awake (settling off) and gpu with the same metrics, then the dam break bands on both; appends `tests/history/compare.jsonl`; rows on a busy machine (GPU over 15 %, load over 2) are flagged and not a baseline |
| `jp twin <still\|slosh\|drop\|dam\|packed\|all> [--seconds s] [--every ticks] [--set k=v ...]` | the same water on cpu (settle off) and gpu from one world: surface space-time, velocity quiver, energies, judged against theory (sloshing period, wave and dam-break front speeds, rest; total energy never rising past the start); every particle tracked across the paths (separation, dye pictures); CSVs and a page in `public/twin/<setup>/`, index at `/twin/`; `--set` as in `jp cases` |
| https://pixel-game-4.projects.localhost/compare/ | the side-by-side page (ADR 0032): a button per start (twin setups, sandbox, dam break) runs it on cpu and gpu in lock step, the gpu drawn by the cpu renderer at the same tick or by its own shader; drag pours into both by the cpu's rule. Probe: Playwright, `jpCompare.run()` |
| `cargo run --release -p jp-harness --example livepour [pour_s] [rest_s]` | the viewer's heavy pour on the live GPU path, headless: count, substeps, speeds, height, particles a pixel each second |
| `cargo run --release -p jp-harness --features gpu --example viewbench [fill_px] [seconds]` | the sandbox filled `fill_px` deep on the live GPU path at canvas size: ms a tick queued and waited, the picture alone, substeps. Check `ioreg -r -c IOAccelerator -d 1 -w0 \| grep Utilization` first: another GPU tab skews it tenfold |
| https://192.168.0.59/ or https://robins-macbook-pro.local/ | the sandbox for a phone or tablet on the wifi (`public/viewer/phone.js`: full screen, slide-in menu, fps and ticks a second). A Caddy block in `/opt/homebrew/etc/Caddyfile` outside the repo, same isolation headers; the device trusts Caddy's root once from `http://192.168.0.59/ca.crt`. The IP is DHCP's: the `.local` name survives a change |
| `jp budget [water\|sand\|honey\|mix\|lava\|plank\|island ...] [--kernels]` | the frame budget (ADR 0040): reference pours at the viewer's canvas on the live GPU path (`island`: three flats asleep 6 s, then a pour in front), timed by phase, against `data/budget.toml`; non-zero over budget on a quiet machine; appends `tests/history/budget.jsonl`. The answer to "what's the budget" is `docs/BUDGET.md`'s template from a fresh run |
| `node tools/notes.mjs [list\|show\|transcribe\|replay\|done\|reopen] <id>` | Robin's session recordings (ADR 0049): the viewer's rec saves a replayable log, stills and a typed or spoken note to `recordings/<id>/` (not in git). `list` open first; `transcribe` by local Whisper; `replay` in headless Chromium on Metal, prints recorded against replayed; `done <id> <commit>` marks it fixed. Check `list` at the start of a session |
| `tools/watch.sh [--report]` | the dev loop: rebuilds the wasm on any change under `crates/` or `data/`; open viewer and report pages reload themselves. `--report` re-runs `jp report` too (~30 s) |
| `node tools/still.mjs <url> <s> <out.png> [pour]` | the viewer's canvas after s seconds in headless Chromium on Metal, with `pour` holding water at its upper middle; for judging the look |
| `cargo run --release -p jp-harness --features gpu --example flatsdrop` | ADR 0050: water dropped in each of three flats on the live GPU path, fall speed against g t in front and g t / 2 behind; non-zero over 5 % |
| `cargo run --release -p jp-harness --features gpu --example flatscross [k] [s] [pour_s]` | ADR 0050 stage C: the island in k flats, the front raised by a pour with crossing off, then crossing on: rise per flat, volume over all flats exact, slosh period against two reservoirs, the crossing's GPU ms; non-zero on a volume change or a step that does not level. `OFF=1` keeps it off, `UNITS=1` dumps the units |
| `cargo run --release -p jp-harness --features gpu --example flatsprobe [flat] [x] [material] [pour_s] [rest_s]` | ADR 0050: a pour on one flat of `?flats=3` on the live GPU path, then the 3D look's surface words for the columns with a heap; `DUMP=a-b` prints every word of columns a to b; the frame to `target/flatsprobe/` |
| `node tools/strip.mjs <url> <out.png> "<plan>" [w:h:x:y]` | the viewer in headless Chromium on Metal through a plan (`gravel/<flat>/<x share>/<s>`, `wait/<s>`, `key/<key>`, `shot`), the shots stacked into one PNG; for judging the look |
| `node tools/viewer-check.mjs [url]` | the viewer in headless Chromium on Metal: loads, pours water 2 s, prints build, path, status; non-zero on a page error or a stalled clock |
| `node tools/frames-check.mjs [url]` | the viewer's frame stepper (`public/viewer/frames.js`; space pauses, `.` and `,` step a tick on and back, F lays the last ten frames out zoomed together, D shows each one's change): pours, steps, opens the row; pictures to `target/frames-check/`; non-zero when a step is not one tick |
| `tools/branch-viewers.sh [--build] [branch ...]` | a viewer per branch as committed (`--build`: built from its code in a /tmp worktree), notes from `docs/branches.md` at the bottom, at https://pixel-game-4.projects.localhost/b/ (`/b/<branch>/`); `/` stays the working copy's build |
| `cargo run --release -p jp-harness --features gpu --example inspect [filter ...]` | the island on `k` flats (1 to 5) on the live GPU path at half the canvas through the scenarios in `examples/inspect/plan.rs` (pours, hoses, push, erase, place and drawn strokes as the viewer does them, `acts.rs`): each second the look, cards and four maps a flat; series, tops and run CSVs and the crossing a tick (`cross.csv`) into `public/inspect/<scenario>/`; every particle to `target/inspect/<scenario>/parts-<s>.bin`, every live crossing unit to `units.csv` there. Filters match substrings; 10 s to a minute a scenario; `VMAX_STOP=<m/s>` moves the stop, `TRACE=<m/s>` writes every tick and the ten fastest particles past it to `trace.csv` |
| `python3 tools/inspect-analyse.py [scenario ...]` / `tools/inspect-body.py` | per scenario and material: mass in front units, centre of mass, speeds, sleep; `body.csv`: voids, pixels with 2+ particles, share under liquid |
| `python3 tools/inspect-depth.py [scenario ...]` / `tools/inspect-plan.py [scenario ...] [--every s]` | across the flats: levels, beds, energy, speeds and mass per flat judged (`depth.json`), a level kymograph and the crossing's discharge as pictures; the plan view, a panel a second of the (x, depth) plane with levels, surface flow and discharge (`plan.png`, `plan.csv`) |
| `python3 tools/inspect-fields.py vy\|voids\|temp <scenario> <flat> ...` | field pictures from the dumps: vertical motion of tracked particles between two seconds, a material's voids and doubled pixels, temperature |
| `node tools/game-check.mjs [scenario ...] [--no-frames] [--seeds n] [--audit]` | the game harness (pixel-game-4#9, review `docs/review/2026-10-26-harness.md`): the blast demo in headless Chromium on Metal under `?fixed&seed=n`, each scenario an input plan (`tools/game/scenarios.mjs`, `blasts.mjs`, run by `public/demo/drive.js`) recorded every tick (`record.js`, with a film of what visibly moves) and judged against `data/game-bands.toml` in on-screen terms, the median over its seeds; series, CSVs, filmstrip to `public/harness/data/`, history in `tests/history/game.jsonl`; non-zero on an unlisted WRONG, a page error or the guard (50 m/s, substeps). `--audit` photographs windows of the real page and checks the film against the screen, frames and change maps to `public/harness/data/audit/`; use it now and then, not every run |
| https://pixel-game-4.projects.localhost/harness/ | the harness's last run: verdict, measures against bands with their tickets, plots, crater mask, filmstrip |
| https://pixel-game-4.projects.localhost/inspect/ | the bug list (`public/inspect/bugs.json`) with its evidence, a status and notes per bug saved to `docs/inspect/notes.json`, and a browser over every scenario |

## Docs index

| file | read when |
|---|---|
| `STATE.md` | start of every session |
| `docs/game/DEVELOPMENT.md` | how game and sandbox work is developed and validated: measure first, established techniques, adversarial rounds, one simulation for every quality, the engine control API, camera comfort, the motion lab; before any game, camera, level or motion work |
| `docs/BUDGET.md` | the frame budget: allocations, the latest reading, the changes; before adding any per-substep cost |
| `docs/BRIEF.md` | the whole brief: vision, scope, why three attempts stalled, structure, physics by family with algorithms and pseudocode, couplings, rendering, interaction, verification, budgets, plan, questions |
| `docs/reference/jelly-toy.png` | the creature look |
| `docs/adr/` | decisions with reasons, one per file, as they are made |
| `docs/MATERIALS.md` | the materials bible: units and scale, every material engine vs real, the interaction matrix and rules, mixtures and the mud build order; before adding a material, an interaction or a moisture/mixture feature |
| `docs/plans/variants.md` | drawn ice as a block, material grades (fine/coarse sand, slush, cubes), water content, and how snow, ice and water connect; before touching the pen rule, a variant or moisture |
| `docs/backport.md` | the GPU-to-CPU backport ledger: what each path has, what a port would take |
| `docs/learnings/` | searched by topic when something odd happens |
| `docs/research/` | literature surveys with links, dated: what the field offers and what it buys here |
| `.claude/skills/engine-design/SKILL.md` | the numbered design rules (engine, shells, game layer) and the review checklist; before designing or reviewing a pass, an export or game code |
| `ROBIN-TODO.md` | what waits on Robin |
| `scratchpad.md` | working notes |

## Rules

The binding principles are the brief's part 3.5. In short:

- **Mechanics by family, constants in SI from measured values.** No behaviour is a probability per pixel.
- **The pixel is the unit of matter, not of motion.**
- **Physical laws are the tests.** A scene that looks wrong with every check green has a missing check: write it
  first.
- **The defining scenes come first.** Overridden by Robin, 2026-10-05: breadth and scale before realism polish
  (ADR 0010). Realism bands stay and stay WRONG where they fail.
- **GPU first** (Robin, 2026-10-07, ADR 0035): new features land on the GPU path only; the CPU path is frozen as
  the fallback and the oracle, its tests kept green. Keep backports easy: shared rules below both paths, tools
  path-agnostic, a "CPU backport" section in each GPU feature's ADR, a row in `docs/backport.md`. Never at the GPU path's
  expense: where the best GPU design is hard to port, the GPU design wins.
- **2D for now** (Robin, 2026-10-25, ADR 0062): master is the 2D engine, one flat by default; the hinterland (ADR
  0050) is parked on its branch and behind `?flats=3`. Keep K > 1 building and its cases where they were.
- **The frame budget** (Robin, 2026-10-07, ADR 0040): 10 ms of GPU a frame on this machine, allocated by phase in
  `data/budget.toml`. A feature takes its time from the reserve or from a line made cheaper first, in the same commit;
  `jp budget` stays green.
- **Fire, smoke and steam: visual appeal over accuracy** (Robin, 2026-10-08). Physics bands stay where they hold, but
  the look decides; look targets are cases of kind `look` (`data/cases/17-look-air.toml`, measured as the viewer
  draws the air).
- **One mechanism, one contract.** A special case for an older behaviour is a design smell: stop and write an ADR.
- **Conservation.** Mass exact in integer units, energy accounted, a band per mechanism and conversion.
- **Sleeping is exact,** with a parity test. **Determinism:** the CPU reference has no clock, platform maths or
  thread-count dependence; the GPU path is deterministic per device, integer atomics for scatter (ADR 0011).
- **Data with units.** No magic constants. Spec ids in tests; a behaviour change changes the spec in the same commit.
- Files: soft limit 400 lines, hard 600. No `unwrap` in non-test code. No printing from libraries.
- Dependencies: established crates only, pinned, each with an ADR.

### Verifying and showing Robin

- Verify behaviour from recorded series and hashes. Screenshots only judge the look.
- A choice that affects the look gives Robin a filmstrip before anything is built on it.
- The verdict shown to Robin is the worst of everything judged; a known failure is shown as WRONG with its numbers.
- **Every batch of work ends with the viewer updated** (Robin, 2026-10-08): `tools/build-web.sh`,
  `node tools/viewer-check.mjs` green, the build committed with the work, the branch's section of
  `docs/branches.md` (state, what to try) brought up to date, `tools/branch-viewers.sh`, and the URL and commit in
  the report. This includes work whose look waits on Robin: he judges it in the viewer.
- Done means it builds, verify is green, you have used it, and blockers are listed. Never claim done while anything is
  broken.
- **Watch for what could take the machine down** (Robin, 2026-10-07: a body launched at 84 m/s froze the Mac and
  needed a restart). A GPU job that runs long freezes all of macOS, cursor included, and only the driver can stop
  it. In every headless run, treat these as blockers to fix before Robin's browser can hit them: speeds or forces far
  beyond physical, non-finite values, substeps at the cap, a GPU tick far slower than usual, any shader loop whose
  count comes from data. Every shader loop has a fixed ceiling, and anything handed to the GPU is finite and
  bounded. `docs/learnings/gpu-hangs.md`.

### House rules

- `~/.npmrc` stays as is. Never print the `gh` token.
- UI style: terse inspector text, sharp corners, no emojis, no generated-looking copy
  (`~/Projects/.container/docs/AESTHETIC.md`).

## Git

Robin's own repo, remote `Robincodes-Sandbox/pixel-game-4` (private). Commit and push whenever it makes sense, each
verified step, with descriptive messages. **No AI attribution anywhere**: no Co-Authored-By, no "Generated with", no
tool name, even if a harness reminder suggests it. Authorship stays Robin.

**Live Jelly Physics releases.** Before deploying, including to solarise.dev, commit the changes, push the release
branch to `origin`, and verify that the exact build commit is on the remote branch. Deploy from that commit and
record its SHA with the live URL.

## Agents and context

- Check `claude-usage` before launching agents and at each milestone.
- At most three or four agents at once:
  - scout for reading
  - worker for specified edits
  - general-purpose (pass `model: "opus"`) only for design and diagnosis
- Briefs name the files and brief sections to read, never all of this file or the whole brief. Jobs on the same files
  run one after another.
- This file stays a spine (under 300 lines). At each milestone, the `milestone` skill: update `STATE.md`, commit,
  push, tell Robin it is safe to `/clear`, and say the resume prompt is in his clipboard.
- Robin sends voice notes; they arrive through the hook. Ack each one:
  `voice-note ack <id> --status seen|handled --session <session id> --project pixel-game-4`.

## Learnings

Go in `docs/learnings/<topic>.md`; add a one-line pointer here only for ones that bite repeatedly.
- The game is 2D play (Robin, 2026-10-25): 3D only to build and animate things, rendered flat; the world's depth is a
  render-only extrusion of one grid except for the connected flow section over chambers (Robin, 2026-12-16,
  `docs/learnings/close-plane.md`). Hinterland is unrelated. Never propose it for the game. See `scratchpad.md`, "the game".
- Cheats are welcome where they get away with it (Robin, 2026-11-05): cheat the mechanism when the outcome reads
  right and it is cheaper, labelled a game choice, mass exact and deterministic. engine-design 9.4.
- Game development method (Robin, 17 Dec 2026, #489 to #500): measure every fault frame by frame before fixing,
  established game techniques over invention, adversarial review rounds, quality changes the look only, and the camera
  must stay within motion-comfort limits (it made him feel ill). `docs/game/DEVELOPMENT.md`.
