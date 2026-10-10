# 0059 Flats cases: the 3D look and its layers judged from data, every defect a small world

Status: accepted, 2026-10-09.

## Context

Robin (2026-10-09), on the Hinterland look (ADR 0050): "upgrade your test harness to pick up on all aspects of this
new setup, including the different layers and how they interact and the visual issues which are arising. Basically,
ensure that you can identify and fix all the things that are going wrong." Then: "ensure you can set up plenty of
small scale demos that replicate any issue you find and isolate fixes."

Until now the flats were checked by one-off examples (`flatsprobe`, `flatscross`, `flatsdrop`, `flatsbench`) and by
looking at strips. A pale bar in the front's water, a sea ending in a hard vertical edge, lava standing in a flat it
was never poured on, a crest drawn as a fin through the whole depth: each was found by eye, after the fact, and none
is guarded now. The live GPU path is not run-to-run deterministic, so frames cannot be compared pixel for pixel.

## Decision

1. **Flats cases are cases** (ADR 0018): the same data files, expectations, sweeps, history, page. A case with
   `flats = k` runs on the live GPU path (`Live::headless`) at the viewer's canvas with the 3D look on, the island
   or a bare floor in each flat, its actions aimed at a flat (`flat = n`). Small worlds: a narrow box, a few seconds,
   so a defect is isolated in seconds, not a minute of the full island.
2. **Provenance.** The look writes, beside each frame pixel, what it drew there: its kind (sky, front matter, front
   water, ground at depth, heap, sea surface, seabed through water, spray, meniscus), its depth in flats and the flat
   and column its colour came from. Read back on demand; off the hot path. Every image measure is defined on it, so
   "a bar in the water" is "a column of pixels whose kind or source differs from both neighbours over n rows", not a
   guess from colours.
3. **Measures by layer**, each one number:
   - matter per flat and material (containment: what was poured on flat 1 stays there unless it is a liquid that
     crosses), mass over all flats (exact), the level of each flat's sea and its spread at rest;
   - where a pile stands in depth (the heap slices' peak against the flat it was poured on), its slope against the
     material's;
   - the image: vertical and horizontal streaks, hard edges with no change of source behind them, holes to the
     background inside ground, opaque kinds under the front's waterline, the meniscus row against the front's
     liquid top, the depth a crest reaches, flicker of kind and colour at rest, frame-to-frame shimmer;
   - cost: view ms by pass, and the guards (vmax, non-finite, substeps at the cap) as for every case.
4. **Every defect becomes a case first.** A defect seen in a strip, a probe or by Robin gets the smallest world
   that shows it, an expectation that fails on it (WRONG, with its numbers), and only then a fix, which turns that
   case green without turning another red. The case stays as the guard.
5. **Fixes are isolated.** One defect, one change, one commit naming the case it turns green.

## Consequences

- The 3D look gains one readback buffer, written only when a case asks for it; the viewer pays nothing.
- Cases on the live path are slower than the matter-only cases and take the GPU; `jp cases flats/` runs them alone.

## The waterline under matter in the air (2026-10-10, bug 30)

`look:under water` takes the front's waterline as its first run of front water with the front's own pixels under it.
A run with anything the march drew at depth straight under it (sky, a sea, ground, a heap, a card), past the front's
drops, is matter in the air: the cut face is air there and what shows is behind it, as `surface.wgsl`'s `hung` takes
it. A wave's lip and the roof of a pocket in a breaking wave at the lava's impact read 243 to 1593 px before;
`flats/lava-lip-look` guards it.
