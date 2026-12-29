# Design gate: Jelly Physics public page 2

Draft, 29 December 2026. Lines marked *open* wait for a GPU run.

Decision: HOLD. On the GPU since `steady` was merged, in parts of two minutes at memory pressure 2: pour, hose, block crossing, drawn
shapes, dots, notes and Size sideways, the early download and the opening stills have passed. So have `check.mjs` at
all five sizes (210 of 210), smoke after Clear (#510), and Full and Light. Left: `check.mjs` once more on the final commit, and a new phone newcomer (Mo was stopped after the first look, so gives no result). Paused by Robin, 29 December. Speed is not measured since the merge. Not tried: a real phone.

Evidence
- Desktop newcomer (Tom) poured, burned, undid and cleared without help -> first act and loop met on a desktop. Tom tried
  neither Hose nor Draw.
- Phone newcomer (Priya) failed. The page faults behind it are fixed. A new one (Dev, build before the `steady` merge): "a toy where you pour sand, water, lava and so on into a tank on your phone and watch it move about". Drew a wooden block to push with the hose, undid it, drew it again, cleared it, all without help -> phone loop met, narrowly: the planned build in the third visit was never reached.
- Spraying a drawn shape across the screen unaided: Dev's block went a bit over a third of the way and stopped -> *not met* then. Merged build, recorded by script on a phone: at middle and full pressure a block 21 or 41 pixels wide reaches the far wall in 0.7 to 2.3 s, hose still or followed along; at low pressure the small one creeps halfway in 5 s and the large one stays. A newcomer doing it unaided: *open*.
- Sideways newcomer (Ines), two visits: "you pour, spray or draw stuff with your finger and watch what it does." They made a
  sand mound with lava on it, then a cup, kept the hose running and re-aimed it by dragging, undid and cleared, all
  without help -> loop met sideways, Hose and Draw too.
- Ines called the opening "clearer now" on the second visit, pressed and held first, and it worked. It runs calm: the water
  levels in about 3 s and lies still, and nothing swaps by itself -> met sideways and on a desktop.
- Gunpowder in water did nothing and nothing said why. Run on the GPU: wet, the page says "Wet gunpowder won't light. Pour
  some in a dry spot." and none burns; dry, 424 particles become 7 -> met.
- Ines's cup showed that Erase passed over a falling drawn shape. It cuts one now: the wall comes off as its own piece, and
  Undo brings the cup back whole (run at 16:31 on ae491d05) -> met. Pour now keeps the Blob in hand, and the hose's label
  matches what it sprays after Undo -> met.
- The Sand mill never says it is done, because it has no end. Left as it is, #524.
- Hose, merged build: reach .29, .34 and .98 of the box at low, middle and high on a desktop, .75, .87 and .96 on a phone; it moves a
  blob at up to 7.7 m/s; angles come out as aimed; keeps spraying after the finger lifts -> met on desktop, phone and sideways.
- Draw: a line, an open box, a crossing and a scribble all become bodies that fall, are pushed and float; a speck is
  ignored -> met at the same three sizes. No water inside a floating shape (0 of 12,624 particles).
- The hose's dots, merged build, 32 jets on a phone: within 2.2 cells of a particle above the floor, except the steep jet at 70
  percent, 1.4 on average and 6.3 at worst (it was 10 to 16). Lava shows none and honey at most three, as they sag -> met.
- Undo and Clear cover both, at the three sizes -> met.
- All eight scene tasks played and left alone on a phone, three on a desktop. Four moved by themselves and were
  reworded -> met on a phone.
- Two long stalls no longer stop the page for good; the third asks -> met in a forced trial.
- `check.mjs` without the GPU passes at all five sizes, 84 of 84, last on 18c57cfd's page scripts and engine. With the GPU on ed78aef9: 210 of 210, five sizes -> met.

Gate 1's list
1. A real phone, upright and on its side: *open*. Every phone run so far is a phone-sized browser on the Mac.
2. The toy's share: 80 percent sideways, 78 on a phone upright, 72 on the smallest -> met. The contract's line for an
   upright phone is 70 percent since 29 December, for Hose and Draw.
3. #510, old smoke over a new scene: Clear and new scenes now take the smoke. Burning oil's smoke was gone half a second after Clear and after a new scene -> met. (Wood doesn't light, #511.)

Required before PASS
1. Ines plays; a new phone person plays, and sprays a drawn shape across the screen unaided.
2. The steep jet again, the GPU check at every size, the moved note and the Size handle on a sideways phone. (All but the GPU check done.)
3. A real phone, which needs Robin's hand.

Keep
- One drag for the hose's aim and strength, and Falls or Stays put on Draw.
- One press for Clear, one for Undo.
