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

## Next (not this branch)

- The cantilever stress check (BRIEF 5.8's second half): a long held span on one small root should break at the root.
- The CPU tick does not detach (frozen path, docs/backport.md).
- Sand that a cut leaves standing at more than its angle of repose stays as ground until it is cut again.
