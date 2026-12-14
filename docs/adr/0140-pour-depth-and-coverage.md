# 0140 Pouring through a 2D slice

14 December 2026, #391–395. The tap used to add a whole visible pixel of lasting volume for
every particle it showed. A short stream filled a narrow tank almost immediately. Simply
reducing the emission rate would thin the stream and weaken the first impact.

## Open depth boundary

In a single sandbox with Flatland enabled, keep the 2D solve, nozzle mass, velocity and
pressure impulse. Treat the front and back as a shared open boundary for new pointer pours.
The game projects a greater effective width for a mobile liquid than a viscous liquid or a
frictional pile. The design targets are two slice widths, one and a half, and four thirds.
They give maximum outward shares of 1/2, 1/3 and 1/4 respectively. These are game geometry
choices. They do not measure the viscosity of a particular real fluid.

Choose one candidate per group of two, three or four successive offers. Vary its position by
a deterministic group seed so a narrow stream cannot keep selecting one side. On admission
the shader clears the transport marker and stores the material, contact time and age in a
word per slot beside the existing live counts. A rejected offer contributes nothing. Paint,
initial beds, body contents, scripted calibration rows, placed shapes and carried pairs
receive no route. The separate stacked flats retain their own transfer rule.

After the pressure, collision and thermal steps, require at least half occupancy in the cell
with support below and a neighbouring occupied cell, or direct contact with a solid below.
Require low vertical speed for roughly 1/12 to 1/6 second. A lateral sheet can still spread.
Use a squared speed limit of 1.44 m²/s² at 15 mm per play pixel, scale it with world length
under gravity and weight the horizontal term by 1/8. Stagger the contact requirement by
particle seed to avoid a whole row vanishing together. Loss of support resets contact.
The route expires after roughly four seconds, or on changing form, taking up pore water,
salt or a pending exchange. Pre-wetted grains are excluded on admission.

An exit removes one whole particle, including its momentum and enthalpy, using the existing
leaver compaction. A survivor carries its route to its new slot. Ordinary exits and erasures
take precedence. A per-material cumulative counter travels back with the existing stats copy.
For a closed, non-reacting test, accepted mass equals mass still in the slice plus the count
through each depth exit times that material's particle mass. There is no return flux or
simulated off-screen reservoir. A save represents what remains in the slice. Reset and load
clear the counts and the routes so existing material cannot drain on reload.

## Surface and silhouette

Read actual bank colour outside the visible silhouette. A dry object above the surface adds
no optical path. Check contact before connecting banks, allow room for a full large gelatin
chamber, and keep the locator in world coordinates. A final bounded row pass runs only when
the controlled stamp is present. It reconciles pockets between limbs with the exterior opaque
pool or a deep grain bed without modifying any simulation pixels. Other objects and fixed
ground stop the pass. It reads lit colours from the same row and only occupancy from rows
above. Hide the overhead health strip when the head is covered. The HUD still shows health.

Treat a slit inside a dense bed separately from an open cavity. A dry pixel between
grains needs nearby flanks with support above and below on each side. Read the completed
grain mask after ordinary pore shading and never extend that mask from a slit repair. A splash requires a short span
and pool water below it to close a dimple. Fixed ground interrupts the search, and an
overhang alone cannot raise a liquid bank by one pixel.

## Replay

Run `tools/check-depth.sh URL target/depth-visual 2` for two serial passes. Each directory
has the full WebGPU and Workshop composite, a copy with unexpected pixels in pink, an HTML
index, measured counts, image hashes and per-scene logs. A failed check stops the run.
Compare stable repeated draws of a frozen scene exactly. Across runs check physical and
visual invariants, since live GPU slot order can vary. Include dry and excavated controls,
a sealed box, a dimple and separated splashes, moving wet and dry piles, the sunlit view,
the opaque locator at two densities and both chamber sizes.

The paired tanks compare the same pointer input with routing disabled and enabled. Check
early particle count and speed, outflow during the pour, final material balance, settled
height at the 95th percentile, a second late reading and reset. The native
`gpu_flatland` test interleaves water and honey above an existing bed and verifies both
inventories separately. The previous impact and flow tests still exercise ordinary placed
material. A comparison strip is in `viewer/workshop/#inflow`.

## CPU backport

Leave the CPU reference unchanged. For a port, share admission grouping and contact criteria
with the GPU, add a matching route alongside loose particles, move it on compaction, and
accumulate the same material counters. Implement foreground sampling after ordinary liquid
and grain shading, including the single-owner silhouette rows. Reuse the tank and image
fixtures against the CPU surface.
