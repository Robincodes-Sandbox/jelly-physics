# pixel-game-4#140 stability: hand-over

Branch `stability` (worktree ~/Projects/pixel-game-4-stab). Read the #140 tix notes first.

## Done
- Harness (crates/harness/examples/jitter.rs, tools/jitter.mjs, tools/jitter-analyse.py): sand/gravel/soil asleep by ~5 s.
- Debug read-out: `jpDebug.askMotion()` then `jpDebug.motion()` (particles, asleep, moving >0.05, >0.5, mean, p50, p99, max).
- Real Chromium run: `tools/jitter-viewer.mjs` (SHOTS=1 POUR=40 for a view-filling pile; run as `node tools/jitter.mjs/../jitter-viewer.mjs [url] material` so other agents' gpuwait sees it) and `tools/jitter-shots.py <shots dir>`.
  Viewer result: sand/gravel still by 5-10 s, soil creeps ~15 s (12.7% of interior pixels change at 5-10 s; 2423 of 18456 particles above 0.05 m/s at +5 s). Disturbance from a tap dies in ~3-4 s, within ~300 px.
- Branch viewer is built from the committed branch: `cd ~/Projects/pixel-game-4 && tools/branch-viewers.sh --build stability`.

## Order now
1. Step 3: why soil creeps (cohesion 5 kPa, phi 30, E 2e6 like sand). Fix the cause, not the sleep thresholds. Show recovery on motion read-out + jitter-viewer.
2. Step 2: sun flicker (crates/gpu/src/shaders/sun.wgsl). Before/after change share, harness and browser; dig a hole and check light responds in a few frames.
3. One viewer run with rAF throttled to 60 Hz (addInitScript).
4. gate.sh, viewer-check + layout-check with and without ?gpu=0, strip/video in ~/Movies/jelly-jitter/viewer-*, delete /tmp raw data.

## Step 3: soil creep (done in data)

- Cause: soil cohesion (5000 Pa) on the GPU friction step. E is unused on this path (soil E 1e7 gives bit-identical harness output).
- Harness, 57.6k-particle soil pile, 30 s pour, particles asleep after settle: cohesion 5000: 23.7k of 57.6k at +14 s (3.5k still moving); friction_iterations 110: 56.6k at +14 s (slower, costs 2x friction rows); cohesion 2500: 46k at +14 s, wandering; cohesion 1000: 47k at +14 s; cohesion 0: all asleep by +7 s, nothing above 0.05 m/s after +3 s, same as sand.
- Fix: soil cohesion_pa 0, as turf already is (grains.md bug 1). Cost: soil no longer holds a steeper-than-repose slope. Intermediate values did not settle cleanly (single runs, noisy).
- Gate green. Still to do: rebuild branch viewer and re-run tools/jitter-viewer.mjs soil; 60 Hz rAF run; step 2 (sun flicker); viewer-check/layout-check; before/after strip in ~/Movies/jelly-jitter/viewer-*; delete /tmp/jitter /tmp/jitterv /tmp/parts-*.

Viewer rerun after the soil fix (branch viewer 61a12cc, POUR=40, jitter-viewer.mjs SHOTS=1, interior change share): settle 5-10 s 5.9 % (was 12.7 %), 0.00 % from 10 s; tap disturbance last above 0.2 % at 5.1 s, nothing after 8 s. At HZ=60 (rAF capped, setTimeout based): same picture, settle 5-10 s 5.7 %, 0.00 % from 10 s, tap quiet by 4 s. Display rate does not change it.

## Step 2: sun flicker (hysteresis, sun.wgsl HOLD = 0.05)

A pixel's transmittance in `lit` is redrawn only when the new value is more than HOLD away from the held one (lit persists between frames).
Harness (tools/jitter.mjs, 5760 particles, light on), interior colour change share, before -> after:
- sand: 0-1 s 68.2 -> 45.6 %, 1-2 s 20.3 -> 14.9, 2-4 s 6.3 -> 3.9, 4-7 s 0.37 -> 0.19; after the tap (1 s means) 18.2/11.8/0.5 -> 9.1/4.6/0.2.
- soil: 0-1 s 56.5 -> 33.9 %, 1-2 s 16.5 -> 9.6, 2-4 s 4.1 -> 2.1; after the tap 12.5/7.0/3.2 -> 5.0/2.7/1.1.
- Draw-side share of the changed interior pixels (same particle shown, colour changed) in 0-2 s: sand 51 -> 42 %, soil 43 -> 24 %.
Dig test (JIT_DIG=1 erases a 30 x 16 px hole inside a settled sand heap; surviving matter within 45 px of it): mean luminance rise +2.5 at the dig tick, +5.3 at +8 ticks, +10.4 at +20; without the hold (HOLD -1) +2.2, +4.9, +9.5. The light responds as fast with the hold as without.

## Done (all steps)

Browser, soil POUR=40 (jitter-viewer.mjs SHOTS=1, branch viewer 680f603), interior change share, soil fix only -> plus sun hold: settle 0-1 s 32.2 -> 14.2 %, 2-5 s 13.0 -> 5.2, 5-10 s 5.9 -> 1.7, 0.00 from 10 s; after the tap 0-0.5 s 4.8 -> 2.4, 0.5-1 s 13.2 -> 5.6, 4-8 s 0.33 -> 0.01; last above 0.2 % at 3.7 s (was 5.1). viewer-check and layout-check pass on the branch viewer with and without ?gpu=0. Strip: ~/Movies/jelly-jitter/viewer-soil-sun/strip.png (changed-pixel masks, soil-fixed 60 Hz run vs sun-held run; different runs, so timing is not identical). Raw /tmp data deleted. ?gpu=0 drop numbers not measured (tap missed the pile on the CPU canvas).

## #183 stage 1, cohesion that settles: hand-over (branch `cohesion`, worktree ~/Projects/pixel-game-4-cohesion)

Brief: docs/plans/round-two-claude.md section 4. Soil's cohesion went to 0 here (#140) because 5 kPa crept.

Tools: `JIT_COH=<Pa>` and `JIT_SET=section.key=v,...` (a `[matter]`-style settings key or `<material>.<key>`) on
`crates/harness/examples/jitter.rs`; `python3 tools/jitter-motion.py <raw dir> [out.json]` reads its particles: share
moved over 0.5 px in the last second, share over 0.05 m/s, asleep, interior and slope mean speed, repose, each second
after the pour. Runs: soil, 10 s pour, 31 s settle (`jitter <dir> 31 0.5 soil pour 10`). Wrap GPU runs in a script
file so gpuwait's pgrep does not match its own shell (an inline call deadlocked on itself).

### Measured

Soil heap on current master (b9e33a9), 19.2k particles, harness, per cohesion: share moved >0.5 px in the last
second, interior / slope mean speed m/s, repose deg.

| c Pa | +1 s | +3 s | +5 s | +15 s | +30 s | interior +5 s | slope +5 s | repose | all asleep by |
|---|---|---|---|---|---|---|---|---|---|
| 0 | 71.6 % | 21.9 % | 2.66 % | 0 | 0 | 0.0002 | 0.031 | 21.2 | +10 s |
| 689 | 74.2 % | 22.2 % | 4.52 % | 0 | 0 | 0.0013 | 0.046 | 24.1 | +10 s |
| 2000 | 79.3 % | 20.3 % | 0.10 % | 0 | 0 | 0 | 0.0004 | 31.1 | +10 s |
| 5000 | 80.8 % | 0.22 % | 0.03 % | 0 | 0 | 0.0001 | 0.0008 | 38.5 | +10 s |

So on today's master 5 kPa does not creep at this size: it stops sooner than 0 Pa and stands steeper. The #140
measurement was 57.6k particles (30 s pour) on 25a3d1f; next is that size on master and on 25a3d1f
(`target/release/examples/jitter-old`, built from a /tmp worktree at 25a3d1f) to find what changed.

### Next

1. Heap at 0, 689, 2000, 5000 Pa. 2. Cause in friction.wgsl. 3. Fix, sourced damp-soil cohesion, cases (cut, hole,
wall), stills to ~/Movies/jelly-cohesion/. 4. Merge checks (gate, web build, branch viewer, viewer/pad/game-check).
