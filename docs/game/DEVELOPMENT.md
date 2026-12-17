# How the game is developed and validated

Robin's standing direction for the game and the sandbox under it, gathered on 17 Dec 2026 from his messages and
voice notes (#489 to #500). It applies to every change to the game, the camera, levels, materials and the engine
under them. `CLAUDE.md` and `docs/BRIEF.md` part 3.5 still bind; this file says how game work is done on top.

## 1. Order of work

1. **Measure before fixing.** Every reported fault is first reproduced as a recorded series and a test that fails
   today. Then fix until it passes. No fix lands on the strength of a screenshot.
2. **Established techniques first.** Camera, game feel, level generation and budgets use the methods commercial
   games use, named and cited. Invent only where nothing established fits, and say why in an ADR.
3. **Adversarial review rounds** after each build: separate reviewers for the mechanic itself, for the look, for
   comfort or readability as the area needs, and an abuse pass. Repeat until a round finds nothing serious. Be
   ruthless about level design and aesthetics: it has to feel like a real destructible world.
4. **The engine is analysed alongside the game**, not only through it (#500).

## 2. One simulation for everyone (#491, #495)

- The simulation is fixed and identical on every machine: grid, cell size, timestep, substeps, solver iterations,
  material constants, budgets. These are simulation settings.
- Quality presets change presentation only: render resolution, lighting, shaders, cosmetic particles, post
  effects, background detail.
- The simulation runs on a fixed timestep decoupled from rendering; drawing interpolates between steps.
- Guards: identical simulation-state checksums at matched steps across every quality preset, and across render
  rates of 30, 60 and 144 Hz. A new setting declares which kind it is.

## 3. The engine serves the game through an API (#491)

- The sandbox engine exposes a general control API: region activity and sleep, per-region step rate, material
  caps, sources and sinks with drain rates, budget readouts. Nothing game-specific goes in the engine.
- The game sets the policy: more budget on screen, off-screen regions paused or stepped slowly where that is safe,
  material capped so nothing floods the level.
- Sources and sinks drain at a predictable rate. A pool fed by a lava fall never overflows on its own but still
  splashes, and overflows when something is dropped in.
- Enemies made of material shed real debris that joins the simulation, inside the budget.
- The sandbox runs with the defaults (unlimited) and behaves exactly as before: same tests, same frame times.

## 4. Game feel (#494)

Use the standard assists, each a named constant in the game-feel settings with a toggle and a test: coyote time,
jump buffering, variable jump height, apex hang, corner correction, ledge forgiveness. Every assist is proved by a
scripted-input test that fails without it.

## 5. Camera (#496)

- Built from established platformer camera techniques: a dead zone, look-ahead that eases in, platform snapping,
  separate horizontal and vertical critically damped springs, look-down while falling, zoom that eases out with
  speed and open space and back in when calm, clamping at level bounds, attractors, and shake as an offset layered
  on top that never moves the real camera.
- **Comfort is a hard requirement.** Robin found the camera too fast and jerky, enough to feel ill. Screen-space
  speed, acceleration and jerk have limits drawn from published motion-comfort guidance, enforced by tests. There
  is a reduced-motion option that cuts shake and zoom punch.

## 6. Level design (#497)

A guaranteed critical path across the 3 by 3 screens, with branches and secrets; caves carved procedurally around
it with designed set pieces stamped in; material layered by depth; structures that fail believably. Validated
over many seeds: everything required is reachable with the tuned movement, no softlocks, difficulty and frame
time in range, plus the abuse pass (dig straight down, flood the start, blow up the only route).

## 7. The motion lab (#498, #499)

The validation system for anything that moves, in the game and the sandbox.
See [ADR 0173](../adr/0173-motion-lab.md) and the [local lab](http://127.0.0.1:8796/b/feat-game-engine/lab/).
Run `node tools/motion/capture.mjs URL docs/receipts/GAME-5/runs after 144,60,uneven,30 640 high` against the
game entry with its trailing slash. Repeat with low and use `node tools/motion/check.mjs after`.
Run `bash tools/motion/run.sh` for a fresh browser pass. Include the portrait pointing test in
`node tools/motion/comfort.mjs`. Sweep all 100 clock offsets for the comfort limits.
Include both reduced and normal motion in the aspect sweep. The motion switch fixes the view wide enough for
a fall. Test the stand-alone switch and the OS preference on actual browser stages, with measured sprite size.
The [motion review](motion-review.md) records the baselines and the remaining coverage limits.
The original walk fails on painted frames even though the fixed-tick suite passes. Keep both checks.

- **Capture**: deterministic replays of scripted input. Per rendered frame: frame time, sim steps, the camera (raw,
  smoothed, snapped, zoom), each background and parallax layer, the player and every entity (sim and drawn
  position), particle field statistics, and the frame images.
- **Views**: onion skins (per layer and all together), motion vectors on every element with particle flow coloured
  by speed, the camera path with speed, acceleration and jerk, screen-space velocity per layer, a frame-time and
  sim-step strip, a frame-by-frame scrubber.
- **Motion metrics as tests**: per-layer jitter against a smooth fit, sign flips under steady input,
  zero-then-double steps, camera comfort limits, agreement across render rates and quality presets.
- **Usual causes of judder to check by name**: no interpolation between fixed steps and frames, the camera
  following the simulated rather than the drawn player, layers snapped to pixels separately from the camera,
  smoothing that depends on frame time, inconsistent update order.
- **Material settling**: after a pour, drop or blast, kinetic energy decays to a floor within a set time, resting
  particles stay still (no shimmer or crawl), the sleeping fraction, mass conservation, angle of repose per material
  against its intended value, liquid levels do not creep, settle time.
- **Scenario library** (walk, sprint, jump, long fall, stop dead, turn, grenade, sand pour, water pour, lava into a
  sink, collapse) runs headless with pass or fail per metric, and a review page shows before and after for each fix.

## 8. Sandbox analysis (#500)

Per material and per pair: settling, resting jitter, repose, liquid levelling and creep, mass and heat
conservation, reactions as designed with none running away, boundaries and chunk seams, update-order bias
(mirror the scene and compare), determinism across runs, frame rates and presets, cost per material and reaction.
Stress scenes: a full-screen pour, mixed chaos, a ten-minute idle for drift, the worst case per material. Written up
in `docs/sandbox/ANALYSIS.md` with lab charts, ranked defects, a ticket each. Fixes go in through failing tests and
the sandbox must not get slower.

The [material matrix](http://127.0.0.1:8796/b/feat-game-engine/lab/sandbox/) covers 55 singles and 1,485 pairs.
See [the analysis and limitations](../sandbox/ANALYSIS.md). Run `node tools/stress-lab/check.mjs` for the recorded
idle, load and cadence cases and `node tools/settling-lab/check.mjs --strict` for physical thresholds.
[ADR 0174](../adr/0174-phase-replay.md) records why equal counts can hide different freezing locations.
[ADR 0175](../adr/0175-erase-before-motion.md) distinguishes an edit at the start of a tick from a drain at its end.
[ADR 0176](../adr/0176-heap-flanks.md) separates exterior flanks from interior hollows. Preserve the original fit and the 28–38° band.
[ADR 0177](../adr/0177-viscous-wake.md) records the thermal wake threshold, creep and restart checks.
All five current settling scenarios pass. The archived collapse and lava runs still fail intentionally. Keep the direct spout (#507) in `node tools/settling-lab/repose-check.mjs --strict`. Keep the archived #503 shelf test beside its corrected run.
For the game, check vertical motion and projectile interpolation as well as horizontal walking. Check the actual
sprite alpha against the projected feet, including startup. `node tools/meadow-run.mjs composition` exercises
fractional viewport sizes, reduced motion from the OS and the in-game switch. The fixed and rendered camera
readouts serve different purposes. Pointing input always uses the fixed projection so display rate cannot change a shot.

## 9. Showing Robin

Every finding and fix comes with the lab's charts and a link he can open: the review page, the play link, the
commit. A verdict is the worst of everything measured.
