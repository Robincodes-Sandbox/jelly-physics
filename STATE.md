# State

## Now

2026-10-05. M0 foundation and the scale spike are built and pushed.

- Workspace of eight layer crates (ADR 0002), TOML data (0003), determinism (0004), scale spike (0005).
- Matter solver (APIC, MAC, PCG projection, candidate-A grains), sim with commands, CPU renderer, harness `jp`
  (commands in CLAUDE.md), viewer at `public/` running three pixel sizes live, report at `public/report/`.
- Native and wasm hashes agree on both scenes at all sizes.
- Verdict: WRONG. Dam break passes mass, front speed and back-wall collapse; gate depth 0.56 H (band at most 0.50)
  and end roughness are WRONG. Sand pour now uses candidate B (elastoplastic grains, ADR 0009): it heaps and nearly
  holds, but repose is 12 to 21 deg (band 30 to 36), packing 1.2 to 1.4 per pixel (band 0.9 to 1.05), and it creeps
  above 0.05 m.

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
