# 0149 A connected front section over gelatin

16 December 2026 · FIX-W1 · #455. Implements [the design decision](../design/close-plane.md).
Replaces HalfTall's discrete openings on the one-plane GPU path. Keeps the
fixed-domain projection and measured mesh motion of ADR 0148.

## Geometry and pressure

The slit between viewer and chamber shares its state with the rear slit.
Their combined cross-section A is 0.5 inside the silhouette and 1 elsewhere.
The second plane of the cell mask holds the owning mesh side. The full-depth
terrain plane takes priority. Every pressure cell still holds a single fluid
state. Rest volume is 4A particles. The occupancy correction uses the volume
error in full-cell units. It moves samples without adding kinetic energy.

Two particles per cell are sparse. A flooded sand and water fixture left
6 to 13 isolated empty bins among 400 interior cells. Treating every one
as an atmospheric surface created persistent currents. Where all eight
neighbours contain samples and all four face weights are positive, keep
that isolated cell in the pressure domain. Its actual particle count remains
zero and displacement still fills the volume deficit. Neither liquid
velocity nor pressure is clamped.

The normal volume flux at a face is min(A_left, A_right) times velocity.
The fine pressure operator uses that same coefficient on its diagonal
and shared off-diagonal. Apply the usual pressure gradient once. A cell
shared by two sides of one mesh has no interior shoulder. No extra solve,
particle handoff or per-body velocity field is involved.

Projection alone translated the honey fixture by 0.65 play pixels under
the standard jet. It let a fast sheet pass the shoulder without transferring
its incident momentum. Account for the intercepted half of the swept volume
once before projection. The face control volume extends halfway into each
adjoining cell, so its depth is 0.75. Limit the sweep to that volume per
substep. Apply the opposite impulse and moment to the owner. The expansion
uses the same mixing approximation for the wake. Relative normal kinetic
energy is lost to mixing. Tangential velocity stays free. The usual pressure
load acts only on the blocked area. No distance band around the chamber.

## Appearance and limits

Use immutable liquid splats and the box density in play units. Normalize
by available depth, filter across the silhouette boundary and use a local
fall velocity for fine falling strands. Read the material's extinction
and colour ramp. The stream ends where its samples end. A fully opaque
bath can hide the whole face. Where no film has arrived yet, transparent
liquid on both sides at least 16 play pixels above the sample supplies a
deep optical path. This also covers chambers in held matter. Grains retain their separate burial pass.
Clearing the viewer drops both the flow and placement masks immediately.

Optical cheat for trapped air: interpolate the bank light only when the
same liquid is also above and below, with no grain or barrier in the way.
A few highlights show bubbles. Bound the search to 96 play pixels across
and 64 vertically in either direction. The air volume remains physically
empty. Open channels, large caves and dry shelves stay visible.

A vertical search inside the row sweep scaled poorly on wide wakes. HIGH
open-tank frames took about 15 ms after draining. Let each column mark
its supported gaps in spare bits of the edge field during the preceding
pass. The row then checks one word per pixel. The repeat measured 5.7 ms
median across the open-tank run.

Run `node tools/close-plane-check.mjs http://127.0.0.1:8796/ target/front`.
The recorded reference advances one empty frame after reset because the
old placement mask survived until the following frame. Both pocket fixtures
must contain the same integer inventory. Use the existing chamber-flow
replay to check the fast jet separately.

## CPU backport

The frozen reference retains its current masks. A port needs a cell-owner
plane, the same open areas in divergence and the pressure stencil, a single
shoulder impulse per face, and the projected occupancy target. Match the
per-tick ledger and measured profiles before changing the reference.
