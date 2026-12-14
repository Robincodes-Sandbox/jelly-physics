# 0135 Background pins and driven arms

Accepted 14 December 2026. Pixel-game-4 #375–#377.

## What holds a beam up

New platforms start loose. A pin identifies a point in the body mask and its location in the world. Each independently moving piece can have one background mount. Choosing another pin replaces it. Fixed locks rotation too. Pivot and Motor permit rotation about the selected point. The five wooden ledges in Platforms carry explicit removable centre pins. A disconnected fixed drawing can be lifted into a rigid mask by selecting it with a joint or Unpin. The flood stops at the boundary and refuses masks beyond the edit limit.

A fixed pin switches the rigid body to fixed and stamps ground contact into the pressure grid. Its mass loads the background. A weld with a mobile fluid boundary gave the water a fictitious moving wall. In the loaded Platforms case that left the 99th percentile water speed at 6.36 m/s after 505 ticks. The fixed boundary brought it to 0.081. The stamp is refreshed at placement, so another edit in the same paused frame sees the occupied pixels.

The eraser cuts the mask in its own frame. The normal split returns each component's local offset. Only the surviving component containing the pin gets the mount. Removing the chosen pixel releases the entire joint. Snapshot section WKS1 refers to owners by their order among rigid records. Old setups omit it. Validate mounts, count, ownership, range and sprite values before changing the world.

## Motors

A revolute joint keeps the axle in place. The drive requests a change of angular velocity using inertia about that point, limited by weight times radius and the power setting. Direction, strength and speed can be changed in flight. Gravity, contact and delayed matter forces act through the rigid solver. A delayed push on a mounted piece enters as force and torque without the free-body position correction.

The load meter shows the fraction of available torque used. Heating grows with squared load and peaks at stall. Cooling is proportional to temperature rise. A burnt motor stops supplying torque. The axle can still swing. These are play parameters. The UI reports load, heat and torque from the physical step.

Hammer and Catapult create mixed wood and steel masks. The cup carries actual matter. Launch asks the motor for a short stroke, brakes, then returns to the loading position. The contents keep their momentum. Large contact impulses or sustained obstruction during the stroke can fracture the arm near its hub. The wood cut uses the normal damage and debris path. The surviving hub becomes a free pivot.

## Checks

`node tools/workshop-check.mjs URL pin hammer load block scoop break save` tests pin ownership and release, speed under sand, thermal cutoff, gravel leaving the cup, a blocked arm breaking and motor state after reload. Run `tools/overlap-check.mjs` with the same URL for crowding, jitter, pressure and retained water.

## CPU backport

The joint, drive, body type and split rules are shared in jp-bodies. Use the same mask creation and edit calls in the CPU shell. Represent locked pixels as static in its matter boundary and omit their weight from the loose bed. Feed peak contact impulses to the same arm damage rule and expose the mount controls.
