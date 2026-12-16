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

## CPU backport

The reference solver stays frozen. Record any kinetic contact rule and
its domain below before considering a port.
