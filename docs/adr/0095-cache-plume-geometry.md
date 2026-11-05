# 0095 Cache plume geometry at the fixed tick boundary

2026-11-04, steam-detail, #154; reduces the scan cost of caloric/transport changes.
The inherited air-resolution budget overrun remains owned by #124; no allocation is widened.

The lava budget measured air0.74ms versus0.15 allocated (BUSY). The hot-run width was scanned in every scalar
advection substep and again in every radiating cell. The radiation scan also read neighbour gas while combustion
was updating it in that same dispatch, so its effective depth depended on workgroup order.

Compute hot_width in project, while gas q is immutable, for the tick's scalar transport. Burning then writes its
local gas/heat only; a plume dispatch snapshots the immutable post-burn field, followed by a local radiate/guard
dispatch. The first one-snapshot prototype changed pool height0.405 ->0.564m, so retaining pre-transport geometry
through radiation was rejected. The final split respects the phase at which each law reads its state and eliminates
the old order-dependent neighbour read. This is operator splitting at the existing fixed1/60s tick, not a new rate.
The existing scalar buffer's curl row is no longer read after force, so both snapshots reuse it; blocked cells get
the same positive minimum depth. No new buffer or loop ceiling. Two extra dispatches/tick are paid by removing
repeated per-substep scans, in the same commit; profile final cost rather than assume the first cache's reading.
Velocity sums formerly returned by hot_run were unused by the accepted sqrt(g d) entrainment law and are removed.

In the view, invisible soot and zero steam cannot change the image, so clear pixels return before the new caloric
inverse. This is exactly the existing opacity contract, not a changed threshold.

Re-run the budget and all requested fire cases; changed series are recorded, not fitted by moving appearance bands.
CPU oracle unchanged. This geometry cache does not supply the missing caloric depth state of #167.

Final lava reading: total4.54ms, air0.47/0.15ms, heat0.18/0.12ms, view0.31/0.27ms, BUSY(load11.4,GPU83%).
The scan saving0.74 ->0.47ms is measured under differing busy loads, not a quiet performance verdict; #124 still
owns the inherited cell1 budget debt. No allocation changed.
