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

### Measured (superseded: override reset pixel size to 0.1 m; not a sandbox comparison)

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


## #183 takeover: corrected scale and complete stress warm start (5 Nov)

The inherited uncommitted3kPa soil/turf/loose-soil rows and32-soil.toml belong to this job. Retain them with the
verified Schlosser/Unterreiner1991 TRR1330 p76 apparent-cohesion source, rather than the unverified suction estimate.
Density, terrain strength and mass stay as before. This is a damp-strength proxy; actual moisture remains #160.

### Correct baseline

JIT_COH/JIT_SET rebuilt settings after new_sim and silently changed pixel size0.015->0.1m. Fix it before taking any
strength comparison. The old table above is superseded. Recorded meta.json now confirms0.015m. The corrected
10s pour (19,200 particles), old solver, moved>0.5px over the last second:

| cohesion Pa | +5s | +15s | +30s | interior +5s m/s | slope +5s m/s | repose +30s deg |
|---|---:|---:|---:|---:|---:|---:|
| 0 | 0.391% | 0 | 0 | 0.0000035 | 0.00034 | 24.53 |
| 689 | 1.969% | 0 | 0 | 0.000027 | 0.00114 | 41.92 |
| 2000 | 39.823% | 0 | 0 | 0.01273 | 0.03019 | 51.46 |
| 5000 | 68.484% | 16.396% | 0 | 0.02245 | 0.06697 | 36.03 |

Canonical summary: docs/measurements/cohesion-2026-11-05.json. Raw captures target/cohesion/ are losslessly gzipped
when analysis finishes; Movies/jelly-cohesion/ contains the colour/motion films and settled stills.

### Cause and retained candidate

The split pressure projection followed by friction drops the isotropic part of the retained stress between
substeps. Large cohesive deviatoric impulses then warm start without their balancing pressure. Interleave a pressure
coordinate into the existing55x4 friction colours for cohesive cells, and retain/scale/apply the complete tensor.
Use its mean pressure for the cohesive yield radius. Production WGSL tests cover the unilateral pressure update's
kinetic-energy inequality, fixed-pressure disc admissibility, and a nonuniform static tensor that must leave every
face exactly at rest after warm starting. ADR0097 has the equations. No added dispatch or binding; one f32/cell.

The zero-cohesion law is preserved. Applying the coupled solve to dry sand moved column runout56.6->92.1px and
failed its unchanged bands; the retained split path measures66.0px and passes both. Generalizing the new solve to
dry grains needs separate validation. No band, sleep threshold, loop ceiling or runaway guard was changed.

Rejected: larger warm caps, snapshot/projected warm starts, below-yield affine filtering and RPIC, pressure-only
coupling with its correction cleared every substep. The first four left mixed heaps creeping; cleared-pressure
coupling collapsed a cohesive heap. g2p/APIC is restored. Normal-coordinate interval projection alone helped but
did not fix the mixed-heap regression. The complete pressure warm start is essential, not an optional optimization.

### Cases and scope

All four new soil cases pass, as does the existing turf-on-soil regression (0.0029m/s against0.01). The21cm cut
front stays29.51px inside[29,32]; no soil falls through the10.5cm arch;619 particles remain in the upper wall region.
The wall measurement is particles on flat0, not unsupported count over every flat. A half-second deposit keeps the
dry basal heap below the measurement region: its dry control leaves0 stuck. All mass spans after fill/pour are0.
The23 matched granular/rest/snow/flour cases have no PASS->WRONG. Soil-on-snow and snow-column becomePASS; inherited
rest timing/flicker and flour/water failures remain visible. No claim that the entire historical case suite is green.

Clods are not built: wall material sticks and slumps as a cohesive continuum, without bonded rigid slabs. This
unblocks #169 bonds/damage and #160 per-particle wetness. #181's damp arch now has a measured case; Beverloo discharge
and Janssen silo stress still need their own implementations and checks. Full piles, budget and review checks follow.


### Retained measurements

19.2k particles,10s pour, at+5/+15/+30s: moved-share0/0/0% at0,689 and2000Pa; at5000Pa2.750/0/0.0052%.
At5kPa the old solver was68.484/16.396/0%. The retained+5s slope speed is0.00847m/s (was0.06697).
The57.6k-particle,30s pour at5kPa confirms the cause: moved-share46.65/27.99/0% ->0.26/0/0%; all asleep by+15s,
repose57.0deg. The failed full-rate after capture ran out of disk at46s, not a guard. The completed repeat records
10Hz while stepping60Hz and checking the original guards every tick; the old baseline records60Hz. Per-second
particle displacement and speed are comparable; per-frame colour-change percentages at different rates are not.
Original counts remain57,600 through all three observations,19,200 in each smaller comparison. No mass adjustment.

### Checkpoint, 5 Nov evening

Preserving the inherited candidate and staged master merge before further optimization. Native and wasm clippy,
formatting and the production WGSL law/energy/warm-start test pass. Full gate and rebuilt viewer remain pending.
The last busy budget measured friction 3.27/3.00 ms; next step is dry-row cost reduction without changing its law.
Completed before/after stills are in ~/Movies/jelly-cohesion/large-{before,after}/last-settled.png. The failed
aborted-disk-large-after capture has been moved to Trash. New recordings must be <=10 Hz with compression during
capture and a 5 GiB free-space floor. Leave STATE.md as inherited; this plan is the branch resume point.

### Friction budget and verification, 5 Nov evening

34bea82 is the pushed candidate checkpoint (including the inherited master merge). The earlier 3.27 ms friction
reading was busy. A fresh checkpoint run measures 2.89 ms; packing each checkerboard colour into consecutive lanes
and avoiding the dry cell's zero pressure-correction read measures 1.98 ms against the unchanged 3.00 ms budget.
Sand/mix GPU totals peak at 6.15/10.00 ms; 55 sweeps and 1615/1689 total dispatches are unchanged. GPU coverage tests
exercise odd/even rectangular grids, including one-cell widths. These are busy readings (load4.4/GPU60%), not a
quiet budget verdict. Existing air0.39/.15, heat0.14/.12 and view0.30/.27 overruns stay recorded on #124 and #1.
The full gate passes: 193 passed, 0 failed, 3 existing ignored. Native/wasm clippy and all three web builds pass.
Logs: target/cohesion/{budget-checkpoint,budget-packed,gate-packed,build-web-packed}.txt. Soil/regression and
central viewer checks follow; no guard, sleep setting, material mass or case band was changed.

### Review hand-over: cohesion complete, not merged

Source and rebuilt web: 1c41e93, pushed after checkpoint34bea82. Central viewer published with
`cd ../pixel-game-4 && tools/branch-viewers.sh cohesion`; branch notes generated from this branch's docs.
https://pixel-game-4.projects.localhost/b/cohesion/

27 matched granular/rest/snow/flour/soil regressions: no verdict changes from the retained candidate, no new
PASS->WRONG from master.26 hashes match; live wall's hash differs with identical619stuck and exact mass span0
(recorded against existing insertion-order ticket#108, not diagnosed as its cause). Soil heap58.53deg, late speed0,
all asleep; cut front29.511px/top13.502px; arch fallen0; wall619; turf-on-soil0.002934m/s. All mass spans0 and guards0.
Existing rest flicker/timing and flour/water WRONG remain visible. Logs: regression-packed.txt and packed-comparison.json.

viewer-check PASS (WebGPU Metal,120fps, no errors); pad-check PASS; game-check exits0 with exactly the four known
WRONG: walk, fire-recoil, blast-ground, pool. No new WRONG. Logs under target/cohesion/*-check.txt.
Final before/after cut, arch, wall and heap stills are in ~/Movies/jelly-cohesion/{before,after}/; large heap stills
and lossless motion films in large-{before,after}/. Cut comparison attached to#183. Raw completed captures remain
gzipped; aborted capture trashed.20GiB free at completion. No large recording repeated.

Scope: cohesion stage1 only; moisture#160/#139 and bonded clods#169 stay separate. Darcy#182 is untouched and waits
on#160. Next authorized job is spray#179 from docs/plans/spray.md, then objects slice1b/1c; never merge master.

### Merged with train at 0ffd8ee4, 7 Nov

Merge 48a4f0f7, then 233f11bb and viewer d2f9a4f7 on origin/cohesion. Friction kept both sides: train's `used`, `wet`,
`jam` (ADR 0103) and `compact`/`heft` (ADR 0102), cohesion's pressure coordinate, packed lanes and per-cell `keep`.
`law()` returns as the bound `sweep` clamps to, since train's `used()` calls it; jam runs after the sweeps and before
`keep` adds the pressure. Materials: cohesion's 3 kPa on soil, turf and loose soil with train's compaction clauses.

After the merge gravel-repose read 32.50 (band 33 to 42) against train's 35.19, the same over two runs of each binary.
Cause: the dry branch computed `acc * h / dt` where train's `law` divides by `dt / h`, and dropped the zero
c cos(phi); equal in exact arithmetic, the rounding grows through a pour. `dry_bound()` restores train's expression;
gravel-repose reads 35.19 and sand-repose 29.98, train's exact values (sand-repose is WRONG on train too).

Gate 297 passed, 0 failed, 6 ignored. Cases granular/soil/rest/flour/snow --gpu against train 0ffd8ee4: the same
WRONG set (rest/sand-bed, sand-heap, gravel-heap, soil-heap, water-pool, flour/water, granular/sand-repose,
snow/column), with soil-poured-on-snow now PASS (soil_y min 39.14; train 18.06 WRONG). Turf heap on soil, the
hand-over's regression: speed max 0.0055 m/s (train 0.0011, 0.002934 before the merge, band 0.01), PASS;
flats/turf-heap-rests PASS, speed max 2.3e-4. Busy budget, paired runs (load 7 to 8, GPU 74 to 79%): friction on
island 3.82 merged against 4.43 train, both over 3.00; air, grid, heat and view overruns are train's.

Open, needing a design call rather than a band:
- soil/heap repose 61.78 against [30, 60], asleep min 0.973 (58.53 and all asleep before the merge). With
  matter.jam_rate_hz=0 it reads 63.25, so the jam alone is not the cause; compaction is the other new input.
- snow/column top 31.38 against [25.4, 28.4] (31.32 with the jam off; train 21.56, low). Snow is cohesive (1 kPa),
  so its cells take the coupled pressure coordinate, which removes the divergence the frictional step makes and
  appears to absorb compaction's squish too. Whether compaction's volume change should bypass the pressure
  coordinate is ADR 0097 against ADR 0102.

Checks on https://pixel-game-4.projects.localhost/b/cohesion/ after the fix, viewer d2f9a4f7 (all three wasm cmp
equal to the published copy): viewer-check, pad-check x3, tank-check, mount-check at scale 10 and 2.5,
artillery-check (start=tankfield) all exit 0; game-check exits 0 with exactly walk, fire-recoil, blast-ground, pool
WRONG. Logs /tmp/coh-r2-*.txt (not kept). No guard, loop ceiling, substep cap, band or mass changed.
