# 0143 Workshop patrols, supports and water

14 December 2026, #407–410. Extends 0132, 0134, 0138 and 0142.

## Making room for a support

A new fixed body used to close its pixels before the liquid could leave. A 168 by
10 deck removed 1,680 particles from 24,800. Register the actual newly stamped
pixels for the same one-off displacement used by painted walls. Include pending
placements. Ordinary motion keeps the local moving-face sweep. The existing
route search still needs an open destination.

A pivot can hide volume even when the count is right. The centre hinge replay
packed 578 water particles into a pressure cell that normally holds four. Use
the closed pressure face at a filled rectangular support. Hollow vessels still
need the exact pixel face to retain their contents. Predict rotation about the
joint with zero translation and inertia I + m r². The rigid solver owns
gravity torque. Do not replay free-body gravity or old velocity corrections at
the passive anchor. Powered joints keep their drive prediction. Each readback retains its submitted lever so torque can be returned
about the centre even after the body has moved.

## The picture

A fixed wall could get a liquid flag from the density filter. This coloured
wall pixels and projected light stripes into the pool. Keep fixed pixels out of
the single-slice optical samples. Carry depth through immersed rims, restarting
at a dry face. Check the pool on both faces of a deck when a ring cuts the
horizontal sightline. A short sample along connected wood handles the corner.
Seal the one-pixel pressure margin below a submerged support. These are view
operations and leave the particle inventory unchanged.

## Patrols and Hose

Walker and Drone use one small colour raster each. Transparent pixels are open
in the swept contact query and the stamped mask. The same query that supports
the player supplies hard contacts, loose grains, water and lava. Subdivide travel
to a pixel and reject an animation frame that would put a foot or rotor into
a wall. Both take pressure impulses and direct contacts. The drone loses lift
under water. A short grace period, retreat after contact, four health points
per bump and a limit of twelve robots are game choices. Compact Workshop
layouts omit the second drone. Optional BOT1 records follow the existing WKS1
section. Runtime body IDs are allocated afresh on restore.

The upper limit on the material hose is 120 kPa. Default pressure stays at
6 kPa. The fivefold increase applies to pressure. For water the outlet speed
grows by the square root of five. The same admission, depth and collision
rules apply throughout the range.

## Verification

Run the Metal browser checks serially. Use `node tools/overlap-check.mjs URL`
for displacement, energy, local packing, surface height and wall pixels. The
offset pivot needs time to swing and reach buoyant equilibrium. Set FRAMES to
a path prefix for photographs. Use `node tools/robot-check.mjs URL target/patrol`
for mask contact, knockback, pursuit, defeat, saves and density. Then run
`tools/check-depth.sh URL target/depth` and the Workshop entry and motion checks.
The chamber replay drains each submission before advancing the contact sample.

## CPU backport

The shared robot motion and pins compile natively. The CPU viewer would need
a terrain query, puppet integration, direct contact routing, setup records and
controls. Transfer new support displacement to its edit path, account for the
hinge in face velocities and carry the same optical paths through the CPU
renderer. The playable Workshop remains on WebGPU.
