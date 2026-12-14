# 0144 Workshop controls

14 December 2026, #412–416. Extends 0134 and 0142. The [baseline](../controls/AUDIT.md) distinguishes input event time, simulated ticks and display intervals.

## Dry movement

A jump press is an edge. The existing held swim input also describes how long the jump button stays down. Use that level on land without changing the input or save format. A tap within one display interval still supplies the edge. Store transient state on the runner. Clear it on embedding, swimming, burial or death. A newly placed falling player starts with no recent footing.

Use a short queue before contact and a separate window after leaving the floor. Both are consumed on launch. Check the soles before movement and catch a landing at the end of a sweep too. Only a voluntary arc can be cut on release. Once released, holding again cannot restore the long arc. Dry motion uses a 114 px/s stride at Workshop scale, 1020 px/s² gravity and 342 px/s launch. There is no reduced gravity around the apex. Water and trapped states use world gravity. Keep the terminal speed sweep bounded to one cell per substep, including denser builds. Use a shorter acceleration time on firm ground than on sand and apply weaker steering when drifting. Keep the body facing travel between actions. Shorten the planted stride by five percent when pouring with a clear hose.

A tap alone rises about 28 pixels. To clear the 48 pixel gelatin cube without lengthening every tap, a released jumper steering into a shoulder-high shelf can vault once. Require material within reach, room above it and a clear swept path. This consumes the voluntary arc. The solver still checks every step. Ignore subcell fluctuations under a planted stride on granular beds. For descending rock, hold the current pose if the next animation frame would lift the supporting foot off the ground.

Track height lost since the last apex or support, clearing the measurement on immersion. A normal jump is safe. Charge longer drops by distance even at terminal velocity. Landing dust uses the last descending speed and grounded transition. A body returning a planted stride can deliver an impulse. Deduct the driven movement from the injury calculation, preserving the actual response.

If the helmet brushes stationary terrain on ascent, test sideways one cell at a time in both directions. Every intervening position at the current height and the final raised position must fit the entire mask. Charge successful shifts to a single distance allowance for that jump. When the wrist extends past a cleared helmet, try the upright pose if both positions fit. A full ceiling or moving body still makes contact. Tuning, units and tradeoffs are in data/controls.toml.

## Play feedback

Keep one scene contact separate from the fingers on movement buttons. Only the captured scene pointer can stop its own action. The editor continues to accept primary gestures. The pointer must have a scene sample before it can steer. Until then the initial aim follows the hand. Both the dry jump and swimming use the same hold gesture. Keep the controls guide behind the question mark.

An amber reticle with a dark outline stays distinct from blue water. A health drop with a flash gives a ten-tick bracket. An in-room removal gives a bracket and a separate golden burst even if the first hit was lethal. A robot leaving through the open boundary is excluded. Three different notes in the same audio context mark the action, contact and defeat. A user gesture unlocks sound.

Contact briefly suspends world time for 50 ms without accumulating catch-up ticks. A three CSS pixel pulse moves the whole view. Reduced motion removes the pulse and fixes the burst radius. Robot contact gives the player half a second of protection against additional robot contact. The solver's measured fluid contribution to robot velocity controls the damage under spray. Opening a blocking menu or the guided tour suspends the scene. See public/viewer/play-tuning.js. Test held and released cues by reading the rendered layer outside the timed interval. Replay two simultaneous touches with tools/controls/touch.mjs.

The native overlay regression (#417) compares views with the same simulated contents. Each headless capture encodes the view. Advancing a tick between modes previously compared different positions of a drop beside a wall. Keep the exact air comparison and require the entire plain picture to return unchanged.

## Verification

Run the capture, sheet, trace, report and plot commands in the audit with a phase tag. Then run `node tools/controls/check.mjs C0 C1` for the original failures and `node tools/controls/check.mjs C1 C1` for the change. These commands reproduce the historical 15 mm tests. Use `node tools/controls/check.mjs S1 FIX`, `S2 FIX` and `F3 FIX` for the shipped scale. The C0extra file supplies the roof and repeated press controls recorded on the original build. Run the complete workshop-motion check as well. It includes walking over poured banks, submerged scenes, double density and the soil jump.

## CPU backport

jp-play already owns the motion. A CPU viewer would need to deliver both the rising edge and held state each tick, and supply the same support and velocity samples as the WebGPU viewer. No new GPU dispatch or CPU solver change.

In play mode fit the complete room between a status strip and the phone movement strip. Keep one slot button visible and open the choices on demand. Display pressure and material only for the hose. The question mark opens the control guide. Both panels suspend world time. Tools returns to the original editor. Report the union of visible control rectangles clipped to the canvas, including the additional rows in the old layouts.

## Optional follow view

The overview stays the default. Open the question mark and choose Follow player for a closer view. Show full room and Tools both remove the transform. The clip is the original fitted room, so switching modes leaves the control strips and GPU backing store unchanged. Scale the shared parent of every layer. Convert the stored pointer location back to world cells each tick with the existing screen mapping.

Follow the sprite's facing even when the player is stationary. Keep the lead separate from the anchor so a turn does not consume the dead zone. A seven-pixel horizontal and sixteen-pixel vertical band absorb stride changes. Clamp the goal inside the room and ease the difference by simulation time, snapping the final fraction of a pixel to rest. A landing can finish an ease without reversing it. Reduced motion removes both the facing lead and contact shake. It keeps tracking when the player explicitly chooses the closer view.

The original and new camera replays use Chromium with both motion preferences. Record an idle turn, then restart before the moving sequence so the patrol does not reach the player during setup. Run node tools/controls/check.mjs C3before and node tools/controls/check.mjs C3 to compare measured offsets, projected pointer error, landing direction and drift. The [film](../controls/shots/C3-camera.mp4) aligns the original speed captures by their turns and jumps and plays them at half speed.

## Broad granular support

A single tall patch of grains can form under the leading boot during a stride. On a broad tread with comparable heights across both feet, interpolate between the median patch and the second highest. Keep the existing uphill projection on ramps. After stopping, backed grains directly under a fifth of the sole support the stationary pose. The two-row proximity probe alone cannot do this. The next tick still samples the actual material, so an eroded footing releases the player.

The 15 mm bank stress tests exercise the small physical sprite as well as the 37.5 mm Workshop replays. Log readback ages with every case. Three identical age histograms accompanied different travel distances in the soil test, so a late readback alone does not explain the variation. Keep the same limits for crossing distance, vertical movement, idle motion and material response.

## F4 review at 37.5 mm

A dry launch stores its takeoff height. On the first release, bound the upward speed by the speed needed to cover the remaining distance to 28 px. Half a tick of gravity compensates for integration before translation. The cut never adds speed and never moves the player directly. At six ticks the player has already risen 29.95 px. Allow a gradual continuation on later releases. A mantle can trigger once near the apex. A zero vault speed disables it for the paired replay. The full jump has no release cut on ascent.

Use the braced stride only over firm support in loose grains with the head clear. Impulses and drag still act, and both tall and cohesive faces continue to block the leading toe. On a small physical sprite the descent off a loose bank follows the same scale factor as the stride. The dry arc and Workshop scale are unchanged. Compare the 12 ticks following initial acceleration in flat sand with the dry speed. Also require a complete ascent and descent on the separate heap.

Use a stronger downstroke during immersion. Compare peak downward speed and position after 16 ticks of down input against releasing the same swim with no down input. Listen for a single low footfall and check the drawn dust in a separate dry fall from 80 px.

At creation, size the phone Workshop from the rectangle left after both control strips and safe areas. The preset adapts to the resulting 164 by 308 cells at 390 by 844 CSS pixels. Existing saves keep their dimensions. Put Tools next to the movement buttons, and show pressure over the slider in the same top row as the material. The launcher and hose labels are shorter on phones.

See [F4](../controls/F4.md) for exact replay steps, including the control build with the mantle disabled.
