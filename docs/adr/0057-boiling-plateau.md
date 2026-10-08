# 0057 Boiling as a plateau of the liquid's own curve, and vapour that rises through it

Status: accepted, 2026-10-08, on branch `reactions`. GPU path (ADR 0035). Amends ADR 0052.

## Context

Water boiled only at an open surface (ADR 0052). Below the surface nothing stopped it heating as a liquid: beside the
lava in `demo/lava-pool-cools` it reached 193 C. ADR 0056 proposed a face law, the boiling curve applied where a
liquid meets a hot surface. Robin, 2026-10-08, rejected that shape: heat should move by conduction whatever is
there, and what a material does as it warms should come from its own properties, not from what is beside it.

## Decision

- **A second plateau.** A liquid with a boiling point has one on its temperature curve, as wide as its latent heat of
  vaporising, the same as melting has (ADR 0048). Past the boiling point its heat goes into vapour it holds, and its
  temperature stays at the boiling point. `temp` in `heat.wgsl` and `Material::temperature_at` agree.
- **Vapour rises.** Each cell sums the heat its liquids hold as vapour (cell word 7). A share of it, the bubble
  rise speed times the tick over the pixel, goes to the cell above each tick (`[heat] bubble_rise_m_s`, 0.25 m/s,
  Harmathy 1960). There it condenses into cooler matter, raising its temperature, or joins the vapour held there.
  At an open surface the particle's held vapour leaves to the air as before (ADR 0052), now from the enthalpy past
  the boiling point rather than from a temperature above it. Whole heat units, the same count on both sides.

Nothing names a material or looks at a neighbour's kind. Oil, crude and tar get the same.

Tried and dropped: lightening a parcel by the vapour's volume so that it rises. A pool that is all at 100 C is all
equally light, so nothing moves (`air/boil-down` boiled 0.02 kg against 0.1). Vapour slips through the liquid; the
liquid doesn't carry it.

## Measured

- `demo/lava-pool`: hottest liquid water 42.6 C at real c, as before; there the face is the bottleneck.
- `demo/lava-pool-cools`: hottest liquid water 100 C (was 193 C); the water's end, 21.73 C, is now inside its band (21.7 to 22.2).
- `air/boil-down`, `air/pool-fire`: pass as before.
- Every case on the GPU: the same set WRONG before and after (HEAD built in a worktree, compared).
- `jp budget water`: OK, 4.76 ms of 10.

## Not done

- The lava still loses heat at a third of the rate it should: the skin (ADR 0056) is the next step. It too comes from
  the two materials' properties alone (their effusivities), not from their kinds.
- The boiling point doesn't rise with depth (102.6 C at 1.1 m).

## CPU backport

None: the CPU path has no heat (ADR 0035). Once it does, the plateau is one line in the curve and the rise a stencil
on the cell sums; row in `docs/backport.md`.
