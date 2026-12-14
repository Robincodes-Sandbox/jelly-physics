# FIX-F3: from the independent check of F3 (9363eb37)

Credit: walk 48.5 to 114 px/s, a full jump of 0.68 s with the apex hang down from 19 ticks to 3, a fall cap of 360 px/s, step-up 24/24, downhill 0 airborne frames, corner nudge, pit exit, monotonic fall damage and facing. Each was measured independently at 0.0375 and fails on base data. Nothing was removed to pass a check. This is good work.

Fix alongside the camera:
1. **Tap jump at a human press length.** Only a 1-tick press gives 46%. A 5-tick (80 ms) press gives 39.4 px, 65% of full, which is the regression the brief named. Make the 40-50% hold for 3 to 6 tick presses (cut the jump on release with a minimum-height floor), and measure at 1, 3, 5 and 8 ticks.
2. **Don't let the vault stand in for the tap.** vault() (motion.rs:98) adds about 28 px, so cube reach comes from the mantle, not the tap. Keep the mantle, but report tap reach with and without it, and prove the gelatin and cube routes with a held jump too.
3. **Sand wading.** Wading speed is about 46 px/s, 40% of walking, and the check uses an absolute 110 px threshold, so it catches neither the heap nor a slowdown. Pick a target (I suggest 60 to 75% of walk on flat sand), check it as a speed, and film it.
4. **Checks that can't fail:**
   - The dive half of item 13 passes on base (vy -1.85 base, -1.72 F3). Assert the difference between pressing S and not pressing it, and make the dive clearly faster than sinking.
   - The dust for item 15 comes from the fight data. Use the fall fixture, and add a landing sound or squash, since dust alone is thin.
   - Item 21's scale check (>= 2, which passes on S2) doesn't constrain shrinkage.
5. **Phone room width.** At 390x844 there's about 28 px of dead strip each side, and the hose adds a second toolbar row that shrinks the sprite to 74 px. Use the width, and fit the hose controls without a second row, so the sprite stays at 80 px or more in both states.
6. **Receipt:** put items 5-9 in the receipt's `items` map like the others.
