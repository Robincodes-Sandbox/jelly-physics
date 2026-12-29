# 0170 Contacts are looked for along a body's motion

2026-12-29, steady, #515. Amends 0017: how far ahead a contact is looked for.

## Problem

Contacts are found once a tick and 0.08 px ahead of a face. A body at 6 m/s moves 6.7 px in a tick, so a falling body
was already inside the one below by the time their contact was found. A box recovers, because its shortest way out is
through its own face. A drawn or notched body does not: its contact shape is slabs a pixel thick, and once it is more
than half a pixel in, the shortest way out of a slab is through its flat side into the next slab of the same body. The
solver then holds the two bodies inside each other and they come to rest like that.

## Decision

Every body looks `contact_ahead_px` = 21 px along its own motion (rapier's `soft_ccd_prediction`). That is a tick at
18 m/s, the sandbox's limit on a body's rim speed (20 px), and a little for the fall within the tick. The contact
is found while the faces are still apart and the body stops at the face.

It was 16 px at first (a tick at 14 m/s). Rapier never sweeps one fast body against another, so two small ones
meeting head on at the limit could step over each other: 57 of 84 throws with no look-ahead, 16 with 16 px, none with
21. The pile figures below are the same at 16 and 21 but for one: 120 slabs, 1638 to 1668 px.

## Checks

`jp bench rigid`, eight seconds, mean of six throws, dry. Pixels of one body inside another at the end:

| layout | 40 bodies before | after | 120 before | after |
|---|---|---|---|---|
| boxes | 0 | 0 | 0 | 0 |
| notched boxes | 198 | 22 | 1130 | 584 |
| drawn shapes | 272 | 8 | 1279 | 125 |
| sticks | 354 | 101 | 1238 | 602 |

Drawn shapes gained up to 0.67 percent energy before and none after. Everything still comes to rest. Instructions for
the whole bench 38.7 G before, 38.1 G after. The same runs in water: drawn 193 to 24 and 1312 to 95 px. In sand:
96 to 6 and 1076 to 80 px.

Tests: `ragged_boxes_that_fall_together_do_not_end_inside_each_other`; `crates/harness/tests/body_impacts.rs`, seven
sizes at 18 m/s into walls, floor, corner, a one pixel line at rest and each other.

## What is left

A pile of 120 still pushes slabs into each other under load, which this does not address. Thicker contact pieces with
the internal faces dropped take it to near zero, but sticks then never come to rest; held back, see
`docs/plans/steady.md`.

## What a visitor sees

Drawn and broken shapes pile on each other instead of sinking into each other. Small pieces flung at each other bounce
instead of passing through.

## CPU backport

None needed: one rigid solver serves both paths.
