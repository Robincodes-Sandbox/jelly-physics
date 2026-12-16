# 0150 A shared optical section for piles and pools

16 December 2026 · FIX-W2 · #456 · [Design](../design/close-plane.md)

## Decision

The single-plane GPU viewer infers the part of a material in front of a
solid, or in front of a recess in the slice. The physical state remains
the slice. Keep the chamber passage of ADR 0149. No second velocity
field, extra particles, new impact model or pressure correction.

### Silhouettes

Moving stamps already carry their type. Painted vessel walls and laid
structures now use view tag 252, beside the controlled sprite (253),
rigid body (254) and full ground (255). The vessel bit travels in the
existing pixel flags. Initial packing, edits and restamping use the same
classification. A pre-change ring with no provenance is still ground.
Guessing from its colour could project water through a tank wall.

### Reconstruction

* During the curtain pass, store the RGB and contiguous depth of a real
  pixel. In air store the floor's material, distance, roof flag and later
  the projected height instead. Only the top of a vertical run writes
  distances. Use the distinct material IDs from the grain and liquid
  masks, never hue. The column search and horizontal spans have separate
  bounded loops.
* At the next dispatch a local cross weights occupancy at one and four
  play pixels. Round sparse grains with shading and shorten the path
  of thin falling liquid. Descending liquid with support on both sides
  below it gets broken highlights. The noise is fixed in world space.
  For each exposed floor sample the shoulders out to 96 play pixels.
  A filtered height envelope slopes down into a cut. Powder can retain
  a steep bank. A liquid needs two shoulders and a change of height.
  Keep a straight dry slot, unsupported spray and mismatched banks open.
* One left bank owns each gap. Interpolate between two supported ends
  over a silhouette, allowing a height difference up to ten play pixels
  at a free surface. Sample past the lip on a curved vessel, where
  restarting the optical ramp would draw a stack of bright lines.
  Use the material's seed palette over a powder gap and retain the
  feathered crest of ADR 0139 at direct sprite contact. Preserve the
  local liquid film over gelatin and the dashed opaque locator.
* A recess with a roof, floor and matching flanks gets a shaded interior.
  A cut open to the sky uses the projected floor profile. The parabolic
  cross-section darkens toward the centre. These reconstructions have a
  finite reach (64 play pixels vertically, 128 across a cavity and 256
  across a silhouette). Very large gaps may remain open. Fire and gas
  still use their own passes.

The fourth tag word costs 180 KiB at 288 by 160, 720 KiB at twice
the density. Two extra dispatches per single-plane picture. No extra
solver dispatch. The frame timings in FIX-W2 include the simulation.
The paired check measures the canvas before background compositing
and compares the sprite and ring to their dry frames. A separate colour
check catches stripes even if alpha and the contour both pass.

## Free surface and stride

Averaging the two projected shoulders cancelled opposing slopes. At
tick 60 the first HIGH pour kept the sky out but left 48.5 play pixels
at one height. Retain 62% of the higher projected shoulder, limited by
68% of the lower physical rise. This keeps the centre below the banks.
The old air boundary inside the dip now takes the submerged colour ramp.
Use broken highlights within two play pixels of the crest and bubbles
inside. These fractions are look choices. The profile check measures
both the dip and the longest perfectly flat run.

A moving boot opens short air runs unseen in the held water fixture.
On rows touching the sprite, including four pixels under a lifted sole,
require matching supported liquid at both flanks and no intervening
wall, grain or other body. Continue the water across the remaining
holes. Limit the thin-stream alpha treatment to exposed pixels clear
of a silhouette. Check a real walk separately from the held bank ramp.

## CPU backport

Reuse the saved flags and material table. On the CPU raster keep the
visible RGB and run lengths, build the same projected shoulders from
the floor and composite the spans before the gas pass. Keep the CPU
reference and its hashes unchanged until that port is requested.
