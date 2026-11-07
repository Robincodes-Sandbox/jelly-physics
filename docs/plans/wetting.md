# Pore water, stages 1 and 2 (wetting branch)

Tickets: pixel-game-4#160 (parent), #182 (Darcy, waits on this), #139 (mud). Design: `docs/adr/draft-pore-water.md`.
Branch `wetting`, worktree `~/Projects/pixel-game-4-wetting`. Never merged to master from here.

## Merged with train at 497acbae (7 Nov 2026): shapes

Merge 91ec539, viewer build 4b3ec27. pour.wgsl's tally already kept the two spawn settings apart: the spawn
saturation in word 3 (`_w`, byte 12, `set_spawn_saturation`) and shapes' spawn temperature in word 7 (`spawn_t`, byte
28, `set_spawn_temperature`), so the struct stays as it is. Both pour paths (poured, and shaped with SHAPE_MARK) now
write the pore units into State.w with the water's weight in d, and the temperature into h. Keep-both elsewhere:
SpawnMarks and ViewPixels, pore and hold settings, orange juice and the Twin Peaks rows, the two bars side by side
(the water bar's list is fixed and showWet hides it without a GPU view, so the CPU path needs no guard).

Gate green, 330 passed, 0 failed, 6 ignored (gpu_pore, gpu_sleep in it). Published, cmp identical. viewer-check,
pad-check, tank and mount at `?scale=10&start=tankfield`, artillery at `?start=tankfield`, and a `?gpu=0` load all
clean. shapes-drive passes every step but svg: by then the drive's water polygons sit on its sand circle and soak in
(59 particles in 1.1 s with nothing placed), so the step's exact `after - before === particles` misses (1237 vs
1341). The star itself is right (62 by 58 px, kg within 0.04%). That check needs a count that leaves soaking out, or a
star placed before the water; not changed here.

## Merged with train at 0d00e29c (7 Nov 2026): pore pass made deterministic, gate green

Merge 64bb4e4. The conflicts were all side by side:

- pore rows next to train's compaction keys (ADR 0102) on sand, soil, snow and loose soil;
- both sets of fields in jp-materials;
- both live re-exports;
- loam and orange juice added to train's list palette;
- the water bar next to train's weapon settings.

After the merge one test failed, gpu_sleep: train's version runs the island twice from one start, and the two runs
disagreed (251/236, 212/304 regions asleep). The cause was the pore pass. `apply` handed out each cell's budgets
first come (atomicSub), so the result depended on thread order. With the `pore =` rows stripped, the test passed.

- **1be7072, ADR 0109:** `gather` links each cell's grains and liquid particles into lists, and the budgets go out
  greedily in a fixed order, a hash of position. Mass is still exact, no cell overdraws a budget and none stalls. The
  cells' words are unchanged, so the 7d201c7 parity still holds. gpu_sleep `an_edit_wakes_what_it_touches_and_no_more`
  passed three times out of three.
- **New `tests/gpu_pore.rs`:** a pond soaks into a sand bed for 3 s, twice from one start. The units per cell and
  every particle match bit for bit, and the books are exact. The test fails on the first-come `apply`.
- **deb41ff, snow at train's 210 kg/m3**, using the same formulas: theta_s 0.694 (porosity 0.771), alpha 26.8 /m,
  n 5.76, psi_f 0.0294 m, k 4.89e-8 m2.
- **Gate:** 301 passed, 0 failed, 6 ignored. Viewer 4ef3360, published, all three wasm files the same as the branch.
- **Browser checks, all exit 0:** viewer-check; pad-check three times; tank-check; mount-check at x10 and x2.5;
  artillery-check.
- **Open (overseer's call, not fixed here):** pixel-game-4#279, loam has no compaction keys. pixel-game-4#280, at
  `?scale=100` basalt lands on slot 30, which has no key.

Checks after the fix. Every run is now deterministic, so all three dry runs gave the same numbers. The #216 columns,
before and after the merge and fix:

| case | free water in pile | pile px drawn as water | under the top 3 rows | shaft (R+G+B) |
|---|---|---|---|---|
| dry wide | 941 / 762 | 189 / 171 | 26 / 15 | 70.0 / 71.3 |
| saturated wide | 952 / 954 | 273 / 182 | 76 / 22 | 74.9 / 78.4 |
| dry narrow | 730 / 684 | 205 / 260 | 16 / 56 | 12.1 / 12.4 |
| saturated narrow | 716 / 743 | 222 / 228 | 13 / 31 | 13.6 / 15.1 |
| dry narrow under | 451 / 534 | 154 / 144 | 15 / 13 | 7.5 / 6.8 |

All five cases drew 0 grain pixels as anything else, left 0 to 2 holes in the pile, kept the books exact and the
sand count constant. These are measurements, not bands. Train's compaction changes how the pile packs, and the
dry runs used to be a median of three noisy runs. The narrow cases now have more water drawn under the skin: dry
narrow 260 against 205, with 56 under the top 3 rows against 16. Worth a look on #216.

- **darcy:**
  - water-down-20: F 22.5 mm against Green-Ampt 28.9, front 6 px.
  - water-pour-4: F 42.3 mm against 31.6.
  - water-pile-4: out 1090 (1313 before the merge), front 50 px.
  - lava-pour-4: front 40 px, crossing the whole bed.
  - Mass exact in all four. #182 stays WRONG. Pore storage is still the blocker, and capillary cohesion (on the
    cohesion branch) is the likely lever.
- **sandsink:** S 0.95 reached 1.35 s after the pour (was 1.72), end mean 0.981, 96.6% of grains at S >= 0.95, mass
  exact.
- **pondfront:**
  - sand, soil and loam the same as on 6 Nov, except sand under 1 m at 5 px at 5 s (was 4).
  - Snow, now at 210 (K 0.48 m/s): 51 px at 5 s.
  - Mass exact in all.
- **snowsoak at 210:**
  - top 6 rows' S: 0.60 at 0.25 s, 0.24 at 1 s, 0.086 at 10 s;
  - water reached 49 px of 51, juice 47;
  - mass exact.
  - The dry grains among wet ones are still there: 1596 of 3881. The share-out is greedy, now in a fixed order, so a
    partly filled cell still has some full grains and some dry ones. Spreading a cell's units over its grains (the
    "stripes" item under M2) is still open.

## Status (5 Nov 2026, 9929ccb)

Built and pushed: material fields (`crates/materials/src/pore.rs`, sand and soil rows in `data/materials.toml`), the
pass (`crates/gpu/src/pore.rs`, `shaders/pore.wgsl`, wired in `live/tick.rs` after heat), density from S, the
darker draw (view.wgsl `wetted`; jp_render `wet` on the snapshot's `moisture`; parity tests `crates/render/tests/wet.rs`
and `crates/harness/tests/gpu_picture.rs`, which now reads theta from the GPU state), sea beds saturated at spawn
(`pore::wet_spawn`: a pore grain with liquid water above it in its column starts at the porosity, a game choice;
otherwise its particle's `moisture`, the stage 6 slider's spawn point; `Live::dry_start` undoes it for darcy), and
the flats `matter` measure for water counting held water. Gate green, web built, viewer published at
https://pixel-game-4.projects.localhost/b/wetting/; viewer-check and pad-check ok; game-check WRONGs are only the
known walk, fire-recoil, blast-ground and pool. Stage 2 drainage is in the column pass with no long drain case yet.

## Flecks in a pile under water and the thinning stream (6 Nov 2026, pixel-game-4#216)

Robin's report (POOL, sand 24 px, water content dry to saturated): blue flecks through a pile under water, and a
narrow stream that thins as it enters the water. `cargo run --release -p jp-harness --features gpu --example sandflecks
-- [dry|saturated] [wide|narrow] [under]` reproduces both and samples the particles and view.wgsl's own words
(`Live::read_view`) every 0.1 s; CSVs to `target/sandflecks/`, stills to `~/Movies/jelly-wetting/216/`.

- Cause of the flecks: real free water. 700 to 950 water particles sit in the pile's footprint at the end in every
  case, books exact, sand count constant, and no pixel with a grain in it is drawn as anything but a grain. So (a),
  never (b) or (c). They are locked in by the solver: matrix cells (grains over half the mass) hold the grains in
  place and let the liquid only Darcy-drain (g2p `slip`), and `in_pore` liquid takes the grid velocity, so water
  caught in a settling pile stays. The pile is also under-packed (porosity about 0.54 against loose sand's 0.46),
  which is where that water lives. Physically it is pore water, invisible at 1.5 cm a pixel. Hindered settling
  (Richardson-Zaki) was considered and left: too slow at the pile's fraction to clear pockets, and g2p is at its
  ten-buffer limit.
- Fix 1 (9603b24): view.wgsl `pore`: a liquid pixel with no grain on it whose four ways all meet terrain or a resting
  grain within REACH_GRAIN, one at least a grain, draws as the nearest grain when it holds liquid (wet sand);
  `drops` treats a WET fill from such a pixel the same. A pool over a bed, a pond in a hollow and the water round a
  falling stream meet nothing one way and stay water. The first try at REACH_LIQUID 4 left pockets 5 to 8 px across
  (92 of the leftovers measured); REACH_GRAIN 7, the reach that already closes a grain bed's void, takes 84 of them.
- Cause of the "thinning": not sand drawn as water. The stream's width is drawn 82 to 88% grain in the water band,
  the rest the water between its grains, as in the air. The pale shaft under it is depth shading: the stream opens a
  cavity 5 to 12 px deep in the surface, and each column's depth counted from its own first liquid pixel, so the
  stream's columns drew shallow water down to the bed. Grain pixels also counted no depth.
- Fix 2 (9603b24, 78dcf25): `col_walk` counts a grain pixel under the liquid as a pixel of depth; `column_join` starts
  a column's depth at how far its surface lies under the lower of the highest surfaces within TROUGH_REACH 7 either
  side, at most TROUGH_MAX 14 (`column_sum` keeps each segment's highest liquid row, a seventh dens word). Faint
  vertical stripes under a rippled surface go too. CPU twin: jp_render `contiguous::pore`, `contiguous::trough`.

Before (caa5380's view) and after (78dcf25), same example, median of 3 [range] (saturated runs are deterministic):

| case | free water in pile | pile px drawn as water | under the top 3 rows | shaft (R+G+B) |
|---|---|---|---|---|
| dry wide | 906 / 941 | 941 [902-1043] / 189 [178-198] | 712 [654-817] / 26 [24-44] | 90.1 / 70.0 |
| saturated wide | 952 / 952 | 1138 / 273 | 812 / 76 | 96.3 / 74.9 |
| dry narrow | 732 / 730 | 695 [666-731] / 205 [187-208] | 439 [388-493] / 16 [13-21] | 37.5 / 12.1 |
| saturated narrow | 716 / 716 | 678 / 222 | 403 / 13 | 39.9 / 13.6 |
| dry narrow under | 505 / 451 | 373 [304-428] / 154 [137-157] | 226 [174-243] / 15 [13-17] | 7.2 / 7.5 |

Grain pixels drawn as anything else 0 in all; holes (background) in the pile 0 to 6 before and after; books exact.

Left: the pile's top 3 rows still show water where the pool meets the bed (open above, so honestly water); the wide
stream's cavity is wider than the trough reach, so its shaft is only cut by a fifth (a real broad dip, lit as one);
the under-packed pile and the trapped water itself are the physics' (a consolidation/hindered-settling follow-up).

## Mixture M0 and M1 (6 Nov 2026, pixel-game-4#193, `docs/adr/draft-mixture.md`)

Commits e883ede (field capacity checked: the code already matches Twarakavi 2009 eq. 7, water's fc moves by 0),
d66298e (M0: `wetting` on liquid rows, `[pore]` settings, `jp_materials::pair`/`takes`), a4d7219 (M1: one pass per
pore liquid, one liquid a grain), 5ff8cb1 (pondfront `--liquid`, stills), c245c77 (wasm). Gate green, viewer published
and viewer-check ok. Numbers and what is left are in the ADR's "M0 and M1 as built". Stills in
`~/Movies/jelly-wetting/mixture/`.

M1 loose ends (6697e4e, 7c6cec9): `take_pore` reads each grain's own liquid and S; slots 2 and up dispatch
indirectly, only when slot 1's gather has seen their liquid or a grain holding it. sandstream, GPU-waited ms a tick:
run 7.18 to 7.37 before, 6.51 to 6.65 after.

## Mixture M2 (6 Nov 2026, pixel-game-4#193)

Commits cbef037 (snow pore row, Calonne permeability, orange juice, the stain, the melt guard), 054dbd7 (`snowsoak`,
juice on the palette at alt+0, ADR "M2 as built"), 737c052 (wasm). The numbers and their sources are in the ADR.

- Snow: theta_s 0.605, theta_r 0.02, alpha 18.9 /m, n 6.92 (Yamaguchi 2012 eqns 6, 7 at 300 kg/m3 and d 1 mm, d a
  game choice), psi_f 4.36 cm (Morel-Seytoux 1996), permeability 1.52e-8 m2 (Calonne 2012; was 2e-9 unsourced).
  Water's Ks in snow 0.147 m/s. Crude now enters snow (slot 4), not sand or soil.
- Stain: `stain_rgb` and `stain` on a liquid's `wetting`; view.wgsl `wetted` mixes toward it by stain x the darkening
  curve, in 1/32 steps; jp_render `stained` is the twin (`tests/wet.rs`). Strength 0 is the old path exactly.
- Melt: a pore grain becoming a boiling liquid clears its pore word (heat.wgsl `hand_back`); its held liquid is lost.
- `cargo run --release -p jp-harness --example snowsoak [liquid ...]`, 6 px laid on a 60 px snow bed, 10 s:
  water and juice the same to 3 places. Top 6 rows' S 0.90 at 0.25 s, 0.57 at 0.5 s, 0.38 at 1 s, 0.27 at 2 s, 0.18
  at 5 s, 0.13 at 10 s; reached 44 of 60 px; 0 particles free; mass exact every tick; no other liquid in snow. Of
  2952 grains passed, 2429 (water) / 2477 (juice) at S >= theta_r/theta_s, 497 / 461 dry, while 755 / 756 of 756
  matter cells hold that mean: the dry grains are `apply` handing a cell's units to its grains first come, so the
  stained band draws striped. Stills `~/Movies/jelly-wetting/mixture/snow-{water,orange-juice}-10s.png`.

Next for #193: the stripes (spread a cell's units over its grains, which breaks parity with 7d201c7, so a decision);
drainage in snow stops at S 0.13 at 10 s against the field capacity's 0.033 (VG with n 6.9 drains fast then slowly;
check against a long run or a CPU twin); water freezing in cold snow (M3 or later); pk-oil-sand field capacity;
remove `pore_7d201c7.wgsl` and the parity code now that M2 has landed, once Robin agrees.

## Design

- **Where S lives.** Pore units in the low 24 bits of `State.w` on a grain particle (heat state buffer, always
  allocated). High 8 bits reserved for stage 5's pore fluid id. Readers of `w` checked: heat.wgsl `water_left`
  (solvents only), the boiling path (lv > 0 or burning only), dissolve (`w` on solute grains, i.e. salt, which has
  porosity 0 and is excluded). Grains do not boil, so `w` is free on every non-solute grain.
- **Units.** One liquid pixel's volume is U = 2^23 units. A grain holds up to n·U at S = 1 (n the porosity).
  Mass balance: liquid particle count·U + Σ held units is constant.
- **Pass.** New `crates/gpu/src/pore.rs` + `shaders/pore.wgsl`, once a tick in the live path
  (`live/tick.rs` `after_substeps`, after heat, before sleep). Kernels: zero, gather (per particle into cell
  words), column (one thread per column, fixed ceiling: Green-Ampt credit, tickets, drainage), apply (liquids
  claim tickets and retire through the leavers; grains claim drain then gain; d from S).
  `GpuMatter::step` (non-live) has no leavers, so the pass is live-only.
- **Absorption.** Green-Ampt per column, ΔF = sqrt(F² + 2KAΔt) + KΔt − F with A = (h0 + ψ_f)Δθ. Atomic claims
  `old = atomicSub(&budget, want); got = min(want, max(old, 0))`, no give-backs, so the total is exact.
- **Density.** d = d_base + θ·ρ_w/ρ_ref. friction.wgsl reads 1 + d, so it needs no change.
- **Draw.** factor = 0.5 + 0.5·exp(−c·θ): the half at saturation from Lekner and Dorf 1988, c a game choice.
  One Rust function in jp_render, a matching WGSL constant, and a parity test that reads the shader source.
- **Drainage.** Unit gradient, per grain cell above S_fc: move min(K(S)·dt, surplus, room below) down.
  K(S) is Mualem-van Genuchten. S_fc from Twarakavi et al. 2009 (to check).
- **Pore fluid in stage 1:** water only. Oils and the rest wait for stage 5, so pk-oil-sand is unchanged.

## Numbers

`cargo run --release -p jp-harness --features gpu --example darcy -- <case>` (live GPU). F = pore water plus water
held in the bed box, over the face; Green-Ampt with suction at n = 0.43, psi_f 0.0495 m.

| case | before (DARCY_DRY) | after | Green-Ampt | mass |
|---|---|---|---|---|
| water-down-20 | F 0 mm | F 29.75 mm, front 6 px | 28.93 mm (ratio 1.03) | exact (units) |
| water-pour-4 | F 0.5 mm | F 27.4 mm, front 10 px | 32.1 mm (ratio 0.85) | exact |
| water-pile-4 | liquid out 1706, sand out 1085 | liquid out 1313 | 22.2 mm (F 11.9, 0.53) | exact |

water-down-20 series (earlier run): 5 s 15 mm (GA 11.5), 10 s 15 (16), 20 s 22.5 (23), 30 s 28.9. Absorption comes a
whole particle per column (7.5 mm steps). wet_theta 0.40 to 0.35 over 30 s as water moves down.

Flats (`jp cases flats/...`):
- flats/gravel-summit PASS.
- flats/water-on-sleeping-island: conservation and level_left now pass (water constant at 103269 after the pour);
  WRONG on level_right span 3 (sleep on) and 2 (sleep off) against 0..1. With sleep on the right sea keeps all
  its 3300 particles yet its level falls 40 to 37 px: the saturated bed is heavier (bulk density with pore water)
  and settles. Sleep off, 50 px of the right sea soak into its shore.
- flats/cross-grain-sub WRONG: back_soil last 4900 against 2600..4000 (3484 before); wet soil crosses back more.

pk-oil-sand (inspect, against the same build with `pore =` stripped): oil 7200 both, oil centre 79.3 against 80.8 px,
sand heap top 73.1 against 74.0; the island's sea gives 571 px to the dry shore soil and heap. No runaway, substeps 2.

Frame cost: ms/tick unchanged within noise (gravel-summit 9.4 to 9.7 against 10.1 in history, sleeping-island 10.2
against 10.6); viewer 120 fps, frame 8.3 ms. Not isolated per kernel.

Stills: `~/Movies/jelly-wetting/{before,after}/` water-pour-4, water-pile-4, water-down-20 at 1, 10, 30 s.

## Grains in water and the front stop (5 Nov, #194 and Robin's #160 rule)

- #194: sand poured through water landed dry. `column` in pore.wgsl now fills grains in liquid at once: the pond's
  loose grains plus the wetted top of the bed under it (the surface cell and the cells below it already half full,
  so never past the front) take as many whole particles as their summed room holds, from the pond; liquid cells with
  loose grains away from a bed (water in mid-air, a cavity) do the same per contiguous segment of the column. Rounding
  is down, so no grain is given more than it holds and a column's grains can be short by under one particle. The
  "surrounded" test is the cell: a grain whose 2 px cell has pore-fluid liquid in it. It applies to every pore row.
  An earlier try rounded up and kept the overshoot as a per-cell spare; it leaked (mean S 1.5, mass lost), dropped.
- Robin's rule (coordinator, 5 Nov): no soaking that takes an hour. Green-Ampt stops once the front is slower than a
  pixel in two seconds, f / porosity < px / 2 s, per the row's own K, suction and porosity. darcy water-down-20 now:
  front 2 px, F 7.5e-3 m against Green-Ampt's 30 s 2.9e-2 m (ratio 0.26), mass exact. The darcy F-against-GA bound
  no longer means what it did; the cases report it only.
- `cargo run --release -p jp-harness --features gpu --example sandsink`: a 40 px pool, 2 s of tap sand. Mean S of
  the sand under water reaches 0.95 1.72 s after the pour and holds, 0.980 at 10 s (94% of grains at S >= 0.95),
  liquid x U + held exact every tick. Stills `~/Movies/jelly-wetting/after/sandsink-{2,10}s.png`.

## Water content control (5 Nov, #153, ADR stage 6)

- Every spawn (hose, pen, rows) goes through pour.wgsl's `pour` kernel. A pore grain now spawns with
  floor(S x porosity x U) units and their weight; S is the f32 in the tally's spare word (byte 12), written by
  `Live::set_spawn_saturation`. Porosity and rho_w / rho_ref ride heat's mats rows, words 25 and 26 (`_f.y`, `_f.z`),
  filled from `pore::rows`, so any pore row gets it. The water is new, held, so it adds to liquid x U + held once.
- Page: `#wet-set` under the palette, dry 0 / damp 0.3 / wet 0.7 / saturated 1, shown under the hose and the pen when
  `view.holds_water(material)`; kept across starts. View: `set_wetness`, `holds_water`, `request_pore`/`take_pore`
  (JSON of each pore grain's x, y, S read from its d, and the pore fluid's positions).
- `sandsink -- wet`: 1600 grains at S 0.7 hold exactly 1600 x 2524971 units every tick. Browser (temporary
  Playwright script, deleted): bar at wet, 1040 grains S 0.696..0.706, mean 0.700; a drawn concrete tank, 7 s of
  water, 2.5 s of sand: all 1040 grains under water, mean S 0.984, 96.7% at S >= 0.95, 2 s after the pour. Stills
  `~/Movies/jelly-wetting/after/viewer-sand-into-pool.png`, `viewer-wet-sand.png`, `sandsink-wet-10s.png`.

## Known gaps

- Pore water is lost when a grain changes form (sand melting, snow melting: the word is cleared); pore water does
  not boil. M4 hands it over.
- relief.wgsl (3D look) is not darkened.
- The CPU sim has no S; needs a row in `docs/backport.md`.

- water-pile-4 still drains the heap: wetted sand goes through the hole (held 512 px, only 115 in the bed box).
  Dry, no sand passes (pockets.md); the water takes the heap's strength through friction.wgsl's pore pressure,
  and liquid-majority cells have no friction law. Stage 4's capillary cohesion (Codex's `cohesion` branch) is the
  likely fix; faster absorption at the crater floor is the other lever.
- Heat is not handed over when a water particle is absorbed. `GpuMatter::step` does not run the pass.
- crates/materials/src/lib.rs was 605 lines before this branch (now ~611); gpu lib.rs 625 (now ~630).

## Next

1. The two flats WRONGs above: whether a saturated bed under a sea should weigh its bulk (it does now, and MPM soil
   compacts under it) or be buoyed as part of the fluid; then cross-grain-sub.
2. A drain case: a wetted sand column left alone, theta read every 10 s against K(theta) and theta_fc 0.067
   (expected 0.05..0.15; physical drainage at this scale takes about an hour, so a long small run or a CPU twin).
3. water-pile-4 (stage 4 cohesion is the likely fix, on Codex's `cohesion` branch).
4. Stage 3 release; relief.wgsl darkening; heat handed over on absorption; CPU sim S (backport row).
5. The front-stop rule leaves the darcy cases' F well under Green-Ampt's 30 s value by design; decide whether those
   cases should judge against the 10 s front instead. Rounding down leaves a column short by under one particle
   (sandsink: 94% of grains at S >= 0.95, mean 0.980); a rounded-up take with a spare was tried and leaked.

## Stream into a pool and ponding depth (5 Nov, #199 and #200, in progress)

- #199 reproduced: `cargo run --release -p jp-harness --features gpu --example sandstream`, a packed 16 px stream thrown
  at 2.5 m/s into a 40 px pool. Grains in flight (over the median surface by 3 px, moving across at 1 m/s or more, no
  water in their 2 px column over them or in the cell under them) holding water: 463 grain-ticks on 2a20b50's shader,
  S up to 1.0, up to 25 px over the surface; mass exact. Cause, from the column dumps: the run carry in `column`. A
  stream that plunges into the pool is one run of BED cells from the air down into the water; the liquid inside its
  submerged cells was handed out greedily from the run's top, the dry part in the air. Not splash or film particles.
- Fix in progress: a run's own liquid goes only to cells from its level down. Level = the run's top when water is on it
  (the cell over its top at least half liquid), else its highest cell with liquid in it (`LEVEL` = 1); the budget's
  room is the cells under the level less the Green-Ampt spill and the most the cell over the level can drain into it.
  sandstream: 4 grain-ticks left (at 3 to 5 px, S 1.0, liquid two cells under them: grains dipped and thrown back out,
  by the look of the dumps; no particle ids to prove it). Mass exact.
- But sandsink (#194) drops from mean S 0.983 to about 0.92 at 10 s: its pass relied on the bug. The tap curtain's air
  part got the run's water and landed wet; now it lands dry on the bed and the front stop leaves it dry. The fix needs
  a submerged dense run (water over it, or liquid under it: sinking through the pool) to fill from the water round it,
  as the pond's loose grains do, or #200's ponding depth to carry the front through it. Next step here.
- Variants tried (sandstream in-air wet grain-ticks; sandsink end mean S, its band is reaching 0.95 within 2 s):
  level at LIQ >= G: 0, 0.926 fail. LEVEL 1 plus water-on-top: 4, 0.917 fail. Plus a sinking-run fill (a run with a
  half-liquid cell under it fills at once, as the pond's loose grains do) and F excluding the surface cell: 135, 0.961
  but 4.9 s. Plus SUNK = 8 (only under a pond of 3 cm or more): 63, 0.965 pass. LEVEL = 2: 0 and 0.971 pass on the
  first run, then 36/28/32 and 0.904/0.967/0.906/0.926 on reruns. GPU atomics make both runs vary a lot. Baseline
  shader: sandsink 0.983, 0.95 at 1.48 s. This is the uncommitted-then-committed shader state at the time of writing.
- sandsink depth probe on the LEVEL = 2 shader: the dry grains (S < 0.5) are spread 0 to 18 px under the sand top, 7 to
  20 per 2 px band, so they are dry pockets inside the heap, not a dry top layer; a deeper Green-Ampt front (about one
  more cell) would not reach them.
- #200 finding: h0 was already in the Green-Ampt term, A = (pond x px x 0.5 + psi_f) x n. Deep water did not push
  faster because the #194 instant fill of the surface cell was counted in F: 1.29 cm of it is already past the stop
  under 1 m (F_stop = A / 38.1 = 1.18 cm), so Green-Ampt never ran and deep and shallow looked the same. F now excludes
  the surface cell (it is in the pond). Expected: deep water about one more cell (1.8 px) under the filled one, shallow
  about none. The front-depth example (2 cm and 1 m ponds, against analytic Kt = F - A ln(1 + F/A) at 5 and 10 s) is
  still to write.
- Probe (sand under water during the pour, sinking at 0.3 m/s or more, by depth): sinking grains were drier with the
  fix than on 2a20b50 (mean S 0.61 vs 0.78 in the top 10 px, 0.80 vs 0.93 at 20 px): the bug had been wetting them.
  Two additions, both water the grains are in: (1) a plunging run, its bottom cell over water and with water beside
  it, takes the water under it (what the segment's own loose grains leave) into its cells from the level down, by
  the segment's tickets; (2) under a pond, a cell with a half-full cell under it within POCKET = 3 cells is a pocket
  in wet sand, not the front, and fills at once with the rest. sandsink: 0.95 at 2.05, 1.22, 1.48 s after the pour,
  end mean 0.980/0.983/0.980 (2a20b50: 1.48 s, 0.983). sandstream: 27 to 58 grain-ticks left, all at the impact zone:
  their column before the tick was the plunging run's bottom, on the water and beside it, with the pool risen by the
  wall to 3 to 6 px over the median surface. The metric now also counts water where the grain was before the tick.
- #200 measured: `cargo run --release -p jp-harness --features gpu --example pondfront`, a dry bed 60 px deep under a
  pond kept at 2 cm or 1 m, front = median deepest grain at S >= 0.5. Front at 5 s / 10 s, and measured over analytic
  Green-Ampt with ponding (no stop):
  sand 2 cm 3/3 px (GA 0.81/1.17, ratio 3.69/2.55); sand 1 m 4/5 px (GA 3.03/4.31, ratio 1.32/1.16);
  soil 2 cm 3/3 (GA 0.42/0.60, 7.10/4.99); soil 1 m 3/3 (GA 1.22/1.73, 2.46/1.73);
  loam 2 cm 3/3 (GA 0.18/0.26, 16.6/11.7); loam 1 m 3/3 (GA 0.57/0.80, 5.29/3.74). Mass exact in all six.
  The 3 px floor is the #194 instant fill of the surface cell (the bed's top is mid-cell, so up to two cells); deep
  sand gets one to two pixels of Green-Ampt past it now that F leaves the surface cell out. Soil and loam's Green-Ampt
  under 1 m is under a cell in 10 s, so they look the same at both heads: the front is a cell, 3 cm, coarser than
  what they would wet. Same code path for every pore row, no special case.
