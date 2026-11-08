# Wet stripes: the even pore share-out (wetstripes branch)

Ticket pixel-game-4#287. Branch `wetstripes` from train at 50ea97e0 (wetting merged). ADR 0109's addendum is the
design; this file is the status.

## Problem

`apply` handed each cell's DRAIN and GAIN to its grains greedily down the cell's list (ADR 0109). A part-filled
cell ended up with full grains next to dry ones, and the soaked band drew as stripes.

## Design

- Even shares: every grain takes the same level L, or its cap if that is less; the units left over go one each, in
  `before` order. Each grain finds L by halving over its cell's list. Exact, capped, deterministic.
- `spread` (new kernel) shares DRAIN and writes each grain's drain into its list entry (LINKW 5). `apply` shares
  GAIN over room + drain. Both are in `crates/gpu/src/shaders/pore_share.wgsl`, added onto the end of pore.wgsl.
- `pore_arm` dispatches five kernels a slot. CPU twin and tests: `crates/gpu/src/pore_share.rs`.
- Retired: `pore_7d201c7.wgsl`, the `JP_PORE_PARITY` check, `Live::pore_parity`.
- Measuring: `jp_harness::stripes` counts the dry grains and S's spread within a cell. snowsoak and sandsink print
  it. Stills go to `JELLY_STILLS` if that is set.

## Status (7 Nov 2026)

Numbers before / after, all with mass exact every tick:

- snowsoak, water:
  - dry grains in the soaked band: 992 of 3900 (25.4%) before, 63 of 3701 (1.7%) after; 55 of the 63 are in the
    band's bottom 10 px, the front;
  - cells with a dry grain beside one at S >= 0.5: 216 / 0;
  - mean S spread in a cell: 0.438 / 0.050.
- snowsoak, orange juice: dry 1216 of 3701 (32.9%) / 154 of 3900 (3.9%); split cells 334 / 0; mean spread
  0.525 / 0.040.
- sandsink: S 0.95 reached 1.07 s after the pour / 1.73 s (the bound is 2 s); end mean S 0.981 / 0.980; share at
  S >= 0.95 0.964 / 0.944. Sand under water: 0 dry either way, mean spread 0.052 / 0.051.
- darcy (#182, report only):
  - water-pile-4: out 1016 / 1097; F 32.3 / 34.0 mm against Green-Ampt 20.6 / 20.8.
  - water-down-20: F 22.5 / 22.6 mm against Green-Ampt 28.9; front 6 / 4 px.

Stills, the snow bed at 10 s: `~/Movies/jelly-wetstripes/before/` and `after/`, `snow-water-10s.png` and
`snow-orange-juice-10s.png`.

Gate green (336 passed, 0 failed, 6 ignored), gpu_pore and gpu_sleep in it. Viewer 4710c2d0, published, the
three wasm files match; viewer-check ok. `jp budget` ran on a busy machine (load 19.6, GPU 77 %) and gave no verdict.
The share-out costs one dispatch a slot and up to about 34 walks of a cell's list per grain, so it needs a measurement
on a quiet machine.

## Next

- Up to 0.9 S spread still shows in single cells, from grains that have just moved in. The shares are even; what the
  grains already held is not levelled. Filling the lowest grain first would level it as well. Try it only if Robin
  still sees speckle.
- sandsink's time to S 0.95 went from 1.07 s to 1.73 s. The pond's water now spreads over every grain in a cell, so
  the top grains no longer go full at once. It is inside the 2 s bound, but closer to it.
