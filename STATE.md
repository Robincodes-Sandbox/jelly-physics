# State

## Now

2026-10-05. M0 foundation and the scale spike are built and pushed.

- Workspace of eight layer crates (ADR 0002), TOML data (0003), determinism (0004), scale spike (0005).
- Matter solver (APIC, MAC, PCG projection, candidate-A grains), sim with commands, CPU renderer, harness `jp`
  (commands in CLAUDE.md), viewer at `public/` running three pixel sizes live, report at `public/report/`.
- Native and wasm hashes agree on both scenes at all sizes.
- Verdict: WRONG. Dam break passes mass, front speed and back-wall collapse; gate depth 0.56 H (band at most 0.50)
  and end roughness are WRONG. Sand pour is WRONG throughout: it splashes like water and never heaps.

## Next

1. Robin picks the pixel size from the films (ROBIN-TODO 5). Then it goes in `data/settings.toml` and ADR 0005.
2. Unwritten from M0: the layer test promised in ADR 0002 (`crates/harness/tests/layers.rs`); a same-run-twice
   determinism test; the tick-order ADR.
3. Granular spike: the impact splash (ADR 0005, open). Then the liquid spike for gate depth and settling.

## Waiting on Robin

`ROBIN-TODO.md`: the brief's part 12 questions and the pixel size.
