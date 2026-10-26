# 0070 The friction bound from the stress at its own point; a wall's from its own normal stress

Status: accepted on the branch `settle-creep`, 2026-10-26 (ticket pixel-game-4#10). Revises ADR 0044's bound.

## Context

After ADR 0060's revision stopped the blow-ups, blast debris still crept down the bunker's foot at 0.05 to 0.1 m/s
(3 to 6 px/s, over `still_px_s` 2) for 2 to 8 s, so its regions never slept and the game harness's `settle` read
WRONG. `PLAN=settle BX=<px> CREEP=<s,...>` in `crates/harness/examples/debris.rs` dumps every awake grain, its
neighbourhood's kinds and speeds, and each nearby cell and corner row: bound, impulse as stress, strain rate.

Traced at BX=4 on master: one- and two-cell columns of grains standing against a vertical face of terrain with air on
their open side. Every row took its bound as `sin(phi) max(p - u, W) + c cos(phi)`, with W the weight of the grains
above standing in for the normal stress. That is right for a floor, where sigma_yy = W, but on a vertical wall the
normal stress is sigma_xx = p - s (compressive positive, sigma_yy = p + s), about nothing for a column standing free
beside it. With W as the normal stress, a free column a cell wide can stand for any phi over 30 degrees (it needs only
s = W / 2), and against the wall the corner row held it outright. It slid, held, slid: the creep.

## Decision

1. **Each row keeps its law** (`fr`'s law region, `friction.wgsl` `law_at`): sin(phi), c cos(phi), the effective
   pressure p - u and the weight above, per cell and per corner, and a corner's wall share.
2. **The bound is taken from the stress the rows hold at its point**, every sweep (`law`): with s the normal deviator
   there (a cell row's own impulse, a corner's mean of its cells'), sigma_m = max(p - u, W - s), the projection's
   pressure or what the weight makes of it (sigma_yy = W). Within the grains the bound is the Mohr-Coulomb radius
   sin(phi) sigma_m + c cos(phi), as ADR 0044.
3. **On a wall, Coulomb on the wall's plane**: tau <= tan(phi) sigma_n + c, a clamp on tau alone (the corner's s is
   not the contact's), with sigma_n = sigma_m + s on a floor and max(sigma_m - s, 0) on a side, split by the share of
   the wall's normal that is vertical (from which of the corner's four cells are terrain). Against a side wall this
   is the active earth pressure when the grains are at yield and nothing when they stand free.
4. **A corner is on the free surface only where one of its faces has air on both sides.** A concave step (one air
   cell of four) reads faces the projection holds and lies under the surface.
5. The stored `fr` bounds become the law's cap (the passive side), used by `begin`'s clamp of the warm start.

Rejected, with numbers (`PLAN=settle`, twelve bunker offsets, pass = no debris awake 3 s after the last break):

- **Jam in g2p** (a grain's velocity against the position correction removed, up to the correction's speed): 11 of
  12, but `granular/column-collapse` runout fell from 57.5 to 41 (band 56 to 80); capped at one substep of gravity,
  42. It damps every dense flow: a blanket damping by another name (engine-design G11).
- **Static friction above kinetic by 3 degrees** (Jaeger, Liu and Nagel 1989; Pouliquen 1999): no gain on the sweep
  and `flats/pour-stream-look` WRONG (under_cols 5, band 0 to 3). Dropped.

## Evidence

| | master | this |
|---|---|---|
| sweep, six offsets -4 0 4 8 12 16 | 3 of 6 (4, 12, 16 fail) | 5 of 6 (12 fails) |
| sweep, twelve offsets -12 to 20 | 8 of 12 | 10 of 12 (10, 12 fail) |
| game `settle` settle_s, median (range) | 6.58 s (5.18 to 8.07) | 3.70 s (1.35 to 8.03) |
| game `settle` still_s, seeds that stilled | 5.23 to 6.62, one never | 1.30 to 3.70, one never |
| game `blast-wall` / `blast-ground` still_s | 1.62 / 1.42 s | 0.73 / 0.67 s |

Engine cases `granular rest settle look --gpu`: the same verdicts as master but `flats/lava-stream-look` (a parked
K = 3 case: lava digs a crater in the island's grains, under_water 198 against a band of 0 to 100, master 54).
`column-collapse` 57.5 (PASS), `sand-repose` 31.8 degrees, `gravel-repose` 36.8, `look/steam` PASS. Guards: peaks
1.5 to 5.3 m/s, 2 substeps.

## What is left

The two offsets that still fail are not the rows. At BX=-4 and 12 the grains still awake sit in a limit cycle at a
cell boundary: a surface grain over a cell the classifier calls AIR gets a substep of gravity (v_y about -0.07 m/s,
g dt at 1/120 s), crosses into the cell below, and the overfill correction lifts it back (+0.06 to +0.2 m/s, dumped
as `corr`). It moves under 0.1 px a tick back and forth, but its velocity reads 3 to 5 px/s and keeps its region
awake. Two ways forward: the sleep judges a region's net displacement over its settle window rather than its mean
velocity (the same still speed, averaged over the time it is judged on), or the classifier keeps a cell MATTER while
grains rest on its boundary.

## CPU backport

Medium: `granular.rs`'s rows take `limit` from W; they would keep the four law terms per row and recompute the
bound in the sweep from the row's own and its neighbours' impulses, plus the wall share in `corner_limit`. About 80
lines; the CPU's box yield (ADR 0044's backport row) comes first.
