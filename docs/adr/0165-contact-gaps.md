# 0165 · Close small gaps in the foreground at contacts

16 December 2026 · #464, #479

The original 54 motion flags split into 24 enclosed, 11 translucent,
10 open and 9 detached. After 0164 there were 25 enclosed among 53.
Count one dominant category per case from all samples and retain the
underlying four counts. Keep all motion and inspector tests unchanged.

## Observation

In the sand pour a curved blob rests against rock. The side columns
project grains onto its surface. They stop at the boundary of the
sprite, leaving a thin strip of background between the projected sand
and the floor. The same discontinuity occurs below the chamber and
between moving boots. An enclosed sample alone cannot distinguish a
break in optical coverage from a real hollow.

## Decision

Close only short gaps bounded vertically and horizontally by the
completed material picture. Require local material to supply colour
and a contact or projected edge. Unless the gap rests
on rock or meets a projected edge, require two directions to supply
the same material. A single bank can face a dry sprite across a narrow
inlet. Never copy the actor or wall texture.
Reject conflicting source materials and large hollows. Keep existing
material colours, actual particles, collision masks and simulation
untouched. Save the input image in the spent section buffer so that
new colour cannot recursively extend a bank or race a neighbouring
invocation. Single-flat material view only.

The HIGH exit at sample 8 has 277 transparent pixels below the boot,
all empty in the recorded particle state. Check that the trough and
the previous bean hollow remain open. Compare matched pours and
recount the whole matrix at both densities. Ignore timing during
inspection.

## Limits and checks

Use a maximum height of four play pixels and a maximum width of
twelve. This covers the narrow strip under the curved silhouette
without spanning a whole character. Read through at most three play
pixels of shaded bank to find a colour. Never cross another blank
or solid pixel. Native density ranges from one to three. A snapshot
and a fill dispatch share the existing section allocation.

At LOW tick 147 both draws test the same 20 supported pixels. Enclosed
misses fall from 14 to zero. Requiring two material directions in
free air takes dry-bank false fills from ten in the prototype to zero.
At HIGH the wider floor slit persists at sample 26. See the paired
images in the W3 receipt. The test harness disables both contact
dispatches for one extra draw without advancing simulation time.

## CPU backport

The CPU path has no matching foreground projection.
