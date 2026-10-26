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

(Filled in with #14.)
