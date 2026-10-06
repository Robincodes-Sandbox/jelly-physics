# 0027 Friction rows in one cache line

Status: accepted, 2026-10-06. Amends 0020 (the solve's data) and 0025. PHYSICS_VERSION 5.

## Context

After 0026 the friction sweeps were 47 % of a tick in the sandbox with water, gravel and sand poured
(`jp bench sandbox water,gravel,sand 12`), the largest pass by far. Each row held four `(bool, usize, f32)` faces,
four free flags and its densities in a second list. Every face access branched on u or v and went through
`Shared::at`, which carries a bounds assert. Every write divided by the face density.

## Decision

- A row is 64 bytes, aligned: four face indices into one buffer holding the u faces then the v faces, four signs,
  four velocity changes per unit impulse (sign / density on a free face, 0 on a held one), 1 / k, the bound, the
  impulse and the largest change. A face off the grid points at a zero slot that belongs to its band, so threads never
  share it. The sweep is the same straight-line arithmetic for every row: no branches on the face kind, no
  divisions, no bounds checks. The indices are checked once, when the row is built.
- The faces are copied into that buffer before the solve and back after it. The cost is two copies of the face arrays
  a substep, against 45 sweeps.
- Where each impulse is kept for the warm start moves to a side list, which only the end of the solve reads.
- `Shared::ptr` gives the loop a raw pointer. Borrowing the whole buffer mutably in every task would alias.

The arithmetic is reordered (a multiply by 1 / rho for a divide), so the bits change and PHYSICS_VERSION goes to 5.
The order of the sweep does not change, so threads and wasm still agree.

## Measured

Instructions retired, one thread:

| run | before | after | change |
|---|---|---|---|
| `jp bench sandbox water,gravel,sand 12` | 110.7 G | 84.7 G | -23 % |
| `jp cases cost/` | 72.5 G | 66.8 G | -8 % |
| The viewer's heavy pour in wasm | 84.4 G | 75.9 G | -10 % |

Case verdicts are the same apart from the wall-clock speed bands and sand repose. Sand repose wanders between 34.7 and
37.7 deg around the band's top of 36 (0025), and passes here at 35.0. `jp report` has the same 18 WRONG. Hashes agree on
1, 3 and 8 threads and in wasm (scene 1 at 0.05 m for 900 ticks, strata at 0.03 m for 800).
