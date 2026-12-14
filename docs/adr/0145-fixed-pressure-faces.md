# 0145 Liquid contact at fixed pressure faces

14 December 2026, #411 and #416. Extends 0132 and 0143.

## Cause

In the seven-ring case, the shelf fills rows 68 through 72. A two by two cell spanning rows 72 and 73 is closed by the two fixed pixels in its lower row. The grid therefore has no pressure solve there. A particle moving along row 73 previously saw clear pixels and could enter that cell. Continued motion fed a pocket that could no longer spread its load. This also produced false surface highlights under the other shelf. Total water stayed constant.

## Decision

Keep exact contact with every occupied pixel. During the liquid sweep, when entering a different cell through a clear pixel, inspect the other three pixels. Reject entry if two or more belong to fixed terrain or an immovable mask. This matches the fixed-cell threshold in ground.rs using the existing pixel buffer. A particle already in an exposed row can move within the cell and leave it. Each axis of a sliding contact goes through the same test.

This makes no search for a destination and never transports a particle across a solid wall. The stamped-wall displacement step is unchanged. Grains retain their pixel sweep and moving vessel masks keep their existing contact path. There is no extra dispatch or readback. The tradeoff is up to one pixel of clearance at a fixed edge closed to pressure. The test includes a thin shelf, a pivot, a rotating eccentric load, crossing rims and two moving vessels.

## Verification

Use `FRAMES=target/overlap node tools/overlap-check.mjs URL many` for the six pictures and seven samples. The pre-stamp sample has 60,940 particles. The closed ledge is measured across all 90 cells in the exposed row. The settled tail counts every particle beyond eight per pressure cell. The image check counts bright blue pixels around the opposite shelf in the rendered image. `SETTLE=1` adds nine seconds of simulation. Keep the ordinary speed, rupture, inventory and chamber movement checks active.

The [contact sheet](../controls/shots/C4-packing-sheet.jpg) compares both runs at the same ticks. See [the detail](../controls/shots/C4-shelf.png) and [the receipt](../receipts/C4.json). The initial redistribution still has high local occupancy. This change addresses persistent crowding at fixed pressure faces. A completely replaced sealed cell with no outlet remains a different case under #368.

## CPU backport

The reference CPU solver retains its current boundary law. A matching port would reject incoming liquid at a closed fixed cell in the per-axis particle sweep, leaving motion within the original cell possible. Use the same per-pixel fixed mask threshold and replay the inventory and ledge checks.
