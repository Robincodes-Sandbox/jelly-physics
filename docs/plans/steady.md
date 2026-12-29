# Stability and speed, from 29 December 2026 (#515, branch `steady`)

## First report, 29 December

**What gets unstable, and when.** Not the solver: 120 bodies of any kind stayed finite, came to rest, and gained under
5 percent energy. What breaks is drawn, notched and thin shapes ending inside each other, from about 20 bodies, and
growing with the count. At 120 drawn shapes 1,279 pixels were shared. Plain boxes never do it.

**Why.** Contacts were looked for once a tick and a fraction of a pixel ahead, while a falling body moves about seven
pixels in a tick. An uneven shape is made of slabs one pixel thick, so once it is a pixel in, the solver holds it there.

**What makes mixing slow.** Not the number of materials. Two thin liquids cost the same as four, and the substeps stay
at 2. The kind of material sets the cost: water takes 543 GPU dispatches a substep, honey or another thick liquid
580, sand or any grain 773, all three 810. One grain of sand buys the whole friction pass over the whole box. The pass
also kept running after the sand had gone.

**Fixes, in order.**
1. Look for contacts ahead. Done: drawn shapes 1,279 to 125 shared pixels at 120 bodies, 272 to 8 at 40, no more work.
2. Stop friction and viscosity when their matter has gone. Done: 773 to 543 dispatches. It also found that rock set
   from lava had no friction in a box without sand; it has now.
3. Thicker contact pieces for uneven shapes: near zero overlap, but sticks do not come to rest yet. In work.
4. Friction only where there are grains.
5. Edge cases, a ticket each.

**Timed since** (`docs/measurements/2026-12-29-steady.md`): water whose sand has gone 5.1 to 4.2 ms a tick; 120 drawn
shapes 0.34 to 0.14 ms dry and 1.5 to 1.2 ms in water at the middle tick. Water, sand and honey together 7.3 ms
against 3.3 for water alone.

**What a visitor sees differently.** Drawn and broken shapes pile on each other instead of sinking into each other.
Rock that sets from lava piles up in a box that never had sand (a bug fix).

## Matter lost in mixed pours (#516): the count was wrong, not the matter

Nothing was lost. The case's total added up particles only, and water that soaks into the island's soil stops being
particles: it is held in the grains' pores. The water series counted the pores and stayed exact; the total did not,
and read 454 to 504 px low as the soil drank. The case last passed before soil on these flats held water; 9929ccb1 (5 November 2026) taught
only the water count about pores, not the total. No bisect was needed: with the case split by material, water with its pores
(1.010e5), soil (98,952), honey (9,600) and lava (9,600) are each constant. The count now takes the pores in, with a
test, and the case passes with a span of 0. No simulation code changed.

Real, and left: with several flats, four front grains that cross become one grain behind (or the other way), which
keeps one grain's pore water instead of the four's together. `flats/cross-sink-mid` drifts by up to 5 px in 57,110.
Only `?flats=3` has a crossing, so the default sandbox can't meet it. `flats/cross-hose-wall` loses spray over the box's
top, as its own notes say.

## Working notes

- The late push that moved a resting body into the floor (ADR 0042) is fixed; its test passes before and after.
- Case suite before and after both fixes: no expectation newly fails except `flats/block-in-air-look`'s, which pass
  and fail from run to run on the same build (#517).
- `flats/mixed-pours` loses about 500 px of matter over two seconds on the build I started from. Three flats, water,
  honey and lava each exact, so it is one of the island's own materials. It last passed at 6204fe7 (with uncommitted changes).
