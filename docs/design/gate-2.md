# Design gate: Jelly Physics public page 2

Draft, 29 December 2026. Lines marked *open* wait for a GPU run.

Decision: HOLD at 18:00 on 29 December. The queued GPU run never started: memory was short nearly all the time, and it lost
the lock twice when it wasn't. Not run on the GPU since `steady` was merged: `check.mjs` at every size, the steep jet, the honey and lava
dots, spark on wood then Clear (#510), the solver's early download, how the hose and drawn shapes feel beside the earlier
figures, the opening stills. Not met: a newcomer spraying a drawn shape right across, unaided, on the merged build. Not
tried: a real phone. Ready to run: `check.mjs [url] [folder] --all`, `hose-draw-trial.mjs <folder> <size> jets`, then a new newcomer.

Evidence
- Desktop newcomer (Tom) poured, burned, undid and cleared without help -> first act and loop met on a desktop. Tom tried
  neither Hose nor Draw.
- Phone newcomer (Priya) failed. The page faults behind it are fixed. A new one (Dev, build before the `steady` merge): "a toy where you pour sand, water, lava and so on into a tank on your phone and watch it move about". Drew a wooden block to push with the hose, undid it, drew it again, cleared it, all without help -> phone loop met, narrowly: the planned build in the third visit was never reached.
- Spraying a drawn shape across the screen unaided: Dev's block went a bit over a third of the way and stopped -> *not met*, *open* on the merged build.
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
- `check.mjs` without the GPU passes at all five sizes, 84 of 84, last on 18c57cfd's page scripts and engine. With the GPU: *open*, after the last edit.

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
