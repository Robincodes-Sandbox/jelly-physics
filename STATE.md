# Paused at Robin’s request · 17 December 2026

Stop here until Robin asks to resume. All eight tickets remain in review. The verified build is `019a30d4` on `feat/game-engine`. Both worktrees were clean before this hand-over. No uncommitted code, pending test jobs, merge or deployment. Keep W-series debugging paused.

Resume only in `~/Projects/pixel-game-4-controls/target/game-engine-plan`. Read `docs/game/DEVELOPMENT.md` and the ticket comments first. The native gate passed 500 tests with nine ignored before the last presentation-only change. The final phone, tablet, camera and toggle checks passed.

[Play High Meadow](http://127.0.0.1:8796/b/feat-game-engine/game/) · [Motion lab](http://127.0.0.1:8796/b/feat-game-engine/lab/) · [Field tests](http://127.0.0.1:8796/b/feat-game-engine/checks/) · [Sandbox analysis](http://127.0.0.1:8796/b/feat-game-engine/checks/ANALYSIS.html)

## Review queue on restart

- [#495](http://127.0.0.1:8796/b/feat-game-engine/checks/) Quality and clocks · Seven quality and throttling replays matched. The game and sandbox each advanced 60 ticks at 30, 60 and 144 Hz. Next, run `node tools/meadow-run.mjs clocks` on the review build and compare the sandbox hash and player state across all three rates.

- [#496](http://127.0.0.1:8796/b/feat-game-engine/game/) Camera · 504 normal and reduced-motion profiles passed. Portrait shows a 64 px player by default and 49 px with reduced motion. Next, play the seed 487 long drop with Feel → Reduced motion off and on, checking landing visibility and comfort on a phone and tablet.

- [#497](http://127.0.0.1:8796/b/feat-game-engine/checks/) Level design · 512 unarmed round trips passed across 256 seeds, including damaged routes. Next, replay the seed 487 climb with the final camera and check the bridge approach and summit framing against the nine-room gallery.

- [#498](http://127.0.0.1:8796/b/feat-game-engine/lab/#walk) Frame motion · The steady 144 Hz walk went from 41 holds followed by jumps to zero. Eight schedules passed. Next, compare the before and after walk, turn and grenade traces in the lab, including the first two frames after launch.

- [#499](http://127.0.0.1:8796/b/feat-game-engine/lab/) Motion lab · All five current settling cases passed and all 1,095 archived and current frame pairs matched their replay hashes. Next, run `bash tools/motion/run.sh` from the branch root against the local preview and compare the new traces with the committed baseline. Keep the archived failures for comparison.

- [#500](http://127.0.0.1:8796/b/feat-game-engine/lab/sandbox/) Sandbox · The matrix covers 55 materials and 1,485 pairs. All 26,180 sampled replay states matched after the fixes. Shared air limits per-pair heat accounting. Next, isolate wet snow and lava under #288 and record pore water separately from vapour and phase retirement. Sleep drift #505, mirror bias #506 and the slow sand spout #507 remain open.

- [#491](http://127.0.0.1:8796/b/feat-game-engine/checks/) Regional budget · The scripted mix reached the 8,200 cap. The 6,300-particle cutter run measured 60.13 ticks/s and 25.02 ms p95 between changed physics states. Next, rerun `node tools/meadow-run.mjs cadence` on an idle machine and compare the loaded interval with #493.

- [#494](http://127.0.0.1:8796/b/feat-game-engine/game/) Game feel · The input windows, ledge, recoil and abuse tests passed. The pistol queue accepts four ticks and rejects five. Next, replay the seed 487 ledge with the Feel assists on and off, then check jump buffering and weapon swaps against the recorded controls.

Earlier checkpoints follow. Their next steps are superseded by this pause.

# #496 · Reserve a stable view for reduced motion and verify 504 camera profiles · 17 December

Review build on feat/game-engine. Play http://127.0.0.1:8796/b/feat-game-engine/game/ and review http://127.0.0.1:8796/b/feat-game-engine/lab/ . From this worktree read docs/game/DEVELOPMENT.md, docs/game/motion-review.md and docs/sandbox/ANALYSIS.md. All eight display schedules, 504 camera profiles, the five active settling scenarios, all 26180 replay samples and the seven quality controls pass. Latest native gate 500 passed and nine ignored. No engine changes since gate. Remaining leads #288 wet snow, #505 sleep motion, #506 reflection and #507 slow spout. The matrix is a screening test, with shared air and short contact windows. Keep W debugging paused. No merge or deploy.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #498 · Interpolate every paint and bound camera motion across display cadences · 17 December

Play http://127.0.0.1:8796/b/feat-game-engine/game/ and compare http://127.0.0.1:8796/b/feat-game-engine/lab/ . All eight runs, 100 comfort offsets, portrait pointing, launch, composition, touch and five fresh material captures passed with the combined bindings. Worst shared-paint discrepancy 0.016 px. Next check final native gate and publish handover.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #504 · Accumulate tiny thermal changes before waking resting viscous liquid · 17 December

Lava strip drift 1.414 to 0.191 px, settles at three seconds, reopens on source restart. Combined #502 and #504 replays match all 26180 samples. Five current sandbox settling tests pass. Separate slow spout #507 remains below range. Next complete motion replay and native gate.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #501 · Fit sand slopes from the toes and keep the original peak split for comparison · 17 December

All 300 matched sand and shelf frames unchanged. Outer faces give 32.83 and 28.52 degrees within the original limits. Slow direct spout remains a separate 24.67 degree miss under #507. Next lava, camera and combined gate.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #504 · Define a thermal wake experiment for resting viscous liquids · 17 December

The no-draw native control confirms the lava defect. Disabling expansion only for diagnosis reduced drift from 1.016 to 0.194 px. ADR 0177 proposes a general wake estimate. Next test the actual pool with the original physical thresholds.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #501 · Specify a slope fit that excludes interior hollows in sand piles · 17 December

The left flank is 31.93 degrees but the old right fit crosses an interior hollow. Keep both estimates and the original acceptance band. Next replay the eight pile geometries and finish verifying game motion.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #503 · Erase only particles present at the cut before the material moves · 17 December

WebGPU collapse retains all 704 grains from step 59 through 540. Old count 701. Native moving selection and brush regressions pass. Scope and noisy timing limits in tools/settling-lab/README.md. Rebuilt bindings include #502. Next game interpolation evidence and remaining physical flags.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #502 · Retire freezing particles in stable physical order · 17 December

The 360-tick sandbox replay now agrees across all 26180 measured chamber states. Reversed glass changes zero survivor pixels. Matched median 8.715 to 8.688 ms and p95 11.694 to 11.086 ms before adding the loop ceiling. Next gate the combined build and rebuild both viewers.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #498 · Expose optional particle history and a separate controlled sprite for presentation · 17 December

Opt-in presentation API for ADR 0173. Browser build compiled and a 640-step scripted WebGPU replay matched every sampled simulation value against the original 60 Hz run. Next enable interpolation in High Meadow, verify painted frames and gate the solver fixes.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #503 · Specify eraser selection at the instant of a cut · 17 December

A shelf cut lost three of 704 grains despite zero initial overlap. ADR 0175 fixes the order of ordinary edits while retaining filtered drain timing. Next native regression and WebGPU recapture.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #502 · Specify stable phase retirement after the reversed glass trial · 17 December

Reversing cold glass placement changed 223 surviving positions at the same retained count. See ADR 0174. Next prove phase replay and performance against the original matrix.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #500 · Rank sandbox defects from 1540 isolated material trials and GPU profiles · 17 December

Lab matrix at http://127.0.0.1:8796/b/feat-game-engine/lab/sandbox/ . Findings and scope in docs/sandbox/ANALYSIS.md. Short quality runs agree but long freezing runs diverge. Next isolate #502 and #503 and finish the motion replay.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #499 · Measure settling, material loss and residual motion in five sandbox scenes · 17 December

795 images and matching draw-free replay hashes verified. Water and blast pass. Repose, missing grains and lava creep remain on #501, #503 and #504. Reproduce in tools/settling-lab/check.mjs --strict. Next interpolated camera and sandbox matrix.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #500 · Record the ten-minute idle, full tank, mixed load and sandbox cadence controls · 17 December

Stress checks pass at http://127.0.0.1:8796/b/feat-game-engine/lab/stress/ . 36,000 ticks and no hash change after second nine. Matched particle replays across all presets and schedules. Next settling evidence, camera and material sweep.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #499 · Capture painted frames and expose the original judder in the motion lab · 17 December

ADR 0173 and lab at http://127.0.0.1:8796/b/feat-game-engine/lab/ . All eight original schedules reproduce presentation errors. Matched simulation samples agree. Next interpolate the renderer and repeat, with sandbox testing in parallel.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #497 · Keep the summit clear through zoom and publish the gameplay checks · 17 December

Ready for review on feat/game-engine. Play http://127.0.0.1:8796/b/feat-game-engine/game/ or see http://127.0.0.1:8796/b/feat-game-engine/checks/ . All 51 links, 512 round trips, gallery, destruction, feedback, camera, viewer and quality checks passed. Latest native gate 495 passed and seven ignored. Summit overlay alpha 135 to zero. Actual loaded pace 59.87 ticks/s, p95 25.05 ms. Longer frame intervals tracked by #493. No merge or deploy. Resume from this worktree only, with W-series paused.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #495 · Wait for force, heat and particle readbacks at the fixed step · 17 December

Delivery lag changed 55 of 64 states before, zero now. Delayed all four map types, checked each tick, repeated inputs and abuse byte for byte. Destruction, gallery and 2271-tick climb identical. Gate 495 passed, 7 ignored. Next final sandbox recheck and local review links.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #495 · Document late force notifications in the jet replay · 17 December

Delaying only the force buffer callback on 664577b0 gives a tick 9 mismatch, final x 87.44 vs 88.095. ADR 0170 extends the completion contract. Next join outstanding maps and rerun tools/meadow/feedback.mjs, quality and gameplay checks. Local levels page still being prepared.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #497 · Preserve ground fragments when a moving mask covers a cut · 17 December

All 698 underfoot intervals reconcile. Shaft 1626 of 1626, widened cache exit 183 of 183. Both routes and 512 native round trips pass. Full native gate 495 passed, seven ignored. Seven game quality profiles match. Next recheck the committed viewer, publish the local HTML evidence and hand over.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #497 · Vary pit pacing and prove traversal after tread destruction · 17 December

All 512 round trips held 100 HP, 10 to 19 jumps. Added a second secret, discovery cues and switchback landmarks. Timed 16 WebGPU starts and 1400 budget ticks. Five abuse escapes passed. Two cuts lose ten grains underfoot. Next verify the ADR 0169 transfer change against destruction-before.json and repeat the checks.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #497 · Carve seeded terraces and support a breakable mine gallery · 17 December

Fixed five blocked return trips under the mine. Unarmed round trips now pass all 12 checkpoints on 256 seeds. Cutting both supports releases 246 grains. Escape, finite vents, ground, climb and keyboard play passed. Next abuse runs and screen reviews.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #496 · Ease downward landings on the full camera route · 17 December

Camera stress suite and actual 2297-tick route pass. Worst vertical jerk 1.144 to 0.663, minimum head clearance 11.96 px. Native shader gate green. Next #497.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #496 · Track landings and ease aim, travel, fall and blast framing · 17 December

Ten camera runs agree at 30, 60 and 144 Hz. Same-platform jump motion 40.46 px to zero, reversal lag 22 to 12 ticks. Real handset and desktop framing, toggle and climb checks passed. Next #497 generation and structure abuse.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #494 · Reduce airborne drag and measure the full gravel drop · 17 December

Water now falls in 89 vs 126 ticks against an 86 tick reference. Both authored density checks and a real 60-grain drop pass the two pixel limit. Final shader gate 495 passed and seven ignored. Next camera and level review.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #494 · Buffer weapon actions and drive hit feedback from blasts · 17 December

Thirteen controls tested live. The four-tick pistol queue accepts four and rejects five. Recoil lock, slot mash, aim, two-tick stop, nine-tick shake, wall spam, blocked muzzle, burial, jet and fire all passed. Next finish pool checks and improve the central gallery.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #495 · Preserve grain spacing with a stable pixel and particle key · 17 December

The fast sinking-disc regression is fixed at 1.570 m/s within 1.595 plus or minus 0.0715. All four 160-step burial traces agree with final hash 788443338. Full gate running in target/gate495c.log. Next finish controls, water and terrain.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #495 · Keep mask displacements independent of particle append order · 17 December

All 160 steps now match in four 5568-grain burial runs, including 30 and 144 Hz. Final particle hash 3680239668. The first difference had been step 58. Quick gate green. Full native gate running in target/gate495b.log. Next finish action controls and recheck both clients.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #495 · Document a storage-order dependency in collision placement · 17 December

Independent burial captures diverge at tick 58 across all three comparisons including 60 Hz against itself. ADR 0170 adds the source and fix. Next remove slot dependence, retest exact actor and particle checksums, finish the shot and abuse work.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #494 · Expose live movement assists and verify sprite contact windows · 17 December

40 motion traces repeated byte for byte, 69 shelf runs clear and all nine rooms reached at 100 HP. Native gate 495 passed, seven ignored. Open Feel to change each assist. Next weapon input, impacts and abuse cases, then terrain and water scale review.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #495 · Check actual browser clocks and specify opt-in movement controls · 17 December

Six real client loops at 30, 60 and 144 Hz each advanced exactly 60 ticks. Sandbox hash 68463f7d4a0bb04f, player and camera equal. ADR 0171 defines optional runner profile and input boundaries. Next implement and retest.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #492 · Replay the cutter with the production feedback fence · 17 December

Two independent 210-step runs per weapon have byte-identical series. Both cutter runs give 700 water particles and 14 chips, first cut at 17. Also corrected the old water lab caption. Next check the actual client clocks and implement #494.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #495 · Keep visual presets out of fixed physics ticks and wait for GPU feedback · 17 December

Baseline mismatch 2582 vs 2062 vs 1542 particles at tick 90. All seven sandbox runs now 2582 and 8e4f9c013bc57695. Seven game runs match at each of 125 steps including a live switch, renders at 30/60/144 and 4x CPU with extra GPU passes and delayed readback. Viewer, 22 Workshop cases and camera checks passed. Next game-feel assists and design reviews for #494.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #495 · Separate simulation and presentation settings across both clients · 17 December

ADR 0170 traces density, thermal scaling, viewport sizing, asynchronous feedback, simulation clocks and camera policy at bc210587. Next capture failing preset checks before changing code, then verify matched steps and resume #494.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #489 · Publish gameplay replays and regional budget evidence for review · 17 December

Ready for review on feat/game-engine. Play http://127.0.0.1:8796/b/feat-game-engine/game/ and inspect http://127.0.0.1:8796/b/feat-game-engine/review/ . No deployment or merge. All 37 links checked. Viewer, 22 Workshop cases, gameplay and parity checks passed. Gate 495 passed, 7 ignored. Follow-ups #492 cutter sample variation and #493 overload tail timing. No W-series work resumed.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #491 · Replay two minutes of metered lava in the full game world · 17 December

Full-size replay after warmup held the surface between 23.94 and 25.89 px, with no spill until steel displacement pushed 159 particles across. First and last p95 intervals 16.65 and 16.725 ms. Readback age at most three ticks. Next finish input checks and review page.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #489 · Form outcrops, pebbles and rooted grass from destructible ground · 17 December

Seed 487 has 115285 anchored cells and zero loose particles for 600 ticks. A grenade freed 152 cells and produced 152 particles. Real keyboard replay reached the summit and the round trip crossed all nine rooms in 2321 ticks. Peak aim error 0.211 px. Final abuse p95 25.03 ms at peak stock 8200. Next finish the full-size spring replay and browser receipt.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #489 · Equip a lava thrower, gravel scattergun and water cutter · 17 December

Slots 6 to 8 use the shared grip. Against one soil bank the same 100-tick hold gave 300 lava particles, one 28-grain volley, or 700 water particles plus 14 loose chips. All 714 accounted for. Next detail the ground and repeat the climb, cut and stress runs.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #491 · Reserve loose fragments before releasing ground and exercise all three regional tiers · 17 December

All 495 native tests passed, 7 ignored. Six sandbox hashes matched. Median 8.33 ms both and p95 8.975 vs 9.155 ms. Ground release refuses stale, invalid and over-limit edits. Distant fall kept all 96 water and 96 hot particles. All three tiers exercised, peak 8200 and copy age 5. Rerun after ground detailing. Next publish material weapons.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #491 · Specify a conservative single-cell ground release · 17 December

Cutter prototype lost 17 particles using erase. ADR 0169 adds control_release with admission before fracture. Next implement it and replay refusal, conservation and sandbox checks. Material weapons in progress.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #489 · Connect nine chambers across three ascending trails · 17 December

Seed 487 reached all nine rooms and returned in 2323 ticks at full health. Worst aim error 0.215 px. Camera test now checks both sprite margins against actual span. GPU pacing cut peak stale reads from 269 ticks to 5. Normal and abuse p95 9.65 and 25.105 ms. Next material weapons.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #490 · Tune water scale and settling live in High Meadow · 17 December

One-pixel nozzle at 7.5 m/s. Near wall peak rebound 3.33 to 1.24 m/s and 4.52 to 2.52 at double density. Both water and grain totals preserved. Live edit, reload and reset verified. Next connect nine rooms.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #489 · Ease the camera out on runs and drops and return to resting zoom · 17 December

Desktop and phone zoom 1 to 0.797 and 0.796 back to 1. Worst aim error 0.296 px. Check climbs after world expansion. Next water settings.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #489 · Make sidearms fire once per press and cue actual muzzle events · 17 December

Single holds now produce 1, 1 and 1 shots instead of 5, 2 and 2. Rifle fires 15. Mid-press swaps stay quiet and original grenade cut still releases 168 cells. Next camera.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #489 · Buffer landing presses and smooth intermediate jump releases · 17 December

Tap 28 px, hold 60.2 px, landing press accepted 8 ticks early and expires by 10. All 69 shelf approaches passed. Gate 495 passed, 7 ignored. Next firing.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #491 · Budget regional emissions and reserve debris with a metered lava spring · 17 December

Abuse p95 17.14 ms, 10899 peak and 144 fragments conserved. Spring 23.98 to 25.94 px for 120 seconds with no spill until steel impact. Play game/?pool. Workshop checks passed. Recheck the regional run at 3 by 3. Next jumps.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #491 · Add regional sleep, metered ports and admission controls to WebGPU · 17 December

The unchanged sandbox and opt-in build with defaults matched all six particle hashes. P95 intervals 9.355 and 9.190 ms. Viewer smoke passed. Full gate in target/gate491.log. Next connect game budgets, lava and destruction.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #491 · Specify opt-in regional physics controls before implementation · 17 December

ADR 0169 defines region activity, caps, ports, wake behaviour, destructive reserves and parity tests. Next implement controls and prove the default sandbox path.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #489 · Carve seeded chambers and recoverable pits into High Meadow · 17 December

All six pit exits crossed on foot in 754 ticks with full health. GAME-3/caves.json. Next budget ADR for #491 before its implementation, then movement and firing.
Build only on feat/game-engine. No deployment. Earlier checkpoints below.

# #489 · Shelf snag fixed · stop until 21 December

feat/game-engine. Plan 0a42e3ea in docs/game/gameplay-review-1.md.
Seed 487, 69 fixed-tick approaches on six shelf ends. Baseline
5a12f575 failed nine, the game steering change passed all. Longest
stop 54 to 3 ticks. Max retreat 9.19 px. The other 60 traces match.
Run node tools/meadow-ledge.mjs against the local preview. Evidence
docs/receipts/GAME-2. Shared runner and sandbox unchanged. Route,
player parity and viewer smoke checks passed.

Play http://127.0.0.1:8796/b/feat-game-engine/game/
Review http://127.0.0.1:8796/b/feat-game-engine/ledge/
Rebuild previews as in #487 below. No deployment. After the reset,
resume the wider jump work and camera under #488. No other gameplay
changes in this pass. W debugging remains paused.

# #489 · Gameplay review plan · 17 December

See docs/game/gameplay-review-1.md. #488 covers the same note.
Only fix seed 487's floating shelf snag now. Record on 5a12f575
before changing the game. Defer all other work until 21 December.
ADR 0168 applies. No sandbox changes, deployment or W rounds.

# #487 · First playable slice verified · 17 December 2026

Stop here for Robin. feat/game-engine, game code b6a0492a, links
220ac0fc, evidence in docs/receipts/GAME-1. No deploy or W rounds.
Play http://127.0.0.1:8796/b/feat-game-engine/game/ and review
http://127.0.0.1:8796/b/feat-game-engine/receipt/ . Controls viewer
has a link under ? and the catalogue is /b/. Local launch service
local.jellyphysics.controls8796 serves the controls public tree.

Repeat node tools/game-route.mjs and node tools/meadow-check.mjs.
Two runs matched 35,290 cells at rest and 168 released, 35,122
intact. Camera returned to zero. Walk p50 16.67 ms, p95 17.45 ms
(17.21 repeat) for new physics pictures. Both sandbox viewer checks
passed. No changes to the shared player, sandbox or engine.

Next if requested, follow docs/plans/game-engine.html step 3.
Check weak versus hard jet erosion locally and measure the mass
ledger. No sliding solver window, saturation proof or saved edits
yet. See ADR 0168 before extending. Earlier checkpoints follow.

# #487 · Local links verified

The controls ? panel and http://127.0.0.1:8796/b/ link to High Meadow.
From this worktree run tools/branch-viewers.sh feat/game-engine then
python3 tools/meadow-preview.py ../../public/b to refresh only this
preview and the generated links. Both default viewer checks passed.
The recorded out-and-back and blast run is in target/high-meadow.
Next commit the recording, runner and HTML receipt. No deploy.

# #487 · High Meadow playable

http://127.0.0.1:8796/b/feat-game-engine/game/ on controls port 8796.
Playwright walk x=56 to 755.25, camera 0 to 512.11 and zero loose at
both seams. Use ?record for read-only engine samples. Next collect
the trip back, resize and grenade evidence, add the catalogue and
controls links and run viewer-check. Only scenery chunks stream.

# #487 · Route verified

Seed 487 uses 768 by 144 px at Workshop scale. node tools/game-route.mjs
measured zero active particles through 600 ticks, 35,290 intact cells
and 120 matching runner ticks. ADR 0168 records the 800 px limit.
Next add the entry, camera and scenery, then measure travel and a timed
grenade (wait for the fuse and async readback). No sandbox edits.

# Game layer · 17 December 2026 · #487

Robin approved the first playable slice. ADR 0168 is the boundary.
Work on feat/game-engine only. The local server at 127.0.0.1:8796
serves the controls public directory via local.jellyphysics.controls8796.
Next implement the seeded static route and shared runner, then camera,
impact checks, timing and the catalogue link. No deploy or W rounds.

# Game engine plan · #487 · 16 December 2026

Plan only on feat/game-engine, based on controls ef2e1eae.
Read docs/plans/game-engine.html or the local preview at
http://127.0.0.1:8796/b/controls/game-engine/. No implementation
started. Robin has asked for planning only. Next, once requested,
measure the existing sandbox baseline and validate a seeded route
with the unchanged Workshop player. #221 is the scaling reference.
Sandbox and game-mode settings remain separate. W-series debugging
is paused, including #485 and the #486 rendering idea. No deployment.

# Grounded bridge and debugging pause · 16 December 2026

Controls only, no deploy. #483 c68d124b and #484 ADR 0167.
The cold pit preserves 7,840 particles before erasure. At step 290
the first row above the deck holds 172 particles (before 1,957).
Peak cell count 8 from 41. The hot control did not reproduce the same
severe collapse. See http://127.0.0.1:8796/b/controls/contacts/ and
tools/grounded-deck.mjs. The earlier W3 comparison at b8b8a8b8 is
historical. No new W-series or timing work. #485 confirmed visually,
cause unverified. #486 remains an underside rendering request.

Robin asked to stop debugging here. Next is #487, plan only on
feat/game-engine. Keep sandbox controls unchanged.

# Water stripes · 16 December 2026

#483. ADR 0166. Arc false fill LOW 153 to 0, HIGH 456 to 0. Flat pool
channel error 18 and 10 to 0. Wet sand line 67 to 0. Native 495 green,
viewer, volume and depth green. b8b8a8b8 holds the prior W3 receipt.
Next #484. target/w12bridge.mjs reproduces 1,866 particles in row 10
at tick 290 above the fallen Workshop platform in cold water. Treating
the resting deck as constrained in the pressure solve removes the
pile-up in the experimental replay. Implement floor contact, verify
and push. Check #485, then plan #487. No new W rounds, no deploy.

# Foreground contacts · 16 December 2026

Controls only. No deploy. 22911fe9 measured the 54 original motion
flags and the empty HIGH exit trough. ADR 0165 closes short bounded
gaps after volume. LOW sand on the blob at tick 147, 14 enclosed misses
to zero, 6 seams to zero. The viewer, 32 volume and 17 depth checks
pass. HIGH still shows a longer slit at sample 26. The W3 counts come
from target/w11matrixFinal, paired frames from target/w11contact.
Contact fix b6df7756. The final comparison in w3/enclosed/ has 47
motion flags from 53, including 15 enclosed from 25. Enclosed samples
in those 25 cases fell from 1,011 to 345. Markers 169,559 to 162,193.
W3 still WRONG, 92 non-timing cases. No further W-series sweeps.

Next from the overseer, in order. #483 water stripes and horizontal
flashes, then #484 material hidden in grounded objects. Inspect #485,
note #486. Pause W-series debugging after #483 and #484. Plan #487 in
docs with #221 as context. No implementation of game mode yet.
Keep controls separate from Robin’s master and push each step.

# W3 real hollows and moving water · 16 December 2026

Controls only, no deployment. 822cd4fa compares 07684bfe and 2b754dd1
for the baked bean pulse. No centre under the disappearing strips,
no blank 3 by 3 particle neighbourhood in either 5,904-frame sweep.
The 0164 immersion fix ad107f4f limits the air gap at a passing sprite.
3157ad80 records the full rerun. Moving water 9,194 to 7,077 markers,
including the runner 6,500 to 3,960. Full W3 173,715 to 169,559.
All 495 native tests passed, seven ignored. Viewer, volume and depth
checks passed. W3 still WRONG with 99 cases outside timing. See
http://127.0.0.1:8796/b/controls/w3/non-timing/ for both rankings,
overlap and changed keys. The exit trough remains visible. Leave
cohesive and viscous judgments for Robin and timing for idle #470.

# W3 vessel pulses, stride and motion attribution · 16 December 2026

Controls only. No deploy. Ranked inspector replays in w3/sources/ at
http://127.0.0.1:8796/b/controls/w3/. 2b754dd1 limited the reach of
liquid across air alongside a vessel. 101518b6 records 24,966 sampled
frames before and after. Seam pixels 181,566 to 124,134, strands
135,047 to 49,581. W3 still WRONG with 99 non-timing cases of 1260
at this snapshot. Keep the 36 cohesive and 12 viscous judgments for
Robin. Leave timing #470 for an idle machine.

550428fc covers the later stride change. See w3/bob/ for up-down pairs,
29 to 5 at the sprite origin, 25 to zero with continuous contact.
The remaining five include loss of footing. See ADR 0163.

The 54 to 56 motion change on 07684bfe comprised four arrivals and two
cleared cases. All four replay on 22c76aa1. The crate gap differs in
size and timing. See w3/motion-base/ and tools/front-plane/README.md
for reproduction. The full marker sweep above predates the stride fix.

# W3 sand, walking and excavation · 16 December 2026

On controls, no deploy. The matched sand inspection landed in 83684789.
b8c30b4e protects buried rows from pore water. b7fb27cf fixed the
loose-ground stride. Six 600-tick walks at the Workshop scale crossed
the one-pixel vertical limit 168 times before and zero times after.
A second undercut to rock now preserves the roofed foreground and the
settling surface. The third cut opens a genuine shaft. See ADRs 0158
through 0161 and http://127.0.0.1:8796/b/controls/w3/ for the replays.
Final comparison c5322cd8 against 22c76aa1. Over 24,966 frames seam
pixels fell from 238,889 to 181,566 and strands from 158,679 to 135,047.
Motion flags rose from 54 to 56, see #464 and w3/wake/flanks.json.
Keep the 36 cohesive and 12 viscous cases for Robin. Leave #470 until
idle. The marker pass draws extra frames and cannot be used for timing.

# TEST-W3 follow-up · 16 December 2026

Controls only, no deploy. Transport comparison d659e814. Coverage
fixes db341ea2, 1810607d and 0a7e7fbd. Full boundary sweep archived
in docs/receipts/TEST-W3/boundaries. All 470 thickness and 446 surface
tests passed. Unmarked vessel control, lifted pulses and Workshop scale
at http://127.0.0.1:8796/b/controls/w3/transport/. No added pressure.

The wake sweep is in docs/receipts/TEST-W3/coverage. Subsequent frame
pairs show the turf, crate wake, honey, nested board and bean corrections.
a076f529 fixed the final vapour debit. Metering is in 1cad40c7, gas
evidence in 40f399fc, placement replay in e3026fdb. Final WASM 52186183.
Final viewer b2e998f1. All 490 native tests passed, 7 ignored. Nine
browser suites passed. In the final full sweep, 117 of 1260 cases flag
outside timing, down from 143. See docs/receipts/TEST-W3/energy/explained.json
and http://127.0.0.1:8796/b/controls/w3/. Preserve raw flags and #454
and #457 separately. No deployment.

#470 remains blocked on host activity. Three idle windows recorded 180
samples without a qualifying start. The standalone replay selected all
298 original pairs. Its timings are excluded. No performance tuning.
Next on a quiet Mac, follow the isolate.py and performance.py commands
in tools/front-plane/README.md. Run the full sweep afterwards, then
review.py and findings.py. Never feed noisy full-run timing directly to
the final table. Keep the original 120% comparison.

# TEST-W3 · 16 December 2026

Controls only. Viewer 44b2b665, code through 7a156848, lake motion
b1ba54a1, suite 2ddecbd4 with extended energy checks 287b7bef.
No deployment. The local review is at http://127.0.0.1:8796/b/controls/w3/
and the game at http://127.0.0.1:8796/b/controls/?setup=@chamber.

The expanded sweep is WRONG. See docs/receipts/TEST-W3.json and
docs/testing/front-plane-checklist.md. All 55 catalogue entries, 1,260
standard runs, 395 flagged, 143 outside timing. The 76 standard lake
runs passed. One of 12 extended runs flagged, reproduced in isolation.
Native gate green. W2 volume green on repeat with an intermittent wade
gap tracked under #464. No change to #454 or #457.

Next start with #475. Replay the large oil drop with
`node tools/front-plane/run.mjs --replay lake-05-chamber-2-water-300-1-extended`.
Account for pressure work and elastic storage across the moving boundary
before changing damping. Also inspect #473 mixed-layer residual motion,
#467 transit and #464 moving gaps. Tickets #464–475 have outstanding
findings. Use tools/front-plane/README.md to run the matrix. Preserve
the existing local flow, w1, w2 and w3 galleries when refreshing the viewer.
Copy docs/receipts/TEST-W3/ to public/b/controls/w3/ to restore the W3 index.

# Material depth, 16 December 2026

FIX-W2 (#456) on controls. Viewer 203be9a3, shader 0e40e600, registration 7f8f0557,
design e7ed73be. Tick 60 opens on the intermediate build 7de41081
and the corrected curved surface. Host review next.
No deployment. No change to the solver. See docs/design/close-plane.md,
ADR 0150 and docs/receipts/FIX-W2.json. The gallery at
http://127.0.0.1:8796/b/controls/w2/ compares the same inputs on
70715d74 and the new build. If regenerating, run tools/branch-viewers.sh
controls, then copy docs/receipts/FIX-W2/ and FIX-W2.json into
public/b/controls/w2/ with index.html directly inside w2/.

LOW and HIGH each ran 15 scenes, including a moving wade alongside
the held water test. See the receipt for all 396 paired profiles.
The native gate passed 490 with 7 ignored. The final viewer passed 51 upload
checks, 17 depth checks, all 28 Workshop cases, the chamber jet, deep tank,
gelatin and W1.
Concurrent motion runs reproduced #452 and #453, and #457 records a
separate idle threshold miss. Both cases passed the unchanged focused
rerun. Keep #454 separate. Older saved rings without metadata remain
ground. The optical approximation has finite reach.

# Close plane, 16 December 2026

FIX-W1 (#455) on controls, implementation 4e79e4d3. The reference is 9907cf0a.
See docs/design/close-plane.md, ADR 0149 and docs/receipts/FIX-W1.json.
The LOW and HIGH drains passed, as did the 900-tick jet, 1,200-tick deep
tank, 28 Workshop cases, 51 upload checks, viewer, gelatin, depth visuals
and native gate (490 passed, 7 ignored). No deployment. The host handles
integration. #453 is intermittent and #454 remains separate.

For the comparison page, serve docs/receipts/FIX-W1/ as w1/ beside the
branch viewer and copy docs/receipts/FIX-W1.json into that folder.
Local preview at http://127.0.0.1:8796/b/controls/w1/

# Chamber boundary, 15 December 2026

Reopened #450 on controls. Fix 381a8170 replaces ADR 0147. See ADR 0148 and docs/receipts/450-flow/README.md. The native gate passed (490, 7 ignored), along with all 51 upload assertions, viewer, 28 Workshop cases, gelatin, deep drop and matched HIGH and LOW chamber replays. The unrelated dry runner fixture in around-check also fails unchanged on 5e61e2f and is tracked as #454. Waiting for host integration. No deployment or master changes.

# Waterline, 15 December 2026

#450 on controls, fix df74b66f. The host handles integration. No deployment or master changes. See docs/receipts/450/README.md for the matched captures and measurements. The native gate, 51 upload checks, viewer checks, 28 Workshop cases and ten flood repeats passed. Earlier intermittent non-chamber checks are recorded separately as #451, #452 and #453.

# Workshop release candidate, 15 December 2026

#449 complete on controls. Deployable viewer commit bc6420ee. See docs/receipts/WORKSHOP-LIVE.md for the static release checks, pressure interpretation and scene links. Remote master is the only master ref to advance. No deployment by this session. Water and smoke work remains paused.

# Workshop promo, 15 December 2026

#448 delivered separately from the paused game changes. The local 25-second export is in tools/promo/jelly-physics-x.mp4. The replay and preview commands are in tools/promo/README.md. No game or viewer edits. #446 and #447 remain paused.

# Paused at Robin's request, 15 December 2026 morning

Wait for an explicit restart. Work only in `~/Projects/pixel-game-4-controls` on `controls`. H1 is accepted and pushed at `97b15ee9`. No gameplay edits, baseline series or smoke measurements yet. I reviewed the local recording frames and located the existing Workshop checks and shader paths. No test is in progress. The local preview was at http://127.0.0.1:8796/b/controls/?setup=@workshop when paused. Nothing merged or deployed.

**Morning instructions override the older handovers below.** Robin wants faster iterations and will judge by playing. One simple measured check per change, short receipts in docs/receipts, commit and push each verified step and keep this file current. No new trace tooling, fault injection suites or further handset evidence work. H1 is enough. Claude is independently reviewing F4, C3 and C4. Check docs/briefs for follow-up instructions when resuming.

1. Resume tix pixel-game-4#446 first. Read comments and capture the unchanged baseline before rebuilding. Robin's local read-only frames in ~/Notes/voice/2026-12-15-091706/shots/ at +6 s show a stepped slope after running through shallow water. Keep them local. Use the existing tools/workshop-motion-check.mjs waves case as the starting point. At Workshop scale (0.0375 m/px), measure the exposed surface height spread across one connected pool every tick after a wade. Assert it settles and stays within a small justified tolerance in under one to two seconds. Record both series in the short receipt. ADR 0141 covers sandbox slow-wave loss. Avoid levelling across barriers.
2. Then resume pixel-game-4#447. Halve smoke particle emissions and make smoke more transparent. Compare emission count and alpha for the same input in one check. Inspect crates/gpu/src/shaders/gas.wgsl and gasview.wgsl plus the separate airview.wgsl haze. Record the result and push separately.

# Workshop handset checks, 15 December 2026

Resumed from fd9bcb79 on `controls` for #445. The eight 390 by 844 browser trials cover both press orders, both release orders and both camera modes. Each remaining action continued until its own pointer lifted. Run `node tools/controls/check.mjs H1 RELEASE` on the committed recordings. The older F4 joint lift fails this evidence check. See docs/receipts/H1.json. No gameplay change.

**Remaining work.** Physical release order is still unverified. Xcode listed no available phone and USB found none. When a handset is available, open `?setup=@workshop`, select the hose, hold right and drag on the scene. Lift right and keep dragging, then repeat lifting the hose first. Verify each surviving action and the final stop, repeat in Follow player and record the device and outcome against #445.

**Next brief.** Read any new independent review under docs/briefs before further game changes. The latest at restart was FIX-F3.md. C3, F4 and C4 are already on this branch. The earlier overnight notes below are historical.

# Overnight handover, 14 December 2026

Paused at Robin's request. Resume on 15 December in `~/Projects/pixel-game-4-controls` on `controls`. Keep work on this branch. Nothing was merged or deployed.

**Stopped after verification.** F4 and C3 are complete through `1932a089`. C4 is complete through `46a6f0f3`. All code, data, shots and receipts were pushed before this note. The native suite passed 490 tests with seven ignored. All 28 Workshop motion cases and 12 overlap cases passed. The long seven-ring replay retained 60,940 water particles through tick 1,045.

**Half done.** No implementation or test run is in progress. The browser tested two simultaneous contacts and joint release. Releasing each finger first on a physical phone remains unverified. Initial stamp compression still occurs briefly. Fully replacing a sealed pocket with no outlet is separate work under #368. The load captures showed no consistent frame-rate gain.

**Next step.** Check for Claude's independent review of F4 and C4 before editing. Read `docs/receipts/F4.json` and `docs/receipts/C4.json`. If there is no new review, the remaining validation is to run and use the hose together on a phone, release each finger first in separate trials and verify that only the held action continues. No further feature work is queued here.

The archived checks run from the repository root without the local preview server. Run `node tools/controls/check.mjs F4 FIX`, `node tools/controls/check.mjs F4 C3` and `node tools/controls/packing.mjs docs/controls/data/C4-packing.json`. The matching `C4before-packing.json` should fail all three packing checks. The S0 touch failure and F4 pass are in the F4 receipt under `touchBounds`.

# Workshop controls C4, 14 Dec

- #411 and #416 on controls. Liquid entering a fixed half cell now respects the pressure boundary. See ADR 0145 and docs/receipts/C4.json. Run `SETTLE=1 node tools/overlap-check.mjs URL many` for the long shelf replay.

# Workshop controls F4 and C3, 14 Dec

- #415 and #439–444 on controls. Run `node tools/controls/check.mjs F4 FIX` and `node tools/controls/check.mjs F4 C3`. See docs/receipts/F4.json for the paired tests, routes with the mantle disabled, and filmed sand results. In Workshop open ? and choose Follow player. The default remains the full room. Camera traces and comparison film are in docs/controls. The F3 movement and HUD checks remain the baseline.

# Workshop controls F3, 14 Dec

- #424–435 on controls. Run node tools/controls/check.mjs F3 FIX at 37.5 mm. See docs/receipts/F3.json for all 25 items, the phone measurements and the playable routes. F2 remains the pre-movement reference. C3 camera follows separately.

# Workshop controls F2, 14 Dec

- Combat and HUD fixes on controls. See docs/receipts/F2.json. Run node tools/controls/check.mjs F2 COMBAT for these checks. Items 5–16 remain before C3.

# Workshop controls C2, 14 Dec

- #414 and #417 on controls. Run tools/controls/touch.mjs and capture.mjs with the local root and a fresh tag. See docs/receipts/C2.json. The native overlay check now renders all modes on the same tick.

# Workshop controls C1, 14 Dec

- #412–413 on controls. Read docs/controls/AUDIT.md, PLAN.md and docs/receipts/C1.json. ADR 0144 covers the motion rules. Replay with tools/controls and tools/workshop-motion-check.mjs. Tuning is in data/controls.toml.

# Workshop patrols and submerged structures, 14 Dec

- #407–410 on feat/workshop-robots for feat/rendering, ADR 0143. Load `?setup=@workshop` or compare the actual frames at `viewer/workshop/#patrol`. Desktop starts with two walkers and two drones. Compact layouts have one drone. Place more under Enemies, up to twelve. They use the visible mask, retreat on contact, take hits and lava damage, and respond to the material solver. Saves have an optional BOT1 section. The CPU viewer has no Workshop controls.
- 5 Hose keeps its 6 kPa default and goes to 120 kPa, five times the previous maximum pressure. Water near the outlet reached 15.5 m/s, up from 6.94. Full pressure moved a walker from x245 to x371 in the test room.
- A new fixed support used to lose its entire underwater footprint, 1,680 particles in the bridge test. Register stamped supports for the same displacement as a painted wall, including queued liquid. A pivot previously kept 24,800 particles while packing 578 into a single pressure cell. Filled beams exclude closed cells. The GPU predicts rotation about the pin and returns torque about the original centre. Keep hollow vessel faces pixel-accurate. The routing limit for sealed pockets without a destination still applies.
- The single-slice renderer excludes fixed-wall pixels from liquid depth, carries optical depth through a wet rim and uses both wet faces where a ring interrupts a submerged beam. The crossing test measures wall colour, the wood, gaps and the halo underneath. The column walk is now in `columns.wgsl`.
- Recheck on Metal in sequence with `node tools/robot-check.mjs URL target/patrol`, `FRAMES=target/wet node tools/overlap-check.mjs URL`, `tools/check-depth.sh URL target/depth` and `node tools/workshop-motion-check.mjs URL target/motion`. Keep the longer off-centre pivot run. Gravity and buoyancy move it for several seconds before it settles.
- The 12 overlap cases and 11 patrol cases passed. All seven pool fixtures retained 24,800 particles. The centre pivot at tick 346 had seven particles in the busiest cell and RMS 0.005 m/s, down from 0.441. The crossing had no dark slits or dry wood, and a blue-channel difference of three below the rim, down from 78. The seven-ring run retained all 60,940 particles but peaked locally at 37 per cell at rest, then 71 at (192,72) on a second replay (#411). Painting over the final outlet of a sealed pocket is still #368.
- The browser checks passed 28 motion cases, all 17 visual frames, 12 pour comparisons, ten flow and burial scenes, ten depth scenes and 400 overlay frames. The patrol and pressure controls passed on desktop, wide and phone. The small chamber slope briefly missed its visual threshold, then passed with the replay draining each submission before advancing.
- Final release gate passed 482 tests with seven ignored. On the busy M5 (78% GPU, load 7.6) the mixed frame peaked at 6.42 of 10 ms with 1,699 of 2,200 dispatches. Air, heat and view were over their phase targets. #365 still needs a quiet measurement.

# Workshop footing and Hose pressure, 14 Dec

- #403–406 on feat/workshop-footing for feat/rendering, ADR 0142. Load `?setup=@workshop`. Hold A or D across fresh or settled soil. Compare the same 150 ticks of the earlier and current builds at `viewer/workshop/#footing`.
- Jitter came from the moving sole samples losing traction and walking through a bank. Seven supported patches now guide a clearance-tested step. Gravity handles descent. The filmed run rose 23.0 px over a 21.5 px ridge and travelled 184 px, up from 1.6 px and 87 px. The fresh soil pass travelled 179 px, up from 106. The flat crossing had 150 grounded ticks and zero vertical reversals above 0.35 px.
- 5 Hose has a 1 to 24 kPa pressure slider, initially 6. The observed water speed near the outlet ranged from 1.45 to 6.94 m/s. The sleeve stays forward on obstruction. Walk away from a wall to free the outlet. Isolated falling grains clear the hose.
- Run `node tools/workshop-motion-check.mjs URL target/footing walk pressure` for the focused replay with motion.json and frame captures. Omit the final two words for all motion cases. Run `tools/check-depth.sh URL target/depth-visual` separately on Metal. Keep the existing wet-sand and flooded checks.
- Idle traction remains before incoming impulses. Reversing that order at rest blocked the sand depth path. The corrected check kept all 4,191 particles with a peak of nine at the mask centre, up from zero on the intermediate build.
- Gate passed 479 with seven ignored. Desktop, wide and phone controls, player, burial, heat, pin, ride, dense and 17 depth frames passed. All 28 motion cases and the complete depth replay passed. Mixed scene on a busy GPU (80%) used 6.35/10 ms and 1,699/2,200 dispatches. Air 0.393/0.15, heat 0.133/0.13 and view 0.477/0.33 ms OVER. #365 remains open for a quiet run.

# Workshop motion and water, 14 Dec

- #396–402 on feat/workshop-motion for feat/rendering, ADR 0141. Open `?setup=@workshop` or `viewer/workshop/#motion`. Hold W, Up or Space to swim and jump out once. Release to rearm. S or Down dives. Slot 4 Auto repeats the arcade action. Slot 5 Hose has a material picker and uses the same admission, momentum and outflow as a pointer hose. Setup restores the slot. Fresh viewers start the picker on water.
- Scattered static chips and unsupported grain rows no longer carry the player. Real floors, low ceilings, standing on a moving beam, burial and fire still have tests. The single chip previously held the soles up for 57 ticks. It now gives zero elevated stands.
- Local bed coverage and shared optical paths replace full-height streaks. No deep tint in the paired 60-pixel bank, against 7,833 and 30,633 deep mismatches at 1x and 2x before. Slow pressure waves in a stepped pool fell from 0.4225 to 0.0031 m/s RMS at seven seconds with all 8,032 particles accounted for. Sealed sides share inertia in the projection. The largest late step in a sand-loaded, flooded chamber fell from 0.99 to 0.0332 pixels across five runs. Full immersion entrains the fluid with a local pressure guard and damping. A shallow bank carried 663 and 658 out of 2,486 through the projected openings. Three overlap runs gave a largest late rim movement of 0.01 pixels. Short jets still deflect it and drive slosh.
- Run `node tools/workshop-motion-check.mjs URL target/workshop-motion` and `tools/check-depth.sh URL target/depth-visual` serially. The motion check saves PNGs and readings. Examine both the boot row and the lower pool, the slit across the lava chamber, flooded chamber travel and the two material streams. Recheck the real picker and keyboard controls with `tools/workshop-entry-check.mjs`.
- Follow-up to a92758f2 under #396. The first served check exposed gaps under the boots in a wet bed. The new soles fixture reproduces 100 missing pixels before the correction. A supported row now fills only the missing background between the wet banks. The dry slit and sealed cavity stay open. Fourteen consecutive wet runs passed 42 frames. Repeat case names in the depth visual check to retain every capture.
- Follow-up to 918ac9b0 under #396. A late wet replay showed one blue row in otherwise solid sediment. The fixed waist scene catches 20 exposed pixels before the change and zero after. Use the flanking sediment above and below that row and check the completed water layer under rising soles. The two fixed cases plus 48 frames from sixteen independent wet replays passed.
- Native gate 475 passed, seven ignored. The visual suite now covers seventeen frames. Desktop, wide and phone Workshop controls passed. Crowded browser 75.01 fps with 41,750 particles. Overlap kept 60,940 and 51,766 particles. Mixed budget BUSY at 76% GPU load. Total 6.36/10 ms with 1,699 dispatches. Air 0.393/0.15 ms, heat 0.133/0.13 ms and view 0.479/0.33 ms over their phase targets (#365). An earlier first submit hit the 1.5 s guard once. Instrumented repeats passed. Next #388 first-queue latency, #365 idle budget, #379 late float under load. Local Workshop release only.

# Pour depth and visual regression checks, 14 Dec

- #391–395 on feat/depth-validation for feat/rendering, ADR 0140. Open `?setup=@workshop`, `viewer/workshop/#inflow` for the matched tanks or `viewer/workshop/#coverage` for six close-ups.
- Fresh tap and pressure pours still land with full momentum. A sustained, supported fraction can flow out of the 2D slice for up to about four seconds after emission. The target shares are half for thin liquids, one third for viscous liquids and one quarter for loose grains. Per-material counters follow departures through GPU compaction. The boundary is one-way. Old beds, paint and chamber contents have no route. Saves store only the active slice and start fresh counters on load.
- Run `tools/check-depth.sh URL target/depth-visual 2` serially. Each pass saves an index with the Workshop composite, marked failures, paired pours, measured data and logs. Fifteen frames cover light, liquid banks, suspended gaps versus a dimple, the two waterline resolutions, two chamber sizes, burial over time and excavation. Repeat the wet and dry cases to catch run-dependent gaps. Fixed-ceiling seam coverage stays in `gpu_picture`. Native `gpu_flatland` counts interleaved water and honey above an existing bed.
- A 108-tick tap delivered 2,592 particles. In the matched depth run the settled 95th percentile fell from 16.67 to 8.20 play pixels. Flow speed matched before contact and all 1,296 remaining plus 1,296 depth exits were accounted for. Honey spread 864 and sand 648. The painted control kept 2,432. Only the GPU single sandbox gets the rule. CPU calibration and stacked flats retain their previous paths.
- Gate passed 473, seven ignored. The crowded browser case measured 70.24 fps with 42,416 particles. Rings and platforms kept all 60,940 and 51,766 water particles. Mixed GPU budget BUSY at 63% GPU load, worst 6.43/10 ms and 1,699 dispatches. Air 0.39/0.15 ms, heat just over 0.13 ms and view 0.53/0.33 ms still need an idle check (#365). Keep #388 for queue latency and #379 for late float under load. No Solarise deployment in this batch.

# Flow past the worker and gelatin, 14 Dec

- #389 and #390 on feat/partial-depth for feat/rendering, ADR 0139. Open `?setup=@workshop` or `viewer/workshop/#burial`. Pour water on a platform to one side of the player or a gelatin cube. A pinned wall should hold it back. Pour sand until the boots disappear, then cover the helmet.
- The worker and each chamber occupy half the depth on the loose-matter grid. The implied front and rear quarters share actual 2D pressure passages. Solid contact, editing and the sealed inventory keep their complete shapes. Flow varies with the level, friction and the obstruction. Fine films and loose grains can still catch on a contact.
- `node tools/around-check.mjs URL` measures crossing, count, below-helmet height, loose banks, falling sand, hand opacity and double density. At twelve seconds, 1,123 of 2,794 passed the worker and 589 of 2,486 passed the chamber in the matched comparison. None passed either in 3b9c2c1c. Native gpu_flatland checks the crest gradient and dashed edge.
- The final browser comparison counted 1,139 and 533 past the worker and cube. All water remained. At double density 5,289 of 11,176 crossed in four seconds. Removing both banks and the cap released the worker and cleared the hand cover. The serial gate passed 472, with 7 ignored. At 80% GPU load the mix peak was 6.43 ms of 10, with air, heat and view over their lines.
- Keep #388 (first GPU wait), #365 (quiet Metal budget) and #379 (loaded float) separate. Preserve the guards and run graphics suites one at a time. #368 and #94 remain separate investigations.

# Flatland depth, 14 Dec

- #384 saved the prior Workshop on origin as the annotated tag \`good-2026-12-14\` at 6279b8e3.
- #385–387 on feat/flatland-depth for feat/rendering, ADR 0138. Load Workshop and try water, sand and lava over the player. See viewer/workshop/#depth. One 2D grid handles all matter. The apparent foreground liquid only affects the picture.
- The #215 wave detector is now in the sandbox. The paired Metal test counted every grain and all pore units. Beyond 45 px, late water energy fell about 25% on each side. Gravity, viscosity, and actual displacement still apply. A 32 × 12 steel drop from 54 px settled 0.7 px into soil against 19.4 on the tag.
- Run \`node tools/depth-check.mjs URL\` and \`cargo test --release -p jp-harness --test gpu_flatland -- --nocapture\`. Keep #365 open for an idle budget reading. The gate passed 471 tests with 7 existing skips. The 85% GPU run measured 6.10–6.57 ms for five mixed seconds and 24.32 ms for one. #379 and #368 are separate ongoing investigations.

# Carried sprites and physical shots, 14 Dec

- #381 on feat/sandbox-runner for feat/rendering, ADR 0137. Open `?setup=@workshop`. The pointer sets facing. Watch the hands and the recovery line on the selected slot. The three grips are shown together in `viewer/workshop/#grips`.
- The sprite now steps jp-play Flight independently of the vehicle controls. Each bullet and pellet has its own mass, position and velocity. Grenades rebound on moving masks. Flight accounts for the fragments and the viewer finishes each burst through the same code as C4. Velocity scales keep travel readable on a small board.
- Browser checks in `tools/carried-check.mjs` and `tools/workshop-check.mjs` include nine distinct pellets, a wet path ending at the platform face, contact reversal, one burst at double density and a chain reaction. The integer source and ownership totals agreed at each sample. The C4 burst count varies as the material moves.
- #382, ADR 0131. The zero-gravity water emission check at gpu_emit.rs:93 caught pressure clipping. All 316 particles survived and relative momentum error fell from 0.00400 to 0.000484.
- #383, ADR 0116. A gentle ripple now keeps the settling test active through the measurement window. The still island had already fallen asleep at tick 175 with both settings. Timing, mass and comparison assertions are unchanged.
- Next investigations remain #379 under load and #365 on idle Metal. See the 14 Dec notes below.

# Workshop entry, 14 Dec

- #380 on feat/sandbox-runner for feat/rendering. Open `?setup=@workshop` or Load → Workshop to start in control on the bridge above lava. On wider boards the stone shelves also hold a sealed lava cube and a motorised hammer.
- Player beside Quality places the sprite or resumes control. Light shows its current state. On phones both controls sit at the bottom right. The health display stays behind the Load menu.
- Run `node tools/workshop-entry-check.mjs URL` for placement, built-in loading, the direct link, light toggle and resuming play in desktop, wide High and phone layouts. Next up are #379 and #365 below.

# Sprite, workshop and light transport, 14 Dec

- #374–#378 on feat/sandbox-runner for feat/rendering, ADR 0134–0136. Press J for Place. Player, Platform, Pin, Pivot, Unpin, Motor, Hammer and Catapult share the sandbox. One player and one mount per rigid piece. Pins and player state round-trip in WKS1. An opted-in puppet exposes its actual mask to the other actors.
- A fixed pin stamps ground pressure contact, including for another edit before the next tick. The loaded Platforms regression kept all 51,766 particles with 0.112 m/s late p99 in the final run. Run `node tools/workshop-check.mjs URL` for the 13 small cases including double density. The browser control test is `node tools/workshop-view-check.mjs URL`. Filmstrip and light comparison at `viewer/workshop/`.
- #379 follow-up. The separate blob float probe reached 30 of 60 late ticks once in the full serial run against a minimum of 45. It reached 60 on 10bf318f and 60 on both standalone reruns here. Capture GPU readback age and waterline samples together under load.
- #365 still needs an idle Metal run. At 88% background GPU load, mix used 6.25 ms of 10 and 1,694 dispatches. Air 0.39/0.15, heat 0.14/0.13 and view 0.38/0.27 ms were OVER. #368 sealed painted pocket and #94 stiff-liquid buoyancy remain open.

# Vented rings and loaded gelatin, 14 Dec

- #369–#373, ADR 0133. A tight outlet can drain and still build pressure. Moving and fixed masks share the rule. Gelatin uses continuous side velocities and local rebound on another chamber. Ejection respects thin fixed floors. Water quenches flame and spark pixels. Hot fills have sharper moving seams.
- Run `node tools/chamber-check.mjs URL`. The wet pair moved at most 0.013 px/tick late in the run, the dry stack 0.002. All 2,856 lava or cooled basalt particles survived the tar pour. The exposed-oil and flooding controls are in `gpu_fire`. More regression scenes in gelatin, overlap, live-stress and mixed checks.
- Next open work includes #368 (fully enclosed painted pocket) and #94 (stiff-liquid buoyancy). #365 still needs an idle GPU budget run. Busy mix was 6.25 ms of 10 with air, heat and view over their individual targets.

# Water at overlapping rings and platforms, 14 Dec

- #366, #367, ADR 0132. Sandbox stamps displace existing and queued matter from the new wall footprint. The raw set_ground API and eraser retain their old semantics. Gelatin uses the previous support load at low speed and recovers embedded samples with a refined contact sweep.
- Run `node tools/overlap-check.mjs URL`. Two rings and seven rings with extra shelves each retained all 60,940 water particles. The Platforms screenshot case retained 51,766. Its late p99 fell from 1.84 to 0.083 m/s and the dry rim from 0.68 to 0.010 px/tick. Gelatin snapshots and pressure fracture have separate regression checks.
- #368 covers a fully enclosed pocket with its final outlet painted shut. Decide how to keep its contents without crossing an old wall. #365 remains open. The mix budget was busy at 79% GPU, 6.28 ms total, with air, heat and view above their phase budgets.

# Crowded mixing and debris, 14 Dec

- #362 and #363, ADR 0131. Shared cells couple up to four moving masks. Late pushes sweep against neighbours. Fragment spin and translation share the live rim budget. Gelatin reuses rigid poses during each sweep. The liquid pressure guard allows the inlet or rim speed plus the available drop.
- Body uploads merge changed rows. Friction reuses its active rows and stiffness, and speed reductions happen per workgroup. At 2× liquid travel uses play pixels with half-pixel collision tests. Grains, moving rims and the inlet keep the original travel limit.
- Compare 06415db7 with the current build using `node tools/mixed-check.mjs URL mixed-2x crowded-2x crowded rings cubes jets`. Use `crowded-short` on the older viewer because its long runs hit the speed guard. Also run the pressure-fracture and moving-vessels cases in `tools/live-stress-check.mjs`.
- Six alternating 2× mixed runs per build measured 13.36 to 24.63 median FPS (+84%). At 1× the small mix was approximately 112 FPS on both. The two native budget runs were marked busy. Worst total was 6.31 ms of 10 ms with air, heat and view above their individual allocations.
- #364. Next check frame pacing with a second GPU-heavy page running. Record the gentle water jet travel in `tools/gelatin-check.mjs` alongside tick latency. The minimum is 2 px.

# Gelatin membrane cube, 12 Dec

- The sealed liquid now has subtle depth texture that follows the slosh. Lava shows brighter pockets and the released liquid uses its ordinary appearance. #360.
- All intact cubes now fill to the membrane, including earlier saves. The internal texture moves with acceleration and spin. Earlier torn cubes keep their remaining spill inventory. #361.
- The fill uses each liquid's colour and absorption, with clearer edges. #358.
- Fixed material can pin a chamber until it is cleared. Liquid and granular covers still load the membrane through the matter solver. #359.
- In Blob options, choose Gelatin cube, its size and a liquid fill. The original square is Small. Medium and Large flex more and wobble longer after a hit, while the translucent skin refracts the backdrop. #355.
- Rounded corners and tangent arcs smooth the wobble between control points. Highlights wrap around the rounded rim and the tinted core refracts the backdrop. #357.
- If the membrane tears, the selected liquid and the jelly shell become ordinary particles. Jelly also pours from the palette.
- ADR 0130 and #354 cover the physical model. Run `cargo test --release -p jp-play --test gelatin` and `node tools/gelatin-check.mjs`.

# Growth placement controls, 11 Dec

- `feat/rendering` (#352) removes the Growth button, tree/grass/pillar picker, and U shortcut on desktop and phone.
- Existing growth in setups and replays still runs. `node tools/growth-check.mjs` covers setup restoration and the removed controls.

# Sandbox playgrounds and props, 11 Dec

- `feat/rendering` (#348–#351, ADR 0129) adds Levels, Platforms and Landscape to Load, protected walls that the
  eraser or Remove walls can open, and proper blob outflow through those gaps.
- Blob options add Circle, Cube, Triangle and Pentagon, plus placeable crates and barrels. A hard load can
  break crates into physical boards. `node tools/playgrounds-check.mjs` exercises the new viewer paths.

# Blob wall grip and stability, 11 Dec

- `feat/rendering` (#346, #347, ADR 0128) uses the granular wall law on moving blob skins. Viscous and cohesive
  matter follows the skin through the existing solver, and fixed cover holds the blob in place until cleared.
- `node tools/blob-grip-check.mjs` checks material contact, covering and clearing, reset, and an eight-blob timing sample.

# Blob contacts and buoyancy, 11 Dec

- `feat/rendering` (#345, ADR 0127) gives blobs swept pair contacts, surface-dependent bounce, an elastic crouch and hop,
  and different densities and personalities. Choose size and random colour in Blob on desktop or in Blob options on the phone.
- `node tools/blob-contacts-check.mjs` exercises the WebGPU collision, material cover, flotation and toolbar cases.

# Blob interaction with matter, 11 Dec

- `feat/rendering` (#344, ADR 0126) gives the blob finite mobility in the pressure solver, plus limited swim thrust,
  direction-dependent contact squash, wet quenching and a combustible skin. Try Blob (J), Hose (Q) and Spark (F).
- The original entity and Growth setup behavior is covered by the viewer checks. `node tools/blob-forces-check.mjs`
  runs the WebGPU hose, pool and lava probes.

# Sandbox entities on the rendering branch, 11 Dec

- `feat/rendering` (#343, ADR 0125) adds a jelly blob to the single-flat GPU viewer. Blob tool or J, then click
  in open space. The fixed game step handles falling, landing, rolling and autonomous hops. Alt-drag pushes it.
- The figure's puppet proxy carries the creature's contact surface to the matter and impact systems.
  The circle remains the first contact shape. Limbs, creature-to-creature contacts and CPU viewer support are future work.

# Rendering and backdrops, 9 Dec

- `feat/rendering` starts from the published Growth viewer, 3e37e390. Liquid seams inherit colour across the full seal reach. Splat and spray use the live particle bound.
- Both desktop and touch have one backdrop dropdown with the six existing scenes and seven new pixel-art scenes. Test with `node tools/render-check.mjs`.

# Growth sandbox, 9 Dec

- `feat/growth` starts at the verified vessels build, 40969d62. The Growth tool plants trees and grass on soil, and drops rigid rock pillars.
- Growth state is saved in JPS1 setups. Plants use staged collision masks and a local root cohesion field. Test with `node tools/growth-check.mjs`.
- The tar problem reproduces on surface placement and after a fall. See `docs/measurements/soil-tar-2026-12-09.md` and #340. Flatworld's wave correction remains on its branch.

# Cohesion takeover, 5 Nov: measurements and solver candidate, not verified for review yet

- Existing `cohesion` worktree; merge of master cd050b6 is staged but uncommitted. Original dirty material patch
  and32-soil.toml preserved under target/takeover/. Three soil/debris rows currently3kPa with verified source.
- JIT overrides silently reset pixels0.015->0.1m: fixed. Correct baseline and experiment summaries in
  docs/measurements/cohesion-2026-11-05.json; raw outputs under target/cohesion/.
- Normal-coordinate projection now solves its NEW yield radius (production WGSL test passes). Expanding the
  warm-start cap or projecting a snapshot worsened5kPa settling; both reverted.
- Affine-filter and RPIC experiments rejected: they left the mixed-heap regression WRONG; g2p restored.
- Current uncommitted candidate: pressure coordinate interleaved with normal/shear friction in the existing55
  sweeps, one scratch pressure/cell after the kept stress vector. Production WGSL law/energy test passes.
  /tmp/cohesion-coupled-checks.sh measures cases and5kPa jitter. No added dispatches or loosened guards.
- Must reject any new PASS->WRONG in turf-heap-on-soil; before0.0019m/s,3kPa without affine fix0.0253 vs0.01.
  New cut case is narrowly WRONG and must stay visible; do not widen bands. Case wall region now flat0 and
  half-second deposit; dry control sticks0, removing the old false positive. Mass spans exclude initial fill.
- Need complete diagnosis, full gate, web build, central branch viewer, viewer/pad/game checks, stills, commit/push.
  Then spray#179 in its existing worktree; hand-over docs/plans/spray.md. One job at a time, gpuwait before every
  bounded GPU run. Do not merge master. Darcy already pushed d7ae76c, blocked#160, all review checks complete.

# State

## Now (9 Nov): master = train = 4f80e105, impulses landed; scoopticks agent on #322/#323

- **master = train = 4f80e105**: since 5e68e1b6, figure2 (c22a4e69), ricochet (#316), walkback (b8f160e0) and
  impulses (#315, ADR 0122: every edit rect applies, kicks set, impulses add, one IMPULSE_VMAX cap). Wasm cmp same.
- #321 closed: scoop-check's carry share misses more often since impulses (0.19 +-0.11 over 9 runs vs 0.10 +-0.06
  over 6), but the Loader queues no overlapping rects, so its physics is unchanged; the route is the check's
  wall-clock phases. Findings: docs/plans/impulses2.md on branch impulses2 (6291b88e, docs only).
- scoopticks merged (2255c0d2): scoop-check steps the paused viewer tick by tick (#323 done); a shear is its own
  line (#322). 12 runs: pins shear 6/12 on the drive-in (one-tick 31-90 kN spikes against 27.75 kN, likely the
  edge on the buried rock steps); where held, carry loss 0.00-0.10. Runs still diverge from tick ~515 (engine-side).
  #322 waits on Robin: judge pins over a few ticks, dig level as ADR 0120 says, or smooth the pit's rock ramp.
  scoop-check takes a bare base URL; a query string makes it time out.
- #324 (Robin: water splashes run further up the walls): not a regression. The default scale went x1 -> x2.5 with
  toyscale (ADR 0107, 7 Nov 18:17). The tick and max_substep_s are fixed in seconds, so x2.5 takes 1.58x the substeps
  over the same motion and is less numerically damped; halving the substep at x1 splashes higher still. At a fixed
  scale nothing moved 4-9 Nov. tools/splash-check.mjs and harness example splash merged (54467bae). Waits on Robin:
  keep, Froude-scale the clock (ADR), or a measured air-drag loss on loose water.

## Earlier (8 Nov, late): master = train = 5e68e1b6; train queue empty; figure3 running on #300

Robin, 8 Nov: merge verified branches sooner; don't build gameplay round the figures and vehicles on assumption,
propose and ask. Weekly cap 48% (claude-usage), work to it; agents stop where they stand at it.

- **master = train = 5e68e1b6**. Landed today, each verified (head, wasm cmp, remerge-diff) and light-checked on
  /b/train/: machines, characters, weaponscale, wetstripes, hosefix + matedit + hdr, cpu-loop, chipfix, sprayer,
  traction, scoop (#301, c3b26b5d), knockfix (#314 closed, 622d9b49), settle (#269/#270, be131a7a), bodyfriction with
  footing (#313/#258/#240, 7d93e2df; `matter.body_friction` and `matter.bearing_lock` both off by default; re-pin of
  LOOSE_TANK_HASH proven masks-only), figure2 at c22a4e69 (#300, ec1c5e1e/5e68e1b6). Gate 426/0/7.
- Known misses on train: machine-check Tank 1 top speed 5.1 vs 5.33 either way (#292 flake); scoop-check carry-loss
  and lands-below noisy, tip and torque pass some runs (#311 boom torque untaken, #308 nose-over); bearing/plate
  creeps 0.0244 m/s (#258, normal stress, not friction); characters-check x2.5 sand walk 0.48-0.60 of 0.7 since
  traction's ramped pit floor (#285; old pit restored reads 0.69).
- **In flight: figure3 agent on branch figure2 (44f738c7 ahead of master)**: x10 jump from sand fixed (0.276 ->
  0.453 m, push split by the pose it was measured on), x10 weight share 1.000, figure2-check 47/11. Held from train:
  characters-check x1 15/4 (struck figure peak 0); agent is recording why. Plan: docs/plans/figure2.md.
- Next: land figure3 once x1 is explained; sand walk (self-dug trench; and whether the check should walk deep sand);
  #315 (pour.wgsl applies only the first impulse rect, shared with tanks); #311 boom torque; #308.
- Waiting on Robin: body_friction on by default (needs bands + tank checks with it on, and a budget); crew-figures
  idea; #291 rpg size; #289 juice look; twinpeaks look; #221 vs ADR 0108; gels scale; #255; wisp ember.

## Earlier (7 Nov, night): train stage 1 on master at 0d00e29c; stage 2 agents running

Robin, 7 Nov: finish and merge everything in flight, wetting and grains first. Standing OK to merge after verification.

- **master = train = 0d00e29c**: master + arsenal + wisp + ejecta (#263, #264 part) + artillery (#265, #266) + zoom
  (#267; #268 stage 1 behind ZoomDetail, off). Gate 292 passed. On /b/train/: viewer-check (default, x25), pad-check x3,
  tank-check x4/x10, mount-check x2.5/x4/x10/x25, artillery-check x10/default all exit 0.
- The pad-check runaway (failing about half the runs) was two body bugs, both fixed with tests: a struck part kept
  0.075 of its inertia (#275, e2a8bfae), and a lodged rifle round became a 7.8 mg one-pixel steel body the matter push
  threw at 1100 m/s (#277, 7847f70b: lodge refuses a pixel lighter than the lightest solid). Also the blast push now
  pushes by the band share the body covers (#276). No guard loosened. Cherry-picked onto arsenal (6af79316).
- Running, each merging train 0d00e29c INTO its branch, gate + publish + checks, then the overseer merges into train:
  twinpeaks; wetting (holds darcy); shapes (holds spawntemp, platforms). Brief: /tmp/stage2-brief.md.
- Queue after those: cohesion, spray, gels; hdr, matedit; flatworld. micromissile is already in train (its worktree is
  `objects`). Then characters #271, machines #272; settle mode #269, steady state #270; CPU control #273, turn/real-time
  loop #274; sweeps of weapons, materials, sim correctness.
- Waiting on Robin: the twinpeaks look; #221 vs zoom ADR 0108 (live detail-follows-view); gels scale question; #255.

## Objects worktree (6 Nov, 13:00): 1b evidence done, merge held on a Bodies bug

This checkout is `objects`, finished by a Claude agent after Codex stopped. Master 2a356e8 merged in (0c9cef5).
`aabench_objects_env` passes (-0.005130 J against a 0.1 J limit). Three-seed recordings in ~/Movies/jelly-objects/:
10 and 30 degrees on rock and oil on water (#207), low and high. 334d99c fixes rounds frozen in flight against
anchored ground (205 of 663 shots natively, now 0). #207 passes at low (slows 75 to 11 m/s, splashes, bursts on the
pool floor) and in two of three high seeds. **Held from master:** in high seed 2 a late ADR 0042 push (`Bodies::kick`
moves the body by dv x late_s with `set_translation`) carries the resting grenade into the 8 px floor; rapier pushes
it out of the bottom and `Bodies::step` removes it as outflow, so it never bursts. Master's coupling code, not 1b's;
diagnosis and fix options in `docs/plans/objects.md` ("Recordings at 334d99c"). Needs a decision: fix the coupling
on `objects` or on its own branch (bodyvisc #209 works in the same area). 1c's resume point (remove `slow` first,
#217; then grains; then RPG forces #186) is in the same file.

The master-level status below is inherited context, not the state of the objects job.

## Earlier (6 Nov, 11:45): Codex stopped at its limit; eight branches in flight, week at 4% of a 16% cap

- Merged today: palette as a vertical list (#205, d9db992), lodge backdrop (#203, 24a45bf), the one-physical-system
  audit (#208, aa9413a: docs/audits/2026-11-06-one-physical-system.md).
- Direction (Robin, 6 Nov): everything that moves is one physical system (#208): drag and buoyancy in liquids,
  capture in honey and tar (wet Stokes number), bounce off bare walls, heat both ways. Codex took the addendum on
  `objects` (78bb572 shared liquid drag and entry crown, 8250fa7 coated-wall capture) then hit its usage limit; a
  slice 1b is done on `objects` (5012754, gate green) but not merged: a grenade resting on the pool floor is pushed through it by a late liquid kick (#219, master's `Bodies::kick`), fixed on bodyvisc first, then oil-on-water high reruns and objects merges. Robin 6 Nov priorities: 1 a tank that drives (#223, at 15 cm once the scale spike lands), 2 proper rocket and grenade projectiles (1c, #186, first when 1b merges), 3 floating platforms that drop material when damaged (#224, branch platforms, running).
- Running (hand-over in docs/plans/<branch>.md each): `compaction` (#180), `debris` (#206 sparks and debris as
  objects), `spray` (#179 perf runs), `wetting` M2 final checks (#193), `bodyvisc` (#209 bodies feel viscosity),
  `twinpeaks` round two (#204 crude for oil, garmonbozia, #212 name card, #213 isometric lodge from The Return
  stills), `objects` (1b finish).
- Waiting on Robin's look: `spawntemp` (#198, https://pixel-game-4.projects.localhost/b/spawntemp/), `twinpeaks`
  (#204, https://pixel-game-4.projects.localhost/b/twinpeaks/?twinpeaks), `debris`, `hdr`, `wetting`, `cohesion`, `spray`.
- Queued: #215 splashes too big for a 3D-looking world (voice note 2026-11-06-113334; design spike for an
  out-of-plane loss), #210 body heat and ignition. Parked: #214 fabric (Robin: nice to have).
- Tidy: 39 worktrees of merged branches removed (13 -> 17 GB free); one with untracked files kept
  (.claude/worktrees/agent-a539f2ab18132837b, branch backdrop). /tmp/bb-wait.sh gpubusy now ignores shell lines
  (a runner whose own command line named inspect waited on itself for 37 min).

## Earlier (6 Nov, 10:40): six branches in flight, week at 2% of a 16% cap (resets Fri 09:00)

- Robin's voice note 2026-11-06-100756 sets the order: compression first (#180: snow compacts a lot, sand barely),
  vehicles (Codex, `objects`), and a Twin Peaks backdrop (#203) plus a `?twinpeaks` mode with four materials (#204:
  creamed corn, oil, coffee, and my pick, Douglas fir).
- Running (Claude agents, each with a hand-over in docs/plans/<branch>.md): `compaction` (#180), `lodge` (#203),
  `twinpeaks` (#204), `spawntemp` (#198), `spray` (#179 perf, cutting Codex's ~5 ms). `wetting` M2 (#193) is built
  (eb0ef86: snow pores, orange juice, stains; snowsoak numbers in docs/plans/wetting.md); final checks pending.
  Next on #193 waits on Robin: the striped stain band (spreading units breaks parity with 7d201c7), removing the
  parity code.
- Waiting on Robin's look: `debris` (#144, https://pixel-game-4.projects.localhost/b/debris/: 900 of 900 land, 0
  buried, rest 4 s, +0.25 ms), `hdr` (#195, https://pixel-game-4.projects.localhost/b/hdr/: Y or the footer toggles,
  AgX default, ?tonemap=aces, ~0.06 ms), `wetting`, `cohesion`, `spray`.
- Logged: #202 Live::pour_rows drops the fractional remainder.
- Disk: cleared 13 merged branch-viewer caches (target/branches) and the idle darcy and hdr targets, 8.6 -> 21 GB
  free. Codex's cohesion captures (~10 GB in its target) go once Robin has looked at cohesion.

## Earlier (6 Nov, 00:30): master + three branches waiting on Robin's look, week at 97% of a 99% cap (resets Fri 09:00)

- Master: oobleck back on alt+8; palette five columns, names as tooltips (#197). Gate green.
- `wetting` (head 659f371, https://pixel-game-4.projects.localhost/b/wetting/): pore water stages 1 and 2 (#160),
  grains under water saturate at once and Green-Ampt stops when the front is slower than 1 px per 2 s (#194), the
  dry/damp/wet/saturated bar (#153), loam on alt+9 with soil now sandy loam (#196), palette and oobleck picked
  across. #199 (wet grains flung above a pool): column kernel fills by level and splits plunging runs, 463 -> 27-58
  grain-ticks in flight, all at the impact zone; not zero. #200 (pond depth ignored): F excludes the surface cell,
  sand front 4-5 px under 1 m vs 3 px under 2 cm; soil and loam show 3 px either way because their front moves
  less than a cell in 10 s. Open: sandsink's 2 s limit is flaky (1.22-2.05 s). Hand-over docs/plans/wetting.md.
  Merge after Robin's look.
- #193 mixture model on `wetting` (ADR docs/adr/draft-mixture.md, Robin's decisions 6 Nov recorded there): M0 and M1
  built (head 26e64ab, gate green): any wetting liquid soaks in, one per grain, one pore pass per pore liquid; water
  bit-identical to before (0 of 5.6e9 cell words differ); diesel enters sand and soil, crude/honey/mercury walled out;
  mass exact per liquid. Twarakavi 2009 eq. 7 checked, code matched. Loose ends: take_pore reads oil grains with
  water's density; passes run for every pore liquid, not just those present. Next: those, then M2 (snow, stains).
- Scout findings, 6 Nov 09:00 (read-only, each is a note on its ticket): #144 debris is viewer-only (debris.js), the
  start-inside gate at :88 sinks pieces, fix all in debris.js; #198 spawn temperature plan copies `#wet-set`; #195 HDR
  side buffer + log-luminance reduce + ACES in draw.wgsl fs, ~0.1 ms est.; #180 compaction can use the unused
  `dilation` slot as ln(V/V_loose); #139 Lu-Likos suction stress from the VG rows, mud past the liquid limit, after
  cohesion merges; #194 sandsink flake is pore apply's thread-order winners, fix by index; #179 spray's cost is six
  dispatches per substep over full capacity; #183 cohesion merges clean on master, mechanical conflict with wetting in
  friction.rs, re-time friction on a quiet machine; #170 honey has no adhesion term, viscosity only slows it.
- `cohesion` (#183, /b/cohesion/) and `spray` (#179, /b/spray/): Codex finished both, checks pass, in review.
  Spray adds ~5 ms per tick at normal pressure: look at its cost before merging.
- `objects`: Codex stopped mid 1b at its usage limit; I committed its work as 87575a6 (represented mass per cell,
  mask edits and split pieces, save format 2). Builds, tests pass, no tests for edit.rs yet. Next: finish 1b,
  then 1c, then the tank (1d-1f). Codex weekly resets Wed 11 Nov; its 5h window first. Robin has the prompt; brief
  status in docs/codex/2026-11-05-sol-objects.md.
- Next for Claude, from Robin's voice notes 2026-11-05-220020 and -221625: #193 one mixture model for any liquid
  in any porous row (oil into sand and soil, water on oily sand, mercury stays out, snow staining); pore stage 4
  capillary cohesion on top of cohesion (wet sand clumps, soil to mud #139); #198 spawn temperature control; #195 HDR and auto exposure; #144 debris lands and rests; #180 compaction; #170 honey.
  Feedback recorded: one consistent model across all materials, never a sand special case.

## Earlier (5 Nov, evening): master c797a15, stopped at the 95% weekly cap (resets Fri 09:00)

- On master: blastperf (#89, review; browser high sand barrage 20.2 -> 8.3 ms mean, 98 -> 15 worst) and bubble
  shading (#188 done). Gate green on both trees.
- Codex (Sol) brief: docs/codex/2026-11-05-sol-objects.md. Design 1a done on `objects` (docs/plans/objects.md, ADR
  0096); Robin passed it the build prompt for 1b+1c (#184, #186 doing). 1g now says component damage is stepped
  (100/75/50/25/0%), no per-pixel axles.
- Claude jobs, docs/plans/round-two-claude.md, each pushed with its hand-over, none merged:
  - Darcy #182, branch `darcy`, hand-over in docs/plans/pockets.md (41d5cbe: the wet gate at friction.wgsl:109 was
    measured and reverted; crater-floor scour is the lead). Not gated.
  - Cohesion #183, branch `cohesion`, hand-over docs/plans/stability-140.md. Running when the cap hit.
  - Spray #179, branch `spray`, hand-over docs/plans/spray.md. Started just before the cap.
- Resume: read each hand-over, restart one fresh agent per branch from it, verify before merging.

## Earlier (5 Nov, 10:00): master 921836c, round six and backdrops merged, Sol stopped at its usage limit

- On master: guns round six (impact smoke into the air grid, debris by impulse over mass at a 0.1% ejecta share,
  shared bubble trails; #176, #175 done; docs/plans/weapons.md "Round six") and backdrops (hall, mountain, forest, the
  picker; #177 done; docs/plans/backdrops.md). Gate green at 921836c: 186 passed, 0 failed, 3 ignored. Stills in
  ~/Movies/jelly-guns/r6-* and ~/Movies/jelly-backdrops/. Robin on round six: "looking improved".
- Not started, both in docs/codex/2026-11-05-sol-guns-backdrops.md (jobs 1 to 3 done): job 4 blast performance (#89),
  step 0 first: a blast as a growing invisible solid, per direction by each material's resistance so soil over rock
  loses the soil and keeps the rock; then job 5 granular spray (#179). Restart Sol with "Read
  ~/Projects/pixel-game-4/docs/codex/2026-11-05-sol-guns-backdrops.md; jobs 1 to 3 are done and merged; do jobs 4 and
  5 in order, following its rules."
- New rule, engine-design 9.4: cheats that get away with it are welcome, labelled, mass exact, deterministic.
- New tickets today: #183 soil clumping, #184 munitions as bodies, #185 grenade trail too thick, #186 the RPG as a
  real force-propelled round (rename rocket to rpg), #187 mountain needs snow. Candidates for Sol after job 5: #186
  with #185, then #140 (cohesion creep, which blocks #181, #183, snow) and #182.
- Statuses tidied: no ticket left "doing"; merged work (#110, #125, #135, #136, #160) in review for Robin's look.
- Worktrees guns and backdrops removed (merged). The usage cap is 93%, week at 92% until Fri 09:00.

## Latest (2026-11-04): integrate merged to master at 026a4b7

- Merged (docs/plans/integrate.md): stability 6a480b9, smoothing d4e8507, pockets 0d77827 (its three flats
  regressions accepted by Robin), flour with new-materials 91d1dda (6-bit material ids), melting 0b15fa4, steam-detail
  d1d272f. Web build rebuilt; gate green at 4cb56eb (151 passed, 0 failed, 2 ignored); viewer-check, layout-check
  (five sizes) and pad-check ok on https://pixel-game-4.projects.localhost/b/integrate/ .
- guns merged too (Robin: "just merge guns its fine", the laser gets reworked anyway): revert undone at e222d0d,
  gpu_beam's sand case held `#[ignore]` as WRONG (guard clips 70109 J of 900000 J, 7.5 cm deep; the beam's carry
  stops at the old 1200 C ceiling, sand melts at 1700 C under 3000 C; #111). Round six part-done: impact smoke,
  debris speed (#176) and bubble trails (#175) left, docs/plans/weapons.md. Web build f4150fa; gate green at 468b5e5
  (175 passed, 0 failed, 3 ignored); viewer-check and pad-check ok on master. backdrops (unfinished, #177,
  docs/plans/backdrops.md) and the older branches left out.
- Known WRONG carried in: flour/water (48.74 against 20.5-22.1, needs #160 pore water), granular/soil-poured-on-snow
  (18.14 against 35-80, already WRONG on master), steam-detail's look/fire-pool and fire-spread (#167, #168).

# Flour branch: 2026-11-04

Dry corn starch #163 implemented at measured 689 Pa cohesion; jitter settles by +6 s, live heap case passes
(55.48 deg, zero late speed, 100% asleep). Water case remains WRONG: dry-bulk projection buoyancy raises the cloud,
COM 22 -> 48.09 px in 8 s; conserved pore water belongs to #160. Never change dry mass to pretend this is solved.
Gate: 148 passed, 0 failed, 2 existing ignored; full web build complete. Viewer/layout pass; stills in ~/Movies/jelly-flour/. Committed branch viewer is served from this worktree at
https://pixel-game-4-flour.projects.localhost/b/flour/ . Robin authorised central publishing; --build flour, viewer-check and all five layout checks pass at
https://pixel-game-4.projects.localhost/b/flour/ (16f5fa3 source-identical handover).
Handover: docs/plans/flour.md; source row: data/materials.toml; cases: data/cases/29-flour.toml.

---

# Fire-depth checkpoint: 2026-11-04, steam-detail

#154 remains incomplete. Source step76fa3e9 and cp(T)/feedback/face-transport/cache checkpointaee6cfd pushed. Closing at Robin's request.
Pool look0.561m WRONG; steam PASS; spread0.21m WRONG. All5 heat-fire stay PASS. Width4 never ignites,
width16 too tall, width64 meets box top. Exact fuel/heat ledgers close, but new no-guard check exposes1.365MJ clipped.
Blockers:#167 column sources still use slice caloric mass/O2; #168 inert900C pilot reaches912.12C. No band widened.
Left4 incomplete; Left5-7 not started. Gate148 passed,0 failed,2 ignored; full web build done. Budget/publication
checks PENDING: other worker's inline waiting shell matches gpuwait itself. Own queued wrapper stopped; no
background GPU job left. Central viewer built at aee6cfd; recorded gallery HTTP verified. Final lava budget BUSY(load11.4,GPU83%), total4.54ms; air0.47/.15, heat0.18/.12,
view0.31/.27 OVER (#124), not a quiet verdict. Resume from docs/plans/fire-depth.md (Sol section); all before/after values in
 docs/measurements/fire-depth.json. Recorded stills:~/Movies/jelly-steam/fire-depth-2026-11-04/.

---


# State

## Latest (2026-11-04): steam-detail (#136), branch not merged

- The heat tool is a flux in W/m2 into matter faces open to the air (heat.wgsl `tool_flux`), three settings in
  settings.toml (low 7e4 hob, medium 3e5 hot-air gun, high 1e6 torch), buttons in the heat panel, default medium.
  `air.wgsl absorb` no longer warms the air in the brush: it held the air over a pool at ~1000 C, which is why steam
  never made fog. Cases: heat-tool/water-surface (+ -40s) record boil rate vs q A / L, heat-tool/sand-torch.
- Open: look/fire-pool (flame height 0.80 against 0.12-0.45, smoke 0.40 against 0.25) and look/fire-spread (width 0.24
  against 0.5) are out of band with the 1e7 W/m2 igniter override; ignition needs 3+ s at 5e6-1e7. Sand at high reaches
  710 C in 30 s (23 K/s at the centre), not 1700; 2.5e6 would.

## Branch `guns` rounds three and four (2026-11-04): 3D impacts, organic debris, air puffs, 6f8ab36, not merged

- Round three: 3D crater (cavity = E / impact_pa, cone, 64 samples a pixel), grains pushed by their slab share, drawn
  fragments (event 5) from the matter outside the slab. Round four: no rebound at the shooter (ejecta curtain about the
  normal; glance only within 10 degrees), fragments seeded at the cut pixels with lognormal speeds and scatter, an
  overlay of dust, chips and bouncing chunks (`public/viewer/debris.js`), and a crater's fines and the muzzle's smoke
  into the air grid as SOOT (event 6, a labelled reuse; `crates/play/src/impact/puff.rs`, `tests/gpu_puff.rs`).
- Open: the air draws the fines in smoke grey, faint on the dark backdrop; a dust quantity of the air's own (coloured,
  settling) is the follow-up. Fracture #148 not started. Details: docs/plans/weapons.md round four hand-over.

## Branch `guns` round two (2026-11-04): forces, debris, splash, not merged

- Crater and debris from forces only (`impact.rs`). Grain radial share 0.004: rifle in sand 16 unique particles
  (target 4 to 12, over), gravel 3. Law test `the_matter_is_given_the_momentum_the_round_loses` passes.
- Crown: back jet in liquid, scaled by Re (water yes, lava none). 0.12 m / 81 g at 45 degrees in water, noisy at 60.
  Bubble trail visual only (guns.js). Muzzle flash stronger; tools/flash-still.mjs. Stills ~/Movies/jelly-guns/round2-*.
- Open: debris still above 12 in sand, scorch 1 to 2 px, #148 fracture not started. Details docs/plans/weapons.md,
  docs/branches.md `guns`.

## Branch `guns` (2026-11-04): weapons rework, 60095bc, not merged

- #130 aim like the hose (arrows/WASD set `guns.aim`; the cursor is the muzzle, press fires at once; hose arrow overlay).
- #132 penetration by Poncelet drag in SI units (`impact.rs`): 7.62 ball 12.6 cm in sand within 30%, rifle 3.35 m in
  water. `GRANULAR_AREA` 4.5 is fitted, not measured. Units table: docs/plans/weapons.md "Units of a shot (#137)".
- #133 scorch: a 4-bit level in `Part.m` bits 24-27, ground stained through `set_ground`; darkens in `view.wgsl`.
- #134 crater with ejecta (cap 14 px, 260 cells, 6 m/s) and a muzzle blast that digs a pit behind the first loose cell.
- #131 visuals: muzzle flash sparks, smoke (JS only, the engine's air takes no soot), 120 px tracers, dust in the
  material colour. #137 scale: the viewer pixel is 1.5 cm; `data/settings.toml pixel_size_m = 0.1` is stale.
- Verified at 60095bc: gate 153 passed; viewer-check, layout-check on GPU and `?gpu=0`; game-check fire-pistol ok,
  fire-recoil unchanged WRONG (listed #12), seen_share 1 after the pit-spark fix. Stills in ~/Movies/jelly-guns/.
- Known: shotgun pellets 2-9 bore deeper than pellet 1 (earlier craters are vacated); no measured 9 mm-in-sand figure.

## Latest (2026-11-04): Astra merged, master 6cf1e15, pushed, not shipped

- perf-stability merged (f57928c): the fused solve, contact, pressure and vapour quench. Against `pre-astra` with the
  same demos (docs/perf/pre-astra, post-astra): dispatches -13 to -16% on all seven budget workloads, GPU ms/frame
  about 8-14% down (pre-astra was taken on a busy machine; re-take A B A B pending), no PASS->WRONG in 162 GPU cases,
  4 improved (look/lava-water, salt/grain-used-up, pairs/lava-over-water, column-collapse-runout). Still OVER:
  friction 4.31/3.00, view 6.68/0.27. #98, #106 done.
- #118: the fusion had put mg and cg at 11 storage buffers; the browser fell back to the CPU. Partials now live in the
  scalars buffer; `Gpu::module` asserts ten; viewer-check fails a GPU URL that fell back. Gate 147; viewer, pad,
  layout checks green on GPU (webgpu apple metal-3) and `?gpu=0` at f57928c.
- Robin on the lava quench: "looks great ... crunchy". Voice note: water under and among cooled lava reads as holes
  (#121: draw priority so rock wins a shared pixel; basalt #119).
- Waiting on Robin: `steam-detail` 1159a8d (air cell 1, substeps 8 / cell, eddy mixing 0.003 m2/s for the hollow,
  dense look, #125). Gate 147, no GPU PASS->WRONG, browser checks clean; air 0.48 ms. #126 (runaway pause with lava)
  not reproduced by pairs/water-onto-lava-bed; needs deep water and the full-pressure hose, or a recording.
- In flight: new-materials worker (foam #127, three dense liquids #128) in ~/Projects/pixel-game-4-mats.
- Designed, not started: machines (BRIEF 8.2, docs/plans/machines.md, #123), M0 a driven axle as a kinematic body
  first; load against strength (#122, a jet snapping a thin slab). Weapons plan (#109-#115) still next after that.
- `gpuwait`'s pgrep matches any command line containing "gate.sh" or "viewer-check", including the waiting shell of a
  heredoc-launched script and another agent's wait: two waits deadlocked on 4 Nov. Launch scripts from a file, never
  inline in the same command.

## Latest (2026-11-03, later): #74, #72, #61 merged, master 888129f, pushed, not shipped

- #74 (906f90c): the pad wheel is SVG ring arcs over the full circle, tile-filled; the outer ring needs a push past
  0.93 and lets go below 0.85. Size and pressure are no longer remembered per material (pad or desktop); hose.js
  `prefs()` is just `{ aim, step }`. pad-check covers the arcs, a 0.85 push staying inner, and kept settings.
- #72 (3e9e193, ADR 0081): the fast oobleck crater was the case pour, not the overfill correction: `run_pours`
  started a tick's rows below the spout, inside the pool. Spout moved to 10 px; the CPU projection gained the ADR
  0047 stiff-face weighting. Fast 1e4 CPU 63, GPU 65 (floor 60). Follow-up #75: walk pour rows upstream like the hose.
- #61 (888129f, ADR 0080): air-path pool fire keeps burning under thermal expansion; fog draws only steam past
  saturation, so `look/steam` clears at 5.65 s. Follow-ups: #76 LN2 vapour still fogs (needs its own slot; heat
  module at ten storage buffers), #77 air-path flame doesn't spread, #78 (Robin) the look/steam and look/fire-pool
  bands.
- Gate 146; viewer, pad, layout checks green on GPU and `?gpu=0`; heat-fire, air/pool*, liquids-three all PASS.
  look/steam, look/fire-pool, look/fire-spread WRONG, as on master before.
- Remote branches `viscous-overfill` and `pool-fire` are merged but not deleted (remote delete was refused here).
- Waiting on Robin: #73 look review, #70 band ceiling, #71 LN2 pace, #78 look bands, the OK to `ship jelly`.
- Next: the demo film (#57: tools/promo, ElevenLabs music, replaces the Jelly film on https://smallmill.app/works/).
  viewer.js still over 600 lines. Take /diag/ down when PC work ends.

## Latest (2026-11-03, night): five branches merged, master 7e6f244, pushed, not shipped

- Merged: `pad-menu` (#66 drawing no longer stalls the main thread: the overlay paints only what changed, 12.4 ->
  0.33 ms script a frame on a 128 px stroke; #65 controller layout v2 with `menu.js`, `wheel.js`, scenario picker
  `#scn`; #68 the hose leaves the circle's front rim, `rim()` in pour.rs, one round brush), `lighting` (#56, ADR 0076,
  `sun.wgsl`, `?light=0`; #67 edge smoothing, ADR 0079, `set_smoothing`, toggle beside quality and in the pad menu),
  `liquids-three` (#59, ADR 0077: mercury, shear-thickening oobleck, liquid nitrogen with film boiling; steel and
  concrete tiles split), `overhead-band` (#60, ADR 0078: matter over the top flies ballistically and returns,
  removed past 2 world heights; #69 the pack measure counts only matter under the band top).
- Gate 146 passed; viewer-check, pad-check, layout-check green on GPU and `?gpu=0`; band, liquids-three and
  flats/hose-underwater cases as the branches reported.
- Known wrong: `liquids-three/oobleck-crater-fast` (#72): the overfill correction (ADR 0032) ignores viscosity.
- Waiting on Robin: #73 look at the merged lot; #70 band ceiling (2 or 3 screens); #71 LN2 pace (5x?).
- tools/branch-viewers.sh now unlinks a symlinked entry under public/b instead of rm -rf through it (it emptied
  a worktree's public/ once).
- viewer.js is 880-odd lines against the 600 hard limit (already over before these merges).
- Next: #61 (thermal expansion kills the pool fire, steam fog lingers; LN2 fog lingers too), #72, then the demo
  film (#57, tools/promo, ElevenLabs music). The diag channel (`~/Projects/.jelly-diag`) comes down when PC work ends.

## Latest (2026-11-03, late evening): viewer-tidy and win-perf merged, master 8da60e2, not shipped

- Tidy viewer (#51, #52, #62): one top bar, icon tools, material tiles, the quality dropdown (low, high, ultra),
  Xbox controller (`public/viewer/gamepad.js`, `tools/pad-check.mjs`), heat tool on, T/P one overlay at a time.
- Windows (#63): Dawn/D3D12 charges ~50 us per indirect dispatch, even empty; the pressure solve now dispatches
  direct over every tile. Robin's PC (RTX 5060 Ti): empty 14 -> 120 fps, ~40k water 21 -> 120 fps. Bench hash
  unchanged. `docs/learnings/windows-d3d12.md`. High and ultra not yet measured there.
- In flight, one agent each: `lighting` (#56, ADR 0076), `liquids-three` (#59, ADR 0077, plus the steel/concrete
  tile colours), `overhead-band` (#60, ADR 0078). Then #61, then the demo film (#57).
- Remote diagnostics for the PC: `~/Projects/.jelly-diag` at https://192.168.0.251/diag/ (LAN only); to come down
  when the PC work ends.

## Latest (2026-11-03, late): grain-slip (#55, #58, the overturn half of #6), ADR 0075

- Slip needs a liquid in the cell (GPU `mix.wgsl`, CPU `grid.rs`): grains no longer sink through grains. Gravel on
  soil stays on top on both paths; a turf-over-soil heap in the viewer is under 1 cm/s within 3 s of the pour and
  its core stops changing from 13.5 s (master: 6 to 9 % of its pixels every half second through 20 s).
- Left: the frictional creep (#6): gravel heaps spread 0.2 to 0.4 px/s and stand at 24 to 27 degrees, master alike;
  soil on snow still sinks, half as far (`granular/soil-poured-on-snow` WRONG).
- New cases: `flats/turf-heap-rests` (viewer path), `granular/turf-heap-on-soil` (plain GPU, flicker a record).

## Latest (2026-11-03, night): heat-fire (#53, #54), ADR 0074

- Overlays: `set_overlay(kind)` 0 none, 1 temperature, 2 pressure, GPU and CPU; matter only, so clear air holds.
- Thermal expansion: liquids' density follows temperature (`expansion_per_k`); warm water turns a pool over.
- Fire and smoke pixels: `light(x, y, width_px)`, a 65536-slot ring in the heat module; a lit oil pool burns at the
  pool-fire rate (5.27e-4 kg/s measured, 5.3e-4 expected) and spreads. Air-combustion cases pin `heat.fire_px_kg = 0`.
- Rough: lava under water does not steam; wood terrain cannot burn; flames read as dots, not tongues.
- Next: #55 (grains sinking through grains, the slip fix from `sleep-displacement`), #58 (GPU heaps not settling).

## Latest (2026-11-03, evening): layered-black merged (#49), not shipped

- Robin on #46 live: still black pixels in motion, water pixels on sand. `--example layered` (six layers poured,
  every tick judged; `-- compare` makes the table and contact sheet): background inside matter 404 -> 178 px a frame
  in motion, 282 -> 150 at rest. Causes: the fill gave up at the sealed liquid (wet beds), seam 2, no fill between
  moving and resting grains. Lone water on sand while pouring is mostly real drops (the sim); the picture's 3.8 -> 0.7.
  ADR 0073 amendment; view 0.22-0.25 of 0.25 ms (no headroom). Rough: #47 tears, an oil-on-water gap band, CPU optics.

## Latest (2026-11-03): contiguous matter merged, master 07fe064, not shipped

- #46 (Robin: little black specks in sand): grains drew one pixel per particle in a 2x2 cell of four, so a bed was
  27-33 % background. ADR 0073: enclosed empty pixels take the nearest grain, a `seal` kernel closes the liquid's
  pinholes; CPU renderer mirrors it. Bed 27.4 -> 0.7 %, falling sand 27.1 -> 5.4 %. view 0.21-0.24 of 0.25 ms.
- Known: `flats/pour-stream-look` WRONG (one-column crack bridged, in the ADR); stream tears are the sim's (#47);
  island view 6-7 ms on master already (#48). Overseer ships.

## Paused (2026-10-26, evening): three branches parked mid-work, master e9737bf

- Robin paused everything here. Master e9737bf carries: foundation (gate, jp-play, lockstep clock), backdrop,
  settle-debris and settle-creep (ADR 0070), character steps 1-3 (ADR 0069, crates/character, not in the demo).
- Harness on master: ok jump, slope-step, blast-wall, mass; WRONG walk (#11), fire-recoil (#12), cover (#36),
  blast-ground (#32, #35), pool (#36, #40), settle (#43). Guard ok everywhere.
- Parked, unmerged, each with a resume list in its `docs/branches.md` section:
  - `impacts-force` 387e2f8 (#36, ADR 0066 I1-I4 built, GPU impulse adds momentum): blast-wall and mass go ok;
    cover still WRONG because each round leaves a 3 cm tunnel the next one uses (#44); settle regressed to 4.5 s (#45).
    Then game-bands rewrite, drop `impact_pa` with debris.rs, remove the eprintln, `--audit`, merge.
  - `sleep-displacement` 4555178 (#43): cause found, `mix.wgsl` `mixed` let grain-only cells slip (also bug 1 in
    grains.md). Slip fix alone gives 12/12; drift sleep is optional (16 B/particle). Before merge: split the
    gravel-on-0/-1 repose drop, re-band gravel-on-sleeping-island to about 52 ± 5, REHIT checks, gate, build-web,
    checks, ADR, CPU backport row (`crates/matter/src/slip.rs`).
  - `character-rig` a829757 (#11, steps 4-5): rig API in jp-bodies on a rapier multibody, tone, root spring. Spike
    numbers untrusted: a 17 mm joint gap in a multibody means a placement or measuring bug. Fix that, choose,
    write the step-4 and step-5 tests, split bodies lib.rs (437 lines), gate.
- ADR numbers: sleep-displacement and character-rig both planned 0071. Whichever merges first takes it, the
  other the next free.
- Next after those: enemy E1-E4, guns G1-G7, character steps 6-12.

## Latest (2026-10-26): harness, settle fix, designs for force impacts, the character and the enemy, f6909e2

- Robin's binding asks this day: real physics to scale (engine-design G11: masses, summed forces, impulses, no
  assigned velocities); projectiles actually simulate their force into matter (ADR 0066, #36); a skeleton enemy with
  particle skin and damageable legs, arms, brain and core (ADR 0067, #37); gameplay in lockstep with the engine tick
  (#17); the headless harness is the main testing ground and tests what a player sees (#38), with an occasional
  `--audit` of real frames.
- Landed on master: the engine-design skill and architecture review (#8, tickets #14-#30); ADR 0065 and
  `docs/plans/character-build.md` (#11, #12); the harness `node tools/game-check.mjs [scenario] [--audit]` (#9,
  reworked in #38; page /harness/, bands `data/game-bands.toml`, review `docs/review/2026-10-26-harness.md`); ADRs 0066
  and 0067 with `docs/plans/enemy-build.md` (I1-I5 impacts, E1-E10 enemy); the settle-debris merge 78cd091 (anchor on
  every face to a solid cell: #31 and #39 blow-ups gone, guard ok on every seed).
- Harness now: ok jump, slope-step, blast-wall, mass; known WRONG walk (#11), fire-recoil (#12), cover (7 of 10 rounds
  through 45 cm sand, #36), blast-ground (#32, #35), pool (#36, #40), settle (creep, #10).
- In flight, each in its own worktree branch, overseer merges: `foundation` (#27 gate, #15, #14 jp-play with #17
  lockstep clock and one RNG, #19, #20); `settle-creep` (#10's creep at the bunker foot, bug 1's friction slip);
  `backdrop` (#13, air alpha 0 under a flag, a grey monolith parallax canvas behind).
- Next after those merge: ADR 0066 impacts I1-I5 in jp-play; the character build steps 1-12 and guns G1-G7; enemy
  E1-E4 (no character needed) then E5-E10. Open numbers to check are listed on #36 and #37.

## Latest (2026-10-25, night): impacts by grid cell, splashes (ADR 0064 revision), 1b9910c

- Robin: rounds hit far too hard, and water explodes when shot. Both fixed and measured by `tools/demo-check.mjs`, which
  now also fires the rifle into the pool and fails over 12 m/s.
- Cause of the explosions (and #7, closed): a lone broken pixel left its 2x2 grid cell solid (`ground.rs` `cell`,
  two of four), and the chip placed in it was thrown out at 76 to 425 m/s. Ground breaks a cell at a time now
  (`Live::cell_px`); chips join the engine where they broke and the engine flies them (the page no longer flies or
  sprays chips; `?nospray`/`?spraymat` are gone).
- Packed ground about 4x harder, one-round track, grenade fragments 0.5 g: the rifle makes small holes. Water: each
  liquid pixel on a track gets the round's lost momentum, capped 2.5 m/s, 48 a round, plus an entry splash.
- Result: peak 2.0 m/s, substeps 2, particles exactly start + broken. Robin judges the look (splash size, hole size).
- Next: Robin's verdict on the feel; then melting as the sim's rule (#3's second half); then the scrolling world,
  walkable caves (flood fill vs the 7x22 figure, jump ~40 px), water that settles in them, parallax, CC0 assets.

## Before (2026-10-25, late): impacts on the engine (ADR 0064), 20df13e

- The blast demo's ground is all engine now: packed sand, soil, gravel and sod hold as ground and break into their
  grains; a bunker of plaster over concrete over a steel core; a pool. `GpuView::strike` marches rounds of real mass
  and speed (rifle 4 g at 900 m/s, buckshot, grenade fragments), breaks ground by each material's `impact_pa`, kicks
  grains in place (a kick word in the eraser, pour.wgsl), glances rounds off hard solids and sparks off steel. The
  page flies chips until they rest and sprays them back. Weapons on 1-4, wheel, Q; a weapon bar.
- `node tools/demo-check.mjs` scores each gun: about 200 cells for the rifle in 2.5 s, 1000 a grenade, mass held
  except through the open top. `?nospray` and `?spraymat=<name>` are its bisection switches.
- Found: cohesive debris heaped in a crater blows up on the GPU friction step (2145 m/s, substeps at the cap): bug
  1's defect again. Debris is cohesionless for now. A smaller spike (~70 m/s, a second) remains: #7.
- Next, in order: #7 (and a per-particle speed bound as the safety net); melting as the sim's rule so the plasma's
  page melt mask goes (#3's second half); then Robin's asks still open: a large scrolling world, caves drawn so they
  stay walkable (flood fill against the figure's box, jump about 40 px), water poured that settles into them,
  parallax and CC0 assets (Kenney, Quaternius), each licence checked.

## Before (2026-10-25): Rust first (ADR 0063)

- The game is built here. `~/Projects/kaigen-game-1` mirrors this engine on Kaigen to make showcase demos and never
  leads: the beta licence allows no commercial use, and s.7(i) bars using Kaigen to improve a competing engine. Decide
  Kaigen or Bevy for the game's renderer before the key expires on 2027-02-04 (kaigen-game-1#4).
- **Bug 1 found** (`docs/learnings/grains.md`, cases `granular/gravel-*-on-soil`): it is the frictional grain model on
  both paths, not the GPU port. The CPU passes only because settling freezes a placed block before it moves; with
  settling off it turns over just like the GPU. Not the sweep count; the warm start makes it worse; with big cohesion
  the step adds energy. The elastoplastic model holds. Fix options are ranked in the learnings, starting with "jam":
  grains under yield held at once, as GPU sleep.
- **The game's order here** (changed: the game's platforms are solids with a strength, not soil, so #3 is the real
  gate and bug 1 is rubble resting):
  1. breakable and meltable solids on the GPU (#3);
  2. bug 1 by jamming (#6);
  3. the character controller on the solid-pixel grid, then its render's mask as a moving body (#4,
     `kaigen-game-1/docs/CHARACTER.md`);
  4. massive levels by fidelity tier, ADR first (#5).
  #2 (the demo's feel) still waits on Robin.

## 2026-10-25: the blast demo, `public/demo/`

- https://pixel-game-4.projects.localhost/demo/ is the first game test. A D move, Space jumps, the mouse aims, the left
  button fires the rifle and the right button the plasma; R resets. The concept is in `scratchpad.md`, "the game".
- The page drives `GpuView` and keeps its own mask of the ground it painted; nothing is read back from the GPU.
  - The rifle walks a ray to the first cell, wears its hit points down (rock 4, brick 2) and spills gravel.
  - The plasma is the hose firing lava at 7.8 m/s through a 2 px nozzle. A ballistic trace from the muzzle finds where
    it lands, and the cells it dwells on glow and melt into placed lava, which sags, drips off edges and crusts. The
    trace and the stream agree in the stills.
  - The figure is a 7 by 22 px box with axis-separated collision against the mask; it is not matter.
- `node tools/demo-check.mjs` drives it headless: stands, walks, melts (58 cells in 3 s), chips (21 cells in 31
  shots); stills go to `target/demo-check/`.
- Known limits: melting is the page's rule, not the sim's (rock has no melt point), so lava the sim moves never
  melts anything; the plasma's lava pools on the floor (about 1,000 particles a second); there is no character art yet.
- **Next for the game:** Robin's feel verdict. Then breakable solids in the sim (strength per material, heat melting
  ground on the GPU), so the page's mask and trace can go; a coarser game pixel; the baked-sprite figure.

## Before that (2026-10-25): 2D for now (ADR 0062), on `master`

- Robin: purely 2D for now, the hooks kept for 3D later. Master fast-forwarded to hinterland (dbe11e1) and the viewer
  starts with one flat; `?flats=3` opens the hinterland. No 3D code removed; the flats cases keep running.
- One flat builds none of the 3D look, no crossing, no back-flat gravity. It keeps sleep on the GPU, the pressure
  anchor and every 2D fix of 8 to 10 October.
- **Next:** a quiet-machine `jp budget` and `viewbench` on master against the reactions tip 9191ceb (owed, ADR 0062);
  then the front-physics bugs from `public/inspect/bugs.json`: 1 (soil carries no load, likely under 2, 3, 6, 7),
  gravel sinking through soil, the shore churn that keeps water awake (`flats/island-sleeps`), 29, 38.
  `paused-crossing-16` and `paused-look-33-18` are 3D and wait for the hinterland's return.
- The hinterland's own resume point is the next section.

## Hinterland, parked (2026-10-09 to 10-10) (ADR 0050), on branch `hinterland`

- `?flats=3` stacks the sandbox three times in one GPU grid with an island in each. They are drawn front to back,
  raised and fogged. `[` and `]` pick the flat the tools act on.
- The back two are worlds at twice the scale in the same cells, drawn 1.6 and 1.28 times the frame, so their ends
  never show. Gravity is halved from the air below flat 1 (`Params.grow`, `gk`); `flatsdrop` measures it exact.
- 43k particles, 91 fps headless.
- **Next:**
  - Robin's verdicts on the bug list at https://pixel-game-4.projects.localhost/inspect/ (notes in
    `docs/inspect/notes.json`), then fix in its order, front bugs on this branch. Bug 1 (soil carries no load) likely
    underlies 2, 3, 6 and 7. Round 2 (2026-10-09, 69 scenarios on 1/4/5 flats, 27 bugs, 9 hinterland).
    Fixed 2026-10-10: 25 (the wall jet: the pour no longer places particles inside the ground) and 28, found on the
    way (a rare whole-domain kick: CG breaking down on awake water sealed by sleeping cells; ADR 0060, the pressure
    anchor, 1e-6 on faces to sleeping cells only; 1e-5 cost sleep in `gravel-on-sleeping-island`). Committed 1313b3f,
    marked fixed in `bugs.json`. Cases `flats/hose-*` (`data/cases/21-flats-hose.toml`); `SOLVER=<file>` on a flats case logs the solver to that file.
    26 too (the hose packed water 35 to a pixel underwater and it spilled on stop): matter poured into a full cell
    is a volume source in b1 (ADR 0061), `flats/hose-underwater*`; added only on a pour tick, so a tick without a
    pour keeps HEAD's bits (`b1 = q - div` with q zero flipped -0 to +0 and moved `salt/grain-used-up` by 1.2 s,
    `docs/learnings/bands.md`). The look's `under_water` skips front water with sky under it, a drop in flight
    (664c5e7). `jp cases flats/` after: the same five WRONG as at HEAD (gravel-on-1 at the 0.1 edge, lava-mound,
    gravel-summit, gravel-on-dry-soil, island-sleeps). Not run yet: `jp budget` on a quiet GPU (Robin's Chrome held it
    at 87 to 95 % all session). Found on the way, not fixed: 29, a full jet's
    first impact splashes at 54 to 109 m/s one run in eight (before 1 s, unjudged). 27 (the eraser opens the box
    floor) waits on Robin's call. Rerun one scenario:
    `cargo run --release -p jp-harness --features gpu --example inspect x-hose-down`, then
    `python3 tools/inspect-depth.py x-hose-down`.
  - Round 3 (2026-10-10, 597c426): the look at 100 ms through pours, dropped blocks, lava and the hose; bugs 30 to 38
    in `bugs.json`, the tmp cases in `docs/inspect/r3-cases.toml` (copy into `data/cases/`, `jp cases tmp/r3 --gpu`,
    take out again; `/tmp/r3tools` held the strip scripts and is gone after a restart). Fixed: 30 (c02668b, a58bd0f),
    matter in the air drawn as a tower: `surface.wgsl` looks under a liquid run with 4 rows of air beneath it (ADR
    0050), `flats/block-in-air-look` (new measure `look_air_px`). `jp cases flats/` after: lava-mound, gravel-summit,
    gravel-on-dry-soil, island-sleeps as before, plus `lava-stream-look` WRONG at its impact frame (234 px under water
    against 100, 0 at HEAD where the splash was a slab; 12 columns between the splash and the front sea show flat 0's
    surface over the cut face's line). Also left: a few dark lines inside a block the frame it lands.
    Second batch (2026-10-10, two opus agents in worktrees, merged 3e0032c and after; reports in
    `docs/inspect/agent-crossing.md`, `agent-look.md`): 37 partly (6a3c4bf: liquid leaves a head only past a free
    fall through GAP of its own flat's rows, 1.1 m/s front, 1.5 behind; `flats/cross-pour-mid` -0.255 to -0.465 m;
    left, the front ends 8 cm over the sea behind: 21, 22). 30's leftovers: 2efbe07 (the under-water measure read a
    splash's lip as the waterline; `lava-stream-look` passes) and a9ad49a (`hung_vote` over five columns; lone glass
    lines on a landing block gone, a wide band remains for that frame; `flats/water-block-landing-look`).
    `jp cases flats/ --gpu` merged: WRONG only lava-mound, gravel-summit, gravel-on-dry-soil, island-sleeps (flips:
    asleep_water 0.16), gravel-on-1 and -2 at the 0.1 edge. `look/` lava-air, lava-water, fire-pool, fire-spread
    WRONG on the GPU since before (the look agent checked at 717befa). `surface.wgsl` 433 lines, over the soft limit.
    Third batch (2026-10-10, merged after c4b32ae; reports under "Batch 2" in the two agent files): crossing fixed 23
    (c568fb8), 14 (f2cf9a9), 20 (dcd8170, and 29 with it), 19 partly (5bd08f2; `cross-hose-wall` WRONG on purpose:
    spray over a box's top is lost, ROBIN-TODO 19); 22 and 21 not reproduced per basin (2c32e15, 725ed80); 16
    reproduced, not fixed (front water 6660 to 6528 in 10 s with crossing on; momentum inside the dead band). Look
    fixed 17 (confirmed, fbf1e8a), 33 partly (003e28e), 34 partly (35d2370); 32 measured, WRONG on purpose
    (`slope-film-look`), with 31 and 35 waiting on Robin (ROBIN-TODO 17, 18); 18 triaged (the toe slot is the look's).
    Shaders split: `landform.wgsl`, `cross_film.wgsl`, `cross_grains.wgsl`; relief.wgsl 516 lines. `jp cases flats/`
    merged: the known WRONGs plus the three on purpose (cross-hose-wall, block-landing-boxes-look dark faces,
    slope-film-look). One flatscross run in ten with the bug 14 shader read 4 particles of volume change, not seen in
    15 more. Robin's calls (2026-10-10): water left on a slope, and any small blob (drops, lava droplets), is drawn as
    a blob local in depth, not extruded back through the flat; heaps and mounds still extend (bugs 32, 31). Terraces
    and spray left to me: the island is smoothed (35, one re-baseline of the island cases), spray over a box's top
    falls back into the flat it left (19). He wants frame-by-frame analysis, 5 to 10 frames in a row, because nothing
    looks stable: the viewer's stepper (8e1a60a, space . , F D) shows about 2 % of the picture changing every tick
    with nothing poured, sparkle on the island's slope and dashes on the sea lines. Next: a look-flicker measure at
    rest by what drew each pixel, and its causes, first. Paused by Robin 2026-10-10 evening with two agents mid-run,
    their work pushed unmerged and unverified (no regression run yet): `paused-crossing-16` (3227eb1 bug 16, the
    front's sea no longer drains at rest: a unit with dry shoal columns reads the water level about it, perched
    columns leave the median; then a WIP commit touching live.rs, pour.rs, tick.rs, likely 38 or the tap) and
    `paused-look-33-18` (3d015bf water casts no shadow, dark faces 540 to 9, 33's case PASS; 535fd4e relief.wgsl split
    into paint.wgsl; c359bd7 the toe slot, look:slots 171 to 0; then a WIP commit in spray.wgsl and view.wgsl, likely
    34's spray dots). To resume: run each branch's cases and `jp cases flats/ --gpu`, drop or finish the WIP commit,
    merge, add bugs.json entries. Then 16 (log drive and depth per unit, damp flow inside the dead band), 33's dark cone face, 18's toe
    slot, 38, then the front physics bugs. `jp budget` waits on a quiet GPU and on ROBIN-TODO 16.
  - Robin's look at it.
  - Done 2026-10-08 night: back flats raised (`DEPTH_RISE` 0.22 of a flat, back seas 46 px), and the picture skips
    what the screen never shows, 0.52 to 0.42 ms, pixel for pixel the same frame (`flatsbench 3 island`). Looser
    solves behind are the next saving if one is needed: the solve is ~11 ms, the picture under 0.5.
  - Done 2026-10-08 night: the 3D look (ADR 0050 "Looking 3D"), as a heightfield a flat and a column march
    (`surface.wgsl`, `relief.wgsl`), on by default, V toggles. 82 fps against 86 as cards, view 1.5 ms against 0.5,
    parity 0 pixels in both looks. Waiting on Robin's eye. Next for it: spray in depth, smoke in depth, AO.
    Quiet GPU, viewer: 81 fps in depth, 86 to 88 as cards, 120 without flats. Steep faces take the flat's section.
  - Done 2026-10-08 late: stage C for liquid (ADR 0050 "Crossing in depth, liquid"; `cross.wgsl`, `live/cross.rs`,
    `flatscross`). Heads from occupancy and the top liquid row, median over the wet columns, a one-back-pixel dead
    band, falling liquid left out. Mass exact; rest holds within 3.5 cm over 30 s; a 38 cm step levels within 3 cm
    (two flats) and 1.6 cm (three) by 20 s; 0.16 to 0.2 ms a tick on a busy GPU. `c` toggles it, `?cross=0`.
  - Done 2026-10-09: the fish-tank look (Robin: eye halfway up, see-through below the waterline, wave tops above;
    ADR 0050 "Looking 3D"). Bed a column in `surface.wgsl`, a second bed march in `relief.wgsl`, perspective toward
    the eye in `flats.rs`. No measurable cost, parity 0 px. Waiting on Robin's eye.
  - Done 2026-10-09 (b49bda9 and after): the landscape between flats (ADR 0050 "The landscape between the flats"),
    after Robin's dictation (piles stay at the depth they were poured, surface interpolated between layers, water
    level, lava/tar/gravel undulating). Ground opened, softened and mixed; heaps as cones at repose; the sea a level;
    drops flagged out of the ground; seabed lit; cracks shaded. View 1.81 ms against 1.56. `tools/strip.mjs` films a
    pour plan, `flatsprobe` dumps the surface words (`DUMP=a-b`).
  - Robin's six look points (2026-10-09): all done (waterline, streaks, seabed light, depth under the pointer, the
    front glass, height-field light and shadow, spray in depth, per-material slope); waiting on his eye.
  - Done 2026-10-09 (844a6bd to 12f2493): the flats harness (ADR 0059). `jp cases flats/` runs small island worlds on
    the live GPU path and judges the picture by provenance (`look:<measure>`) and the words against the particles
    (`look_over_rest`, `look_under_rest`, `bed_columns`, the sea's level); `--dump <s> <file>` writes every column
    and the frame (`.raw`). Fixed with it: cracks and grain gaps in the front, a pour's stream (grains, then lava)
    drawn as the heap it falls on, the phantom sea, lava drawn where it is the bed. Open: lava-mound WRONG (physics,
    ROBIN-TODO 14), the surge sheet (TODO 15), banding in a crater's lava pool, lava scouring the island to the
    floor in 0.5 s (physics question). `docs/branches.md` and `scratchpad.md` carry the numbers.
  - Done 2026-10-09: grains crossing (ADR 0050 "Crossing in depth, grains"): a bed per column, q = e sqrt(g e) / 2
    past dz tan(phi), whole grains traded on ticks the liquid is not. Rest trades nothing; mass exact; cases
    `flats/gravel-on-*` judge `depth_excess_m` (new measure) under 0.1 m at 12 s, all flats/ PASS but lava-mound.
    Open: gravel poured on a summit sinks into the soil within seconds, crossing on or off.
  - Done 2026-10-09: the hollow measured (`flats/hollow-off`, `flats/hollow-on`, `hollow_share`; ADR 0050 stage C).
    During a dam break's surge crossing changes nothing (air 0.10 of what stands under the front's surface against
    0.11): a head crosses the 1.2 m spacing in ~0.6 s, longer than the hollow lives. After it, half the air with
    crossing on (0.025 against 0.047). Both PASS.
  - Found 2026-10-09: gravel on soil sinks through it on the GPU, front or back, wet or dry (`flats/gravel-summit`,
    `flats/gravel-on-dry-soil`, both WRONG with numbers): two grains of different density interchange like liquids;
    the friction rows do not hold the inversion. Next steps in `scratchpad.md` (2026-10-09 the hollow).
  - Done 2026-10-09: sleep on the GPU (ADR 0050 "Sleep on the GPU (stage B, as built)"; `sleep.rs`, `sleep.wgsl`).
    Stillness per 8 px region by its mean velocity; frozen particles, their cells solid to the grid. Wakes by speed
    (reach grows with it), count, a moving neighbour, support, and rectangles from edits, the brush and bodies. The
    island: soil 72 to 80 % asleep, water 15 to 22 % (the shore churn, the grain inversion's family; `island-sleeps`
    WRONG on it). Parity: every `flats/` case on and off gives the same verdicts but that one; the pair in
    `data/cases/20-flats-sleep.toml` lands water and gravel on a sleeping island as with sleep off. `gpu_sleep.rs`
    guards edit wakes. `jp budget island` added; `sleep` 0.10 ms from the reserve; no quiet reading yet.
  - Next: the grain inversion (gravel 1800 through soil 1300 in `friction.wgsl`; first gravel on gravel and sand on
    soil, suspects in `scratchpad.md` 2026-10-09 the hollow). Then a quiet-GPU pass: `jp budget` (island with sleep
    on and off), `profile_cross`, `flatsbench`; every run on 2026-10-09 had another load (VM and node, load 95).
    ROBIN-TODO 16 (the 3D look's budget line) blocks a green `jp budget` with the island.
  - Viscosity and heat lengths scaled in the back flats.

## Latest (2026-10-08, afternoon): fire look harness, pointer badge, combustion design (ADR 0055)

- **Look harness** (b5b5cd4): cases see the air as the viewer draws it (`crates/harness/src/case/air_look.rs`);
  `data/cases/17-look-air.toml` holds Robin's appeal targets, kind `look`. `look/steam` PASS; `look/fire-pool` WRONG
  (flame 0.96 m tall, no flicker), `look/fire-spread` WRONG (never wider than 0.24 m, out at 15 s).
- **Pointer badge and heat ramp** (13d0d3b, viewer JS only): a badge at the pointer shows tool and material; the heat
  tool ramps from 15 % to full over 4 s held, its badge spinning orange clockwise (warm) or blue anticlockwise (cool),
  faster with the power. Probed headless: power 0.15, 0.20, 0.36, 0.63, 1.0 at 0 to 4 s, one warm call a frame.
- **Robin, 2026-10-08:** the fire should be low and flickering, flash across oil, answer to water, sand and oxygen,
  as general principles. Design in **ADR 0055**: evaporation below boiling from vapour pressure (flash point
  emerges), lean and oxygen limits with steam dilution, premixed spread, turbulent mixing, puffing. Order of work and
  look targets in the ADR.
- **Demos (ADR 0056, `data/cases/18-demo-lava.toml`):** Robin's 25 kg of lava in 1000 gallons, scaled by ratio into
  the box, every expectation a law with its working. Both cases WRONG: the lava loses 3.4 % of its heat by 60 s
  against 12 to 25 %, never crusts, and liquid water beside it reaches 193 C (cut c). Causes: no sub-cell skin
  and no submerged boiling; the design is in the ADR. Boiling under water is done as general physics (ADR 0057, Robin: no rules keyed to what is beside a cell): a
  boiling plateau on each liquid's curve and held vapour rising at bubble speed. The skin is next, from the two
  materials' effusivities alone.
  `data/cases/18-demo-ice.toml`, 2 kg of ice in 40 L at 30 C: WRONG, the block slumps into a raft (ice is granular)
  and melts none of itself in 67 min-equivalent against 32 to 82 min, since water has no thermal buoyancy.
- **Next stage of the materials plan: ADR 0058, contacts and skins.** Every interaction is carried state, a flux
  across a contact from the two sides' properties and the contact's age, or a material's rule on its own state; no
  pair tables. The skin (penetration theory: heat, dissolving, moisture) closes the lava gap first. Its order of work
  is in the ADR; step 1 is the contact age and the heat face law.
- **ADR 0058 review:** gaps by material, the failing cases by cause, a scene with every material (`demo/croft`, a
  winter eruption above a croft, 16 steps each with its law), the properties and rules to add, ten problems with
  their answers, and the next phase in order. Found: snow spawns at 20 C with no `melted`; lava never sets; brine
  exists twice; `look/lava-water` reads 1200 C from 1150 C lava (energy created somewhere).
- **Next:** the next phase list at the end of ADR 0058: the max-principle bug and the data fixes first, then the
  skin (steps 1 to 3), thermal buoyancy, lava setting; ADR 0055 sits at step 5.

## Earlier (2026-10-08, night): salt (ADR 0053), on branch `reactions`

- **Salt** (`data/materials.toml` row 16, `heat.wgsl`'s `dissolve`, `crates/gpu/src/salt.rs`): a granular solute
  that dissolves into water at the shrinking-grain rate (a pixel lasts 45 s in fresh water) up to 0.36 kg/kg,
  counted in whole units (pixel / 2^24) on the particle state's new `s` word, so salt is kept to the unit. Water
  carrying salt is denser (998 + 750 x), so brine pools at the bottom; a carrier boiled dry leaves a salt grain.
  No diffusion between pixels (40 h a pixel): only flow mixes it.
- **Cases** (`data/cases/16-salt.toml`, `jp cases salt/ --gpu`): `salt/layer-under-water` (rate 2.653e-3 kg in the
  first second against 2.656e-3, units exact, brine stays at the floor) and `salt/grain-used-up` (gone at 55.9 s,
  band 45.1 to 57.3) PASS. heat/, air/, phase/ unchanged.
- Gaps in ADR 0053: no freezing or boiling shift, the `brine` row is still separate, no brine tint.
- **Live: 82a377d**, fire and salt in the viewer (Robin passed the fire look). Each branch's committed viewer is at
  `/b/<branch>/` (`tools/branch-viewers.sh`); every batch now ends with the viewer rebuilt (CLAUDE.md).
- **Robin's notes, 2026-10-08 midday** (fire and steam looked good but too heavy):
  - Done: smoke and fog drawn through the box's real depth (one pixel, not 0.1 m), about a quarter as heavy.
  - **Dots under the water during a fire:** single empty pixels at the oil-water interface, and the water renderer
    lights the column under each hole (the streaks). They show only while oil burns; without heat there are none, on
    master or here. Not water boiling: a probe case (oil 6 px on water 10 px, warm 3 s) loses no water and makes no
    steam, while about 6 % of the oil boils off its top over 12 s. Suspects next: the viewer's compaction of boiled
    particles (`pour.wgsl` leave_*), and voids from oil leaving that the projection doesn't close.
  - Done, **gas physics more realistic** (ADR 0054): the flame radiates through its soot, kappa = 1862 fv T, onto the
    matter and out of the box; the fixed 35 % radiant fraction is gone. `air/pool-fire` burns at 0.038 kg/m2 s after
    the tool (Babrauskas 0.037, now a band; was 0.16), hottest air 1315 C (was 1840 to 2000). Left: radiant fraction
    0.62 against a real 0.3 to 0.4, and only about 55 % of the vapour burns (`burn_s` is a guessed time constant).
  - **Lava into water does little:** boiling happens only at an open surface, so water heated by submerged lava never
    boils. Wants boiling at a hot contact, the vapour rising to the surface above it.
  - **Ice should be water, frozen, and rigid** (Robin: "different states of different materials", not ice as a
    separate thing acting like particles). Today ice is a separate cohesive grain row. Wants a design (ADR): a state
    per material (solid, liquid, gas) with each state's mechanics from the material's measured properties (frozen
    water as an elastic solid that holds its shape, cracks and floats as one piece), and how the view shows a state.
- **Next:** the dots, then the ice-as-state design, then lava-water boiling. Oobleck (stage C)
  after. Then a boil-dry salt case, plume rise, the air's own energy closure, wood burning.

## Earlier (2026-10-08, evening): fire, smoke and steam (ADR 0052)

- **The air grid** (`crates/gpu/src/air.rs`, `shaders/air.wgsl`, `shaders/airview.wgsl`): stable fluids on 4 px cells
  over the matter, run in the heat pass. Integer heat, fuel vapour, O2 deficit, soot and steam carried donor-cell.
  Water boils to steam, oil, crude and tar to fuel vapour; fuel burns past 260 C. Soot is drawn as flame and smoke,
  cool steam as fog. `air.cell = 0` turns it off.
- Measured with `cargo run --release -p jp-harness --features gpu --example firestrip <oil|water|lava> [s]`: an oil
  pool lit by the heat tool burns on its own. Numbers and gaps are in ADR 0052.
- **Cases** (00603cd, `data/cases/15-air.toml`, `jp cases air/ --gpu`): `air/boil-down` (steam M c dT / L, to the
  unit) and `air/pool-fire` (O2, soot, water a kg of fuel; fuel and energy balanced through per-tick tallies) PASS.
  Still to write: plume rise (Morton, Taylor and Turner), the air's own energy closure.
- Known WRONG under `jp cases --gpu`, all identical on HEAD before the air: the rest/* timing and flicker bands,
  heat/lava-crust, look/lava-air, thick/tar-*, honey-pour, sand-on-tar. look/lava-water's premise ("without boiling")
  is out of date now water boils: rewrite it.
- **Not live.** The viewer is still 6e1ba99, which has no fire. ROBIN-TODO 14: the look at `/fire/` waits on Robin;
  once he says yes, run `tools/build-web.sh` on `reactions`.
- **Live 6e1ba99:** the nozzle stops at 64 px, and the GPU eraser carries the brush's rows (up to 1024 a tick), so a
  round erase is round. `gpu_ground` checks it.
- `heat/lava-crust/gpu` is WRONG (surface 30.2 C at settle, band 4.7 to 7.0) on master too, so not from the air.
- **Next** (then): salt, then oobleck (stage C). Wood burning
  after that (ADR 0048's reaction row). Parked: Hinterland (`hinterland`), tar, the scale legend.

## Latest (2026-10-08, later): stiff liquids measured, pixel density, Hinterland proposed

- **Live is the sweeps** plus the pixel density toggle (1.5 or 0.75 cm in the same box). The multigrid viscosity
  (stage B) is parked on branch `viscosity-mg`; it went live by mistake once and Robin saw tar settle wrongly.
- **Law cases** in `data/cases/12-thick.toml`, known WRONG with their numbers:
  - `thick/tar-column` (law 75.4 px at 4 s): sweeps 14, multigrid 64. The split projection-then-viscosity gives no
    extensional resistance; the fix is a symmetric-stress viscous operator (Batty and Bridson 2008), then perhaps
    the coupled Stokes solve (Larionov, Batty and Bridson 2017). Unchanged by the weight below.
  - `thick/tar-u-tube`: sweeps 22.5 WRONG, multigrid 24.4 PASS (law 26.0). Channel flow is right converged.
  - `thick/sand-on-tar` (Robin's voice note: sand doesn't press tar down): ADR 0047's projection weight holds the
    load up; live the slab stalls at 9.3 px at 1000 Pa s (law 1.2 to 2.5). Multigrid with the weight removed (a
    two-line experiment, not committed: `stiff` returns early, `viscosity_mg.wgsl` stops taking 4 k mu off) passes
    there and every other thick case holds, `tar-on-puddle` included; but at 1e5 it sinks to 1.5 px against 6 to
    9.5, a rate the viscosity does not set: a plunge of 2.4 px in the first second (the law: 0.12 px/s), then a creep
    of 0.18 px/s where the law gives 0.04; the same in the slab's middle columns. Suspect sand overlapping tar in
    shared cells (overfill), not flow. Find that before shipping the multigrid.
- **Hinterland** (ADR 0050, proposed): Robin's layers of stage behind the front, toward a theatre (flats of
  scenery, grass and trees on each, puppets between, three scales of view). Bands of one grid so the dispatches stay
  fixed, settling brought to the GPU so scenery at rest is free, matter crossing in depth by repose and surface
  height. Stage A: three bands, fast, look filmstrip. Robin's first priority for it: speed with three layers.
- **Next:** the 1e5 sinking rate; the weight out on `viscosity-mg`; the symmetric-stress operator; then C oobleck,
  D salt, E fire.

## Earlier (2026-10-08): ice and phase change (ADR 0048 stage A), settings and hotkeys, session recordings (ADR 0049)

- **Ice.** Water freezes to ice below 0 C and ice melts back: one enthalpy curve for the pair
  (`crates/materials/src/phase.rs`), energy kept through the change of form, the mushy-zone conductivity on the
  plateau, the change made in the GPU hand-back. Cases `phase/freeze-top` (Stefan rate), `phase/ice-floats` and `phase/ice-melts` (the latent heat balance) pass.
  The floating crust looks speckled: ROBIN-TODO 13 with a filmstrip.
- **Settings and hotkeys** (`public/viewer/prefs.js`): the viewer remembers tool, materials, brush, view, scene, path;
  hover a left or radial item and press 0-9 to bind it, Backspace unbinds.
- **Recordings.** The viewer's `rec` button marks a stretch; on stop a panel takes a typed note and a voice clip.
  `node tools/notes.mjs list` at the start of a session: open recordings are Robin's bug reports. `transcribe`,
  `show`, `replay` (prints must match on the same build), `done <id> <commit>`.
- Heat tool (H) and temperature view (T) on the GPU path. ADR 0048 has the numbers.
- **Next:** ADR 0048 stage B multigrid viscosity (`thick/tar-on-puddle`), C oobleck, D salt, E fire.

## Latest (2026-10-07): stiff liquids in the projection (ADR 0047), harness cases, optics filmstrip

- Gravel on tar now stays on top (`thick/gravel-on-tar` PASS: mean height 12.9 px, was 8.6) and water under tar
  stays under (`thick/water-under-tar` PASS): the projection weighs viscous faces by 1 / (rho + 4 k mu), the GPU slip
  has the CPU's Stokes cap.
- **Tar is still too liquid** and this is the open problem: red-black Gauss-Seidel does not converge at tar's
  k nu (about 450 a substep at 1.5 cm). `thick/tar-on-puddle` WRONG: the pile flattens in 6 s, and its height goes
  with the sweep count (5.1, 7.5, 11.1 px at 16, 64, 256). Next: multigrid viscosity (ADR 0047, Next).
- Honey sprays (`thick/honey-pour` WRONG: 2.5 % of particles detached, band 1 %): the facts are right (7.4 Pa s,
  1420 kg/m3); the sim has no cohesion, so viewer-scale pours (Re about 170) break into drops that real honey
  (Ohnesorge about 200) cannot form. Next property: surface tension / cohesion, for every liquid.
- Harness: measures `detached` (particles with no neighbour in 3 by 3 px) and `bottom_px`; cases `thick/*` above;
  `case::run::run_seeing` hands each sample's sim to a callback.
- Optics filmstrip at `/optics/` (`--example opticstrip`, cases `data/cases/13-optics.toml`): Beer-Lambert per
  channel along the light's path, with gloss, four variants. Waits on Robin's pick, as does `/glow/`.
- Scale legend in the viewer: not done.

## Before: thick liquids (ADR 0046), glow filmstrip

- Honey and tar now spread at lubrication theory's rate: viscosity after the projection, no slip at the wall's
  face, a film's drag at its own thickness. `thick/honey-slump`: 54 px against 55 at 7.4 Pa s, 23.5 against 22 at
  740. Tar is 1e5 Pa s at 20 C; honey and tar thin when hot (curves extrapolate past the spawn point).
- Glow filmstrip at `/glow/` (`--example glowstrip`) waits on Robin's pick of variant. Cell means cannot show
  lava's crust (a mm skin inside a 3 cm cell): `heat/lava-crust` and `look/lava-*` carry WRONG physical bands. Next
  for heat: a skin node (ADR 0045, Next).
- Next for thick liquids, per Robin: yield stress (tar holds folds and plugs holes), adhesion (grains caught in
  honey, goopy balls), tar stiffening and solidifying in water (heat, then ADR 0030 stage 3). Robin asked for the top
  three new material properties: proposed in the session, not decided.

## Before: heat on the GPU (ADR 0045)

- Every particle carries enthalpy (the state array beside `parts`); once a tick, heat is conducted across the
  matter grid and lost to the air at open faces by convection and radiation. Rows name specific heat,
  conductivity, emissivity and a spawn temperature; lava spawns at 1150 C. Skipped until something hot exists.
- `jp cases heat --gpu`: `heat/slabs` (conduction's time constant, the mean, the maximum principle) and
  `heat/newton` (cooling at the surface's rate) pass within 1 % of theory, energy kept to 1e-4.
- `jp budget lava`: heat 0.03 ms of its 0.1 ms line (taken from the reserve).
- Lava's viscosity follows its temperature: log-linear from 300 Pa s at 1150 C to 1e6 at 800 C
  (`viscosity_cold_pa_s`, `temperature_cold_c`, both or neither). `heat/lava-crust`: the surface of a pool in air
  crosses 800 C at 30.15 s against 30.2 s from theory (c cut tenfold). Tar has no curve yet (spawns cold).
- Next in ADR 0045: glow, after a filmstrip for Robin (lava cooling in air and under water).

## Latest (2026-10-07): bodies in the pressure solve (ADR 0042), the material contract (ADR 0043)

- The body's velocity is solved in the projection with the matter (operator A + K), so a solve cannot add energy.
  A plank onto a thin puddle throws water at 3.7 m/s in the viewer (60 to 71 before); wood on wood, dry or wet,
  lands and settles. ADR 0041's stopgaps are gone (added mass, reaction given back, inelastic limit).
- Energy bands in `gpu_bodies.rs` (test-only, nothing at run time): never rising past 2 % of the fall, for a plank
  onto a puddle low and high, a block into a pool. `jp budget plank`: bodies 0.21 ms of 0.3.
- Open, WRONG: heave underdamped (`wood_stops_bobbing`, 2.1 px against 2); wood on the floor under water stays down.
- `jp twin` judges total energy never rising past the start (3c5f839): still, slosh, drop, dam pass on both paths.
- Viewer (927833f): a start select for the sandbox (pool, puddle, planks, oil on water, beach, sand under water),
  the wheel sizes the brush, right-click opens a radial menu (drop, draw, erase, then the mode's materials), erase is
  a mode (X), shift-drag still erases.
- Material interactions (Robin: "move ahead with ... material interactions"): ADR 0030 and its amendment. Stage 0 is
  done: ADR 0043, the material contract. Rows are checked at load by family (`materials/src/contract.rs`). It also
  decides the GPU state array (enthalpy, moisture count, damage beside `parts`), the transition rows, and the single
  GPU material buffer that stage 2 builds. Next: stage 1, on the GPU friction (ADR 0035; the CPU-first line is
  overtaken): cohesion that holds (snow variant B), wake on load (undercut heap slumps), load against strength.
- Also open: the floor seep; heave damping; Robin's wood-on-wood crash if it recurs (it did not reproduce headless,
  before or after ADR 0042).

## Before: drawn solids as bodies on the GPU path, ADR 0041

- Live in the viewer: a solid drawn in draw mode falls as one object (rapier on the CPU, the matter's push read
  back late); "in place" (E) keeps it as ground. Wood floats at Archimedes within a cell, brick sinks, a plank
  dropped on a puddle no longer flies off (the inelastic limit). Tests: `gpu_bodies.rs`; viewer probe:
  `node tools/body-probe.mjs [--shots dir] [--trace file]`.
- Crash guards after the freeze (`docs/learnings/gpu-hangs.md`): g2p's walk capped, every shader loop bounded
  (`bounded_loops.rs`), body speeds capped before the GPU, the viewer pauses on a runaway or repeated stalls.
- Open, WRONG: wood lying on the floor when water covers it stays down. A seep through the contact gives the right
  buoyancy at first, then the gap's suction, read late, pulls it back (ADR 0041 Open; `target/wip/bodies-seep.wgsl`).
- Open: a plank slapping thin water throws a 60 to 70 m/s jet for about 0.4 s, frames 45 to 90 ms meanwhile.
- Next: the floor seep; a pour with a body in `jp budget` to measure the 0.3 ms `bodies` line; viscosity follow-ups
  (ADR 0039); pressure, loads and breakage per `scratchpad.md`; device-loss handling.

## Now: restart of the fluid, back to the original idea (Robin, 2026-10-05 evening)

Robin on the first live window (3599374): it does not look like fluid, it has drifted from the idea, start the fluid
again. What he wants, in his words, is in `docs/learnings/robin-feedback.md`: pixel based, realistic flow, larger
pixels for speed, material properties decide behaviour, rocks and wood tumble as objects and break back into pixels.
Robin agreed the plan below ("yeah go for it"). The GPU live window (`jp live`) is parked; it steals focus, so never
run it for checks.

Plan:
1. Pixel look: every world pixel crisp, a few screen pixels each; liquid drawn per pixel, splashes as single pixels.
   Amends brief 7 (liquids as a smooth surface) by ADR.
2. Hand-sized world: pixel 1 to 2 cm, about 320 by 180, so a fall across the screen takes the 0.6 s the eye expects.
3. Fluid: keep the pressure projection (what levels a pool and sloshes a tank), redo what sits on top (transfer
   that keeps splash energy, the density correction, the scale). Filmstrip against the current one before anything
   is built on it; if it still reads wrong, replace the method.
4. Then the rigid spike: objects of pixels with material strength, breaking into smaller objects and pixels.

Done (e0bb56c, ADR 0014): liquids keep their own motion, FLIP relaxed to the grid over 0.05 s; lone liquid particles
drawn as spray pixels. Dam break at 1.5 cm: holes 0.0126 to 0.0057, roughness passes, the far-wall sheet breaks into
drops, still water settles. GPU path still APIC.

Robin approved the bottom pane of `public/report/restart/dam-apic-vs-flip.mp4` ("the bottom one looks good"). ADR
0015: crisp world pixels, liquid body plus spray pixels, a 1.5 cm play pixel. Steps 1 to 3 done on the CPU path.

Done (ADR 0016): the sandbox page, https://pixel-game-4.projects.localhost/, one pane at 1.5 cm, palette from the
table, drag pours or paints, right-drag erases; the world's bottom edge with outflow mass. Tested headless with
Playwright (`/Users/robin/Projects/node_modules`): 2000 particles at 10 to 12 ms a tick in wasm.

GPU path takes ADR 0014 too (same band verdicts as its APIC, roughness and holes better at 5 cm).

Rigid spike (step 4) under way, ADR 0017: rapier2d 0.35.3 (deterministic build), bodies as pixel masks with
rectangle contact, `Body`, `Push`, `Grab`/`Hand`/`Release` commands, scene 4 topple (not in the report).
`tests/rigid.rs` passes: 20-stack, 105-pyramid, tipping threshold, stack topples as one, bullet and plank,
repeatability, the hand lifts a stone but not a boulder. Topple hashes match native and wasm. Viewer: a solid draws
a body or paints ground; pressing a body grabs it (40ccf3e, live). Topple filmstrip made for Robin (ROBIN-TODO 6;
ignored folder, regenerate with `jp film 4 0.015 6 public/report/restart/topple.mp4 0.05 3`). 2,000 sleeping bodies PASS
(`jp bench bodies 2000 5`, 0.9 % on the sandbox in use); ground per chunk with a seam hook so slides don't catch.
Open: hinge and motor wheel, then fracture (ADR to write: contact time from elastic transit) and body-matter
coupling. rapier traps: `docs/learnings/rapier.md`.

Sandbox speed (Robin: "ludicrously slow after just a bit of water, sand, gravel"): `jp bench sandbox` measures
it. elastic_cfl 0.5 to 1.0 halves grain cost (sand 76 to about 35 ms a tick at 4,800 particles native); one new
WRONG, sand-pour 0.2 m repose 29.4 deg (ADR 0009 amendment). Water stays at 15 ms for 4,800: every pass is over the
grid's bounding box, about 500 ns a particle a substep. Next for speed, before more in the browser: grids per active
region, extrapolation near matter only (ADR 0008). Take notes and commit at
each verified step (Robin, 2026-10-05).

Cases (ADR 0018; Robin: "build a powerful test harness ... let me view these in an interface"; priority speed, then
look, then accuracy): `jp cases`, `data/cases/*.toml`, page at `/cases/`. 28 cases, 8 PASS, 20 WRONG on the first
runs. What they say:
- Rest costs as much as motion: settled heaps 3 to 5 us a particle a tick against 0.05 wanted; pours 0.8 (water) to
  4 (sand) against the 0.5 budget. Settle/mobilise (brief 4.4) is the fix for both cost and look.
- Heap jitter follows the density correction (ADR 0012): flicker 0.088 at 0.3, 0.015 at 0; elastic_cfl and Young's
  modulus do not move it. A flat bed is still at either.
- A filled sand column 16 x 32 px barely spreads (front 22.6 px, Lube says about 64). Sand pours fine, so the fault
  is in sand that starts as a block.
- A rock box slid at 5 m/s stops 4.4 % short in a fresh world; `tests/rigid.rs` passes the same at 3 % in the sandbox.
- Small poured heaps read 27 to 47 deg depending on size: the repose measure is unreliable under about 15 px of heap.

Settle and wake (ADR 0019; Robin: "figure out what's the best way to model all this, ensure it's a principle that will
apply to plenty of other materials"): matter at rest is world, matter in motion is particles, the solver is the only
law. Tiles of 8 px whose particles have all been under 2 px/s for 0.5 s become settled world pixels; a particle over
8 px/s, a changed pixel, or an inverted pair (denser matter on a lighter liquid) within 2 px wakes them. Measures count
settled pixels as matter at rest, so every band reads the same asleep or awake; the `settle/*` cases sweep
`settle.enabled` for parity. Results: `rest/sand-bed`, `sand-heap`, `water-pool` and the diag heaps now PASS; a
settled heap costs nothing (us_pixel 0 from 5 s); a settled heap has 1.8 % empty pixels under its surface against 30 %
awake (one pixel a grain, grains bunch); `oil-rises` needed the inversion rule (a flat interface is still for 4 s
before the Rayleigh-Taylor wave grows). Bookkeeping costs about 10 % of a water pour. Open, with numbers in the ADR:
- a settled heap is rigid under load: `granular/gravel-repose` ends at 44 deg asleep against 35 awake, now WRONG. The
  fix is to wake on load, which needs woken grains that don't sag (elastic state is lost; they sag at 3.5 px/s, so wake
  sits at 8). The non-elastic grain model (brief 5.4 candidate A) removes the sag;
- `rest/soil-heap` never rests in the solver (0.2 to 0.47 m/s at 6 s); `rest/gravel-heap` sleeps late (6.1 s);
- `cost/water-pour-one-grain`: the grains sleep, then the water reaches and wakes them; the substep is still global;
- strata loses 37 to 50 grains through the floor at 0.1 and 0.2 m with settling on or off (outflow, not settling).
Next: the non-elastic grain model (ADR and filmstrip for Robin first), then wake on load.

Frictional grains (ADR 0020, accepted; Robin's voice note 2026-10-06 09:02: "5 times faster"; he saw the filmstrip
at /report/grains/ and said yes). The default for every granular material since this commit; the elastoplastic model
stays selectable. One thread: robin-floor 15.44 to 2.51 ms a tick (6.2x, PASS), sand pour 3.5x, mixed pour 3.3x,
water plus one grain 3.9x. Native and wasm hashes match (scenes 1 to 3, 0.1 m, 300 ticks). Laws hold (column
collapse 61.5 px, sand 35.2 deg, gravel 36.5). WRONG under it, numbers in the ADR: heap surfaces creep at 1 to 2 px/s,
so heaps do not fully sleep, and the report's coarse sand pours freeze mid-slump steep asleep (40.8, 41.6 deg) against
flat awake (29.7, 23.6); settle/heap peak 19.0; sand on water stays on top.

Speed, 2026-10-06 (Robin: "still very slow when e.g. dropping gravel into water"). Threads over fixed partitions
(ADR 0021, rayon, one hash for any thread count), grid passes over spans near matter (0022), then longer substeps
(0023: cfl 3, friction 90 sweeps, sealed pockets solvable, PHYSICS_VERSION 2). Cost cases 144.9 G to 91.2 G
instructions at one thread; gravel-into-water 7.84 to 4.63 ms a tick; the viewer's heavy pour in wasm 330 G to 152 G.
Browser threads (0024: wasm-bindgen-rayon, nightly, COOP/COEP on Caddy, `tools/build-web.sh`) work and fall back to
the single build; their gain is not measurable on this loaded machine. Report 19 WRONG (was 20): sand-pour heaps
are steeper with friction converged (0.05 m 39.6 deg, aspect 0.786). Next: the steep heaps and the creep, a
residual stop for the friction sweeps, then measure browser threads on a quiet machine.

Snow (Robin: "not acting realistically at all"): it spreads like dry sand and a block that should stand slumps
(`snow/column` WRONG). Cause found in the corner shear rows, two fixes tried, neither clean yet: docs/learnings/snow.md.
Speed research for the next 50 %: docs/research/2026-10-06-speed-2.md; the profile was friction 34 %, projection
21 %, particle-to-grid 16 %. Done: friction warm start and quiet-band skip, 45 sweeps (ADR 0025, PHYSICS_VERSION 3):
cost cases 91.4 G to 80.3 G, wasm heavy pour 152 G to 126 G, report 18 WRONG. A global early exit never fires (some
grain always flows). Then cfl 4 (ADR 0026, PHYSICS_VERSION 4), judged by the new `impact/gravel-into-pool` case:
cost cases 72.4 G, wasm heavy pour 84.4 G (-33 %). Session total so far: cost 91.4 G to 72.4 G (-21 %), heavy pour
152 G to 84.4 G (-44 %). Tried and dropped: a pressure warm start (1.7 %). Unjudged candidates: pcg_tolerance 1e-4
(-3 %), multigrid_sweeps 1 (-1 %). Sorting particles is weak natively (IPC 5.3, compute-bound). Tag
`speed-2026-10-06` on 985d569. Then the friction sweep: flat 64-byte rows over one u/v buffer (ADR 0027), red-black
order within a band at 55 sweeps (ADR 0028, PHYSICS_VERSION 6): cost cases 67.2 G, heavy pour 77.4 G, grain sandbox
about 21 G to 16.7 G cycles. Viewer shows fps; brushes to 128 px. Settle's awake set is a bitmap (exact, -0.4 %).
Survey 3, `docs/research/2026-10-06-speed-3.md`: what is left ranked (settling as the scale lever, transfers 2 to
4 %, the GPU path), and the plan for bodies in matter (bricks: masks as moving held faces, impulses back to rapier,
cases first). Bodies in matter logged as ADR 0029 (proposed, parked by Robin).

Matter states, branch `matter-states` (Robin, 2026-10-06: "I want the matter we have currently, liquids etc to
interact more realistically"): ADR 0030 (proposed) and `docs/research/2026-10-06-matter-states.md`. Five stages,
cases first each: cohesion that holds (snow's variant B plus a free surface for sand), heat on the tick clock, phase
change as material transitions (ice, basalt as sintered grains), moisture in integer units, then the air grid with
steam. Next: stage 1.

Save files and the profiler (ADR 0031, on `matter-states`): the viewer's `save` and `load`, `?metrics=1` for a row
of metrics a tick with a chart and CSV, and `jp state <file> --run s --csv out` natively with phases timed. The first
profile is of a full tank overflowing (sandbox, 120k water and gravel, 32 ms a tick native at default threads):
- the mass that "shrinks and grows" is outflow, not settle fighting wake. Matter spills over the walls and falls out
  of the world: 154k particles left in one browser run, against 1k woken.
- Water never settles while the tank drains over its rim.
- Phases per tick: projection 11 ms, friction 7.5, p2g 3, advect 2.5, settle 2.4, classify 2.
- Spikes of 70 to 136 ms are all friction (50 to 98 ms on single ticks). Unexplained so far.

Next on speed: the friction spikes, then a full tank at rest costing near zero, then the awake budget.

GPU solver, branch `gpu-solver` from master at 43f9f5f (Robin, 2026-10-06: "speed is an absolute priority", "keep
CPU as fallback when GPU isn't available"). ADR 0032 (proposed): the GPU becomes the default in the viewer and
natively, the CPU wasm is the fallback, the state stays on the GPU, and families are ported in cost order, each
judged by the CPU bands. The baseline: 94k water particles at 3.9 ms a tick on the M5 GPU (`jp bench --gpu 3.2`),
against 32 ms on the CPU for a full tank of water and gravel.

Step 1 done (2026-10-07, ADR 0032 "Step 1"): the browser build on WebGPU, liquid only. It is the path select at
https://pixel-game-4.projects.localhost/; `?gpu=0` or a lost device falls back to the CPU. Comparing with the CPU
found three GPU faults and fixed them (FLIP's old field, three correction iterations, a non-Galerkin multigrid that
preconditioned badly). It also found a fault on both paths: at one substep a tick the density correction did half
its work and poured water packed. Now `matter.max_substep_s` = 1/120 s, PHYSICS_VERSION 7, costing the CPU about
1.6x in calm scenes (ROBIN-TODO 8). `jp twin` compares the paths particle by particle. At 10 s, still water is
identical, slosh and packed water are within a pixel median, and the drop and dam diverge by chaos from the
surface and front. The GPU costs 3.3 ms a substep at 50k particles, 5.8 at 230k and 36 at 2M, at 745 to 947
dispatches a substep.

Side by side (ADR 0032, same day): https://pixel-game-4.projects.localhost/compare/ runs one start on both paths in
lock step, the GPU drawn by the CPU renderer at the CPU's tick. Building it showed two differences in the viewer
apart from the physics: the GPU pour is twice as fast and takes the pointer's velocity, and the GPU shader draws a
coarser field. Robin chose the CPU's for both. The pour is done: the viewer pours by the CPU's rule on the GPU.

Every difference between the paths is listed in ADR 0032 ("Every difference"). One was a solver fault: the GPU kept
the velocity of faces with no matter on either side, which the CPU discards and refills (ADR 0020). Fixed in
`update.wgsl` `free`; `jp twin` slosh tracers are now 0.14 px apart at 10 s against 0.60, and packed water's rest band
went from WRONG to ok.

The GPU's picture is the CPU's (406cc59, ADR 0032 "The CPU's picture on the GPU"). Robin: "just show me the
pixels". The view kernels run `jp_render::render`'s rules, with colours from its own functions. `tests/gpu_picture.rs`
finds 0 differing pixels on all seven starts. The foam shader is gone.

Tools and the other ten materials (Robin, 2026-10-07): ADR 0034, proposed. The verbs are pour, place and drop, with a
held drop growing a pebble to a boulder; it waits on Robin (ROBIN-TODO 10). Its GPU port order: ground, liquids,
grains, bodies. Step 1 is done: ground drawn and erased, and water placed, on the GPU path (`tests/gpu_ground.rs`).
Liquids of several densities on the GPU (ADR 0037, done 2026-10-07): brine and oil drop and draw on the GPU path.
Particles carry material and density, the projection is weighted by `face_rho`'s rule (`mix.wgsl`), slip runs in
mixed cells, and the picture draws each liquid in its own colours. `tests/gpu_liquids.rs`: an oil block rises and a
brine block sinks within 0.8 px of the CPU each second. Water weighs exactly 1 everywhere, but its bits moved with
the compile (`docs/learnings/gpu-bits.md`). Crude and lava wait for implicit viscosity, after warm start.

GPU first (ADR 0035, Robin 2026-10-07): new features land on the GPU path only. The CPU path is frozen as the
fallback and the oracle. `gpu.js check()` refuses the GPU path on a missing or software adapter, or under 10 storage
buffers a stage. When behind real time, the viewer takes one tick a frame and says so.

In flight: `jp flow` (Robin, 2026-10-07: "a way of confirming that the actions and forces acting at any given point
in the water ... look realistic"). The matter probe is committed (dd78798). `crates/harness/src/bin/jp/flow/` has the
setups and the frame reader, not yet wired up. The checks, the page and ADR 0033 are still to write. The planned
checks and their tolerances are in the 2026-10-07 transcript summary:
- Newton for the whole body;
- hydrostatics and wall forces;
- Kelvin's theorem and the slosh's pressure mode;
- effective viscosity from the energy loss;
- the jet's floor force and stagnation pressure;
- the drain's discharge coefficient.

Phone and tablet (d8b619b): https://192.168.0.59/ or https://robins-macbook-pro.local/ on the wifi, full screen,
slide-in menu, fps and ticks a second only (`phone.js`); trust steps in ROBIN-TODO 12. Tag `good-2026-10-07` is
2bb0cb7, the last good build before it.

Grains on the GPU, ADR 0038 (proposed; Robin: "yes continue with the rest"): grains in the particle set, friction rows
in four colours over tiles in workgroup memory, effective stress (the CPU's friction counts the water's weight), sand
slipping at its grain's settling speed (Ferguson and Church), a seeded pixel each in the picture. Its order is the
next work, ahead of the list below; warm start waits. Step 1 is done: grains ride the GPU as a heavy liquid, drawn
pixel for pixel as `jp_render` draws them, offered in the viewer only with `?grains`. Step 2 is done: the friction
rows on the GPU with effective stress in the bound, four colours a global dispatch each (tiles later); heaps stand dry
and under water, column collapse in band, the heap within 2 deg of the CPU's awake one (`tests/gpu_grains.rs`,
`jp cases --gpu`). Next: tar and honey (Robin, 2026-10-07: "tar (relatively runny, maybe hot) and honey"), which
need implicit viscosity on the GPU; then step 3, the wet cases.

Next on the GPU, in order:
- accuracy (Robin accepted 2026-10-07): 1, a sub-cell (ghost-fluid) free surface; 2, the density correction run to
  convergence. Targets: slosh keeps at least 0.99 of its amplitude a period; rest packs at most 1.05 a pixel. Each
  needs an ADR, a PHYSICS_VERSION bump, and both paths;
- fewer dispatches (Robin asked, 2026-10-07; roadmap, not started). A substep runs about 746. The solve is 12 PCG
  iterations: 8 for pressure and 4 for the correction. Each iteration is about 8 dispatches of CG plus a V-cycle
  of 7 a level over about 6 levels, so roughly 600 of the 746 are the solve. They are already in one compute pass,
  so the cost is each dispatch's fixed overhead plus the barrier between them. In expected yield:
  1. Coarse levels in one workgroup: every level under about 4096 cells solved inside one dispatch in workgroup
     memory. That removes about 20 dispatches an iteration, about 250 a substep.
  2. Warm start: start from the last substep's pressure. If PCG then converges in 3 to 4 iterations, not 8, that
     saves about 250. Judge it by `jp twin` and the residual.
  3. Fuse within a V-cycle: residual with restrict, and prolong with the first sweep. About 2 a level an
     iteration, about 150.
  4. Fuse CG: apply with its dot, step with the residual dot, direction with roll. The dots become one-pass, with
     a last-workgroup-done reduction. About 4 an iteration, about 50.
  5. Then measure again: below about 300, the time a dispatch takes, not the count, may become the limit.
  The aim is under 300 a substep, the multigrid's share of 3.2 ms falling with it. Weak GPUs gain most from it;
- faint vertical seams near the surface, now in both pictures alike (the CPU renderer's own);
- crude and lava: implicit viscosity and the Stokes cap on slip (ADR 0037 "Later"), after warm start;
- then ADR 0036's order: bodies as moving terrain with water, the float, sink and jet cases.
`matter-states` waits at the same commit. Robin, same day: much more graphics to come. The pixel data is the
basis for rendering a solid, real-feeling world, and rendering reads the GPU buffers in place (ADR 0032,
Rendering).

Scale, Robin, same day: a world built on real physics that can be destroyed and manipulated, possibly about 50
times the tank (4.6M pixels), with most of it settled at any moment and waves less damaging. Feasible on the GPU at
5 to 10 percent awake. What it takes:
1. Liquid that settles reliably.
2. Settled water keeps a shallow-water height field per column, so waves cross it without waking particles. It
   wakes only where the surface breaks (the tall-cell and hybrid literature). This needs its own survey and ADR,
   after the GPU port.
3. A bounded wake, checked by a timed case.
4. The CPU grid by active tiles, as the GPU's already is.
5. A plan for the worst case: slow simulated time, freeze or coarsen far regions, and keep a draining lake as
   columns.
6. Robin's frame for it: the settled world behaves like the earth's mantle, solid on short timescales and liquid on
   long ones. So settled matter is not frozen. It runs a reduced model on a slow clock: height columns for liquid
   (levelling, waves), creep for heaps, Darcy seepage through soil. Implicit steps keep it stable at a large dt.
   Off-screen regions use the same reduced model rather than stopping. Activity picks the model, not the camera, so
   the outcome doesn't depend on where you look. This replaces "sleeping is exact" with a parity band between the
   reduced and full models, which needs an ADR.
7. An example, not a decision (Robin: "still to determine what that is! Don't bake use case into anything yet"). Others
   he named: Terraria with a massively deformable world, Noita with realistic graphics. One of his: an island of real strata, soil, grass and plants growing, little people and
   houses. A big rock dropped in the ocean washes it all away. Mapping:
   - The ocean is a height field, and the shallow-water equations are what real tsunami codes solve.
   - At the shore it breaks into particles, and the coast wakes.
   - Roots add cohesion to soil, a measured few kPa.
   - Houses are bodies, loaded by flow through ADR 0029.
   - Erosion is sediment transport.
   - Growth runs at rates, not per-pixel chances.
   - People and plants run on the CPU, which the GPU solver frees. They read coarse per-tile summaries, one frame
     late.
8. Device floor, an estimate scaled from M5 memory bandwidth, to be measured:
   - 60 Hz with about 30 to 50k awake particles on a WebGPU integrated GPU from about 2020: Iris Xe, Vega 8, M1,
     Steam Deck.
   - 4 ms of simulation on the M5 is the line, matching Robin's 200 to 300 fps.
   - Phones are a reduced tier.
   - The CPU fallback gets small worlds only.
9. What every candidate shares: a big persistent world, mostly at rest; activity local to the player and to events;
   edits by digging and blasts; heavy rendering. The optimisations that pay off for all of them, in order:
   1. Cost follows activity: active tiles and a sparse grid, on CPU and GPU, plus a timed case for a big world with a
      small active corner.
   2. Settled matter as a reduced model on a slow clock (6).
   3. Fewer GPU passes: fused kernels, since 350 dispatches a substep is a fixed cost that weak GPUs feel most.
   4. State resident on the GPU, with rendering and async summaries read from it.
   5. Chunk paging: settled chunks compressed, loaded when needed (the save format is chunked already).
   6. A burst governor: cap substeps, then slow simulated time, as a data setting.
   7. A particle cap and pooled memory (the wasm OOM at about 385k).
   Kept as policy in data, not built in, because they depend on the use case: whether off-screen regions run, the
   pixel size, the set of materials.
10. Robin's next idea, from the "human lifetime against geological aeons" framing: occasional cataclysms that move the
    whole world are simulated coarse, with pixels 4 to 8 times larger, while the camera is zoomed out. The fine
    pixels are filled back in afterwards from matter and state. Notes:
    - The engine already runs at any pixel size; `jp report` judges every scene at 0.05, 0.1 and 0.2 m. At 8x the
      pixel count drops 64 times and the substeps about 8 times, so a 50x world runs coarse for about the cost of
      today's tank.
    - Coarsening sums integer mass per material for each coarse cell and averages state such as temperature,
      moisture and dilation, so it is exact.
    - Refining keeps the original fine pixels wherever a coarse cell didn't change, so a round trip at rest changes
      nothing. Changed cells are filled by physics, for example deposits sorting by settling velocity (graded
      bedding), with a deterministic seed per position, not noise.
    - Content below the coarse scale can't be carried as pixels: grass, people, houses, layers one pixel thick. It
      needs a per-cell inventory, or bodies tracked apart with damage from the coarse flow.
    - Switching the whole world at once avoids a seam between coarse and fine; a two-scale interface is the hard
      version.
    - Scale-dependent behaviour (viscosity, cohesion, surface tension) needs its band at each size.
    - Needs a survey: adaptive and two-scale particles (Solenthaler and Gross 2011), detail synthesis (wavelet
      turbulence, Kim et al. 2008).

Pressure, strength and engines (Robin, 2026-10-07: "expanding lava might crack settled rock", "engines driven by
steam"). Proposed amendments to ADR 0030, waiting on his go:
- Expose the projection's pressure in the inspector and the metrics.
- Stage 1 adds load against strength for settled solids. The pressure on a settled piece's faces is set against its
  tensile strength across its thinnest section, with a beam rule for spans. That one check covers cave roofs, dams,
  crust over magma and bursting vessels.
- Phase change includes freezing's 9 % expansion, which is frost wedging.
- Stage 5's air grid is compressible (ideal gas), so steam in a sealed pocket holds pressure.
- Bodies gain joints.
A steam engine then needs nothing extra: heat, boiling, compressible gas, gas on a body face, joints. Its work is
banded under Carnot.

## Direction from Robin (2026-10-05, after the films)

The approach is sound; water and the dam break read as real, sand reads as water (known). Smoothness is the next big
challenge. Build for web first, with headroom for native: the same simulation runs on both, larger and more complex
scenes are allowed to run slower on web and faster on native. Pixel size not yet picked.

A web engine (ADR 0006): native may add rendering, effects and budget, never different mechanics or landscape; hash
parity is the contract. The dev loop is `tools/watch.sh` (rebuild on change, open pages reload). A native renderer,
when it comes, is wgpu so the same renderer can also compile to WebGPU.

## Breadth phase (Robin, 2026-10-05; ADR 0010)

Ten materials in data and in the strata scene (viewer scene 2, `jp series 2`): five liquids sort by density, four
grains drop in at 6 s, snow floats, the rest sink to the lava. Layer-order bands PASS at 0.05 and 0.1 m (0.2 m still
sorting at the drop). New: implicit viscosity, cohesion, slip, grains in the projection with shear-only F. Sand pour
moved: repose 25.5 deg, packing 0.61, both still WRONG. Live commit cd256cb.

Breadth next, in order: sandbox page (scene 3 exists natively; web needs pour/fill/erase exports, a material palette
and one pane); then scale (exact sleeping with parity test, grids per active region, the out-of-world rule).

## Scale: GPU compute (Robin, 2026-10-05; ADR 0011)

Target a hundred times strata (about 2M particles) at 60 Hz. The solver moves to wgpu compute, native and WebGPU
from one source; the CPU solver stays as the test reference; hashes are per device, bands judge both. Robin put the
GPU spike first.

Spike live (`crates/gpu`, `jp bench --gpu`, `jp series ... --gpu`): liquid of one density, fixed box. The dam break
on it gets the CPU's verdicts band for band. 2.07M particles run at 178 ms a substep on the M5; the particle work is
13 ms, the solves the rest. Solves now run over active tiles with warm start at 6/3 iterations: 68 ms a substep
(ADR 0011, spike results). Film: `public/report/gpu/dam-2m.mp4` (`jp bench --gpu 15 600 <out.mp4> 4`).
Two-sided density correction (ADR 0012) closed the interior voids; strata layer order regressed (WRONG, cause open).

Native window live (ADR 0013, commit 3599374): `jp live [scale]` runs the dam break on the GPU with pour and push,
drawn from the particle buffer; 147k particles at 14 ms a frame. Robin asked whether it embeds in a web page: yes,
that is next. Next, in order: the WebGPU build of `Live` into a canvas on the project page (web-sys and
wasm-bindgen need an ADR; async device init; browser buffer limits), an energy band on a pushed scene (splash
reaches 90 m/s against vref 27), a human-scale box for live, mixed materials on the GPU. Then fused passes and the
5060 Ti. Sandbox page waits.

## Next

1. Robin picks the pixel size from the films (ROBIN-TODO 5). Then it goes in `data/settings.toml` and ADR 0005.
2. M0 leftovers done 2026-10-05: layer test, run-twice determinism test, tick-order ADR 0007.
3. Granular spike, in progress (ADR 0009): B beats A, which never rests. Two causes are found: the heap is too few
   cells tall for the method (a 3x pour lifts the angle from 17 to 25 deg), and F drifts from the packing through
   the dilation bank. Next there: one volume mechanism for grains (geometry owns volume, F keeps shear), and a
   repose scene big enough for the method.
4. Rigid spike (brief 11.1, item 3), not started. The brief runs it alongside liquid, before granular; it is the
   largest missing piece of M1. Proposed to Robin as the next spike, 2026-10-05.
5. Performance (ADR 0008). Step 1 done: multigrid-preconditioned PCG over row runs; dam break 2.5 ms/tick at 9k
   particles, 20 at 50k, 112 at 230k (`jp bench`). Step 3 (classify from chunks) and a bit-identical tidy round
   done: 50k about 15 % faster. Single-thread tuning is now at the noise floor; next are the structural steps:
   exact sleeping, native threads over fixed partitions (1-against-N hash test), grids per active region.

## Waiting on Robin

`ROBIN-TODO.md`: the brief's part 12 questions and the pixel size.
