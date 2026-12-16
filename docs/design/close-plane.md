# Close plane · FIX-W1 · #455

16 December 2026. Robin wants liquid between the viewer and the moving
silhouette to carry a wave and real falling drops. Keep one 2D play grid.

## A connected shallow section

Model the gap as a change of cross-section. The current gelatin lattice
has the right average volume but sends horizontal currents through a
series of narrow throats. Replace those cores with a continuous strip over
the footprint. Half the depth is available to loose matter, representing
the front and rear together. Showing their shared state at the front is
a game approximation. There is no independent rear wave.

Store the owner of the strip next to the pressure cells. A full cell holds
four particles, a half-depth cell two. Weight the divergence and the
pressure matrix by the same open area on each shared face. Take the smaller
opening on the two sides. A wall still has zero through-flow. Apply the
pressure on the blocked fraction to the mesh once. As an edge moves,
ordinary volume displacement redistributes the excess. Do not brake
particles near a body or force the banks to an average height.

A particle entering from either side, above or below is the same particle
on the next substep, with the same material, momentum and heat. A poured
stream enters at the top, falls in the gap under gravity and rejoins the
pool. No separate reservoir, emitter, random handoff or mass rounding.
Count each particle once, including sleeping matter. Record deliberate
edits, world exits and the existing pointer depth outflow separately.

## What crosses

* Water and other liquids use their own density, slip and light absorption.
  Viscous fluids retain the existing shear solve. Hot lava keeps its heat,
  opacity and emissions. A falling strand uses its own material colour.
* Powders share space by volume and keep friction, compaction, burial and
  pore water. They must never generate a liquid surface. Preserve narrow
  articulated contact masks where the feet and grain bed need them.
* Fire, smoke, steam and other gases stay in the air and thermal passes.
  Evaporation and phase changes remain owned by the existing solver.
* Terrain, pinned barriers and full-depth structures seal the section.
  The chamber's sealed interior remains independent. The intact silhouette
  still owns tool placement and rigid contact.

## Picture and proof

Use the liquid particles themselves for local coverage across a chamber.
Filter their density in play units relative to available depth. Read
immutable neighbouring samples, preserve the local falling component
and composite after the gelatin skin. Never switch a whole row on the
arrival of a distant bank. Air below a connected pool is an optical cheat.
Show attenuated water and small bubble detail where the surrounding column
and flanks support it. Keep open sky, dry cavities and walls separate.

Reproduce a top pour and a right-side removal. At LOW and HIGH record
the rendered front contour against the pool by column, gaps and specks,
refill time with and without a chamber, integer inventory each tick and
frame timing. Compare to committed controls before the change. Retain the
#450 jet and mixed-cover checks. The CPU reference keeps its current
full-depth solver until a matching aperture operator is backported.

## FIX-W2 · #456 · a shared optical volume

Robin, 16 December 2026. A hole in a cross section should read as a
hollow in material. Extend the picture to all loose materials and all
object silhouettes. Keep W1's pressure section for chambers. No further
physics change is needed. A ring can stay watertight and have water in
front of it. Extending flow to it would change the contents of the ring.

### Registration

Use the existing view stamps for a moving or pinned body, runner and
gelatin skin. Mark static vessel pixels when painting the wall runs,
carry the bit in the existing saved ground flags and give those pixels
a distinct view tag. Preserve the tag when a moving stamp leaves the
row. Erasing or breaking a wall removes the marker with that pixel.
Ordinary ground, the tank wall and sealed terrain cavities remain optical
stops. Older saves without vessel provenance retain their terrain.

### Optical cheats

Use the material id on the completed liquid and grain masks. Estimate
thickness by filtering matching samples in a small footprint in play
pixels. Full neighbourhoods have full optical depth. Reduce the path
at a rim and in narrow falling strands, keeping the stream centred on
the actual samples. Never average identities across an interface.

* Water, brine, oils, honey, jelly and other liquids retain their colour
  ramps and absorption. Thick lava and mercury can hide a silhouette.
  Preserve the locator and the local W1 chamber film. A fast descending
  strand meeting broad liquid gets a short, broken bright rim and bubbles.
  Weight the highlight by transmission so an opaque melt keeps its colour.
* Sand, soil, gravel, snow, salt and other granular materials sample the
  lit grains on the banks. Retain grain variation and darken a hollow.
  Interpolate the crest across a silhouette, including the legs and gaps
  within the outline. Keep wet sediment distinct from water.
* Fire, smoke, hot gas and steam keep their existing passes.

Mark supported vertical gaps once per column. At a horizontal break,
identify matching flanks, a floor and any silhouette. Continue the material
over the silhouette at the local bank heights. A roof closes an internal
pocket. Inside an open cut, taper the visible recess from the shoulders
toward the centre, keeping the floor visible as a shaded dish. Retain
open sky between separate splashes and dry slots where there is no
support. These are optical approximations. No draw operation adds a
sample to the solver, changes the player's state or modifies a collision.

### Cost and verification

Keep the work in the existing one-plane view stages. Reuse the edge field
and tag scratch for coverage where possible. A 288 by 160 LOW frame has
46,080 samples and HIGH has 184,320. Budget at most one extra 32-bit word
per sample (180 and 720 KiB respectively) and a fixed local stencil.
Do the longer searches only at boundaries. Keep horizontal and vertical
searches separate, with fixed ceilings, as measured in W1. Measure
frame submit through queue completion at both densities.

Record a top pour, a dug sand pile, a player in sand and in water and a
half-submerged ring. Measure the contour by column and count background
under it before drawing the skyline. Check the object tint separately
because a dry opaque object can pass an alpha-only test. Include before
and after pairs, negative controls and the W1 wave replay. Keep #454
separate. CPU backport would read the same ground flag and reconstruct
coverage from its material and silhouette buffers.
