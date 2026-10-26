# 0068 jp-scene and jp-play: the shells off the harness, the game rules out of the shell

2026-10-26. Accepted. Tickets pixel-game-4#15, #14 (with #17, #19, #20). Amends ADR 0002's rank table.

## Context

The review of 2026-10-26 found both browser shells (jp-web, jp-webgpu) depending on jp-harness for the scenes, the
twin setups, the GPU look, the body coupling and the metrics row: a shell took the judging crate, its bands, its
report and its toml reading to start a world, and a change to the harness rebuilt both shells. The game rules for
rounds, chips and splashes sat in `crates/webgpu/src/strike.rs`, wasm-only, reading the GPU `Live` directly, so
nothing about them could be tested natively and ADR 0066 had nowhere to land.

## Decision

Two crates at rank 6, between render and the harness:

| rank | crate | role |
|---|---|---|
| 6 | `jp-scene` | what a shell starts a world from: scenes, twin setups, flats, the GPU look and body coupling (`gpu` feature), the metrics row, `new_sim`, `load_state`, `commands_at` |
| 6 | `jp-play` | the game rules: projectiles and what they do to matter, behind a `Matter` trait; engine-free |
| 7 | `jp-harness` | measures, bands, cases, report; re-exports jp-scene's modules under their old paths |
| 8 | `jp-web`, `jp-webgpu` | the shells |

`crates/harness/tests/layers.rs` gains a rule of its own: no shell depends on jp-harness, in any dependency table.

jp-scene is code moved, not changed: the modules kept their names, and `jp_harness::{scenes, flats, twin, metrics,
look, bodies}` and `jp_harness::run::{new_sim, load_state, commands_at}` are re-exports, so the harness's own code
and tools did not move with it. The harness's `gpu-view` feature now only turns on `jp-scene/gpu` and its flat look.

jp-play depends on jp-base (the one RNG) and jp-materials (the material rows) and on nothing that knows the GPU or
the sim. The shell adapts its world to `Matter`; the tests adapt a plain grid. See the jp-play section below.

## Reasons

- The shells build without the harness, so the harness can grow (more measures, more toml, ffmpeg) without
  touching what a player downloads, and a shell change does not rebuild the judging.
- A name for what is shared, rather than a `shells` feature on the harness: features compose badly across a
  workspace (one crate turning on `gpu` turns it on for all), and the rank rule cannot see a feature.
- `jp-scene` over `jp-start` or `jp-worlds`: it holds the scenes and their setups, and `scenes` was already the
  module everyone imported.
- `jp-play` over `jp-game`: the brief calls the layer "play", and `game` is already the name of the page, its
  harness and its bands.

## jp-play

The rules moved first and changed second: this step is the march of ADR 0064 as it stood, ported, so the harness
verdicts hold and ADR 0066's force law lands later as a change inside one crate, measured against laws that already
pass.

| file | holds |
|---|---|
| `lib.rs` | `Kind`, `Cell`, `Props` (a material row as the rules need it), `trait Matter`, `Play`: the one owner |
| `flight.rs` | `Flight`: every round, fragment and grenade in flight (#19), stepped once a tick; `Flown`, what a step reports |
| `impact.rs` | `strike`: the march through the matter, breaking, glancing, the splash; `Impacts`, the damage and held chips |
| `place.rs` | the chips and sprays held, handed to the solver a few a tick |
| `guns.rs` | `data/guns.toml`, the guns by their real masses and speeds (#20) |
| `rng.rs` | `Draws`: the one stream (#17), jp_base's counter-based numbers under the page's seed |

`Matter` is the world as the rules need it: `size`, `pixel_m`, `gravity_m_s2`, `at(x, y) -> Cell`, `props`,
`cell_of` (the solver's 2x2 cell), `room`, and the four writes `kick`, `vacate`, `break_cell`, `place`. It is narrower
than ADR 0066's sketch (no `impulse` word yet): that word arrives with the force law, as a fifth write. The WebGPU
shell's `World` (strike.rs) is the ground from the sim's record and the loose matter from the particle copy; the
tests' `Grid` is a plain array. ADR 0066's file names (`projectile`, `resist`, `handoff`) are for the force law;
`impact.rs` splits along them when it lands.

Every number the march used inline is a named constant with its unit and reason at the top of its file
(`EJECT_MAX_M_S`, `GLANCE_DEG`, `LIQUID_DECAY_M`, `SPARKS_STOP` and the rest); the guns, the only ones a designer would
tune, are data.

**The clock (#17).** One game step is one engine tick at the engine's `tick_s` (`GpuView::tick_s`). The page owes
real time and pays it in whole steps, at most four a frame; under a tick carries to the next frame, and whole ticks
past the cap are dropped and counted (`demo.dropped()`). Each step runs the figure, the trigger, `fly` and one engine
tick (`GpuView::step`); the frame then presents once (`GpuView::present`) and draws the figure between its last two
steps. Under `?fixed` exactly one step a frame, once the particle copy of the tick before has landed, as before.
`GpuView::frame(ticks, ...)` stays for the viewer.

**One owner (#19).** The page no longer keeps rounds or grenades. `fire` returns the shot's momentum, `lob` sets a
grenade at rest, and `fly` steps everything and returns the rounds' strikes and the bursts for the page to draw,
record and play. A grenade's fragments join the flight in the step it bursts and fly from the next.

**One stream (#17).** Spread, muzzle speed, fragment directions, chip throws, splashes and sparks all draw from
`Play::draws`, seeded by `game_seed`; the page draws nothing judged. A seeded run makes the same draws in the same
order (`a_seed_fixes_every_event`).

Native tests, `cargo test -p jp-play`, as physical laws on the grid: a round stops on steel; a round buries itself in
sand and its energy is the sand it throws; a round slows in water by the decay law; packed ground breaks a cell at a
time and every joule is accounted; a seed fixes every event; a shot carries the momentum of its rounds; a grenade
falls, rests on the ground and bursts into its fragments.
