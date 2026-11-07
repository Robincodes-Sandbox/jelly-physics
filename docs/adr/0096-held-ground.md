# 0096 Held ground: platforms that stay while they reach a root, and drop what a cut leaves

Status: accepted on the branch `platforms`, 2026-11-06 (ticket pixel-game-4#224). The first half of BRIEF 5.8
(connectivity rooted at anchors, recomputed locally); the cantilever stress check, its second half, is not in it.

## Context

Robin, 6 Nov: "build e.g. an initial 'platformer' style layout with floating platforms for now made out of material
but initially fixed in place. when material is damaged some of it drops down". Every `Fill` makes fixed ground
(`FLAG_ANCHORED`) that never moves, however little of it is left; a platform shot through stayed hanging in the air.

## Decision

1. **Roots and held ground.** Fixed ground is a root, or held (`jp_world::FLAG_HELD`, 4, on top of `FLAG_ANCHORED`).
   Held ground stays only while a chain of fixed ground joins it to a root. Nothing but a layout marks ground held, so
   every world built before this, the sandbox's floor and walls included, is all roots and behaves as it did.
2. **The anchor rule.** A layout (`data/layouts/*.toml`) holds all it lays but for each platform's anchor spans
   (`anchors_m`), which are roots the full thickness of the platform: the hidden piers it floats on, two to a platform,
   about a quarter in from each end. The ground runs are held and rest on the sandbox's floor and walls. So an edge hit
   beyond the outer anchor drops the end, a blast between the anchors leaves both halves, and two cuts round a span
   with no anchor in it drop the span. A bridge with no anchors of its own hangs from the piers at its ends. Rejected:
   "every laid pixel is a root" (nothing would ever fall) and "the bottom row is the root" (a platform would stand on
   nothing).
3. **Hold is directed.** It passes from a pixel to the one above always, and sideways or down only when neither pixel
   `loosens` (a material key: packed sand, packed soil, sod, packed gravel). Packed sand rests on what is under it and
   hangs from nothing: sand over a hole, and rock hung under sand, have lost their hold.
4. **Recomputed locally.** `Sim::detach(cuts)` after the edits that took ground away, once a tick on the GPU path:
   from the fixed ground beside each cut, a search back along hold for a root. The first root or held pixel it meets
   ends it and the path is marked held for the rest of that detach. A search that runs out has found a whole piece
   with no root: it falls, and the ground it held is searched next. `settings.toml [hold] search_max_px` (65,536) caps
   one search; past it the ground stays, a game choice.
5. **What falls.** A joined run of falling solid that does not loosen becomes a rigid body (jp-bodies, ADR 0041), its
   mask keeping each pixel's material and seed so it looks as it did; under `[hold] body_min_px` (6) it goes as its
   debris. What loosens comes back as one grain of its debris a pixel, at rest, placed in the solver.
6. **Mass.** Pixels are exact: ground before = ground after + cut + body pixels + grains. A body is its pixels'
   rho s^3 (`Mask::mass`), and keeps it while it falls. A loosened grain is ADR 0064's debris convention, a pixel for a
   pixel at the grain's own density; the ledger carries the ground's mass it came from (`GpuView::hold_ledger`).
7. **The look.** Laid ground (`FLAG_LAID`, 8) is drawn with its edges: a darker rim on the faces the sun from above
   does not light, its underside darker for two rows more, its top row a shade lighter, and its anchor spans a shade
   darker, so a player can see what it hangs from (`jp_scene::look`, per pixel as ADR 0015 draws). Ground that is not
   laid is drawn as before.

## Consequences

- A layout lays every edge on a whole 2 px cell of the GPU's terrain (a game choice): the terrain breaks a cell at a
  time, and a platform laid from an odd row kept a pixel's skin under every crater, holding all of it up.
- The GPU path only: the CPU path lays the layout as fills and holds nothing (docs/backport.md).
- A detach allocates a dense box over the world's chunks (9 bytes a pixel, 0.84 MB at the sandbox's 408 by 228),
  only on a tick with a cut in a world with a layout. A much bigger world wants it windowed round the cuts.
- Next: the cantilever stress check (a long held span on one small root breaks at the root); sand a cut leaves
  standing steeper than its repose stays as ground until it is cut again.
