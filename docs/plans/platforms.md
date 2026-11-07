# Platforms: a platformer start, and ground that drops when its hold is cut

Robin, 2026-11-06: "improve how we present the world, build e.g. an initial 'platformer' style layout with floating
platforms for now made out of material but initially fixed in place. when material is damaged some of it drops
down". Ticket pixel-game-4#224. Branch `platforms` (worktree `~/Projects/pixel-game-4-platforms`), from master 46dd0b2.
BRIEF 5.8 (union-find over solid pixels rooted at anchors, recomputed locally).

## The anchor rule

Fixed ground is a root or held. `FLAG_ANCHORED` alone is a root, as every `Fill` has always made; `FLAG_HELD`
(`jp_world::FLAG_HELD`, 4) on top marks ground that stays only while a chain of fixed ground joins it to a root.
So every world built before this keeps its ground exactly where it was: nothing in it is held.

The layout marks what is held: a platform is held but for its anchor spans (two by default, about a quarter in from
each end, the full thickness), the ground is held and rests on the sandbox's own floor and walls, which are roots.
Why not "the platform's laid-out pixels are anchored": every pixel of a platform is laid out, so nothing would fall.
Anchor spans read as the hidden piers a platform floats on: an edge hit beyond the outer pier drops the end, a blast
between the piers leaves both halves, two cuts round a span with no pier in it drop the span.

Hold is directed: it passes from a pixel to the one above it always, and sideways or down only when neither pixel
`loosens` (a new material key, on packed sand, packed soil, sod and packed gravel). Packed sand rests on what is
under it and hangs from nothing: sand left over a hole, and rock hung under sand, have lost their hold.

## How it works

- `jp_sim::Sim::detach(&[PixelRect]) -> Detached` (`crates/sim/src/hold.rs`), after edits that took ground away. It
  searches from the fixed ground beside each cut back along hold for a root; the first root or held pixel ends the
  search and the path found is marked held, so the next search stops sooner. A search that runs out has found a whole
  piece with no root: it falls, and the ground it held is searched next. `settings.toml [hold] search_max_px` caps
  one search (65,536; undecided ground stays, a game choice).
- What falls: each joined run of solid that does not loosen becomes a body (`jp-bodies`, the mask keeps the pixels'
  seeds, so it looks as it did); under `body_min_px` (6) it goes as its debris. What loosens comes back as one grain of
  its debris per pixel, at rest, for the caller's solver to place (`Detached::loose`).
- `Sim::hold(rect)` marks fixed ground held.
- The ledger: pixels are exact (ground = ground left + cut + body pixels + grains). A body is its pixels' rho s^3
  (`Mask::mass`). A loosened grain is ADR 0064's debris convention: a pixel for a pixel at the grain's own density.

## Steps

1. Hold flag, `loosens`, `[hold]` settings, `Sim::detach`, native tests (`crates/sim/tests/hold.rs`).
2. The layout: `data/layouts/platforms.toml` in metres, rasterised by jp-scene, fitted to the sandbox.
3. The GPU shell: `GpuView::layout`, and detach after every cut (`break_cell`, `erase`), once a tick.
4. The start: `platforms` in starts.js, `?start=` in the viewer.
5. Presentation: platform edges and depth.
6. Gate, build-web, publish /b/platforms/, recordings and series in ~/Movies/jelly-platforms/.

## Done

- Step 1: 9 native tests in `crates/sim/tests/hold.rs` (severing, both halves, the ledger across a fall, loosening
  sand, rock hung under sand, an unheld world unchanged, the search cap).
- Step 2: `data/layouts/platforms.toml` (60 by 33 m: two ledges, a chasm, soil, concrete, sand, wood, a pool and a
  brick bridge between two piers), `jp_scene::layout::{lay, apply}`; 6 tests in `crates/scene/tests/layout.rs` (the
  same pixels at 1.5 and 15 cm, nothing falls uncut, an edge hit, the bridge, sand pouring, the ledge undercut).

- Step 3: `GpuView::layout` and `detach_cut` (`crates/webgpu/src/platforms.rs`): a crater's broken cells and the
  eraser's rectangles queue as cuts (`Sensed::cut`), detached once a tick before the bodies step; bodies go through the
  coupling, grains are placed at rest; `GpuView::hold_ledger` for probes. The CPU shell lays the layout as fills.
- Step 4: `platforms` in `public/viewer/starts.js`, `?start=platforms`.
- Step 5, presentation, built: laid ground (`FLAG_LAID`) drawn with its edges (`jp_scene::look`): a darker rim on the
  unlit faces, a darker underside two rows deep, a lighter top row, anchor spans a shade darker; one look test.
- Found while filming: the GPU's terrain breaks in 2 by 2 cells, and a crater left a skin a pixel thick under a platform
  laid from an odd row, so nothing ever fell. A game choice: the layout lays every edge on a whole cell
  (`layout.rs CELL_PX`). The concrete platform runs to 35 m, its outer anchor 27..28.5 m, so a rocket's crater (about
  12 px each way at 1.5 cm) leaves an end to drop.
- Step 6, evidence in ~/Movies/jelly-platforms/ (`tools/platforms-film.mjs`, 10 Hz asked, mp4, csv and summary each):
  - edge: a rocket down onto the concrete's end at 30.5 m. One body, 168 px, 1.3608 kg, at 0.7 s; its mass the same
    at every sample while it falls into the chasm.
  - bridge: a launcher grenade at 28.5 m cuts the brick through and nothing falls (both halves reach a pier); a second
    at 33.5 m drops the span between, one body of 88 px, 0.5643 kg, at 5.9 s.
  - sand: the eraser through the rock under the sand platform's end: one body of rock, 160 px, 1.404 kg, and 144 grains
    of sand, 0.8262 kg as packed sand; fell = body + grains to 1e-9 kg at every sample.
  - Frames: median 8.3 ms (p10 8.2, p90 9.3) in all three, noisy; single frames to 225 ms come and go before any
    detach too, so they are the capture's, not the hold's. A detach natively: median 0.024 ms (21 runs, max 0.12) for
    the concrete edge cut.
  - Red specks on surfaces after a rocket burst are not the hold's (no brick broken, none in the eraser film); not
    looked into.

## Merged with train (7 Nov, through shapes)
- In shapes, merged with train at 0d00e29c; hold.rs and layout tests green in the gate (318 passed).
- Films rerun (`tools/platforms-film.mjs`, output in /tmp/shapes-checks while it lasts). Train renamed the rocket
  `rpg` and steps the guns only while something is driven or flying, so the tool now fires the rpg and marks the shot
  as in flight (a218f43d). The ledger holds exactly in every run:
  - sand (eraser), x2.5: one rock body 160 px, 21.94 kg, and 144 grains, 12.91 kg; the same pixels as before (k^3).
  - edge, x1: train's rpg is real size (#243) and goes through the concrete to burst in the packed sand floor: 5
    detaches, 148 px of packed sand fell as grains (0.8491 kg = 148 x 1700 x 0.015^3), no body from the platform.
  - bridge, x1: the launcher now fuses from first touch and bounces on brick: one body of 16 px, 0.1026 kg, its mass
    unchanged while it falls (was 88 px with the contact-fused launcher).
  - edge and bridge at x2.5 (the viewer's default now): nothing breaks. The rpg and launcher break 0 cells at x2.5 on
    train's own tankfield as well (x1: 16), so it is the real-size weapons at 3.75 cm, not the hold.
- Open, for Robin: at the default scale no weapon on the Weapons tool cuts a platform. Either platforms want weaker
  ground, a scaled weapon, or the films want a heavier charge; a game call.

## Presentation not built

- Parallax: the backdrop's layers moving at their depths with the camera.
- Shadows the platforms cast on the backdrop.
- Edges that crumble: a broken edge drawn rougher than a laid one.
- The detach grid windowed round the cuts (now the world's whole box, 0.84 MB at the sandbox's size).

## Next (not this branch)

- The cantilever stress check (BRIEF 5.8's second half): a long held span on one small root should break at the root.
- The CPU tick does not detach (frozen path, docs/backport.md).
- Sand that a cut leaves standing at more than its angle of repose stays as ground until it is cut again.
