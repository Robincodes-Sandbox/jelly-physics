# Blast performance (pixel-game-4#89)

Branch `blastperf`, worktree `~/Projects/pixel-game-4-blastperf`. Brief: job 4 of
`docs/codex/2026-11-05-sol-guns-backdrops.md`. This file is the hand-over: what was measured, what changed, what is
next. Resume from here.

## How it is measured

`crates/harness/examples/aabench_blast.rs` (named under `aabench` so the shared `gpuwait` sees it). The sandbox on high
(0.0075 m a pixel, the viewer's 1225 x 672 canvas, 816 x 448 px) on the live GPU path, launcher grenades fired by the
game's own rules (jp-play: fired straight down 12 play px over the surface, seated, 1.5 s fuse, 48 fragments, 32 g).
Per tick to `target/aabench_blast/<out>/<scenario>.csv`: substeps, dispatches (substeps x per-substep + once-a-tick),
wall ms waited on the GPU, the substep rule's vmax, the particle copy's speed p50 / p99 / max, how many particles are
over the floor speed (the speed past which the substeps rise above the floor), regions asleep, blasts.
`KERNELS=10` adds a kernel profile every 10 ticks (`<scenario>-phases.csv`; perturbs the run, use it for ms only).
`STILLS=<dir>` writes the view before the first blast and 0.1, 0.3, 0.6, 2 s after each.

```
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
cargo build --release -p jp-harness --features gpu --example aabench_blast
gpuwait; perl -e 'alarm shift; exec @ARGV' 900 ./target/release/examples/aabench_blast barrage 8 target/aabench_blast/before
```

Scenarios: `barrage` (rock under packed soil, a concrete wall, sand under water; eight grenades 0.4 s apart),
`layers` (one grenade on 7 play px of packed soil over rock), `wall` (one fired level at a concrete wall's face),
`sandwater` (one on a sand bed under 50 play px of water).

## Baseline (master 40c546f, 5 Nov 10:20, load 2.6 to 2.8, M-series GPU)

Floor 2 substeps at high (`max_substep_s`); the substeps rise past it once any particle passes 7.2 m/s
(2 x cfl 4 x cell 0.015 m / dt). 859 dispatches a substep with grains and liquid in the box (631 with only ground).

| run | ticks | substeps mean / max | dispatches mean / max | wall ms mean / max | p99 m/s max | max m/s | over floor max | regions asleep mean |
|---|---|---|---|---|---|---|---|---|
| barrage at rest | 26 | 2.00 / 2 | 1789 / 1789 | 9.96 / 10.90 | 0.0 | 0.0 | 0 | 651 |
| barrage during blasts (1 s after each) | 228 | 8.48 / 24 | 7357 / 20687 | 39.49 / 112.96 | 32.3 | 84.6 | 1029 | 528 |
| layers during blast | 60 | 3.87 / 8 | 2461 / 5069 | 17.14 / 33.41 | 25.1 | 27.1 | 16 | 4 |
| wall during blast | 60 | 5.48 / 8 | 3481 / 5069 | 22.76 / 33.98 | 26.4 | 27.1 | 10 | 2 |
| sandwater during blast | 60 | 2.15 / 7 | 1918 / 6084 | 12.11 / 32.07 | 0.6 | 32.3 | 1024 | 1531 |

(layers and wall at rest: 2 substeps, 1283 dispatches, 5.5 ms.)

GPU ms a pass (barrage, kernel profile every 10 ticks, medians): a substep is 3.9 to 4.4 ms whatever is happening,
dispatch-bound: friction 1.88 ms (228 dispatches), pressure solve 1.13 (393), overfill solve 0.58 (199), grid 0.14
(30), gather 0.11, scatter 0.05, extrapolate 0.05. Once a tick: air 1.29 ms (42), view 0.84 (19), heat 0.24 (7),
sleep 0.05 (3). So a tick is about 4.1 x substeps + 2.4 ms: 10.6 at rest, 73 ms at 16 substeps.

## What the numbers say

- The whole cost of a blast is the substep count. A substep costs the same at 0 and at 144k particles; the
  particles' number barely matters.
- A handful of particles set it. `layers`: 16 particles of 272 over the floor speed held 8 substeps (4x) for 0.15 s
  and 3 to 5 for another 0.5 s. `barrage`: up to 24 substeps (113 ms) when bursts overlap.
- Where the speed comes from: the blast places its broken ground at the throw speed (`blast.rs`,
  (2 eta E / M)^(1/2): 84.5 m/s for 32 g in packed soil, 124 m/s in concrete) and kicks loose grains at it (32 m/s in
  sand). The placed particles are down to about 27 m/s by the next tick (2 substeps sized on the old vmax cannot carry
  84 m/s), then fly for 0.5 s at 10 to 27 m/s. That is real ejecta, not a solver artefact, but most of it is lost in
  the first tick anyway, and the crater it comes from is small: reach 0.086 m in packed soil (game-check's
  blast-ground wants a crater 0.2 to 0.5 m wide; it reads 0.105).
- Under water the blast costs little (`sandwater` mean 2.15): the water stops the kicked sand within a tick.
- Blasts wake about 120 of 650 sleeping regions in the barrage.

So the order is step 0 (bound the speeds the blast hands the GPU) then step 2 (the fast throw flies off the GPU).
Step 3 (cheaper substep) lowers both quiet and blast frames but cannot reach 1.5x on its own: 1.5x of a 2-substep
tick is 3 substeps, so the blast must hand the GPU nothing over about 10.8 m/s at high (14 m/s for 3 at the floor
speed's 1.5x).

## Step 0 as built (a16d330, 00bde2a)

In jp-play, so the viewer and the bench share it (`crates/play/src/blast.rs`, `heave.rs`):

1. `Matter::calm_m_s()` (default infinite): the fastest a particle may move without raising the substeps over the
   floor, from `jp_gpu::Matter::calm_m_s(dt)` = floor x cfl x h / dt beside `size_substeps` (7.2 m/s at high).
2. `rays()`: 64 rays from the charge, each with crater_share x E / 64, spending per half-pixel step resistance x its
   3D cone, (4 pi / 64) (r2^3 - r1^3) / 3, so a surface charge digs the hemisphere of `crater_radius_m` exactly. A ray
   is turned back at unbreakable ground, the world's edge, 0.1 m of open (`VENT_M`), or 2 cm (`CRACK_M`) into ground
   at least 2x (`HARD_RATIO`) the seat's resistance (the softest breakable within 2 px of the charge). What a
   turned-back ray carries goes, in up to 8 rounds, to the rays that ran out of energy, which march on with it. What
   nobody can spend (about 3 to 5 percent, the last step's grain) is the air's.
3. Resistance: a new optional material column `crater_pa` (J/m3), else `impact_pa`. Set on packed sand 5e6, packed
   soil 6e6, sod 7e6, packed gravel 9e6 from cube-root crater scaling (about 0.9 m/kg^(1/3) across for surface
   charges in dry soil): 32 g digs a bowl 0.29 m across in packed soil (was 0.17 on impact_pa, 0.105 in game-check).
   A liquid costs max(impact_pa, 1/2 rho 15^2): 32 g on sand under water heaves the water to 0.46 m, near the Willis
   bubble radius for that charge (3.3 (W / (Z + 10))^(1/3) m, about 0.48 m), from memory.
4. `Heave`: the crater grows band by band over max(3, ceil(R / (v dt))) ticks, at most 12 (#52); each tick the band
   is broken (whole cells, debris placed) or kicked (loose ground and liquid), outward from the charge at
   v = min(throw speed, calm, 15 m/s). Held in `Flight::heaves`, stepped at the start of `Flight::step`. The throw's
   energy is booked as 1/2 M v^2 at that speed; the rest of the throw share goes to the air.
5. Not built yet: the few fast ballistic ejecta (step 2). Real ejecta from a 0.3 m crater leave at about 4 m/s
   (game-check's throw band cites Housen and Holsapple), so a heave at calm (7.2 m/s) already throws what a player
   expects; the old 84 m/s in packed soil was the energy share on a too-small crater.

Tests (`crates/play/tests/blast.rs`): soil over rock (the rock cracked at most 2 cm plus a cell, more of the soil
layer gone than without the rock), a charge at a concrete wall (a bite out of the face, the far side and the floor
whole), sand under water (both kicked, nothing broken), a ray's hand-over (steel on the left, the right reaches
further), and in every case: deterministic, never one tick, nothing faster than calm, every broken pixel placed once,
the account closed.

## After step 0 (00bde2a, 5 Nov 11:00, load 2.5 to 2.9)

Same bench, same scenarios, `target/aabench_blast/after/*.csv`.

| run | ticks | substeps mean / max | dispatches mean / max | wall ms mean / max | p99 m/s max | max m/s | over floor max | regions asleep mean |
|---|---|---|---|---|---|---|---|---|
| barrage at rest | 30 | 2.00 / 2 | 1789 / 1789 | 10.31 / 11.98 | 0.0 | 0.0 | 0 | - |
| barrage during blasts | 228 | 2.01 / 3 | 1797 / 2648 | 11.23 / 22.04 | 7.2 | 7.2 | 196 | 365 |
| layers during blast | 60 | 2.00 / 2 | 1283 / 1283 | 9.51 / 10.32 | 7.2 | 7.2 | 2 | 5 |
| wall during blast | 60 | 2.00 / 2 | 1283 / 1283 | 9.41 / 9.87 | 7.2 | 7.2 | 0 | 0 |
| sandwater during blast | 60 | 2.00 / 2 | 1789 / 1789 | 11.13 / 11.79 | 2.0 | 7.2 | 191 | 1595 |

- Barrage: 1.09x the quiet frame on the mean (was 3.96x), 3 substeps once in 228 ticks (was 24). The 22 ms ticks
  are single ticks at 2 substeps and no extra dispatches: 320, 326 and 440 follow the bench's own `STILLS` captures
  (b+120, b+6, b+120 of the blasts at 199, 319 and 319; tick 61 spikes the same in the baseline, after the "before"
  capture), 380 has no capture and sits in a 3-tick bump (15, 21.5, 14 ms): machine noise or the wake below.
- Layers and wall: 2 substeps throughout. Their 9.4 ms against the 5.6 ms quiet frame is not the blast: the quiet
  scene has no particles, and any particle at all costs the full particle pipeline, 8.7 ms at 2 substeps, the
  same as the baseline's tail once its debris settled. Against the settled scene it is 1.07x. Only step 3 (a cheaper
  fixed cost a substep) moves that.
- Sandwater: nothing over 7.2 m/s; the 191 over the floor are water at the calm speed for a tick or two.
- Regions asleep in the barrage fell from 528 to 365: the 0.29 m crater wakes more than the 0.17 m one did, and the
  debris keeps them awake. Step 4 (wake only what the blast reaches) is the lever if that ever costs; at 2 substeps
  it does not show in the frame time.

So the 1.5x gate holds on the mean in every scenario; steps 1 and 2 have nothing left to buy here (no particle is
placed over calm, so there are no spurious fast particles to chase and no fast throw to take off the GPU).

## In the browser (5 Nov 14:40, merged with master 57fcad6)

`HIGH=1 node tools/guns-stills.mjs <url> sand <out> launcher 60 6`: the launcher held on sand 60 degrees down for 6 s
on high, frame interval from requestAnimationFrame. Master: 20.2 ms mean, 97.9 worst (514 frames, 6 blasts). Blastperf:
8.3 ms mean, 15.3 worst (1212 frames, 7 blasts), under a load of 16.6 from other agents' runs, so if anything
pessimistic. The tick itself is the same (0.36 against 0.33 ms mean); the difference is the GPU's substeps. Stills in
`~/Movies/jelly-blastperf/browser/`. (The packed-soil runs failed: the palette has no "packed soil" button.)

## Status

- Done: the bench, the baseline, step 0 (rays, crater_pa, the heave over 3 to 12 ticks, capped at calm), its tests,
  the after table, stills in `~/Movies/jelly-blastperf/before/` and `after/`.
- Next: the gate, web build, `docs/branches.md`, branch viewer, viewer-check, pad-check, game-check, browser frame
  times under a barrage on high (`HIGH=1 node tools/guns-stills.mjs <url> sand <out> launcher 90 <hold_s>`, master
  against `/b/blastperf/`).
- Left for later, not needed for 1.5x: step 2's ballistic ejecta (job 5 may still want them for guns), step 3, step 4.
