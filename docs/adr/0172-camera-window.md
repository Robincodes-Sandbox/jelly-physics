# 0172 · Platform camera and world layout

17 December · #496, #497

At 1317713d a repeated same-height jump moves the camera centre through 40.46 pixels and zoom through 0.168. A direction reversal produces 7.78 px/tick³ of horizontal jerk. The camera has no aim, blast or point-of-interest response.

Use a horizontal camera window, a grounded vertical anchor and a threshold for breaking out into falling follow. Put the resting feet below centre to fit a full jump. Solve critically damped springs analytically per fixed tick on independent axes. Ease intent before combining travel, aim and capped landmark attraction. Widen with speed and measured headroom, retain a decaying blast impulse, then return to resting scale. Bounds and sprite visibility are invariants. The bounds toggle controls early edge easing. Keep shake on the presentation layer. A canonical view without user preferences makes regional policy independent of screen shape and presentation quality.

Compare identical trajectories with grouped 30/60/144 Hz paints. Record the two axes, zoom, finite differences and settling. Repeat on the actual keyboard route and in portrait. Keep every tuning parameter with the movement controls.

Generate a coarse graph of chambers, shafts and shortcuts before adding detail. Protect the critical corridor and a return path from noise. Test clearance with the player mask and measured jump envelope, then replay traversal in the game. Layer depth-dependent material, seeded noise, authored pockets and failing structures on the graph. Scan support connectivity after damage, releasing isolated fragments only through budget admission. Use compact geometry and route checks over a larger seed set and a separate smaller set of full GPU replays.

## CPU backport

Presentation and game policy only. No solver change.
