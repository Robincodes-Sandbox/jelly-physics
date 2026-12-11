# ADR 0125 · Sandbox entities

Status: implemented on `feat/blob-entities` for pixel-game-4#343, 11 Dec 2026.

The sandbox gets a cast of entities on its fixed game tick. The first kind is a jelly blob. Its state is a continuous
position, linear and angular velocity, deformation and a hop timer. A registered kind can choose its own appearance
and behaviour. The first body has a round contact shape. A future articulated kind can supply a different contact
shape and controller.

## Terrain and impacts

- The circle advances in sweeps of at most half a world pixel. Each intersecting terrain cell contributes a contact
  normal from its closest point. The normal impulse supports the body or rebounds it. Coulomb friction at the rim
  transfers tangential motion into spin. Gravity can carry it down a stepped slope without input. The sphere's
  inertia and volume give the rolling model and mass. The bounded hop is a game choice, with its range, height,
  period and the rest of the toy's tuning in `data/entities.toml`.
- The binding queries the game's fixed ground and asynchronous granular occupancy, plus nearby non-puppet body
  masks. Ground edits are current on the next tick. Loose terrain follows the latency of the existing particle copy.
  Circles rest on this occupancy model. Granular bearing and creature-to-creature contacts are outside this first
  slice.
- The binding reuses the figure's non-fracturing puppet proxy (ADR 0112). The proxy's stamped mass is constant
  as the silhouette squashes, and its hit impulses reach the entity through the existing body route. The matter
  solver also sees its moving surface. Pressure impulses reaching the entity are bounded to one tick's weight per
  axis while reciprocal terrain contact and buoyancy remain simplified. The push brush shares the matter brush's
  footprint and applies a bounded acceleration. The Erase tool removes the entity when it covers the proxy mask's
  centre of mass. The collider-free frame's origin can sit at the creature's feet. Erasing the supporting ground
  makes it fall.
- A procedural green silhouette carries an eye that rolls with the body. The landing squashes the silhouette
  and the deformation relaxes on the game clock. The circle used for contact remains the rest radius. This
  is a game choice for this creature, ahead of the soft continuum and limbs described in brief §5.9.

## Viewer and cost

The Blob tool and J place a blob in open space on the single-flat WebGPU viewer. The cast holds eight blobs.
Session replay records placements and uses the existing asynchronous matter copy. The CPU save format has no
entity records. No new compute pass or readback type is introduced. The cast reuses the body stamp and the
existing loose occupancy copy requested by the game when a character is active.

## CPU backport

`jp-play` already builds natively with a terrain callback. A CPU viewer backport needs a callback over its ground,
loose material and body occupancy, an entity store at its tick, and a publisher for the entity pose. The CPU
reference's matter solver has no entity step in this batch.
