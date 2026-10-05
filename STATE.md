# State

## Now

2026-10-05. M0 foundation and the scale spike are built and pushed.

- Workspace of eight layer crates (ADR 0002), TOML data (0003), determinism (0004), scale spike (0005).
- Matter solver (APIC, MAC, PCG projection, candidate-A grains), sim with commands, CPU renderer, harness `jp`
  (commands in CLAUDE.md), viewer at `public/` running three pixel sizes live, report at `public/report/`.
- Native and wasm hashes agree on both scenes at all sizes.
- Verdict: WRONG. Dam break passes mass, front speed and back-wall collapse; gate depth 0.56 H (band at most 0.50)
  and end roughness are WRONG. Sand pour is WRONG throughout: it splashes like water and never heaps.

## Direction from Robin (2026-10-05, after the films)

The approach is sound; water and the dam break read as real, sand reads as water (known). Smoothness is the next big
challenge. Build for web first, with headroom for native: the same simulation runs on both, larger and more complex
scenes are allowed to run slower on web and faster on native. Pixel size not yet picked.

A web engine (ADR 0006): native may add rendering, effects and budget, never different mechanics or landscape; hash
parity is the contract. The dev loop is `tools/watch.sh` (rebuild on change, open pages reload). A native renderer,
when it comes, is wgpu so the same renderer can also compile to WebGPU.

## Next

1. Robin picks the pixel size from the films (ROBIN-TODO 5). Then it goes in `data/settings.toml` and ADR 0005.
2. Unwritten from M0: the layer test promised in ADR 0002 (`crates/harness/tests/layers.rs`); a same-run-twice
   determinism test; the tick-order ADR.
3. Granular spike: the impact splash (ADR 0005, open). Then the liquid spike for gate depth and settling.
4. Performance ADR, web first and native headroom, all within the determinism rules: grids per active region
   instead of one bounding box, sleeping (exact), PCG warm start and a multigrid preconditioner, wasm simd128,
   native threads over a fixed partition with fixed-order reductions (wasm threads later: needs COOP/COEP headers).
   Baseline now: 9,216 particles at 10-14 ms/tick native, single-threaded; the viewer runs three copies at 0.6x real
   time. Brief M1 asks for costs at 50,000 and 230,000 particles.

## Waiting on Robin

`ROBIN-TODO.md`: the brief's part 12 questions and the pixel size.
