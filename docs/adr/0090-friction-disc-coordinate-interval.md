# 0090 Friction sweep: the disc's interval for one row, not a radial scale

Status: accepted, 2026-11-04, GPU path only. Amends ADR 0044's disc yield. Review 2026-11-04 S4, pixel-game-4#6.

## Context

ADR 0044 made each friction row return radially: with its trial impulse `tw` and the other component at its point
`oc` (the mean of the neighbouring rows of the other kind), the row took `tw * bound / sqrt(tw^2 + oc^2)` when the
pair was outside the disc. Only the row's own component changes, though, so that is not a projection onto the disc.
Past the bound the new pair satisfies own^2 + oc^2 = bound^2 + oc^2 (1 - bound^2 / mag^2), outside the disc for any
oc != 0: each sweep let the shear impulse exceed Mohr-Coulomb wherever both components were active, which is
everywhere inside a moving heap. Contact rows (oc = 0) and pairs already inside the disc were unaffected.

## Decision

`sweep` in `crates/gpu/src/shaders/friction.wgsl` clamps the row to the interval the disc leaves it with the other
component held: |own| <= sqrt(max(bound^2 - oc^2, 0)). That is the row's own minimum of the kinetic energy within
the disc, so the pair ends inside it; where the other component alone is past the bound the row takes none.
Contact rows and pairs inside the disc are unchanged.

## Consequences

Measured on `--gpu` (`jp cases granular/ rest/ snow/ --gpu`, the ledger build 982aa9b, no sim change, against this):

| case | value | before | after | range |
|---|---|---|---|---|
| granular/column-collapse | runout last, px | 56.62 | 67.71 | 56 to 80 (Lube 64) |
| granular/gravel-repose | repose last, deg | 36.83 | 34.01 | 33 to 42 |
| granular/sand-repose | repose last, deg | 30.78 | 30.86 | 30 to 36 |
| granular/sand-repose | aspect last | 0.556 | 0.556 | below 0.78 |
| rest/sand-heap | repose last, deg | 30.53 | 31.85 | 28 to 38 |
| rest/sand-heap | drift_px_s max 6.. | 0.192 | 0.117 | below 0.05 |
| rest/gravel-heap | flicker max 6.. | 0.083 | 0.058 | below 0.001 |
| granular/gravel-poured-on-soil | gravel_y min 4.. | 42.59 | 43.23 | |
| granular/soil-poured-on-snow | soil_y min 4.. | 23.42 | 22.45 | 35 to 80 (WRONG both) |
| snow/column | top last | 21.23 | 21.56 | 29 to 32 (WRONG both) |

No case changes between PASS and WRONG. The collapse runs out to within 6 % of Lube's 64 px instead of sitting on
the 30 degree floor; `granular/column-collapse-runout` (GPU only, 60 to 72 px) reads WRONG before and PASS after.
Gravel repose falls to 34.0, inside its range but under the 35 to 40 degrees of real gravel: the box (ADR 0044) and
then this overshoot had been holding it up, and a steeper gravel wants a larger phi, not a looser yield.

The friction ledger (`LEDGER=2.0:2.04 LEDGER_COLOURS=1 inspect k1-sand-summit-20`) shows friction removing energy
in every substep before and after (warm start plus sweeps, about -65 to -75 J a substep at 2 s). Single colours
still raise the energy in many sweeps, before and after: they hand back part of a warm-started impulse that the
current state no longer needs, and the `other` coupling is a neighbour mean rather than a shared variable. Neither is
a gain over the start of the solve.
