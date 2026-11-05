---
name: engine-design
description: Strict design rules for Jelly Physics v4 (pixel-game-4), the 2D pixel-matter engine in Rust and WGSL with a frozen CPU oracle, its wasm/WebGPU showcase and the game layer growing on it (character, guns, levels). Covers explicit data in and out, a fixed step, determinism per path, one owner per datum, limits on every loop and buffer, no fudges (every constant in a table with a unit and a reason), extension by registration, the GPU pass list, the CPU/GPU contract, the shells, and the game layer's own rules (input as intent, a fixed step, no logic in drawing, weapons and materials as data, testable natively). Use when designing, writing or reviewing any code here, including a new pass or shader, a material property, a GpuView export, anything in public/demo/, and before calling such work done.
---

# Engine design, strictly

Each rule can be checked, so a review says "breaks 6.1" rather than "feels off". The project's `CLAUDE.md` and
`docs/BRIEF.md` part 3.5 override this file where they differ; an ADR overrides both for its own scope. Adapted
from backrooms-terrarium's engine-design rules (Lamplight) on 2026-10-26; Lamplight's own laws are replaced by
this project's, in section 11.

## 1. Components

1.1 **One responsibility, data in and out.** A component (a crate, or a module with a crate's discipline) reads
    only what it is handed: state, input, the material table, settings. It never reaches into another
    component's internals, a global, the clock, the window or the canvas.
1.2 **Pure cores, thin shells.** `fn step(state, input, table, settings) -> state` where it can be. The GPU,
    files, the window, wasm-bindgen and the DOM live in shells around pure cores.
1.3 **Layers point down** (ADR 0002, `crates/harness/tests/layers.rs`). base, materials, world, then matter /
    gpu / bodies, then sim, render, then tools and shells. A shell (`web`, `webgpu`, the native game) never
    depends on the tools crate (`harness`); whatever a shell needs from it moves below it.
1.4 **A replaced component is deleted** in the same branch. No flag picking old or new. A path kept as the
    oracle is the exception, named in an ADR (ADR 0035: the CPU).
1.5 **Engine and game rules are native Rust.** Anything that decides an outcome (a round's flight, damage, what
    breaks, a character's move) is in a crate that builds and tests natively. `#![cfg(target_arch = "wasm32")]`
    is for bindings only.

## 2. Time

2.1 **The simulation runs on a fixed step.** `dt` comes from `settings.tick_hz`, one source, read by every layer
    that steps, the page included. Never a second constant for the same thing.
2.2 **A frame runs whole ticks.** The accumulator is clamped to a named maximum of ticks per frame (the
    spiral-of-death guard), and time dropped by the clamp is counted, not silently zeroed.
2.3 **Nothing that changes state reads wall time or the frame delta.** Presentation-only motion (sparks drawn,
    flashes fading) may, and it never feeds back.
2.4 **Input becomes intent once per tick.** Device events fill an `Intent` (move axis, jump, fire, aim in
    radians, weapon). The step consumes intent, never events.
2.5 **Frame-rate independence is a test.** The same intent for the same simulated seconds at 30, 60 and 144 Hz
    of rendering gives the same state.

## 3. Determinism

3.1 **The CPU reference is byte-identical** across runs, thread counts, native and wasm (`jp hash`,
    `tools/wasm-hash.mjs`, `tests/threads.rs`). No clock, no std transcendental where the result must match
    across targets, no thread-count dependence.
3.2 **The GPU path is deterministic per device**: integer atomics for scatter (ADR 0011), no float atomics, no
    order taken from append slots.
3.3 **Randomness is a counter-based stream keyed by purpose** (`jp_base::rng`), seeded from the world seed.
    Never `Math.random`, never time, never an address. One RNG family for engine and game.
3.4 **No `HashMap` or `HashSet` iteration reaches the output.** Use a `Vec` indexed by cell, `BTreeMap`, or a
    sorted `Vec`.
3.5 **Sized types at boundaries.** wasm, the GPU and files get `u32`/`i32`/`f32`, never `usize`.
3.6 **State hashing has one implementation** (`jp_base`'s `StateHasher`). A second FNV loop is a duplicate.

## 4. State

4.1 **One owner per datum.** Ground, matter and bodies each have one writer. Two copies kept in step by hand
    (a CPU `Sim` and the GPU `Live` both edited for the same paint) is a finding until one is derived from the
    other with the version it came from.
4.2 **No hidden state.** No `static mut`, `thread_local!` caches or module-level mutable game state. A cache is
    a value the caller owns, with the tick it was taken at, and is never read as current when it is stale.
4.3 **Handles, not pointers** for bodies, particles and GPU resources: index and generation.
4.4 **Decide from one source.** A decision that reads two sources of truth at once (CPU ground and a GPU
    readback some frames old) states which one wins and how old the other may be.

## 5. Data and the GPU

5.1 **Know the access pattern first.** Hot loops walk contiguous plain arrays; structure-of-arrays where a pass
    reads one or two fields.
5.2 **Batch.** One call over many things: one strike call for all rounds of a tick, one readback, one upload.
5.3 **Allocate up front.** A tick and a frame allocate nothing in steady state, natively or in wasm. Buffer
    capacities are named limits.
5.4 **Readbacks are asynchronous and budgeted.** No blocking `read` in the tick loop. Every per-frame
    copy-back has a line in `data/budget.toml`.
5.5 **The GPU is fed from records.** Per-material properties reach shaders through one packed table built in one
    place from `jp_materials::Table`, not a per-pass array built by hand in each pass.
5.6 **Typed dispatch config.** A shader's per-dispatch config has named fields with units, not `cfg.a` /
    `cfg.b` meaning different things in each file.

## 6. Limits and assertions

6.1 **A limit on everything**: loops, queues, marches, retries, buffers, recursion. Named, with a unit. Hitting
    one is a counted event or an error, never a silent truncation (`.min(4000.0)` on a march with no count is a
    finding).
6.2 **Every shader loop has a fixed ceiling, and everything handed to the GPU is finite and bounded**
    (`docs/learnings/gpu-hangs.md`, `crates/gpu/tests/bounded_loops.rs`). A long GPU job freezes macOS.
6.3 **Assert invariants.** `assert!` where a violation corrupts state; `const _: () = assert!(...)` for relations
    between constants. Pair checks where data is produced and where it is consumed.
6.4 **Two kinds of error.** An operating error (device lost, missing file) returns a `Result`. A programmer
    error asserts. No `unwrap()` outside tests; `expect("…")` names the invariant. A missing material is a
    programmer error, not `map_or(1000.0, ..)`.

## 7. No fudges

7.1 **Every tunable is in one table** with a name, value, unit, range, reason and source: `data/materials.toml`,
    `data/settings.toml`, `data/budget.toml`, or a `const` block with doc comments at the top of the module. No
    bare literal in logic other than 0, 1, 2, 0.5 and identities.
7.2 **Every clamp, epsilon and guard is one of three things**: an invariant (asserted), a derived bound
    (computed from other constants), or a workaround with its expiry and a ticket. Anything else is a fudge.
7.3 **Fix the cause.** "Buried: climb out one pixel" is a symptom patch until the cause is named.
7.4 **Units in names or types.** `speed_m_s`, `aim_rad`, `x_px`. Pixels and metres never mix without a named
    conversion; one frame of reference per layer (world pixels, y up), converted once at the shell.
7.5 **Material by property, never by id or name.** No `LAVA = 7`, no `MaterialId(1)` as a stand-in. Look it up
    by name once at load, or better, choose by family and property.

## 8. Interfaces and growth

8.1 **Name the growth seam** in the ADR: the constraint the design starts from, how it is usually outgrown,
    and the seam left so growth needs no rewrite (a trait, a registry, a record format, a version field).
8.2 **Extension is registration.** A new pass, phase, material response or weapon is a table entry or a
    registered record. Never an insertion index, a bool on the god struct and a hand-ordered list
    (`friction_at`, `viscous_at`, `extras()`), and never a `match` arm keyed on a case in a shared hot path.
8.3 **Narrow exports.** A shell exposes one small typed surface per client (viewer, compare page, game). An
    export with more than seven arguments takes a struct; a bare `false` at a call site is a missing name.
8.4 **Versions on everything persisted**: saves, recordings, cases. A reader rejects a version it does not know.
8.5 **Events across the boundary are typed records**, laid out once with a version and a size, not positional
    floats decoded by stride in JS.

## 9. Presentation

9.1 **Rendering reads; it never writes simulation state.** Drawing code changes no game state and draws no
    random numbers.
9.2 **Specialise rather than branch** in hot shaders: override constants or separate pipelines for modes that
    are fixed for a run (flats, the 3D look, temperature view). Parked work (ADR 0062's hinterland) costs
    nothing on the 2D path.
9.3 **The look may cheat; the matter may not.** Fire, smoke and steam put look over accuracy (CLAUDE.md); a look
    constant still has a name and a reason.
9.4 **Cheats that get away with it are welcome** (Robin, 5 Nov 2026: "Not everything has to be totally accurately
    physically modelled. If you can do stuff like that and get away with it, then go for it"). The matter may cheat
    on mechanism when the outcome reads right and it costs less: a blast as a growing invisible solid instead of
    resolving the shock. It is still a game choice in a table with a name and a reason (7.1), keeps mass exact and
    stays deterministic; what it may not do is break those, or hide a bug (7.3).

## 10. Measurement and verification

10.1 **A performance claim has a number, a tool and a commit** (`jp budget`, `jp bench`).
10.2 **Correctness comes from recorded series** and hashes, not screenshots. Screenshots judge the look.
10.3 **Physical laws are the tests**, as bands (brief 3.5).
10.4 **Done means**: `cargo test --release --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`
     natively and `cargo clippy -p jp-webgpu --target wasm32-unknown-unknown -- -D warnings`, the web build,
     `tools/viewer-check.mjs` and `tools/demo-check.mjs` green, `jp budget` green where a pass changed.

## 11. This project's laws

From `docs/BRIEF.md` 3.5 and `CLAUDE.md`. Each has its check.

- **J1. Mechanics by family, constants in SI from measured values.** No probability per pixel. *Check:* no
  random draw decides whether a pixel moves; constants in `data/` carry units and a `source`.
- **J2. The pixel is the unit of matter, not of motion.** Motion is continuous; pixels are where matter is.
- **J3. Physical laws are the tests.** A scene that looks wrong with every check green has a missing check.
- **J4. GPU first, CPU frozen as the oracle** (ADR 0035). New mechanics land on the GPU; the CPU keeps its tests
  and a row in `docs/backport.md`. Shared rules (the material table, settings, unit conversions) live below
  both paths, once. *Check:* a constant or rule written in both `crates/matter` and `crates/gpu`.
- **J5. One mechanism, one contract.** A special case for an older behaviour needs an ADR. *Check:* branches on
  scene, case, flat count or material id in `crates/gpu/src/shaders/` and `crates/gpu/src/live*`.
- **J6. Conservation.** Mass exact in integer units, energy accounted, a band per mechanism and conversion. A
  break, a chip, a splash and a kick conserve mass; a march that drops a particle counts it.
- **J7. Sleeping is exact,** with a parity test.
- **J8. The frame budget** (ADR 0040): 10 ms of GPU a frame, by phase in `data/budget.toml`. A feature takes its
  time from the reserve or from a line made cheaper, in the same commit.
- **J9. 2D for now** (ADR 0062). The hinterland builds and keeps its cases, behind `?flats=3`, at no cost to 2D.
- **J10. Small modules.** 400 lines soft, 600 hard, per file, Rust, WGSL and JS alike. A struct over about 20
  fields or a function over about 80 lines is two things.
- **J11. Dependencies**: established, pinned, each with an ADR. Prefer a small well-kept crate to our own where
  the thing is not the project's core (`rapier2d` for rigid bodies is the example).
- **J12. Native is the game; web is a showcase** (ADR 0063: Rust first). Game rules are written so a native
  binary can run them unchanged.
- **J13. Decisions don't sit open; reporting is honest.** The verdict is the worst of everything judged.

## 12. The game layer

The character, the guns, the levels. Today a page (`public/demo/`) over `GpuView`; by ADR 0063 a native crate.

- **G1. A game crate, below the shells.** Character controller, weapons, projectiles, damage and level
  building are a native crate (`jp-play` or similar, rank between sim and shells) with `step(game, intent,
  world_query, rules) -> (game, events)`. `crates/webgpu` binds it; the native game binds it; JS draws.
- **G2. Module boundaries in JS too.** Until G1 lands: input, step, draw and HUD are separate modules, each with
  its own state object passed in. No module-level mutable state, no top-level `await` doing work beyond
  loading.
- **G3. One fixed step.** The game steps at the engine's `tick_s`, once per tick, never once per frame with
  `dt = ticks * TICK_S`. Projectiles, character and grenades step in the same loop as the engine.
- **G4. One owner per projectile.** A round's flight (gravity, march, ricochet) belongs to one component.
  Grenades, frags and bullets are one projectile kind with parameters, not three implementations.
- **G5. Weapons, projectiles and material responses are data.** A weapon is a table row (mass kg, muzzle m/s,
  spread rad, rate Hz, pellets, fuse s), a projectile class a row, the response of a material family to a hit
  a row (glance, stop, bore, splash). Adding a gun or a material edits a table, not a branch.
- **G6. The character controller is one predicate.** One "can stand / can move here" function over one
  occupancy source, used by the move, the step-up, spawning and level validation. Step heights, speeds and
  accelerations are named with units.
- **G7. Levels are data with a proof.** A level is a file or a seeded generator, validated by a test that the
  spawn stands, the routes are walkable by G6's predicate, and every material named exists.
- **G8. No logic in render.** Drawing reads game state; it never decides, integrates or draws randomness.
- **G9. Testable without a browser.** The game step runs in `cargo test` on a tiny world: a round into steel
  stops, into sand buries, into water slows; a jump lands; a fixed seed gives the same events. The headless
  page check (`tools/demo-check.mjs`) covers only the binding.
- **G10. One coordinate frame.** World pixels, y up, metres by `pixel_size_m`. Canvas, device pixels and the
  hose's "angle from straight down" are converted once, in one named function.
- **G11. Real physics, to scale** (Robin, 2026-10-26: *"do real physics to scale, calculate force, motion etc"*).
  Every moving thing in the game has a mass in kg and moves by the forces on it, summed and integrated at
  `tick_s`: gravity 9.81 m/s^2, traction limited by friction (mu N from the material underfoot), drag, terrain
  resistance, recoil and hit impulses (N s over kg). No velocity is set directly except a reset; no tuned "kick"
  or "knockback" constant without a unit and a source. Tests are physical laws: momentum conserved across a shot
  (round + gas + gun + body), a jump's apex from its impulse, a slide stopping in the distance mu g gives.

## Review checklist

Name every failure by its rule.

1. Does a shell depend on `harness`, or does game or engine logic sit behind `cfg(target_arch = "wasm32")`? (1.3, 1.5, G1)
2. Is there more than one tick length, or a step run once per frame with a multiplied `dt`? (2.1, G3)
3. Does anything that changes state read wall time, `Math.random`, or iterate a hash map into output? (2.3, 3.3, 3.4)
4. Is any datum written in two places (CPU and GPU, page and engine)? (4.1, 4.4, G4)
5. Does a tick or frame allocate, or block on a readback? (5.3, 5.4)
6. Is every loop and march bounded, and is hitting the bound counted? Every shader loop capped? (6.1, 6.2)
7. Is every literal in logic in a table with a unit and reason? Every clamp an invariant, bound or dated workaround? (7.1, 7.2)
8. Is a material picked by id or name in logic? (7.5)
9. Does a new pass, gun or material need edits outside its own table row and module? (8.2, G5)
10. Does any export take more than seven positional arguments or a bare boolean? (8.3)
11. Are events across wasm typed and versioned? (8.5)
12. Does drawing change state or draw randomness? (9.1, G8)
13. Does a fixed-for-the-run mode branch inside a hot shader? Does parked work cost the 2D path? (9.2, J9)
14. Is a rule or constant written in both `matter` and `gpu`? Is the backport row there? (J4)
15. Does any file pass 600 lines, or a struct about 20 fields? (J10)
16. Are clippy natively and for wasm32, tests, the web build and the page checks green? (10.4)
17. Does the game step run in `cargo test`? (G9)

## Sources

- TigerStyle (limits, assertions, static allocation): https://github.com/tigerbeetle/tigerbeetle/blob/main/docs/TIGER_STYLE.md
- Holzmann, *The Power of Ten*, NASA/JPL: https://spinroot.com/gerard/pdf/P10.pdf
- Fiedler, *Fix Your Timestep!*: https://gafferongames.com/post/fix_your_timestep/
- Fiedler, *Floating Point Determinism*: https://gafferongames.com/post/floating_point_determinism/
- Nystrom, *Game Programming Patterns* (Game Loop, Command, Type Object, Data Locality): https://gameprogrammingpatterns.com/
- Weissflog, *Handles are the better pointers*: https://floooh.github.io/2018/06/17/handles-vs-pointers.html
- West, *Using Rust for Game Development*, RustConf 2018: https://kyren.github.io/2018/09/14/rustconf-talk.html
- Gregory, *Game Engine Architecture*: https://www.gameenginebook.com/
- backrooms-terrarium `.claude/skills/engine-design/SKILL.md`, the source of sections 1 to 10.
