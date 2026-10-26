# 0002 Workspace and layers

2026-10-05. Accepted.

## Decision

One crate per layer, prefixed `jp-` (jelly physics). Dependencies point downwards only; `crates/harness/tests/layers.rs`
reads every `Cargo.toml` and fails if an edge points up.

| rank | crate | role |
|---|---|---|
| 0 | `jp-base` | deterministic maths, counter-based random, state hashing, fixed step |
| 1 | `jp-materials` | the material table and solver settings, loaded from `data/*.toml` |
| 2 | `jp-world` | sparse chunks of world pixels, particles (SoA) |
| 3 | `jp-matter` | the matter solver: liquid and granular particles on a MAC grid |
| 4 | `jp-sim` | commands, the tick orchestrator, the snapshot |
| 5 | `jp-render` | snapshot to RGBA, CPU |
| 6 | `jp-scene` | scenes and what a shell starts a world from (ADR 0068) |
| 6 | `jp-play` | the game rules behind a `Matter` trait (ADR 0068) |
| 7 | `jp-character` | the figure: skeleton, IK, silhouette raster, the controller on the grid (ADR 0069) |
| 7 | `jp-harness` | measures, bands, contact sheets, films, report |
| 8 | `jp-web` | the wasm viewer shell |
| 8 | `jp-webgpu` | the viewer's WebGPU path: the GPU solver in a canvas (ADR 0032) |

Amended 2026-10-26 by ADR 0068: jp-scene and jp-play at 6, the harness to 7, the shells to 8, and no shell may
depend on the harness.

## One departure from the brief

Brief 4.2 draws render above harness. Here render sits below it, so the harness draws its contact sheets and films
with the same code the viewer uses. Render still reads only the snapshot and never writes back; the change is only in
who may call it.

## Reasons

- Crate boundaries make the layer rule a compile error rather than a convention.
- Short names, one role each; solvers for air, heat, rigid and jelly get their own crates at rank 3 when they exist,
  and couplings sit between them and `jp-sim`.
