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

## Contacts through a body's internal faces: tried and dropped (fix 3)

A body's contact shape is rectangles cut along its pixel rows. Once two bodies overlap by more than half a pixel, the
shortest way out of a one pixel slab is into the next slab of the same body, so the solver can hold an overlap instead
of undoing it. Dropping those contacts was tried with three ways of cutting the shape, 8 throws each, dry:

| 120 shapes | pixels inside another body, sum | at rest |
|---|---|---|
| sticks, now | 522 | 7/8 by 6.9 s |
| sticks, thick overlapping pieces, one owner a spot | 206 | 2/8 |
| sticks, thick overlapping pieces, no owner | 197 | 6/8 by 10.1 s |
| sticks, today's rectangles, internal contacts dropped | 353 | 7/8 by 7.5 s |
| drawn shapes, now | 138 | 8/8 by 4.0 s |
| drawn shapes, today's rectangles, internal contacts dropped | 20 | 8/8 by 6.5 s |
| notched boxes, now | 592 | 8/8 by 2.8 s |
| notched boxes, today's rectangles, internal contacts dropped | 493 | 3/8 |

The thick pieces are most of what kept sticks awake: with the contacts left alone they still rest in only 4 of 8.
Today's rectangles with the contacts dropped are the best form, but notched boxes then stop coming to rest. It also
costs 5 % more instructions for sticks, 31 % for drawn shapes and 56 % for square boxes (pile). Not kept: a body that
never settles is worse than a small overlap.

## Bodies lost from big piles: they go over the wall

The rigid bench stacks its rows far above the box: at 240 shapes the highest starts at 692 to 1,266 px, over a box
224 px tall. Traced over 8 throws, 16 sticks and 1 drawn shape left the box above the wall's top and 16 and 1 were
lost; of the mixed boxes 11 went over and 10 were lost. None left through a wall. Losing them is right: what leaves
the box falls out of the world.

## Resting bodies cost less (fix 5)

The speed limit after each rigid step took every body mutably, sleepers included, and rapier works through every body
taken that way again in its next step. It now reads first and takes a body only when it is over the limit. Looking a
body up by id no longer reads every other body's state on the way. Motion is identical, digit for digit, in the
recorded series of 240 drawn shapes (30 s) and 120 sticks (12 s). Instructions for the whole run:

| dry run | before | speed limit fixed |
|---|---|---|
| 40 drawn shapes, 30 s | 0.434 G | 0.390 G |
| 240 drawn shapes, 30 s | 3.347 G | 3.079 G |
| 240 boxes, 30 s | 1.311 G | 1.082 G |

The lookup's own gain is on the coupled path (several lookups a body each tick) and is not in these numbers.

## A softer contact spring: tried and dropped

`contact_hz` 90 in place of 120, 100 throws of 120 shapes each, 12 s:

| layout | at rest, 120 Hz | at rest, 90 Hz | energy gained, 120 | 90 | pixels inside, 120 | 90 |
|---|---|---|---|---|---|---|
| sticks | 95 | 98 | 3.44 % | 2.47 % | 574 | 530 |
| steel slabs on 1 px lines | 90 | 98 | 0.17 % | 0.09 % | 1,509 | 2,065 |
| heavy on light | 100 | 100 | 0.31 % | 0.18 % | 9 | 51 |
| drawn shapes | 99 | 100 | 0.04 % | 0.01 % | 136 | 128 |
| notched boxes | 100 | 100 | 0.33 % | 0.18 % | 599 | 560 |

Not kept. Piles settle a little more often, but a stack of twenty boxes sinks 0.54 px at box 7 and fails its test,
the test of a late move along the floor fails, heavy blocks sink further into light ones, and the tank drives
differently. Most throws that are awake at 12 s do settle: given 40 s, 49 of 50 (sticks) and 48 of 50 (slabs) rest
at 120 Hz.

## Edge cases: tiny, thin and heavy on thin

New layouts for `jp bench rigid`: `tiny` (1 to 3 px), `thin` (1 px lines), `slab` (30 by 20 px steel on 1 px wood
lines). Tiny and thin shapes all come to rest at 20 to 240 shapes with none lost. Slabs do not do so well: lines end up
inside the steel and stay there, up to 18 px deep (#520).

Three more layouts, 20, 60 and 120 shapes, ten throws of 12 seconds each, on the CPU:

- `nested` (shapes drawn over one another): all at rest within 5.4 s, none lost, top speed 7.9 m/s.
- `embedded` (drawn half inside the walls and floor): finite throughout, top speed 16.9 m/s, but only 9, 2 and 4 throws
  in ten at rest after 12 s, and 13 shapes lost at 120. With 60 shapes, 6 in ten rest by 40 s: one shape creeps at under
  0.02 m/s (#522). The page cuts a drawn shape out of what is already there, so a visitor gets this only by painting
  fixed ground over a loose shape.
- `thrown` (every shape started at 18 m/s in its own direction): all at rest within 6.1 s and finite. 29, 83 and 278
  shapes left the box, presumably over the open top; that was not traced shape by shape. Its energy gain figure means
  nothing, since the throw itself arrives in the first step.

## Shapes afloat cost the processor less (fix 6)

A shape in water never sleeps, so every tick each one is drawn into the solver's grid again and the faces that push it
are found again. That was most of the processor's share of a tick with many shapes afloat. The same work is now done
with less searching: a row of a turned shape visits only the pixels that can lie in it, a cell with none of the shape's
pixels is passed over at once, and the faces are gathered in a list instead of a tree and a hash table.

The results are the same to the bit: old and new ran side by side for 360 ticks each of six layouts in water (200 drawn
shapes, 120 sticks, 120 thin, 60 slabs, 120 tiny, a pile of 60), comparing every entry and every span and checking that
no pixel of a shape is skipped. The processor carries out 4 to 5 percent fewer instructions over a whole run, in all four
pairs. In milliseconds nothing shows above the noise (see the measurements), so claim no speed for it.

## Friction only where there are grains: tried and dropped (fix 4)

A few grains buy the whole friction pass over the whole box, so the idea was to hand the graphics chip only the cells
with grains in them. It gains nothing: cutting the pass to 256 threads changes the middle tick by 2 percent at most (ratios 0.98 to 1.02).
Leaving the sweeps out altogether takes about a quarter off a tick (1.7 to 2 ms). So the cost is the 440 separate passes
a tick, one after another, and not how many cells each covers. Fewer sweeps would be faster but let slopes slump (see
"Fewer friction sweeps"), so the full version keeps its 55. What did help is fix 2: no sweeps at all once the last grain
has gone.

## Undo in mid flight ran too few steps (fix 7)

Undo forgot how fast the world it brought back was moving. The next tick was then sized for matter at rest. Water at
72 m/s ran 2 steps where it needed 10, for one tick, or for as long as the first reading took to come back. The speed
now comes from the restored particles themselves, and that tick runs 10. Visible only when undoing into a blast or a
hard splash. Test: `undo_into_fast_matter_steps_finely_from_the_first_tick` in `gpu_edges.rs`, which fails without it.

## Edge cases in motion

On the engine (`crates/harness/tests/gpu_edges.rs`): a full particle store takes no more and keeps what it has, and
Clear in mid flight leaves nothing.

Where splashed water goes, 6,000 particles thrown at the floor and followed to rest, every loss put to a cause:

| thrown at | left | off a side, over the wall | off the bottom, outside the wall | in the box | bad numbers | store full | spread out of the plane |
|---|---|---|---|---|---|---|---|
| 4 m/s | 5,978 | 14 | 8 | 0 | 0 | 0 | 0 |
| 30 m/s | 5,045 | 953 | 2 | 0 | 0 | 0 | 0 |

So water leaves only by flying over the 224 pixel walls. None vanishes inside, and the speed limit and the merge of
particles take none. The box has no lid, so this is as built.

Left alone for 106 seconds, water, sand and the two side by side keep their mass to a hundredth of a pixel in 21,840 and
come to rest. Beside sand the count of water particles drops (16,747 to 16,253) while the mass doesn't: the sand drinks it.

In the browser (`tools/edge-trial.mjs`, on the page itself, water alone and sand alone): four window sizes in a row
while matter flies, a hidden tab for 3 s, the processor slowed 6 times, four pours each undone at once, Clear and its
Undo, 5 s alone. Time ran at full rate after each one (1.00 to 1.02 s a second), no errors, and settled matter kept its
count. The slowed processor doesn't slow the graphics chip, so this isn't a slow phone.

Two things that look like loss and aren't: a fresh pour spreads out of the plane for its first seconds (ADR 0140), and
sand soaks water up (#516).

Left as it is: the step count follows a reading of the fastest particle that arrives after the tick it describes. With
no wait at all between ticks a hard splash (30 m/s) stayed at 2 steps where 10 were asked for. Everything stayed finite
and out of the walls, and it settled at the same speeds.

### Water poured into a drawn cup (#525)

Counted every 0.1 s on the page, sideways phone size, water held for 2.5 s over a cup and left 6 s
(`node tools/cup-trial.mjs`, behind the GPU lock):

| cup | in the cup at rest | left by the open front and back (ADR 0140) | together, from the end of the pour to rest | bad numbers | over the walls |
|---|---|---|---|---|---|
| Falls | 391 | 389 | 780, never changing | 0 | 0 |
| Stays put | 397 | 395 | 792, never changing | 0 | 0 |

So nothing is lost: poured water spreads out of the plane by design, up to half of it, a moment after it settles. A visitor
sees the level sink a little just after letting go. Whether a cup should keep all of it is a matter of taste, so it stays.

### Left alone, and paused

- Sand, water and both left for 106 s of play: mass exact (8,400, 13,440 and 21,840 px), and at rest. Beside sand the
  water count falls as the sand drinks it; the mass doesn't.
- Paused in mid pour for 4 s: time and count stand still, and play carries on from there. Left alone for 60 s in the
  browser: nothing changes. One earlier run showed a fresh scene after the minute, because a new build landed during it
  and the page reloads onto a new build by itself.

## Fast rigid impacts

`crates/harness/tests/body_impacts.rs`: specks, one pixel lines, boxes up to 40 px, each at the 18 m/s limit from twelve
starting offsets. None of 336 got its centre into a wall, the floor or a corner, and none of 84 passed a one pixel line at
rest. Head on, 16 of 84 passed through each other (57 before fix 1): the look-ahead covered 14 m/s, not the limit. At 21 px
none do (fix 8, ADR 0170), and the pile bench is otherwise unchanged.

## No more bodies than can be drawn (fix 9, #519)

The graphics side takes 256 bodies. Placing and drawing stop there, but a body splitting and ground cut loose did not
ask, so the pieces past 256 moved unseen and matter went through them. Both now ask first. A body whose pieces have no
room stays whole, wear that leaves one piece still works, and ground with no room stays up until a later cut beside it.
Tests in `crates/bodies/src/edit_tests.rs` and `crates/sim/tests/hold.rs`. Seen only in a box with 256 shapes in it.

## Fewer friction sweeps, tried for the phone figures

Not changed in the repository. Sixteen GPU cases, one run each, against the current 55 sweeps:

| change | what differs |
|---|---|
| 28 sweeps | a poured gravel slope stands at 31.2 degrees, was 33.1 (the band starts at 33) |
| 14 sweeps | the same (31.7), and a flour heap doesn't fall fully asleep |
| pressure iterations 5, was 8 | nothing |
| viscosity sweeps 8, was 16 (thick liquids and soil only) | nothing |

One run each says nothing about spread, and these scenes are small. Taller heaps need more sweeps.

## Working notes

- The late push that moved a resting body into the floor (ADR 0042) is fixed; its test passes before and after.
- Case suite before and after both fixes: no expectation newly fails except `flats/block-in-air-look`'s, which pass
  and fail from run to run on the same build (#517).
- GPU cases, one run each of old and new: 141 of 145 compared, 73 with fixes 1 and 2 and 68 with every fix in. No
  expectation newly fails; one that failed passes (`phase/sand-melts-to-glass`, 0.253 kg of glass, now 0.270, band 0.26 to
  0.29; one run each, so it may be chance). Four take longer than the time limit; over their first 40 s
  the same expectations fail in old and new.
- `flats/mixed-pours` was a wrong count, see above (#516).

## A drawing case that passes and fails at random (#517)

`flats/block-in-air-look` counts lines hanging from a block in the picture. On one build it reads 1 to 9 of 60 columns from
run to run. The matter is the same, so the fault is in the picture and not in the physics. A late readback is ruled out.
The likely cause, not proven: which grain gives a pixel its tag is decided by its place in the store, and the sort on the
graphics chip doesn't promise the same order twice. It needs several flats, which the page never uses, so it stays open and
unfixed. Read that case's failure as this one before suspecting a change.
