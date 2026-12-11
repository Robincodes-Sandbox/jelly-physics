# ADR 0126 · Blob interaction with matter

Status: implemented for pixel-game-4#344 on the rendering line, 11 Dec 2026. Extends ADR 0125.

## Forces and contact

The blob's puppet publishes finite mass and rotational inertia to the existing pressure projection (ADR 0042).
Motion is still owned by the entity. The stamp's mass is the mass of a disk in the solver's one-pixel-thick slice,
using the same depth as the displaced fluid. Inertia is `m r² / 2`. The projection can move the body and matter
together during each GPU substep. The game step consumes each completed force and torque sample once, before
publishing the next pose. The same coupling applies to water, thick liquids and grains. The existing speed and
sweep limits bound extreme inputs. Figure and plant puppets use their existing coupling.

Terrain contact combines the gel's coefficient with the contacted material's coefficient by geometric mean.
An oblique contact applies a normal restitution impulse, a Coulomb-limited tangential impulse and its torque.
Compression follows the impact normal and recovers on a half-life. The area-preserving silhouette is also the
surface seen by the matter solver. Terrain collision uses a conservative swept circle, so compression does
not let the blob tunnel through narrow walls.

## Behaviour and heat

- A bounded ring of occupancy samples estimates the wetted share. With enough liquid to paddle, the blob thrusts
  toward the surface and tries diagonal or sideways routes under an obstruction. It can push off solid support
  when pressure pins it to the bed. Thrust is limited and the
  pressure and viscous solve continue to govern motion. On terrain it hops away from a strong shove and tries to
  leave hot contact sooner. These are game choices in `data/entities.toml`.
- The skin is a thin thermal node. It exchanges heat through the existing object/environment pass (ADR 0096) and
  can ignite from hot matter or direct Spark and Fire tools. Immersion cuts off the flame, and cool matter
  removes heat through the same exchange. Skin fuel is finite, and spending it chars the surface. A coated blob
  can still move and recover its shape after the flame goes out.
- Both bindings reuse the solver's existing readbacks. Heat batches run at most once every four ticks and only
  while heat is already active. Burning blobs share the existing fire brush emitter.

## Verification and CPU backport

Native laws cover released support, rolling, walls, an impact normal, traction, swimming under a roof and skin
ignition and quenching. `tools/blob-forces-check.mjs` drives the actual pressure and heat bindings for a hose,
water immersion and a lava bed. The CPU viewer would need to hand off its own boundary impulse and thermal
exchange to the same native entity step.
