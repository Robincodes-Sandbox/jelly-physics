# Design gate: Jelly Physics public page 2

Draft, 29 December 2026. Lines marked *open* wait for a GPU run.

Decision: HOLD, until the open lines are filled in

Evidence
- Desktop newcomer (Tom) poured, burned, undid and cleared without help -> first act and loop met on a desktop. Tom tried
  neither Hose nor Draw.
- Phone newcomer (Priya) failed. The page faults behind it are fixed -> phone loop *open*, for a new person.
- Sideways newcomer (Ines) made a sand mound with lava on it, undid the lava and cleared it without help, on the page
  before the opening changed -> making, undoing and clearing met sideways; Hose and Draw *open*.
- Ines found gunpowder in water did nothing and nothing said why; the page now says it is wet. The tool's note stayed
  after Clear; it goes now. The Sand mill never says it is done, because it has no end -> first *open* until run.
- Ines could not tell the opening from a demo, and Tom saw it change by itself. The sand that poured by itself is to go.
  The scene is to run, calm, its wheels loose, until the first press, water in hand, under one line: "Press and hold to
  pour water over the paddles." -> written, *open* until it has run and the next newcomer has judged it.
- Hose: reach on a desktop .18, .34 and .98 of the box at low, middle and high; it moves a blob at up to 2.4, 4.7 and
  7.9 m/s; angles come out as aimed; keeps spraying after the finger lifts -> met on desktop, phone and sideways.
- Draw: a line, an open box, a crossing and a scribble all become bodies that fall, are pushed and float; a speck is
  ignored -> met at the same three sizes. No water inside a floating shape (0 of 12,624 particles).
- The hose's dots are within 4 cells of weak and middle jets of water above the floor. Honey and lava sag, so their dots
  stop where the fall begins (written, not yet run). The steep jet at 70 percent was 10 to 16 cells out and has been
  refitted -> *open*.
- Undo and Clear cover both, at the three sizes -> met.
- All eight scene tasks played and left alone on a phone, three on a desktop. Four moved by themselves and were
  reworded -> met on a phone.
- Two long stalls no longer stop the page for good; the third asks -> met in a forced trial.
- `check.mjs` without the GPU passes at all five sizes on 24856d7f. With the GPU: *open*, after the last edit.

Gate 1's list
1. A real phone, upright and on its side: *open*. Every phone run so far is a phone-sized browser on the Mac.
2. The toy's share: 80 percent sideways, 78 on a phone upright, 72 on the smallest -> met. The contract's line for an
   upright phone is 70 percent since 29 December, for Hose and Draw.
3. #510, old smoke over a new scene: Clear and new scenes now take the smoke. Verify with spark on wood, then Clear: *open*.

Required before PASS
1. Ines plays; a new phone person plays, and sprays a drawn shape across the screen unaided.
2. The steep jet again, the GPU check at every size, the moved note and the Size handle on a sideways phone.
3. A real phone, which needs Robin's hand.

Keep
- One drag for the hose's aim and strength, and Falls or Stays put on Draw.
- One press for Clear, one for Undo.
