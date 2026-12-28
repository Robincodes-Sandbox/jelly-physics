# Design gate: Jelly Physics public page 1

Decision: HOLD

Evidence
- The first press pours at every size with nothing to close first -> first act met.
- Size, material, erase, undo and scenes each take one tap; targets are 44 px or more -> loop and touch lines met.
- Press to pour is 24 to 73 ms whenever frames ran at 9 ms; slower readings (`first-press.txt`) all fell in frame stalls
  of 80 ms or more on a busy machine, with and without the opening pour -> under 100 ms met, to repeat when quiet.
- Frame times match the live page on the same scene (`shots/1-front/frames-and-checks.txt`) -> performance met.
- The toy has 80 to 85 percent of the screen, but 76 with a phone on its side -> misses the density line there.
- No person and no real phone or tablet has used it -> the personas' "unaided" is a judgement.

Required before PASS
1. Open it on a real phone, upright and on its side -- verify with walkthrough steps 1 to 5.
2. Decide the 76 percent: 44 px targets in two columns cost the width -- change the contract or the layout.
3. pixel-game-4#510, old smoke over a new scene -- verify with spark on wood, then Clear.

Keep
- The wedge (one stroke for every change in the size trial), the opening pour, one-tap Clear with Undo.
