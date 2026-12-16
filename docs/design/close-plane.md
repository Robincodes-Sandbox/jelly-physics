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
