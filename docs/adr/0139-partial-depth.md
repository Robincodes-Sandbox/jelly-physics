# 0139 Flow around a body and sand burial

14 December 2026, #389 and #390. In the one-plane sandbox a shallow bank could remain on one side of
a standing worker or a gelatin chamber forever. ADR 0138 put a liquid in front of a silhouette when
the banks met. The pressure solve still treated every body as spanning the whole depth.

## Projection onto the pressure grid

A puppet now supplies a `BodyDepth` along with mass, inertia and spin. It travels with its stamp,
independent of the optics and of which body the player controls. A change of depth invalidates the
stamp even at a fixed pose. Fixed masks, vessels, platforms and unconfigured bodies displace the full
depth. Leave the stacked flats and the calibration cases alone.

A worker takes the middle half of the depth, with an implied quarter free on either side. The two
paths share one capacity in the 2D solver. The same holds for a chamber. Represent that capacity with
connected open rows and columns across the silhouette. A worker displaces a 6 × 4 core per 8 × 6 tile
and a chamber a 4 × 6 core per 6 × 8 tile. Each unit is two play pixels on each axis. This gives the
narrower worker more frequent horizontal crossings. The taller cores distribute the pressure load of a
jet over more of the wide chamber's sides. At normal resolution each passage is two pressure cells
wide. A single cell restricted lateral transport too much. The tile stays on the grid, so translating or
deforming a body only changes stops at its moving boundary. Both pressure faces and particle sweeps
use those stops. The ground wins, including inside openings. Body load, solid contacts, the picture and
the placement brush retain the full footprint. The inventory inside a gelatin membrane is separate.

This is a game approximation. A complete tile has 50% open area. A cropped silhouette can have more
or less. A shallow film can stop at a core, and friction can bridge grains. There is no prescribed
flow rate and no separate front and rear particle stores. The normal solver transports the actual
matter, including its temperature, using the pressure and friction already present. No copies or
special transfers are created.

## Burial

The optional `bury` pass follows the liquid passes so it can sample the final colour of wet sand.
It runs only with grains and bodies in a single sandbox plane. It writes only the worker and chamber
pixels. Search each side for adjacent grain banks, stopping at walls, other objects and gaps wider than
four play pixels. Check the width of each contact and sample six heights up to twelve play pixels above it.
A ten-pixel transition from the crest gives nearly full cover at the base. A single bank tapers across
the near flank. Stable world-space noise varies the crest and chooses samples from real grain colours.
The existing locator marks deeply buried portions of the worker. The hands use the last contact map at
matching heights. A pair of stray drops in sand can no longer colour 64 pixels below them without a
pool extending to either side.

## Checks

- `cargo test --release -p jp-harness --test gpu_flatland -- --nocapture` reads a green mask in dry air
  and at three depths in a sand bank. The red channel increases from 0 to 48 to 188. Rendering leaves all
  particles untouched. Water, lava, pore accounting and the wave-energy comparison still pass.
- `node tools/around-check.mjs URL` releases water below the tops of the worker, honey chamber and
  pinned steel wall. Counts use particles beyond both the original and current right edge. On 3b9c2c1c
  none passed the worker or chamber in twelve seconds. The first matched run passed 1,123 of 2,794
  and 589 of 2,486 respectively. A repeat on the final build measured 1,139 and 533. The browser
  receives forces and particle snapshots asynchronously. All particles remained. The wall passed zero.
  The suite also covers double density, loose banks, falling grains, shallow, deep and wet burial,
  and the release of a trapped worker after digging. Set `FRAMES` to a file
  prefix to capture the final states.
- `node tools/gelatin-check.mjs URL` covers a water jet, size-dependent motion, sealed fill and recovery,
  direct painting, cover by five materials and release. The Workshop gallery has a comparison at #burial.

## CPU backport

Use the shared depth mask in both the CPU grid boundary and the particle sweep. Keep a complete footprint
for placement and contact. Draw the grain banks from the lit material pixels after the existing liquid
cover. Preserve the default full-depth reference for the calibration cases.
