# Motion review · 17 December

[Play High Meadow](http://127.0.0.1:8796/b/feat-game-engine/game/) · [Scrub the replay](http://127.0.0.1:8796/b/feat-game-engine/lab/) · [Method and sources](../adr/0173-motion-lab.md)

Use Feel → Reduced motion to disable dynamic zoom, camera lead and shake. The OS preference also applies. Regional budgets and pointer projection keep their fixed-step clocks.

## The original reproduction

The headless input script uses a level shelf, a 182-cell fall and a second shelf. The player runs left and right, jumps, fires a grenade, scatters gravel and fires the cutter into soil. This controlled course isolates the response from changing terrain. The existing summit run and stress trajectories separately test the generated world, walls, aiming, repeated jumps, bounds, blast and idling. The lab measures logical CSS pixels on a 1024 × 576 viewport. Its five-plane preview is downsampled to 320 × 180 for scrubbing. The original player shared the field plane. The new player has a separate plane.

At 144 Hz the old 60 Hz tick pose caused 41 hold-and-jump pairs for both actor and ground in the measured part of the walk. Rounding each mountain and cloud translation again introduced larger independent steps. The renderer now blends both poses and the camera's offset from the actor, uses one subpixel transform, and draws moving particle samples from their GPU history. The corrected trace shows zero holds and zero reversals. The two-tick, one-tick and zero-tick frames all use the same algorithm.

| 144 Hz | Before | After |
| --- | ---: | ---: |
| Camera residual, CSS px | 2.275 | <0.001 |
| Player residual, CSS px | 1.516 | <0.001 |
| Ridge residual, CSS px | 1.753 | <0.001 |
| Ground residual, CSS px | 2.000 | 0.001 |
| Peak translation and lens speed, widths/s | 1.342 | 1.225 |
| Peak acceleration, widths/s² | 9.818 | 7.281 |
| Peak jerk, widths/s³ | 111.135 | 78.037 |

The display schedules are synthetic. Their agreement says nothing about a particular device's ability to sustain 144 fps. The frame-time strip reports the supplied intervals. The raw records also include elapsed capture cost, including readback, and CPU time spent submitting the draw. These are separate from the sandbox stress timings.

## Adversarial rounds

1. **Comfort and readability.** A slower vertical spring missed the 12-tick advance view of the landing and exceeded the route jerk limit. Retain platform locking and the existing vertical response. Shorten the horizontal lead and ease speed zoom quadratically. The first turn still produced 87.9 widths/s³ on one clock phase. Measuring every millisecond offset exposed a second miss at 81.8. Shorter lead, a smaller window and a gentler travelling lens response brought all eight schedules below 79. A permanent reduction in zoom activity is available through the motion switch.
2. **Startup, animation and weapons.** The first paint originally used an uninitialised transform. Initialise the pair at spawn, then check the actual actor alpha bounds. The worst deviation between the rendered sole and projected feet was 0.5 CSS px. Pose indices remain discrete. Movement and the held grip interpolate, projectiles use a stable identity and short-arc rotation. The tests cover travel, ascent, falling and the grenade against the fractional tick. They do not assert that every simulated contact point is a visible tip pixel. Contact and depth still use the physical pose. Terrain scars appear on their edit tick.
3. **Abuse and UI.** Uneven frames crossed a damage boundary and shifted the HP field 8.4 px. The quality label caused a similar shift. Both have reserved space. The final eight schedules compare against the 60 Hz high reference, including the uneven frame strip. Controller position, stock, sampled velocities and shot positions match at common simulation steps. Common presentation samples differ by at most 0.016 CSS px. The real browser checks retain all ten controls on both orientations and desktop.
4. **Fractional scale.** A horizontal seam in the sun escaped the geometry checks. With a fixed clear-sky seed, 64/80 samples showed a dim interior on the old scanline renderer. Composing the silhouette as one path reduced that count to 0/80. The same approach removes shared-edge gaps in the distant cave. The atlas includes the whole sky plane. The individual parallax components have separate numerical traces and arrows.

5. **Pointer and launch.** The first weapon check began after the projectile had already travelled a tick. On emission the grenade first appeared 27.6 CSS px ahead of the muzzle, then stalled. Interpolate from the muzzle on the launch tick. The added test checks the fractional travel at first sight. A separate pointer test replays the measured player path, reconstructing velocity from successive positions. At 390 × 409.5 the camera had magnified the fall to 2.287 screen widths/s. The camera now takes a wider view on narrow screens, increases vertical damping and blends aim with travel. Peak speed on this path is 1.216 widths/s, and the stationary pointer swing peaks at 26.9 widths/s³. On a 390 px phone the resting player is about 64 px tall. The extra camera test uses reconstructed poses rather than another full physics run.

6. **Reduced motion.** Turning off zoom left the tablet camera too close. A 768 × 614.4 stage reached 1.587 widths/s and 150.93 widths/s³. A fixed 288-cell horizontal span brings that to 1.140 and 48.86. The 390 px phone now shows a 49 px resting player with reduced motion, 64 px by default. The normal tablet lens reserves more width too. Six view sizes, two preferences and three input patterns passed, followed by 84 aspect ratios from 0.95 to 1.78 with the same profiles. These 504 numerical runs had peak speed 1.248, acceleration 7.461 and jerk 79.903. The limits are project checks, not a guarantee of comfort for every player.

## Real-time check

At 93ca484e, cutter fire reached 6,300 particles. Over ticks 920–1140 the real client averaged 60.13 ticks/s with 25.02 ms p95 between changed physics states. Frames can be painted between those states. The seven quality and throttling replays matched, and both clients advanced 60 ticks at each of 30, 60 and 144 Hz. The native gate passed 500 tests with nine ignored. The final narrow and reduced camera adjustment changes only JavaScript presentation.

## Reproduce

Run `bash tools/motion/run.sh` for fresh game and settlement captures. The final sandbox step exits nonzero for any unresolved material threshold. Run `node tools/motion/check.mjs before` for the failing baseline and `node tools/motion/check.mjs after` for the current recorded game. `node tools/stress-lab/check.mjs` verifies the separate ten-minute and overload records. For the remaining material flags see [the sandbox report](../sandbox/ANALYSIS.md).
