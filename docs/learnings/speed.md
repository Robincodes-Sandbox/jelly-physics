# Speed

## Quality tiers, 2026-11-03 (viewer-tidy, pixel-game-4#62)

Low 1.5 cm, high 0.75 cm, ultra 0.5 cm (density 1, 2, 3) on this Mac: Apple M5, 10-core GPU, Metal 4. Chromium
headless (Playwright's `chromium` channel, WebGPU on), a 1512x982 window at device scale 2. Viewer at 2b0dcc3, bench at
the commit that adds this section. The scene (`tiers`): a full-width water layer for 8 s, two sand pours, gravel into the
water, a lava pour (3 s each, 16 px brush), then 10 s still. Two runs of each. Other sessions were running throughout
(load average 4 to 12), so read the spread as well as the numbers.

```
cd ~/Projects/pixel-game-4-tidy
U=https://pixel-game-4-tidy.projects.localhost/
node tools/viewer-bench.mjs tiers $U --quality low|high|ultra              # GPU ms a tick (timestamp queries)
node tools/viewer-bench.mjs tiers $U --quality low|high|ultra --no-timer   # fps and sim/real, untimed
node tools/viewer-bench.mjs tiers "$U?gpu=0" --quality low|high            # the CPU path
```

Adapter: `apple metal-3 Apple M5`, timestamp-query yes; maxStorageBufferBindingSize and maxBufferSize 4294967292,
maxStorageBuffersPerShaderStage 10, maxComputeInvocationsPerWorkgroup 1024, maxComputeWorkgroupStorageSize 32768.

GPU ms a tick: the compute passes' summed timestamp time over the ticks the view advanced, median and p95 over the
run's seconds. Draw: the render passes' time a frame. fps and sim/real: median, then the low tail (the value 95 % of
seconds beat). Particles: peak / at rest (the last second).

| path | quality | run | GPU ms/tick | draw ms/frame | fps | sim/real | particles |
|---|---|---|---|---|---|---|---|
| WebGPU | low | 1 | 8.5 / 9.2 | 0.27 | 120 / 116 | 1.00 / 0.99 | 17,392 / 17,392 |
| WebGPU | low | 2 | 8.2 / 9.4 | 0.25 | 120 / 120 | 1.00 / 0.99 | 8,704 / 8,704 |
| WebGPU | high | 1 | 17.1 / 21.7 | 0.62 | 41 / 19 | 0.90 / 0.67 | 29,152 / 29,152 |
| WebGPU | high | 2 | 15.6 / 23.9 | 0.68 | 38 / 23 | 0.95 / 0.73 | 30,064 / 30,064 |
| WebGPU | ultra | 1 | 34.1 / 51.4 | 1.41 | 23 / 13 | 0.52 / 0.22 | 43,608 / 43,608 |
| WebGPU | ultra | 2 | 28.2 / 44.7 | 1.13 | 25 / 19 | 0.53 / 0.31 | 43,464 / 43,464 |
| CPU | low | 1 | 6.3 / 7.8 (CPU) | | 69 / 62 | 1.00 / 0.99 | 15,925 / 14,259 |
| CPU | low | 2 | 6.4 / 9.5 (CPU) | | 67 / 44 | 1.00 / 0.94 | 16,212 / 14,947 |
| CPU | high | 1 | 29.1 / 45.0 (CPU) | | 15 / 13 | 0.26 / 0.21 | 71,053 / 68,425 |
| CPU | high | 2 | 28.0 / 41.5 (CPU) | | 14 / 12 | 0.24 / 0.20 | 67,533 / 65,797 |

GPU ms comes from the timed runs, the rest of a WebGPU row from the untimed run with the same number. Ultra is GPU only.

- **The timer costs frames, not pass time.** With every pass wrapped in timestamps, low drops from 120 to 46-49 fps and
  high's sim/real from 0.9 to 0.57; the pass times agree with the untimed runs' wall time a tick where the GPU is the
  limit (high 16-17 ms timed against 18.5 untimed, ultra 28-34 against 32). So fps and sim/real are read untimed.
- **The cost follows the grid, not the particles.** Low and high hold similar counts in this scene and high costs
  twice as much a tick; ultra about four times low. The pressure solve and the grid passes scale with cells (4x and
  9x low's), so even an empty ultra box is behind real time.
- **On this Mac:** low runs in real time with room to spare; high is just under real time at peak, 0.67-0.73 at
  its worst seconds; ultra runs at about half real time, 23-25 fps. "Only runs well on high-end systems" is fair,
  and an M5 is not quite one for ultra.
- **The GPU hose pours by frame, not by tick.** The same scripted drag gave 8.7k to 17.4k particles at low between
  runs and fewer at ultra than the CPU pours at high; counts are a reading of each run, not a fixed load. A
  tick-locked pour in the bench would make tiers comparable particle for particle.
- **The CPU path at high** pours 4x the particles of low and runs at a quarter real time (28-29 ms a tick).

## Robin's floor, 2026-10-06 (voice note 09:02; case `cost/robin-floor`)

The viewer's whole sandbox, sand floor, lava pool, water over both, a tap: 40 to 60 ms a tick in the browser at 11k
to 15k particles, sim/real 0.33. Native, the case runs 14 to 15 ms a tick at about 4,900 awake particles of 9,300.

- **Why it stays awake.** At 7 s, 3 s after the tap stops, tiles are blocked by matter that really moves: the water
  layer sloshes at a median 5.5 px/s (p90 31) and drags the sand surface with it. The inversion rule is not what
  holds it (66 particles of 4,900 sit in ready tiles). A 6 to 12 px layer over 6 m sloshes for many seconds in life
  too, so this is not a settling bug.
- **Why each awake particle is dear.** Awake sand sets 13 substeps for everyone (elastic wave), and every pass runs
  13 times. Standing in a sand that needs no elastic substep (`--set matter.elastic_cfl=4.0` or
  `sand.youngs_modulus_pa=1.25e5`, 4 substeps): 6.1 and 5.5 ms, 2.4 to 2.7 times faster, the same scene.
- **Profile** (`/usr/bin/sample <pid> 6`): transfers 25 %, pressure solve 26 %, extrapolation 14 %, grid passes
  (classify, solids, advect) 10 %, lava viscosity 9 %, grain elastics 9 %. Nothing dominates.
- **Extrapolation over a band, not the box: slower** (14.9 against 14.4 ms). The box is already tight around the
  matter (cells are 2 px; a floor is 20 cells tall), so the band is most of it and sorting it costs more.
- **Granular over a liquid must still count as inverted.** Counting only liquids above (so sand on water may
  sleep) freezes a sand layer filled on water for good (case `settle/sand-on-water`).

## Frictional grains (ADR 0020), what did not work on the way

The model that holds: PGS friction rows after the projection, terrain as held faces, overburden as the normal stress
floor, free faces invalidated. Tried and reverted, each measured on `rest/sand-heap`, `settle/heap` and
`granular/column-collapse`:

- **Projecting again after friction.** The second projection removes the friction's shear along with its divergence;
  the heap slumps as if frictionless.
- **Corner normal stress over grains only (air excluded).** Surface corners read the full step's weight and the
  flanks over-stick; worse on every heap band.
- **No density correction for grains.** Perfectly still heaps that compact to 6.5 px peak (20 wanted).
- **Correction on overfill only, a yield gate, a sliding gate on speed, 3 deg hysteresis, a stronger correction.**
  None moved the creep: the correction's churn and the surface slide are the same 1 to 2 px/s, and each gate either
  let it through or froze heaps mid-slump.
- **Invalidating free faces under the elastoplastic model too.** Regressed its bands, which were measured with the
  leak; gated to frictional.
- **Sweeps.** 30 is as good as 50 or 100 on the laws and up to 1 ms a tick cheaper on a sand pour, at cfl 1 only.
  At cfl 2 it leaves heaps at 27 to 30 deg; see below.

## In the browser, frictional against elastoplastic (2026-10-06, f8f504d)

Headless Chromium on the viewer at 1.5 cm, the same scripted drags (three sand pours, gravel, two water pours, then
still), ms a tick from the inspector: peak 25.5 against 7.5, after the pours 12 to 16 against 1.4, and the elastic
build fell behind real time (sim 24.6 s at 25 s wall) where the frictional one kept up. Script: drag with Playwright,
read `.label` each second; swap the wasm by building with the other `granular_model` and restore after.

## Longer substeps (ADR 0023, 2026-10-06)

Robin, after threads and spans: still very slow dropping gravel into water. No pass dominated (about 250 ns a
particle a substep each); the substep count did. cfl 1 to 3 with friction at 90 sweeps: cost cases 144.9 G to
91.2 G instructions.

- **A fixed sweep count hides a dt dependence.** Raising cfl with 30 friction sweeps flattened heaps (27 deg). It
  looked like dt; sweeping the count showed convergence: at 60+ sweeps repose is the same from cfl 1 to 3.
- **Converging one solve can expose another.** With friction converged, strata ran its pressure solve to the cap on
  a pocket of liquid sealed by settled tiles: a Neumann-only system whose rhs sums to 1e-7, not 0. Two case worlds
  did not reproduce it; a hand-built grid in a unit test did (5 iterations against 400).
- **Measure by instructions retired.** `RAYON_NUM_THREADS=1 /usr/bin/time -l jp cases <filter> --jobs 1`, then
  `git checkout tests/history/cases.jsonl`. Wall clock here swings 30 % or more with the other sessions.

## The browser build (ADR 0024)

- Threads in Chromium measured within noise of one thread at a load of 8 to 14. The Node replay
  (`tools/wasm-bench.mjs`, instructions retired) is the number to trust for single-threaded wasm.
- simd128: 9 % fewer instructions, same hash.
- Caddy runs as root on this machine: `brew services restart caddy` leaves the old config. Use
  `caddy reload --config /opt/homebrew/etc/Caddyfile --adapter caddyfile`.
- zsh does not word-split `$s`: a variable holding `--set a=b` reaches `jp` as one argument and the setting looks
  ignored. Use `${=s}`.

## The friction sweep is latency-bound (ADRs 0027, 0028)

- **Count cycles, not instructions, once a loop waits on memory.** Flat rows cut instructions 23 %; red-black order
  cut cycles about 20 % with instructions nearly flat. Each update no longer waits on the face its neighbour just
  wrote.
- **Red-black converges slower per sweep.** At 45 sweeps sand-pour 0.05's creep went 0.0115 to 0.0206 (limit 0.02);
  55 sweeps put it back. Re-check the creep bands whenever the order of a Gauss-Seidel changes.
- **Don't run `cargo fmt`.** The repo is not rustfmt-formatted; it rewrites every file in the crate.
- **`pgrep -f` finds the shell.** For `sample`, copy the build to a unique name and use `pgrep -n -x <name>`.
