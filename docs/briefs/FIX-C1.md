# FIX-C1

An independent measurement of the baseline (7530aab7) against C1 (2464e0c3), at 1440x900 with keyboard and mouse and at 390x844 touch. Evidence: /tmp/review/pixel-C0-baseline and /tmp/review/pixel-C1 (per-frame CSV logs, video, contact sheets, scripts).

C1 really is better on the ground: 3 frames to top speed, a 2-frame stop, a 4-frame reversal, coyote time and the jump buffer all work. But it is tuning on top of the wrong base, and the apex hang makes the floatiness worse. Check every item against C2 (d8c7c522), since some may already be done, then do the rest before C3. Each item needs a check in check.mjs that fails on 2464e0c3.

## Your audit measured the wrong game
AUDIT.md's tick file uses 15 mm cells (walk 1.151 m/s, fall cap −5.4 m/s). The shipped Workshop uses 37.5 mm cells (walk 1.82 m/s, cap 8 m/s). So "steps 1, 2, 3, 5 px pass" is false in the real game: a 3 px step stops the player dead in both builds. Re-run every C0 measurement on the shipped Workshop config, and correct AUDIT.md.

## Combat comes first (re-rank the plan: this goes ahead of the camera)
1. The hose does 0 damage (robots.rs:68). At 120 kPa it pushed a walker 180 px and a drone to the ceiling, both still at 100 HP. The main weapon can't win the fight. Give it damage, or an explicit soak-then-stun role the player can see.
2. Walkers deal 4 HP per contact on every tick: HP fell from 100 to 16 in 40 s. Give the player about 0.5 s of invulnerability after a hit, with a visible flash.
3. Robots deal damage while the tutorial is open (88 HP when it closes on the phone). Nothing may hurt the player while a tutorial or menu is open.
4. Gun hits are flat: a 75 ms flash, a few sparks, no shake, no hit stop, no sound, no death effect. Add 2 to 4 frames of hit stop, 2 to 4 px of shake on a hit, a hit sound and a death burst. Make the pistol feel like it lands (4 hits to kill, 316 ms apart).

## Scale
5. Walk is 48.6 px/s (1.35 body heights/s), so crossing the screen takes 7.9 s. The target is 100 to 140 px/s, about 3 to 4 body heights/s.
6. Gravity is 7.3 body heights/s², so a full jump hangs 62 frames, and C1's apex half-gravity made it worse. The target is a full jump of 0.6 to 0.7 s in the air. Drop the apex hang until gravity is about 2 to 3 times what it is now.
7. A tap jump is 68% of a full one, and C1's tap no longer reaches the gelatin block. That is a regression; see gel-tapjump-C0-vs-C1.png. The target is a tap at 40 to 50% of full height, while still making every jump the level needs. Show a reachability check over every gap and ledge in the Workshop at the new scale.
8. The fall cap is 213 px/s. Raise it to 350 px/s or more.
9. controls.toml says air reversal takes "about eight ticks". It takes 19. Make the file true.

## Terrain
10. Step up at least 4 px (11% of body height). Today 3 px blocks.
11. Snap to the ground going downhill: on a 1:1 slope the player is airborne 11 of 25 frames.
12. Corner correction of 4 px on a ceiling edge. Today 6 px still bonks.
13. The player can't swim out of a 35 px water pit with W held, and S (dive) does nothing.
14. A sand heap stops the walk until you jump.
15. Fall damage is inconsistent: an 80 px drop did 0, a 60 px drop did 7. Make it monotonic, and give landing some feedback (a squash, dust, a sound).

## Feel and readability
16. Moonwalking: facing follows the mouse, so running while aiming behind slides the sprite backwards. Face the direction of movement and turn the arm or weapon to the aim, or face the aim only while firing.
17. Phone: buttons are 40x34 px and weapon slots 21 px tall. Make every control at least 44 px.
18. The pause button is labelled "spc", but Space jumps. Fix the label.

Report each item with its proof in the next receipt.

## C2 addendum (independent review of d8c7c522, evidence /tmp/review/pixel-C2/)
C2 did real work: the reticle and hit brackets read clearly, and two-finger touch works in a CDP replay (run and fire, run and jump and fire, hose while running). Touch buttons are now 44x44. What remains:

19. **ADR 0144 rules out hit stop, shake and sound.** You wrote that ADR today, in 2464e0c3. It is your own scoping, not a project constraint, and it cuts out the two cheapest wins for game feel. Robin asked for shooting that feels good. Remove that exclusion. Hit stop can be a deterministic global pause of 2 to 4 ticks, or a freeze on the render side. Shake can live in the view. If keeping the simulation deterministic stops you doing either one, say exactly where in the next receipt, with the code reference. Audio goes through the existing context in public/viewer/play-contact.js: a sound on fire, on hit and on a kill.
20. **Kills get no cue at all.** The bracket only fires on an HP drop while the robot still exists, so the pistol's fourth hit and a shotgun one-shot draw nothing, and the robot just blinks out. Add a kill bracket and a death burst.
21. **Phone HUD.** It hides 26.8% of the scene, the same in C0, C1 and C2. The 94 px move made it worse: it now covers the lava surface, which is the hazard. Your receipt calls this "part of the pit". Target: under 12% of the scene, with no hazard underneath it. Slot buttons are still 21 px tall; make them at least 44 px.
22. **Desktop bar.** It is one row of 9 to 10 px text, but it wraps to two rows when the hose is selected. Drones pinned by the hose sit at world y 237, behind the bar. No wrapping, nothing in play hidden under it, and text large enough to read at a glance.
23. **The tutorial still drains HP on the phone,** from 100 to 88. Same as item 3.
24. **Mint reticle on cyan water** is the closest colour pair on screen. Separate the two.
25. **Real-device check.** Two-finger release order has only been checked by reading the code. List it in the receipt as unverified on a real handset.
