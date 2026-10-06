# 0028 Friction rows red-black within a band, 55 sweeps

Status: accepted, 2026-10-06. Amends 0025 (the sweep count) and 0027. PHYSICS_VERSION 6.

## Context

After 0027 the sweep retired few instructions, but it was latency-bound. A cell row and the corner row after it share
two faces, as does each pair of neighbouring rows, so every row's rate waited on the last row's store.

## Decision

- Within each band the rows run as cell rows of even columns, then cell rows of odd columns, then corner rows the same
  way. Neighbouring rows in the sweep share no face, so the core overlaps them. The order depends only on the grid.
  A band's rows still touch only its own faces and its neighbours' borders, so the wavefront and thread parity hold.
- Red-black spreads stress through a heap more slowly than the index order. At 45 sweeps the 0.05 m sand pour still
  crept at 0.0206 m/s in its last second (the band's top is 0.02; the index order gave 0.0190), and the 0.1 m heap no
  longer went still. At 55 sweeps it creeps at 0.0115 m/s, the 0.1 m heap stops, and repose comes down from 40.5 to
  38.6 deg. 65 sweeps is no better. So `friction_iterations = 55`.

## Measured

Cycles, one thread, on a loaded machine (about 5 % noise):

| run | before | after | change |
|---|---|---|---|
| `jp bench sandbox water,gravel,sand 12` | 20.3 to 21.6 G | 16.7 G | -18 to -23 % |
| `jp cases cost/` | 13.4 G | 12.6 G | -6 % |

Instructions go up slightly because of the extra sweeps (cost cases 66.8 G to 67.2 G).

Cases give the same verdicts apart from wall-clock speed bands, and granular/sand-repose sits at 36.07 deg against a
top of 36, inside its known wander. rest/sand-heap drift halves, 0.23 to 0.12 px/s. `jp report` has the same 18 WRONG.
Hashes agree on 1, 3 and 8 threads and in wasm (strata at 0.03 m for 800 ticks, scene 1 at 0.05 m for 900).
