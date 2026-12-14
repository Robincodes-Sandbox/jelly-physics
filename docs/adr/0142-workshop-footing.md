# 0142 Workshop footing and Hose pressure

14 December 2026, #403–406. Extends 0134, 0138 and 0141. These controls are
game choices at the scale of the authored sprite. The particle solver, saved
worlds and materials keep their existing rules.

## A step on loose ground

The opaque soles change shape during a stride. They measure load well enough
for the cohesion rule, but sometimes the raised boot covers no grains and the
other boot is already inside the bank. The hard contact sweep cannot step on
grains. In a replay of a 21.5 pixel rise this left the worker at floor level.

Use seven patches across the stance, from eleven play pixels behind to eleven
ahead. Within each three-sample row, require two grain samples and at least
two backed rows below. Seek a crest up to seven pixels above the soles.
Three packed rows above reach stop motion into that side unless the instep
can still finish a lower step. Use the two highest backed patches, giving
the upper one 65% of the weight and limiting their difference to four pixels.
The uphill boot can lead while the torso clears the bank. Reduce support
height by up to 0.55 pixel as the bearing capacity falls below body weight.

On an active stride, apply traction to the loaded velocity. At rest, apply
it before the incoming impulse. Braking after that impulse while idle
prevented the player yielding to the side of a sand heap and stopped
all 4,191 particles short of the centre of the mask in the depth replay.
Lift costs horizontal travel, at most
1.2 pixels per pixel of travel and 1.8 per tick, and every intermediate
position must clear the solid mask. A stationary player gains no lift.
Keep contact across at most four pixels of downslope while already walking,
two when landing. Let gravity lower the player. Snapping down to follow
individual samples reversed the vertical motion 53 times on a level crossing.
Remove support immediately if the bed disappears. Swimming, upward jumps
and burial exclude the step probe. The matter still sees the animated mask.

## Hose

The pressure slider sets the inlet pressure for the carried material hose
between 1 and 24 kPa, initially 6 kPa. Convert to Pa once at the control.
The existing pressure and density law and its speed and emission ceilings
still apply. The last entry of runner_state, index 22, exposes the setting in Pa.

A single passing grain may brush the hose. Grains backed across the row
beneath them, a solid cell or another body obstruct the outlet. Stop the
flow while obstructed. Gather the flexible section and position both gloves
within the available reach. Keep the final six nozzle pixels at the tip as
space allows. Reverse the same pose for the opposite facing direction.

## Checks

Run `node tools/workshop-motion-check.mjs URL target/footing walk pressure`
on Metal. Inspect motion.json and the frames alongside the series. Omit the
selectors to run the wider Workshop suite. The walk covers fresh pointer
pours, settled soil, sand, gravel, a flat bed, reverse travel, double density,
two impassable banks and a jump from soil. Test vertical variation, reversals,
clearance, progress, grounding, idle drift and displaced grains. Compare water
exit speeds, real obstruction, passing grains, both sleeve poses and advancing
with honey. The entry check moves the slider on desktop, wide and phone layouts.
Native runner tests exercise all three densities, support removal and low roofs.

## CPU backport

The play crate owns the boot and obstruction queries. Feed it per-tick grain,
hard contact and body samples. Supply the same pressure to the existing CPU
hose and carry the swept reach to the viewer. No new GPU pass or readback.
