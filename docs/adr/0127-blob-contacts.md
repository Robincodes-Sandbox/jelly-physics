# 0127. Blob contacts, buoyancy and individual behaviour

Accepted 11 December 2026. Ticket #345.

## Context

The first blob controller swept each actor against terrain independently. Actors could pass through one another,
and the same restitution was used on every surface. A blob could swim away from the bottom, but the sandbox
needed a way to place individuals who would float, sink, hop and respond to other creatures differently.

## Decision

Keep the gameplay collider as a continuous disc. Advance the cast in shared substeps and alternate finite-mass
disc contacts with terrain contacts. A pair exchanges equal and opposite normal and tangential impulses, using
its members' masses and moments of inertia. Use the geometric mean of the two restitution coefficients and
suppress restitution at settling speeds. Terrain supplies the friction, restitution and support normal from the
material at the point of contact. Loose sand and snow provide upward support from the sampled bed, while their
moving loads come from the matter solver. Held grains provide fixed contact surfaces. A blob enclosed by a terrain edit looks for a nearby clear pose.
If it has no room to move, it suspends its motion and mask until the terrain opens.

A grounded hop loads a short crouch, then launches along the support normal and along the tangent in the chosen
direction. Surface restitution moderates launch and impact; contact normals also drive visible compression.
The stretched silhouette approximates the shape during impact and the continuous disc defines its gameplay contact.

The size setting scales the disc, mass and the heat exchange surface together. Four profiles vary density,
restitution, hop height, hop period and social steering. Nearby grounded blobs can approach or back away
according to their profile. Pressure passes through the finite-mass coupling, with gravity acting on each
blob according to its motion. A deeply immersed blob can paddle and a grounded wet blob can push off the bed.
Separate immersion thresholds let an exposed blob rest without constantly restarting its stroke.

Blob options are on desktop and in the phone Tune button. Colours draw from a replayable palette sequence,
and the recording stores the selected size and colour flag for each placement. Earlier placement events still
use the original entry point.

## Verification

The native entity tests cover swept separation, momentum, supported pair impacts, different surface restitution,
terrain cover, and opposite social steering. The WebGPU check exercises an unequal-size landing, steel against
snow, a loose sand pour and solid cover, passive flotation and swimming, and the desktop and phone controls.
