# Settle mode and steady water (pixel-game-4#269, #270)

Branch `settle` from origin/train 497acbae. Design: ADR 0111, `docs/adr/0111-settle-mode.md`.

## Status

- Updated 7 Nov 2026 by the settle agent.
- Built in order, each step usable:
  1. Settle mode (#269): region age in sleep.wgsl, full sim for `full_s`, a damping ramp, the quiet regime; sleep is
     ADR 0050's, unchanged.
  2. Steady water (#270): asleep non-grain particles drawn with a travelling wave (settle.wgsl), no sim cost.
  3. The world signal: `Live::settled()`, `settle_since_s()`, `settle_reading()`; on the webgpu view `settled()`,
     `settle_since_s()`, `settle_counts()`, `set_settle_mode()`. The game loop (#273/#274, cpu-loop branch) is not
     touched here.
  4. Viewer: status line "full sim / settling x.x s / settled (n quiet)", L or `?settle` for the settle map,
     `?settlemode=0` for the reference.
- Tests: `crates/harness/tests/gpu_settle.rs` (two, plus an ignored region map `diagnose_awake`), unit tests in
  `settle_mode.rs`, `sleep.rs`, `live/settle.rs`. Feature check `tools/settle-check.mjs` on the beach start.

## Files

- `crates/materials/src/settle_mode.rs`: the settings and their bounds.
- `crates/gpu/src/shaders/sleep.wgsl`: AGE/REQAGE/NAGE/SEEN words, the `mode` buffer (8 parameter words, summary from
  word 8), the damping in `still`, `req_blocks` and the quiet rule in `still_at`, the summary in `commit`.
- `crates/gpu/src/sleep.rs`: `SettleReading`, `mode_params`, `set_mode`.
- `crates/gpu/src/live/settle.rs`: the Live API and `wake_spawns`.
- `crates/gpu/src/shaders/settle.wgsl`: the lap and the map's colours.
- `crates/webgpu/src/settle.rs`, `public/viewer/settle.js`.

## Next

- The flood case from Robin's words: a tank of water poured into a hollow, as a flats case with
  `settle_mode.enabled = true`, timing the return to steady.
- Bodies on steady water: the lap is draw-only, so a floating plank does not bob. A body could read the same wave.
- Quiet regions held awake by seepage: an arrival slower than `quiet_px_s` into a quiet asleep region could join at
  rest instead of waking it, with the region's held count updated; that touches the exact-sleep parity, so it waits.
