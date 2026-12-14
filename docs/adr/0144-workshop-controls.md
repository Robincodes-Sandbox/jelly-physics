# 0144 Workshop controls

14 December 2026, #412–416. Extends 0134 and 0142. The [baseline](../controls/AUDIT.md) distinguishes input event time, simulated ticks and display intervals.

## Dry movement

A jump press is an edge. The existing held swim input also describes how long the jump button stays down. Use that level on land without changing the input or save format. A tap within one display interval still supplies the edge. Store transient state on the runner. Clear it on embedding, swimming, burial or death. A newly placed falling player starts with no recent footing.

Use a short queue before contact and a separate window after leaving the floor. Both are consumed on launch. Check the soles before movement and catch a landing at the end of a sweep too. Only a voluntary arc gets variable gravity. Once released, holding again cannot restore the long arc. External throws and water exits keep their old response. Draw active steering from a higher acceleration budget than drift. Keep yielding beds on their previous traction curve.

If the helmet brushes stationary terrain on ascent, test sideways one cell at a time in both directions. Every intervening position at the current height and the final raised position must fit the entire mask. Charge successful shifts to a single distance allowance for that jump. A full ceiling or moving body still makes contact. Tuning, units and tradeoffs are in data/controls.toml.

## Play feedback

Keep one scene contact separate from the fingers on movement buttons. Only the captured scene pointer can stop its own action. The editor continues to accept primary gestures. The pointer must have a scene sample before it can steer. Until then the initial aim follows the hand. Both the dry jump and swimming use the same hold gesture. Keep a short hint beside the corresponding controls.

A mint reticle closes around the active point. Four warm brackets stay at a damaged robot's position for ten simulation ticks. A health drop and a flash on the same robot are both necessary. This marks damage without assigning credit to a specific player action. The visual hold does not freeze the world or change energy, action timing or audio. See public/viewer/play-tuning.js. Test held and released cues by reading the rendered layer outside the timed interval. Replay two simultaneous touches with tools/controls/touch.mjs.

The native overlay regression (#417) compares views with the same simulated contents. Each headless capture encodes the view. Advancing a tick between modes previously compared different positions of a drop beside a wall. Keep the exact air comparison and require the entire plain picture to return unchanged.

## Verification

Run the capture, sheet, trace, report and plot commands in the audit with a phase tag. Then run `node tools/controls/check.mjs C0 C1` for the original failures and `node tools/controls/check.mjs C1 C1` for the change. The C0extra file supplies the roof and repeated press controls recorded on the original build. Run the complete workshop-motion check as well. It includes walking over poured banks, submerged scenes, double density and the soil jump.

## CPU backport

jp-play already owns the motion. A CPU viewer would need to deliver both the rising edge and held state each tick, and supply the same support and velocity samples as the WebGPU viewer. No new GPU dispatch or CPU solver change.
