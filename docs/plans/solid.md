# solid: loaded ground reads as solid (#230)

Branch `solid`, worktree `~/Projects/pixel-game-4-solid`, cut from master 2ec88f5. ADR 0103. Viewer:
https://pixel-game-4.projects.localhost/b/solid/

Robin: ice poured into a tower on MOUNTAIN "feels like foam ... the whole thing wobbles like jelly". "Don't want the
world wobbling. So even a dampening fudge factor here would work well as weight increases."

## What the wobble is

Measured with `crates/harness/examples/solid.rs` (ice tower, 32 px nozzle, 1.5 cm pixels, GPU path):

- It is not an elastic ring. The GPU solver is incompressible FLIP with rigid-plastic Mohr-Coulomb friction; it
  never reads `youngs_modulus_pa` (that is the frozen CPU path), so there is no spring to ring. The top's vertical
  ringing is 0.1 to 0.2 px.
- It is creep. Tracked points at the top, middle and flank keep moving at 2 to 3 px/s for as long as the run lasts,
  so the sag grows with time, and under a tenth of the regions ever sleep. During the pour the upper body sways
  sideways (mean u from -12 to +16 px/s).
- Why: the base sits near Mohr-Coulomb yield (ice's unconfined strength 34.6 kPa against a 36 kPa column; 12 to 35%
  of rows above 0.95 of the limit), the overfill correction shuffles grains at 3 to 10 px/s everywhere, and a
  residual of about g dt a substep of velocity survives the friction solve. Together that reads as foam.
- Ruled out: four times the friction sweeps (220) does not stop it and costs 5x the friction phase; a lower density
  correction does not change the shuffle (it is driven by the motion) and zero correction collapses the tower;
  damping faces in the friction pass by the projected pressure has no effect (the pressure is about half the weight
  above, and small in the upper body).

## The law (a game choice)

See ADR 0103. Per grain cell, each substep, in g2p: the grain keeps `exp(-d)` of its velocity and affine terms, with

    d = rate * dt * W / (W + stress) * (1 - u) * max(1 - |v| / speed, 0)

W the weight above the cell when the column stands on something, u the cell's largest yield share, |v| its grid
speed. Settings in `data/settings.toml` `[matter]`: `jam_rate_hz`, `jam_stress_pa`, `jam_speed_m_s`. `jam_rate_hz = 0`
switches it off, and the pass is not dispatched. The density correction is not held: it carries no momentum, and
holding it left flour/heap shuffling awake.

Only dry grains are held. The pass skips a cell with liquid in its pores (`pore_liquid`, over a quarter pixel that
is not grain) and a cell with a wet 4-neighbour (matter that is not granular, or grains with liquid in their pores).
Water never went through the jam itself (g2p scales grain particles only; the pass skips cells under half grain),
but held grains at a sea's bed and shore and round a pocket of melt changed the liquid beside them: without the
gates phase/snow-melts-under-tool went to 0.084 (deterministic, three runs) and phase/lava-sets to lava 0.154
against 0.05 (master 0.017). With them both pass and the towers are identical to the last digit.

## Measurements

The tower and phase runs are deterministic: three runs of the 128 px ice tower, jam on and off, gave identical numbers to the
last digit (spread 0), so one run per setting stands for the median below. The flats cases are not: the same
binary and seed give different numbers run to run. Harness:
`JAM=0|2000 target/release/examples/solid tower <mat> 32 4 12 6` (pour 12 s, rest 6 s, 1.5 cm pixels). Creep is the
tracked top's and middle's fall and the flank's spread after the first second of rest. Raw output in
/tmp/solid/m (not kept).

| tower, 32 px nozzle | height m | slump % | creep top/mid/flank px/s | ring top px @ s | flank deg | asleep at end | half asleep |
|---|---|---|---|---|---|---|---|
| ice, before | 2.94 | 67.6 | 16.5 / 0.35 / 1.97 | 0.33 @ 1.29 | 69.6 | 17% | never |
| ice, after | 3.30 | 0.7 | 0.05 / 0.01 / 0.01 | 0.22 @ 0.16 | 84.6 | 85% | 2.25 s |
| sand, before | 2.93 | 43.3 | 0.17 / 0.60 / 21.1 | 6.9 @ 0.14 | 24.7 | 100% | 2.0 s |
| sand, after | 2.93 | 46.1 | 0.01 / 0.07 / 14.9 | 7.0 @ 0.17 | 24.8 | 100% | 2.0 s |
| gravel, before | 2.91 | 47.5 | 2.6 / 0.15 / 17.7 | 5.3 @ 0.20 | 27.5 | 100% | 2.5 s |
| gravel, after | 2.92 | 43.7 | 0.69 / 0.06 / 20.0 | 5.7 @ 0.24 | 25.0 | 100% | 2.5 s |
| snow, before | 2.97 | 77.5 | 15.8 / 1.28 / 0.79 | 4.1 @ 0.26 | 57.1 | 74% | 5.25 s |
| snow, after | 3.07 | 87.4 | 31.0 / 1.36 / 12.9 | 6.0 @ 0.22 | 50.6 | 78% | 4.5 s |
| ice x10 (15 cm px), before | 31.6 | 4.0 | 0.03 / 0.00 / 0.05 | 0.28 @ 0.16 | 42.8 | 99% | 0.25 s |
| ice x10, after | 31.6 | 5.1 | 0.08 / 0.00 / 0.14 | 0.14 @ 0.25 | 42.0 | 99.5% | 0.25 s |

Sand and gravel heaps spread by surface avalanches (flank creep is that), as they should. The slump figure for
them is the tracked top sliding off. Snow is not helped (below). At x10 the tower already stands without the jam,
so the problem is a 1.5 cm one; the law is in physical units and changes nothing there. The scale branch is not
merged; x10 here sets the pixel size directly (`SCALE=10`).

Liveliness, before and after (jp cases --gpu, `--set matter.jam_rate_hz=0` for before):

| measure | band | before | after |
|---|---|---|---|
| free fall, ice and sand (solid fall) | 1% of g | +0.15%, +0.17% | +0.15%, +0.17% |
| granular/column-collapse-runout runout px | 60-72 | 65.7 | 64.4 |
| granular/sand-repose deg | 30-36 | 30.4 | 30.1 |
| granular/gravel-repose deg | 33-42 | 36.7 | 33.7 |
| liquid/dam-front front | | 159.9 | 159.9 |
| blast/level (pool) level | 44.7-46.2 | identical series | identical series |
| flour/heap, dense-foam/foam-heap | | PASS | PASS |

There is no ice repose case; the tower's flank angle above stands in for it. The ground crater lives in game-check
(blast-ground, a known WRONG). On master and on /b/solid/ alike it times out in page.waitForFunction (30 s) before
any tick, so neither gives crater numbers; the pool blast above (blast/level) is identical before and after.

Suites: granular rest settle snow liquid blast impact dense-foam flour flats phase, the gated build against the
same build with `jam_rate_hz = 0` (master's physics). 63 PASS both, 34 WRONG both, 5 WRONG to PASS, 3 PASS to WRONG.

- now PASS: flats/front-sea-after-gravel, flats/gravel-on-dry-soil, flats/gravel-on-sleeping-island (settle off),
  flats/hose-underwater, flats/water-on-sleeping-island (settle off). granular/soil-poured-on-snow and
  impact/gravel-into-pool, which passed under the ungated jam, are WRONG again, as on master.
- now WRONG, three, none of them the jam's alone. Bands not touched.
  - flats/block-in-air-look (air_px, band 0-8 over 0.4-0.75 s; a water block let go over the sea, no grain in it):
    flaky on master's physics. Jam off: 110, 101, 117, 122, 1, 112, 112, 118, 106. Jam on: 1, 119, 120, 117, 1,
    106, 122, 125, 78, 1, 118, 115, 114, 1, 121. Master's own tests/history flips between 0 and 103-125 at the
    same commit.
  - flats/water-on-sleeping-island, settle on (level_right span 3, band 0-1): a knife edge. The right sea's surface
    columns sit at 37 or at 40-41 px and the level is their median, so it flips late (11-17.5 s) while the water
    mass stays 3305-3313. Master's physics with friction_iterations 54 instead of 55 also gives span 3; 56 and 60
    pass; jam rates 20 and 200 pass. The settle-off variant flakes on master too (span 13 in three runs, PASS in
    another).
  - phase/sand-melts-to-glass (glass 30 and 0.253 kg at 120 s, bands 30-34 and 0.26-0.29): a knife edge. Two molten
    particles are still at about 1930 C at the end. Master's physics gives 32 and 0.27 kg; with friction_iterations
    54, 56 and 60 it gives 28, 30 and 29, all WRONG. Jam rate 200 gives 32, rate 20 gives 28.
  - flats/water-block-landing-look (glass max, band 0-300) passes in the suite run but flakes. Jam off, 17
    runs: 99, 18, 0, 27, 9, 9, 0, 27, 54, 9, 27, 9, 27, 18, 27, 0, 18 (none over 300). Jam on, 19 runs: 36, 315, 9,
    27, 396, 18, 9, 27, 18, 207, 36, 18, 216, 36, 18, 45, 18, 9, 45 (two over 300). The case's own basis records 1485
    and 2043 on master before its fix and calls the landing chaotic; master's tests/history has 45, 117, 225, 81. The
    jam's tail looks a little heavier (0 of 17 against 4 of 19 over 200, p about 0.07), with no path from the jam to
    the sea: the bed and shore grains under and beside water are gated out, so only dry island sand is held, which
    can only reach the landing through the chaos. Logged, not chased.
- phase/snow-melts-under-tool and phase/lava-sets pass (above).
- flats/turf-heap-rests passes; it failed only under the 0.3 m/s version.
- The rest (rest/*, settle/*, snow/column, flour/water, ...) are WRONG on master and stay so.

Cost: `friction.jam` 0.022 ms a substep on the tower's grid (profile, 7.7-7.9 ms total), plus the support scan inside
`friction.column` (0.085-0.094 ms with it). Not measured on the viewer's HIGH preset.

Stills: ~/Movies/jelly-solid/ (compare-moved.png: orange is what moved between 1 s and 6 s of rest, 52,974 px before
against 3,060 after).

## After merging master (0543751: compaction, scale, objects; then dc98c16, tank)

The jam on top of compaction (ADR 0102). Merge conflicts were only in friction.rs/friction.wgsl (both sides kept:
compaction's two slots per material, heft and `compact`, the jam's slot last and its fifth gsum plane) and the docs.
The jam reads `cell_law(c).w`, which compaction keeps as the weight above, now from `heft`.

One more gate came out of it. On the merged tree the jam kept flour/heap awake (asleep 0.55 from 15 s, at jam rates
2000, 200 and 20/s: 0.55, 0.87, 0.84) and pushed phase/snow-melts-under-tool to 0.0945; with flour's compression line
removed (a throwaway build) the heap slept with the jam. So `compact` clears a cell's support flag when a grain's
dilation falls that substep, and the jam leaves a cell still compacting alone (ADR 0103). Both cases pass with it.

Towers on the merged tree, jam off against on (same harness, deterministic):

| tower, 32 px nozzle | height m | slump % | creep top/mid/flank px/s | ring top px @ s | flank deg | asleep at end | half asleep |
|---|---|---|---|---|---|---|---|
| ice, off | 2.94 | 67.6 | 16.5 / 0.35 / 1.97 | 0.33 @ 1.29 | 69.6 | 17% | never |
| ice, on | 3.30 | 0.7 | 0.05 / 0.01 / 0.01 | 0.22 @ 0.16 | 84.6 | 85% | 2.25 s |
| sand, off | 2.92 | 46.9 | 0.39 / 0.15 / 16.3 | 6.7 @ 0.13 | 25.2 | 99% | 2.5 s |
| sand, on | 2.93 | 42.5 | 0.07 / 0.19 / 7.3 | 7.1 @ 0.15 | 26.3 | 100% | 2.5 s |
| gravel, off | 2.93 | 44.6 | 2.6 / 0.16 / 18.9 | 5.7 @ 0.22 | 26.8 | 100% | 2.75 s |
| gravel, on | 2.91 | 48.3 | 1.9 / 0.12 / 15.8 | 6.6 @ 0.21 | 25.7 | 100% | 2.25 s |
| snow, off | 2.93 | 29.1 | 4.4 / 3.2 / 0.39 | 0.36 @ 0.36 | 59.7 | 17% | never |
| snow, on | 2.86 | 15.3 | 1.4 / 0.26 / 0.13 | 0.76 @ 0.28 | 69.7 | 59% | 4.75 s |
| ice x10, off | 31.6 | 4.0 | 0.03 / 0.00 / 0.05 | 0.28 @ 0.16 | 42.8 | 99% | 0.25 s |
| ice x10, on | 31.6 | 5.1 | 0.08 / 0.00 / 0.14 | 0.14 @ 0.25 | 42.0 | 99.5% | 0.25 s |

Ice is identical to the pre-merge numbers to the last digit (ice has no compression line). Snow is the first time it
has both: compaction alone halves its slump (77.5% before it to 29%), and the jam takes it to 15% with the middle's
creep from 3.2 to 0.26 px/s. Before the compaction gate the jam left snow at 37.8% slump (top creeping 7 px/s). Free
fall +0.15% (ice), +0.16% (sand) either way. column-collapse-runout, gravel-repose (36.5 off, 35.2 on), dam-front,
blast/level, foam-heap and flour/heap pass both ways; granular/sand-repose is WRONG on the merged tree both ways
(29.7 off, 30.0 on, band from 30).

Suites (granular rest settle snow liquid blast impact dense-foam flour flats phase), jam on against jam off on the
merged tree: 63 PASS both, 37 WRONG both, 3 WRONG to PASS (flats/gravel-on-sleeping-island settle off,
flats/gravel-summit, flats/water-on-sleeping-island settle off), 3 PASS to WRONG, each a knife edge on master's
physics (jam off, one friction sweep more or fewer):

- flats/water-on-sleeping-island settle on: span 3 against 1, as before the merge. Jam off with 54 sweeps: span 16.
- impact/gravel-into-pool: water level median 43.51 against 42.8. Jam off with 54 sweeps 43.74, with 56 43.43, both
  WRONG; jam rates 200 and 20 WRONG too (43.72, 43.13). Deterministic.
- phase/lava-sets: basalt churn mean from 10 s 0.059 against 0.05. The series is the boil's spikes (single samples to
  0.18 off and 0.21 on); jam off with 56 sweeps gives 0.068 and lava churn 0.167, WRONG; 54 and 60 pass; jam rate 200
  passes, 20 fails on lava churn (0.059).

phase/sand-melts-to-glass is WRONG on the merged tree with the jam off (glass 28, 0.236 kg) and the same with it on,
so it no longer goes PASS to WRONG. flats/block-in-air-look came out WRONG with the jam (122) and PASS without in
this pair, as flaky as before. flats/hose-underwater passes with the gated jam (pack_max 19); the jam-off tree fails
it at 56 sweeps (23). Raw output /tmp/solid/mm and /tmp/solid/m4 (not kept).

## Merging

- compaction and scale are merged (above). The jam is in physical units (Pa, m/s, 1/s), so it holds when the pixel
  size changes; the x10 run sets the pixel size directly.
- solid is master plus the jam at cd34fae and after; it fast-forwards.

## Next

- Snow still creeps at its top (1.4 px/s) and 41% of the tower is awake at the end.
- block-in-air-look, water-on-sleeping-island, gravel-into-pool, lava-sets and sand-melts-to-glass flip on master's
  physics with run-to-run noise or one friction sweep; logged under #230. Their bands want a look on master, not
  here.
- Ice stands at 85 degrees where it slumped to 70; Robin approved the look (2026-11-06, "Ice looks GOOD!").
