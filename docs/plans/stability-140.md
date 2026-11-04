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
