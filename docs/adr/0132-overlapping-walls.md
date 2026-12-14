# 0132 Water at overlapping walls and resting gelatin

Accepted 14 December 2026. Pixel-game-4 #366 and #367.

## Reproduction

In Platforms, a concrete ring crosses two wooden shelves and a Medium honey cube. There were two ways for the water level to fall. Wall runs enqueued erases and the ground replacement removed any remaining particles underneath. In a separate test with the count held constant, up to 743 water particles accumulated in one four-particle pressure cell at the edge of a deforming mask.

## Decision

The sandbox solid brush and vessel stamps remember which pixels close during one edit batch. The host labels completely free pressure cells connected to the top, then floods through the new wall from these outlets. A patch entirely inside a closed vessel uses local outlets. A second search spreads each outlet's load over connected cells, visiting at most 128 cells per source. This avoids pressurising a new sealed cavity simply by drawing its rim.

The routes temporarily occupy the classification buffer. One dispatch before the first substep moves covered particles and clears their old affine gradients. Classification overwrites the entire buffer before the pressure solve. Pausing defers the work. Queued matter follows the same routes before candidate admission. A negative shape mark preserves its temperature and keeps the displacement out of the inlet source. The solver still removes matter at open boundaries, on an erase, or on raw ground replacement. A completely filled pocket with no reachable open pressure cell has no displacement route and keeps the replacement rule (#368).

Filled gelatin sides exclude the exposed pixels of a body cell where pressure cannot act. A hollow rigid shell keeps pixel-level ejection on its incoming side, which is essential to retaining water in moving vessels. The contact sweep refines an embedded sample's exit six times, reducing the correction quantum from half a pixel to 1/128 pixel for shallow overlap.

A side gets its actual velocity from the constrained membrane. Applying delayed impulses to it independently would replay a load already balanced by the other walls. Near rest the pressure solve uses the previous tick's opposing load as a support estimate, including torque, divided across the current substeps. The prediction is bounded at eight gravities of rim acceleration and fades out over four ticks of free fall speed. Changes of slot invalidate history. Pressure can still accelerate each side independently and the owner receives the measured loads.

## Checks

Run `node tools/overlap-check.mjs URL` in Chromium on Metal. It counts water, cell occupancy, speed, fractures and motion of the centre and all eight rim controls. Five cases cover two rings, the screenshot, dry contact, seven rings plus extra platforms and same-tick placement. The first test lost 2,884 of 60,940 particles on 86a114b7. The screenshot case lost 870 of 51,766 and reached 1.84 m/s at the 99th percentile after 505 ticks. The dry rim kept moving by 0.68 px per tick.

On the M5 the two-ring and seven-ring samples both held 60,940 particles with no ruptures. The screenshot held all 51,766 at 505 ticks. The densest cell held 32, the 99th percentile was 0.083 m/s, and the largest rim change over the last 120 ticks was 0.039 px. Dry rim travel peaked at 0.010 px over the same window.

Also run `gpu_ground`, `gpu_bodies`, `gpu_picture`, the native gelatin tests, `tools/gelatin-check.mjs`, `tools/live-stress-check.mjs` and the crowded and jet checks in `tools/mixed-check.mjs`.

## CPU backport

The refined sweep is shared in jp-play. A CPU sandbox port would record covered particles before filling fixed terrain and route those plus pending placements on the same two-pixel grid. It would need the side force history at the projection boundary. The reference solver keeps its existing ground edits.
