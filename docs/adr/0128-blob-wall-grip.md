# 0128. Moving blob surfaces and covered poses

Accepted 11 December 2026. Tickets #346 and #347.

A blob is represented to the matter by a moving body mask. A thick liquid already uses that mask's velocity in
the same no-slip viscosity rows as a wall. The granular solver used moving wall faces only when the global body
friction setting was enabled, so a blob could push grains with pressure and still miss the shear reaction.

Finite-mobility puppets now request moving wall faces in the granular friction solve. Each requested body applies
the existing Coulomb and cohesion bounds from the contacted grains, with their equal and opposite forces passed
back through the body force buffer. Other bodies can still opt in through the global setting. The granular
dispatches with body faces run only when the box has grains and at least one body in this mode. Viscous and
granular particles stay in the matter solver as they contact, move with, and shed from the skin.

A fixed edit across a blob's centre pins the actor to that pose and hides its mask until the opening is cleared.
The sweep has one positional correction budget per actor for the tick, based on its travel plus a one-pixel
contact allowance. Sampled loose grains only support the lower part of the disc at an exposed edge of the bed.
A delayed particle copy within the disc cannot be projected out as if it were fixed terrain. Matter pressure can
still push a covered blob. The proxy's outflow check uses the mask's centre of mass, which can remain inside the
world when the raster origin crosses the lower edge. Reset removes the mask of an enclosed actor as well.

Each tick shares a bounded cache of terrain queries across actors and repeats pair-related terrain work only for
the discs that contacted. Colliders sweep at half a pixel of individual travel, and the relative pair travel stays
below the smallest radius. A motion-only change updates the moving boundary velocity without rebuilding its
raster. The stamp tracks the mask revision as well as the pose so an in-place change in squash reaches the solver.

The same fixed timestep, materials and contact law can serve another moving character that publishes finite
mobility. A different collider shape can publish a mask and use the same material coupling. Native tests check
cover, proxy lifetime and shear with per-body grip versus the global setting. The WebGPU test checks real material
near a moving blob, loose and fixed cover, reset, and host time with a full cast.
