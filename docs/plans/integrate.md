# Integrate: every mergeable branch into master

Robin, 4 Nov 2026: "everything mergable to main plz". Branch `integrate` (worktree `~/Projects/pixel-game-4-integrate`),
from origin/master 0554081. Each branch merged with `git merge --no-ff origin/<branch>`, committed and pushed after
its build and tests. When the gate and browser checks are green, master fast-forwards to integrate.

Order: stability, smoothing, pockets, flour (carries new-materials), melting, steam-detail, guns. Out: backdrops
(unfinished) and every older branch.

Rules for conflicts: built wasm takes either side and is rebuilt once at the end (`tools/build-web.sh`);
docs/branches.md, STATE.md, docs/backport.md keep both sides; code keeps both features. Material ids follow flour's
6-bit scheme. A branch that turns the gate red without a small merge fix is reverted (`git revert -m 1`) with the
failing case's numbers here. Bands are never widened.

## Merged

- stability (a57e865) at 6a480b9: clean merge; build ok, jp-play, jp-render, jp-gpu tests ok. Tickets #140, #141 (no
  branches.md section on the branch; from its commits).
- smoothing (9600c45) at d4e8507: build ok, jp-play, jp-render, jp-gpu, jp-webgpu tests ok. Ticket #157.
- pockets (08a4d9a) at e4164e7: clean merge; build ok, jp-play, jp-materials, jp-character, jp-gpu, jp-harness tests
  ok. Tickets #160, #161. Robin accepted its three flats regressions (gravel-summit, water-on-sleeping-island,
  cross-grain-sub: grains at full bulk density, so liquid inside them is extra volume until pore water stage 1;
  flats are parked, ADR 0062); ROBIN-TODO item 13 taken out. Basalt has no palette tile yet (#173).
- flour (b8d7147, carrying new-materials 5ea1404) at 91d1dda: build ok; jp-play, jp-materials, jp-character, jp-gpu,
  jp-harness tests ok. GPU cases: dense-foam/* 3 PASS, phase/lava-sets PASS, granular/oil- and water-into-sand PASS,
  flour/heap PASS; flour/water WRONG height 48.74 px [20.5 .. 22.1] (known on the branch, 48.09 there: needs #160's
  pore water, docs/plans/flour.md); granular/soil-poured-on-snow WRONG 18.14 [35 .. 80] (known WRONG on master,
  23.42 last run; snow now drains by pockets' permeability). Tickets #127, #128 (new-materials), #163 (flour).
- melting (070bf4d) at 0b15fa4: build ok; jp-play, jp-materials, jp-character, jp-gpu, jp-harness, jp-webgpu tests ok
  after a glass sole row (below). GPU cases phase/* 7 PASS (sand-melts-to-glass, snow-melts-under-tool,
  snow-in-warm-water, lava-sets among them), flour/heap and pore flow PASS, flour/water the known WRONG. Tickets #135,
  #149, #150.
- steam-detail (9b7bce7) at d1d272f: build ok; jp-play, jp-materials, jp-character, jp-gpu, jp-harness, jp-webgpu tests
  ok. GPU cases: phase/* 7 PASS after re-basing melting's two tool cases (below), heat-tool/* 6 PASS. Tickets #125,
  #126, #136, #154 (its fire-depth WRONGs stay as recorded on the branch: look/fire-pool, spread; #167, #168).
- guns (6ee2031): merged at fcf101a, then reverted at 6b773ab. Build ok; jp-play, jp-gpu, jp-webgpu tests ok; jp-harness
  `gpu_beam` a_beam_on_sand_heats_a_column_that_deepens_with_the_energy_and_clips_none fails: guard clips 70109 J of
  900000 J taken (asserts < 1 %), 24 sand pixels lit, 7.5 cm deep (asserts > 10 cm), rise 1017 K against 8367 K.
  Sand now melts to molten glass at 1700 C and the ceiling is 3000 C (melting; guns had 1200), so the lit column is
  shallower and partly other materials; counted as sand + molten glass + glass it still clips 56756 J, 7.4 cm deep.
  The laser's room-to-ceiling walk and the phase change need to agree first; not a merge fix. Out of master.

## Conflicts and resolutions

- smoothing: public/viewer/gpu/jp_webgpu.js and jp_webgpu_bg.wasm, took the branch's (rebuilt at the end).
- flour: crates/gpu g2p binding clash. pockets added two storage buffers to g2p (pore sums at 10, pore fluidity at
  11), flour one (grain settling rows at 10): eleven, past WebGPU's ten. Fluidity is per material id like the
  settling rows, so it rides in the settling row's spare fourth word: bindings pore 10, settling 11, `fluid[m]` is
  `settling[m].w`; lib.rs builds the rows with both. contract.rs: pockets' required permeability_m2 plus flour's
  optional grain_diameter_m and particle_density_kg_m3. materials.toml: basalt (pockets) first, then foam, bromine,
  Clerici, galinstan, flour; ids are by order and every lookup is by name, all under the 6-bit scheme (basalt 31, the
  rest 32 to 36). Foam and flour needed permeability_m2 (pockets made it required): foam 2.0e-9 as settled snow,
  flour 1.8e-12 by Kozeny-Carman (13 um, porosity 0.63). character.toml: one bean sole (both sides added it), basalt
  and flour soles. jitter.rs: stability's (the same two commits plus JIT_DIG). branches.md: both sections.
  Wasm: the branch's.
- melting: materials.toml keeps flour then molten glass and glass (ids 37, 38); glass needed permeability_m2 (1.0e-9,
  pieces as gravel, as ice's). viewer.js: GPU_LIQUIDS and PLACES carry flour and both glasses, so flour stays alt+5
  and the glasses move to alt+6 and alt+7 (melting's section in branches.md says so). index.html: one comment.
  character.toml: a glass sole (tan 35 deg, 0.70); the traction test wants a row for every standing material.
  branches.md: both sections. Wasm: integrate's.
- steam-detail: heat.rs and heat.wgsl, a clash in the heat pass's out words. Melting tallied its phase-change
  bookkeeping (mass_j) in out[11] and cleared 9 to 11 after each read; steam-detail uses out[11] to 13 for the pool
  column's sources, zeroed every tick in gas.wgsl. Melting's tally moved to the free word 14 (words 16 on are its
  per-row balances); the read is 60 bytes, then 9, 10 and 14 are cleared. settings.toml: steam-detail's flux tool
  (low, medium, high, max W/m2) with melting's tool_max_c 3000; tool_k_s dropped (nothing reads it). measure.rs: both
  sets of units. Melting's phase/sand-melts-to-glass and phase/snow-melts-under-tool were written for the old 500 K/s
  tool and went WRONG under the flux tool (sand t_max 389 C, no melt; snow no melt). Their setups now name the max
  setting (1e7 W/m2, which steam-detail's settings say the melting branch needs) and hold 15 s (was 10) and 3 s (was
  0.6); bands unchanged; both PASS. STATE.md, backport.md, branches.md: both sides. Wasm: integrate's.
- guns (kept in fcf101a for re-applying with `git revert 6b773ab`): heat tool buffer keeps puffs at word 8 and the
  laser's spots at 76; steam-detail's igniter pilot moved to word 208 (PILOT_AT, heat.rs and air.wgsl). The laser's
  tally moved from out[11] (the column's) to out[15]; the read is 64 bytes, 14 and 15 cleared. guns' copy of the old
  warm kernel dropped. run.rs gpu_tick: guns' layout plus the pilot argument. viewer.js: alt slots plus gun 'X';
  tools.js: gun hint plus the 3000 C heat hint. ROBIN-TODO: both lists, guns' defaults renumbered 13 to 16.

## Gate and checks

- Web build rebuilt at 4cb56eb. tools/gate.sh green at 4cb56eb: fmt, clippy, clippy-wasm ok; 151 tests passed, 0
  failed, 2 ignored.
- tools/branch-viewers.sh integrate; viewer-check on /b/integrate/ ok (webgpu, 120 fps, 1056 particles after 3 s);
  layout-check ok at all five sizes; pad-check all ok.

## Next

1. ff master to integrate, STATE.md on master, tix notes (done if master's STATE says so)
2. guns: re-apply with `git revert 6b773ab` once gpu_beam's sand case agrees with melting
