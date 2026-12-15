# 0148 One boundary velocity for gelatin

15 December 2026, #450. Supersedes the chamber pressure guard in 0141 and 0147.

## Evidence and decision before implementation

The 5e61e2f HIGH horizontal inlet replay leaves an 18.88 play px difference
between the ends at frame 380. Mean signed flow across the centre is
0.052 m/s then and 0.394 at 450 after erasing the middle and left cubes.
The earlier drop test missed sustained lateral flow. Removing the regional
guard alone also leaves energetic oscillation. Test the two causes separately.

A chamber has one moving mesh. Its four raster owners distribute force to
the mesh. Each owner currently gets its own predicted fall, spin and pressure
response even when the supported mesh stays still. Prescribe the actual
boundary motion in the fluid solve. At rest set normal speed to zero and
leave tangential velocity free. Return pressure loads to the mesh once.
Remove all regional changes to particle speed, spin and pressure allowance.
Keep depth passages open so a shallow pool can communicate in front and
behind the solid. Check for energy injected by changes of raster ownership
or overlap displacement at the source. Do not level a rendered line.

## Solid–fluid inventory at 5e61e2f

Paths below are relative to crates/, shader names to gpu/src/shaders/.
The reason for each intervention is included to distinguish contact, solver
conditioning, and workarounds for delayed response.

* materials/src/flatworld.rs, gpu/src/live/bodies.rs and ground.rs map pixels
  to pressure cells. Full-depth walls seal. The runner and chamber expose
  connected half-depth passages (4×6 solid per 6×8 for gelatin, transposed
  for the runner). The seam crosses shallow water to avoid a false dam
  (0139, 0141). Fixed half-cell occupancy closes leaks (0145). The immersion
  and cover shaders fill visual slits only.
* webgpu/src/gelatin.rs stamps four load receivers, each with a quarter of
  the mass. Wet-contact history, passage checks, pose hysteresis, entrained
  mass, drag, speed limits and delayed impulse handling stabilise the CPU
  membrane against delayed wet loads. They affect water through the pose.
  Moving stamp bounds wake sleeping material to avoid stale terrain.
* gpu/src/live/bodies.rs bounds supplied face motion and quarters each
  side's inverse mass and inertia to approximate a sealed fill. couple.wgsl
  replays outstanding rigid impulses except on pivots and chamber sides.
  fall predicts side support from the last reaction, limited to eight g
  and fading into gravity over four gravity steps of speed. Pressure
  mobility and kick update each side separately within each tick, with a
  rim limit to avoid outrunning the grid. These were intended to stabilise
  delayed two-way coupling. They create motion without a change of pose.
* bodies.wgsl writes the normal speed on solid faces for impermeability
  and integrates pressure and torque with the half-cell hydrostatic head
  for buoyancy. push searches for an open cell on stamp overlap and resets
  velocity and affine motion to prevent trapped or tunneled particles.
  g2p.wgsl sweeps through the pixel mask, stops the blocked component and
  slides along an open axis. These are direct contact paths.
* grid.wgsl, tiles.wgsl, mg.wgsl and update.wgsl exclude solid and sleeping
  cells, impose boundary flux in divergence and omit gradients across
  solid faces. The tiny diagonal anchor fixes the pressure reference in
  enclosed pockets. Ordinary overfill projection repairs volume drift.
  These are common wall rules. No additional pressure source is required.
* gpu/src/live/tick.rs and g2p.wgsl enable a tank-wide kinetic head ceiling
  for any body or offered inlet, allowing fall height, drive, incident
  speed and a cell per base substep. Intended for trapped samples under
  moving masks and pressed inlets. A resting chamber should never enable it.
  Global finite checks, adaptive travel limits and inlet capacity protect
  every scene against invalid steps and overfilling.
* g2p.wgsl and chamber uniforms from webgpu/src/gelatin.rs apply the 0141
  and 0147 guard within four side lengths. Cap gained speed to 0.2–0.6
  gravity steps above free fall, drive or drift to contain pressure pulses.
  Weight by contact, excess impulse and a 150 ms changed-mask flag to catch
  delayed shocks. Brake rising motion to prevent a second crest. Fade
  12/s velocity and 24/s affine loss over one to three side lengths to
  suppress recirculating eddies, relaxed for fast chambers and exempting
  driven flow, grains and pore water from this drag. Overlapping footprints
  cover most of this tank. Remove the entire path.
* flatworld.wgsl spreads energy of pressurised waves and decays the tail
  (0138, 0141). A two-block body exclusion protects carried flow. It
  currently sees stationary bodies too. Ordinary wave physics should apply
  equally near a stationary boundary. sleep.wgsl quiet-region damping,
  freezing and wake prevent perpetual subpixel churn. They can freeze a
  pre-existing head difference.
* Friction, lock, pore and mixture passes transfer bed load, limit granular
  slip and apply pore resistance to wet grains. Viscosity, visc_wall and
  bodyvisc exchange shear with walls and bodies for viscous media. These
  are material contact laws. Keep the prescribed velocity consistent in
  viscosity as well as pressure. Explicit tools, jets and erasure supply
  impulses, add or remove matter only on user action.

## Acceptance

Replay the same horizontal jet and removals on live, local base and local
candidate at HIGH and LOW. Record every tenth tick, including the initial
impact and the open-water comparison. Compare full profiles, band counts,
mean and peak speed, centre transport and spray. A jet, a wall and a
returning wave have different velocities. Check for persistence of a head
difference, local arrest or renewed acceleration after forcing ends.
Keep the deep drop, mixed sand, passage and ordinary wall checks.

## Implementation and follow-up

Set both inverse mobilities of each chamber receiver to zero. If its stamp
is unchanged, supply zero translation and spin. Otherwise supply the mesh
velocity. Skip gravity prediction on the four receivers. Pressure and torque
still accumulate for the mesh, which owns integration. A sample actually
covered by a moving stamp keeps its separating and tangent velocities.
The wave exclusion now checks for moving normal faces. Only a moving rim
or an inlet can request the existing global emergency head limit.

The replay initially used 45 m/s as a diagnostic maximum everywhere.
After erasing every chamber, a second maximum-pressure jet produced
brief peaks of 45.77 and 48.45 m/s. Keeping a four-cell CFL after
release still gave a peak of 52.05 m/s. Retain the shipped timestep.
Keep 45 m/s for the entire chamber run. For the separate open-water
jet, record excursions and check the actual ADR 0051 viewer limits.
This control contains no chamber code paths and measures a different
impact. The pressure and proximity changes stop at the boundary.

The lateral jet check measures flow before the first erase. Its HOLD mode
omits erasure and subsequent jets, giving the pool time to rest. The
previous test released water from above the cubes. It missed a persistent
head across the narrow submerged passages after a horizontal jet.

## CPU backport

The fallback has no chamber coupling. A future implementation should
prescribe the stamped normal velocity and integrate pressure loads on the
shared mesh.

## Applying a change of footprint once

A dry cover exposed a second feedback path. One of six sand drops lost
20 grains. Replacing the contact slip rule or changing grain friction
still gave roughly a pixel of motion per tick. Holding the grid faces at
the new pose reduced that to 0.20 px. The depth passages are fixed to
world coordinates. Advancing them at each edge's velocity also pushes
on the inside of the lattice, even though the raster has already moved.
That pressure comes back as another impulse to the mesh.

Split the moving contact from the fixed-domain solve. Use the supplied
edge motion when a swept pixel actually covers a sample. Project through
the resulting stationary domain for the rest of that tick, including the
depth passages. Still integrate the pressure on the boundary. This gives
one displacement for each change of pose and zero for a resting surface.
