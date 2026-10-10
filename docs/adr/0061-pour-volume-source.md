# 0061 Matter poured into full cells is a volume source

Status: accepted, 2026-10-10. Bug 26 (inspection round 2): the hose packs water and spills it when it stops.

## Context

The hose (ADR 0051) places a tick's rows a tick of travel upstream of the nozzle, so in air they fly out to it and
the stream starts there. Under water the same rows land on water already there: a full-pressure 64 px hose adds 32
rows a tick, about one cell's worth of extra volume in every cell of a 64 by 32 px block. The divergence solve (b1)
then holds that block at the volume it has, packed, because nothing says the volume grew. Only the overfill solve (b2)
pushes back, as a displacement capped at a quarter cell a substep (ADR 0012, `g2p.wgsl`), about 3 px a tick against
32 coming in. Density builds while the hose runs and is released at once when it stops: in the inspection, pixels held
up to 35 particles, and in the second after the hose stopped a fifth of the box rose over its open top and was
deleted.

A hose under water is a source: the water round the nozzle has to make room for what comes out, at the rate it comes
out, as a real flow. That is what the jet's push on the sea is.

## Decision

The pour counts, per cell, the particles it places and those of them placed into a cell already full (`count` from the
last substep at four or more, `pour.wgsl`). Over the tick's substeps b1 asks each such cell for an outflow of that
volume: `q = min(n_full / 4, occ - 1) * h / T`, T the tick, `occ` the cell's count over four (`grid.wgsl` `rhs`,
`Params.pour_sub` the tick's substep count, zero on a tick without a pour). The pressure solve spreads it to the water
round about, which moves with a velocity, so the packed block spreads to its rest volume over the tick. Matter placed
into air or a part-full cell adds nothing: it fills space that was there.

The limit by `occ - 1`: a cell asks for outflow only while it is still over full. Without it, a cell the jet had
already flushed went on pushing for the rest of the tick, which is energy from nowhere: the hose down the wall ran a
mean peak of 37 m/s against 30.5 without the source; limited, 33.

One mechanism for every placement through the pour: the tap, the hose and placed blocks alike. In air it does
nothing; it acts only where matter is placed on matter.

Not chosen:

- Dropping candidates that land in a full cell: a hose under water would then pour nothing, and the jet would not
  push the sea.
- Scaling the overfill cap with the inflow: the overfill correction is a displacement that never enters velocity,
  so the water would be shoved without flowing, and the cap is what keeps a crushed heap from exploding.

## Measured

The two `flats/hose-underwater*` cases (one flat, the island, the hose under the left sea aimed at the island for 3 s,
then 2 s at rest), particles per grid pixel of water from 0.5 s, on the live GPU path:

| | p99 | fullest pixel | water lost 3 to 4 s |
|---|---|---|---|
| full pressure, source off | 6 to 8 | 24 to 66 | |
| full pressure, source unlimited | 4 | 11 | |
| full pressure, source limited (chosen) | 3 to 4 | 15 to 18 | |
| 1125 Pa, source limited | 3 to 4 | | 0 |

Water at rest holds 3 a pixel at p99 and 6 to 11 at most. At full pressure the hose fills the box to its rim in 3 s
(37k particles in), so the slosh when it stops still carries some over the walls, with or without the source: that is
a full bucket, not packing. The gentle hose puts in 15k and loses none.

Not changed by this: the first impact of `flats/hose-side-back` peaks past 60 m/s in about one 1 s run in eight with the
source on (74, 90, 54, 64, 55 in 40) and off (72, 85, 53, 109 in 40); it predates the source and is its own bug (29).

## Consequences

- One storage buffer of two words a cell, cleared on a tick with a pour (`clear_buffer`, not a kernel), and one add in
  `rhs`. The grid and pour modules each take a tenth storage binding, the most any module already used.
- `gpu.pour_source = false` turns it off, for comparison.

## CPU backport

The CPU's pour (`run_pours`) places the same way; the port is a per-cell count of particles spawned into full cells,
read by `project.rs` as a source in the divergence right-hand side, divided over the tick's substeps. The CPU has no
hose (ADR 0051), so nothing on it packs this badly today.
