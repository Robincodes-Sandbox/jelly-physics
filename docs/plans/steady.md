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

**Not measured.** Any time in milliseconds. Memory pressure has been 2 all day and the GPU busy, so everything above is
counts, instructions and positions. Timing needs a quiet spell.

## Working notes

- The late push that moved a resting body into the floor (ADR 0042) is fixed; its test passes before and after.
- Case suite before and after fix 1: 47 WRONG before, 45 after. The ones that changed are timing bands and
  `flats/block-in-air-look`, which passes and fails from run to run on the same build, with and without the fix.
- `flats/mixed-pours` loses about 500 px of matter over two seconds on the build I started from. Three flats, water,
  honey and lava each exact, so it is one of the island's own materials. It last passed at 6204fe75.
