# Hinterland stage A: three depth layers on the GPU path

2026-10-08. A plan for ADR 0050 stage A, checked against the code at 35128cf plus the uncommitted hose work. Nothing
built. Line numbers are at that tree.

## 0. Two corrections to the ADR first

- **Name.** "Band" already means a realism band (`crates/harness/src/bands.rs`, `jp report`, `jp series`). Two
  meanings in one sentence ("the bands of band 1") will cost us. Below: **flat**, the theatre word for a painted
  layer at depth. Flat 0 is the front.
- **"Every kernel runs over that list" is false.** The active-tile list (`shaders/tiles.wgsl`) feeds only the
  pressure and overfill solves (`solve.rs:237`, indirect dot and CG). Classify, faces, forces, rhs, extrapolate,
  gradient, friction sweeps and column (`friction.wgsl:77`, `:280`), viscosity, heat conduct and the view kernels all
  dispatch over every cell or face. Dispatch count does not grow with K; GPU time of those phases grows about K times
  even when flats 1 and 2 are empty. Measure first (section 5); the fix is section 4, item 1.

## 1. Layout

Stack the flats vertically in one grid. Flat k is the sandbox translated up by k * stride. One `GpuMatter`, one
`Live`, one set of buffers and dispatches.

- **Rows per flat, `bny`.** One sandbox builds to 212 x 120 cells (`lib.rs:200`, MARGIN 4, 2 px cells). Pad to a
  multiple of 32 = 2^(levels - 1) for six MG levels, which is also a multiple of TILE 16 (`common.wgsl:45`):
  **bny = 128**, stride 256 px. K = 3 is 212 x 384 cells, 81k, about three times today's grid.
- **No terrain wall between flats.** Each flat's own rock floor (WALL 4 px = 2 cells, `scenes.rs:44`) plus air on
  both sides is enough, and the air is what does the work: flat k's top is at row ~116, so rows 116-127 of flat k
  and rows 0-3 of flat k + 1 (under its floor) are AIR, 16 rows. AIR is Dirichlet p = 0 in classify, so the pressure
  system is block-diagonal; extrapolation reaches 3 layers, heat conducts only between cells with capacity, and
  g2p's walk stops at the floor's solid pixels (`g2p.wgsl:17`). A wall would add nothing a floor and air do not.
- **MG alignment.** `Solver::new` builds levels by halving (nx, ny) until small (`solve.rs:99`). Today's 120 rows go
  120, 60, 30, 15, 8, 4: the odd 15 would let a 2x2 aggregate straddle two flats. Change: take the level count and
  widths from one flat (nx, bny), and each level's height as K * bny / 2^l. With bny = 128 every aggregate lies in
  one flat, and since the boundary fine cells are AIR the Galerkin coarse coupling across a flat edge is exactly
  zero at every level. The bottom solve (`mg.wgsl:128`) is weighted Jacobi on 7 x 12 cells in one workgroup: local,
  no reduction, so it stays per flat.
- **K = 1 keeps today's grid.** `bny = ny` unpadded when there is one flat; every existing hash and case is untouched.
- **Which flat a particle is in: from its position, no tag.** flat = clamp(floor(g.y / bny), 0, K - 1). A particle
  thrown off the top of flat k enters flat k + 1's under-floor air (local y < 0) and cannot pass that floor's rock,
  so the existing rule "below y = 0 leaves" made local (`pour.wgsl:66`) removes it at the tick's end. Bits 24-31 of
  the particle word are free (`taken.rs:13` packs material | seed << 16; every reader masks, `view.wgsl:160`) and
  stay in reserve for stage C crossing.

## 2. Changes, file by file

Rough sizes in lines changed. About 550 in all, half of it the viewer and the bench.

| file | change | size |
|---|---|---|
| `crates/harness/src/scenes.rs` | a scene `Flats(k)`: the sandbox's commands stamped k times at y + 256 k px; world height 256 k. The CPU `Sim` in `GpuView` is the ground record, so it holds the stacked world | 40 |
| `crates/gpu/src/lib.rs` | `Flats { k, bny }` passed to `build` (or read off the scene); validate that each flat's solid bbox sits in its rows; ny = k * bny; Params grows from 16 to 20 words with `nb`, `bny` and padding | 50 |
| `shaders/common.wgsl` | Params fields; `flat_of(gy)`; `grid_xy` clamps to the particle's own flat, [1.5, bny - 2.5] local (`common.wgsl:38`). For K = 1, flat 0 and g.y - 0 are exact, so unchanged bits | 15 |
| `crates/gpu/src/solve.rs` | levels from one flat (above); `dot2` dispatched `[K, 1]`; scalar buffer 4 * MAX_FLATS | 30 |
| `shaders/reduce.wgsl`, `cg.wgsl` | per-flat CG scalars: dot2 workgroup k sums tiles [k tpf, (k+1) tpf) into `scal[4k + slot]` (tiles are numbered row by row, so a flat's 112 tiles are contiguous); step and direction read `scal[4 flat(tile) + ..]` (`cg.wgsl:67`, `:77`); `roll` loops MAX_FLATS (`cg.wgsl:83`) | 25 |
| `shaders/pour.wgsl` | `out()`: local y >= 0 and local bounds; `pour` rejects candidates outside their flat; `leave_count` also tallies particles per flat into a small buffer, no new dispatch | 20 |
| `shaders/heat.wgsl` | `warm` acts only on particles in the tool's flat (tool[4]); `out` per flat optional | 5 |
| `crates/gpu/src/live.rs` | `Live.flat` (the one tools act on), `set_flat`; `to_world` (`live.rs:321`) inverts the selected flat's draw transform then adds k * stride; Ctl grows (section 3); `resize` (`:293`) lays out all flats | 60 |
| `live/look.rs` | look rect covers the stacked world; the view kernels need no change of shape | 10 |
| `live/tick.rs`, `live/pour.rs`, `live/edit.rs` | already go through `to_world`; `place` and `erase` clip to the selected flat's rect; body stamps likewise | 25 |
| `shaders/view.wgsl`, `draw.wgsl` | empty pixels written as a transparent code instead of the background; fs composites flats (section 3) | 50 |
| `crates/webgpu/src/lib.rs` | `create` with flats; `set_flat(i)`; `world(cx, cy)` returning world px for the viewer, since JS can no longer map a back flat's pixels itself | 40 |
| `public/viewer/viewer.js`, `prefs.js`, `tools.js` | a flat selector (keys 1-3 and a row in the menu); `at(e)` asks `view.world` on the GPU path; canvas sized for one flat plus the back flats' headroom | 50 |
| `crates/harness/examples/flatsbench.rs` | the milestone below | 150 |
| `crates/gpu/tests/` | the identity test from the bench, small | 60 |

Bodies need nothing structural: rapier on the CPU (`jp_harness::bodies::Coupling`) collides with the stacked world,
so a body placed in flat 1 lands on flat 1's floor. MAX_BODIES 256 is shared.

The working tree has uncommitted hose work in `live.rs`, `live/pour.rs`, `live/tick.rs`, `webgpu/src/lib.rs` and the
viewer. Stage A edits the same files: land that first.

## 3. Drawing

One extra cost only: a longer fragment shader. Same seven view dispatches, same single render pass.

- The view kernels already render a rect of the world (`look.rs`); make it the stacked world. Column and drops write
  a transparent code for empty and air instead of the background colour (`view.wgsl:105`, `:151`).
- `draw.wgsl` fs (`:25`) loops f = 0 .. nb - 1, front first, MAX_FLATS bounded: map the screen pixel into flat f's
  look with that flat's scale and offset, sample; the first opaque sample wins, mixed toward a fog colour by that
  flat's dimming. Nothing hit gives the sky. Front-to-back with early exit equals painting back to front for opaque
  pixels and needs no blending; spray's soft alpha can blend over the next flat later.
- Per flat in Ctl: scale, offset x, offset y, fog: 4 words x MAX_FLATS 4 = 16 words, mirrored in `live.rs`,
  `view.wgsl` and `draw.wgsl` (Ctl is 24 words now). Starting values: scale 1, 0.8, 0.64; each back flat raised so
  its floor sits behind the one in front; fog 0, 0.25, 0.45.
- Parallax: a camera x the viewer can pan; flat f shifts by cam_x * scale_f. Static camera first, the term is there.
- Back flats are drawn smaller from the same look, so they are minified, not resampled: nearest is fine at 0.8 and
  0.64; a box filter if it shimmers.

## 4. Risks

1. **Whole-grid phases cost K times.** Friction is 2.37 ms worst (sand) and 220 dispatches a substep; with
   viscosity, grid, extrapolate and view about 3.1 ms of whole-grid work per flat at the worst pour. K = 3 with the
   back flats empty: estimate 6.7 + 2 x 3.1 = 12.9 ms against 10. Fix, when it matters: run those kernels over the
   active tiles dilated by one (the solve's list already exists), which makes an empty flat cost nothing and is the
   same change stage B's settling needs. ADR 0038's tiled friction sweeps fit in the same move.
2. **Global CG scalars couple flats.** Without the per-flat scalars of section 2, alpha and beta sum all flats: still
   correct CG on the whole block system, and empty flats add exact zeros, but at fixed iterations a busy flat slows
   a quiet one's convergence. Per-flat scalars are cheap; do them in stage A.
3. **Substeps are global** (`lib.rs:391`, from the fastest particle anywhere). A fast pour in flat 2 substeps all
   three. Cost, not correctness; per-flat substeps would mean per-flat dispatch, rejected.
4. **Overfill correction** is per cell in rhs: fine. **Gravity** is one vector: fine.
5. **Sleeping** does not exist on the GPU path yet; stage B. Nothing here blocks it.
6. **Tile numbering**: contiguous per flat only because bny % 16 == 0; `build` asserts it.
7. **Hashes**: K = 1 grid unchanged. Hashes of K > 1 are new and only match themselves.
8. **Shader loops**: `friction.wgsl:77` and the view column loop run over P.ny, three times longer, still box
   bounded; the new loops are over MAX_FLATS. `crates/gpu/tests/bounded_loops.rs` covers both forms.
9. **Hangs**: 3x the cells at the same substep cap; a 3x longer GPU tick is expected, 10x is a blocker. The bench
   stops on non-finite or above-physical speeds, substeps at the cap, or a tick over 3x its K = 1 time.
10. **Metrics**: `GpuStats` max speed and the heat tally stay global; the per-flat count from `leave_count` is the
    one new reading. CPU fallback: the CPU path would run a flats scene as one tall world; the viewer refuses it
    there in stage A.

## 5. First milestone: `cargo run --release -p jp-harness --features gpu --example flatsbench`

Built like `viewbench.rs`: `Live::headless` at the budget canvas 1225 x 672, a water dam break and a sand pour, 600
ticks each. Runs:

| run | what it shows |
|---|---|
| K = 1, today's grid | the baseline |
| K = 1, bny = 128 | the cost of padding alone |
| K = 3, flats 1 and 2 empty | the whole-grid tax (risk 1), in ms |
| K = 3, the same pour in every flat | the full load |

Each prints ms a tick queued and waited, substeps, `dispatches_per_substep()` and the per-phase GPU timestamps that
`jp bench --gpu` already reads. Checks, non-zero on failure:

- **Identity.** K = 3 with flats 1 and 2 empty against K = 1 at bny = 128: flat 0's particles, read back
  (`lib.rs:475`), sorted, then hashed, bit-identical after 600 ticks. Holds because empty flats add exact zeros to every
  dot, every atomic is integer and the coarse levels never couple across a flat edge.
- **Dispatch count** equal for all four runs.
- **Translation.** K = 3 with the same pour: per-flat mass exact; centre of mass, front position and max speed per
  flat within 1 percent of flat 0's over the first 2 s. Not bits: flat 2 sits 7.7 m up and its float positions round
  differently, and chaos grows the difference.
- **Safety** as risk 9.

Then the viewer: three flats, a tool row, pour into flat 1 and watch it settle behind the front; a filmstrip of the
look for Robin before tuning scale and fog.

## 6. Rejected

- **Side by side in x.** Works, but nx triples, every dispatch over rows and the column loops get wider, and the
  look rect would need slicing. No gain over stacking.
- **A flat index per cell, flats sharing x, y.** Every stencil, scatter and gather would skip other layers. Touches
  every kernel; the stacked grid gets the same separation from air for free.
- **K `GpuMatter`s.** Clean isolation, but three times the dispatches: about 5500 a frame at the worst pour against
  2200.
- **Heightfield layers** (shallow water and a heap on a coarse grid). The ADR keeps it as the fallback; not the same
  sandbox behind the front.
- **Coarser pixels behind.** A second pixel size means a second solver configuration; the draw transform already
  makes back flats look coarser.
