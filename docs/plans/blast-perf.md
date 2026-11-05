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

## Step 0 design (not built yet)

In jp-play, so the viewer and the bench share it:

1. `Matter::calm_m_s()` (default infinite): the fastest a particle may move without raising the substeps over the
   floor, `floor x cfl x h / dt`, from a new `jp_gpu::Matter::calm_m_s(dt)` beside `size_substeps`.
2. Rays: 64 from the charge, each with crater_share x E / 64. A ray spends, per step, resistance x the 3D cone volume
   it sweeps, (4 pi / 64) (r2^3 - r1^3) / 3, so in uniform ground with the upper half vented the crater is the
   existing hemisphere formula exactly. A ray out into the open (a few pixels of empty) is vented and hands its energy
   on; a ray meeting ground with zero resistance, or at least `HARD_RATIO` times the charge's seat (the softest
   breakable within a cell of it), cracks only `CRACK` (one solver cell) into it if it can pay, then stops and hands
   the rest to the rays still going (impedance mismatch: a stiff layer reflects the wave). Leftover nobody can take is
   the air shock's.
3. Resistance: a cratering column (J/m3), defaulting to `impact_pa`, set on the soils and sands from scaled crater
   sizes for surface bursts (apparent diameter about 0.8 to 1 m per kg^(1/3) in dry soil, so 32 g gives about 0.3 m:
   inside game-check's band). Never by name.
4. Growth: the crater grows over `max(3, ceil(Rmax / (calm x dt)))` ticks (#52: never one); each tick the band it
   grows into is broken (ground) or kicked (loose), outward from the charge at the growth speed, at most `calm`. A
   `Heave` held in `Flight` and stepped in `Flight::step`.
5. Throw: a few of the broken pixels on vented rays (a share, deterministic) leave as ballistic ejecta at the
   energy-accounted throw speed: a CPU set in jp-play (`Ejecta`, gravity and the overhead band's Newton drag), placed
   back into the solver where they meet matter, mass exact, momentum booked (what lands on ground goes to the earth).
   The viewer draws them from `fly()`'s output; the bench paints them onto its stills.

Then re-measure; keep it only if it reads right and holds 1.5x.

## Status

- Done: the bench, the baseline above, stills in `~/Movies/jelly-blastperf/before/`.
- Next: step 0 as designed, then the after table, tests (ray hand-off, soil over rock, concrete wall, sand under
  water; ballistic arc against the continuum; mass and momentum across leave and rejoin), the gate and the checks.
