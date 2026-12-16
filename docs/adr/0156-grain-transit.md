# 0156 · Dry grain passage at speed

16 December 2026 · TEST-W3 · #467

The grid in 0155 gives a centreline. For each frame take the largest
axis-aligned square that can move in four directions from that same
upstream column to its reflection. Keep the square inside the vertical
extent of the incoming pulse. Count every hard pressure cell and every
pixel stop in it as blocked. A shared half-section remains open. Report
the smallest such width during the run in play and native pixels.
The width is a clearance bound. A horizontal pulse hitting a step is
not a steady discharge through a hopper.

Keep the pressure solve, launch speed, gravity, mass and scoring time
fixed. Compare dry non-cohesive grains to the raised controls at 50%
when clearance is at least four play pixels. Report powders separately
where the catalogue gives them cohesion. Keep the previous W3 scores.

Probe the relative contributions of wall contact, internal yield, jam
and body load first. The packed-bed friction law assumes sustained
contacts. A fast stream can instead have intermittent contacts with a
surface and can lose speed before it reaches a gap. Any change must
preserve resting beds, wet grains, pressure and material identity. Test
the travelling pulse, the pile and the player on the same build. Do not
apply a driving force, change sources or count grains still upstream.

## Decision

Release only a fast, laterally driven dry stream. At entry, require
half the reference density times the excess horizontal speed squared
(vx² − vy²) to exceed the configured jamming stress. Using reference
density gives powders and heavy grains the same entry speed. Remember
transit through a deflection until speed squared falls below g times
one grain radius. The horizontal component must still clear that same
scale to change yield. A speed-only trial let collapsing beds spread
too far and opened holes after excavation.

Exclude bonded grains, rigid aggregates, roots, water-loaded grains,
submerged and mixed cells. Gather the largest qualifying incident
speed squared in the jam plane before support replaces it. In the
column pass take the larger of this and the mean squared lateral face
speeds, subtract cohesion divided by bulk density. For positive
residual u² above gR/2, scale friction and cohesion by gR/(2u²), the
fraction of a radius fallen in one radius of travel. Both cell and
corner stresses read the adjusted fixed-point sums. This is a contact
approximation. It adds no driving impulse.

For a free grain the stored compression ln J is nonpositive. Use the
opposite sign in transit (+0 becomes −0). Read −abs(word) for the
physical ln J and preserve the sign flag when compacting. Existing
zero and negative compression values remain readable. The aggregate
offset uses a different layout and never participates. The GPU setup
snapshot retains the flag. A CPU export retains only compression.

## CPU backport

The reference solver stays frozen. A port needs a separate per-grain
transit state and the same dry-cell gates before the stress sweeps.
