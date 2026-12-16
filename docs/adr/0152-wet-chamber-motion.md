# 0152 Chamber translation in a lake

16 December 2026 · #463

At 60 Hz the old wet translation multiplier was 1/11. After dropping a
48 px lava chamber into water, its lower edge was still at 19.35 px
over a 4 px floor after five seconds. Oil went entirely underwater.
ADR 0149 integrates pressure and incident momentum over half the slice.
The chamber calculation applied those impulses against the full load.

Use the same slice fraction for the chamber's translating mass in the
fluid response. Keep the parcel inventory, the contact model for direct
hits, and the separate shape damping. Derive translational resistance
from displaced inertia, speed and side length. The shallow-contact target (0.5) and a face within one simulation pixel of a solid support retain the contact response. The first free-motion trial also doubled the lateral impulse at the floor. The LOW jet then left a 10.13 px end difference against the 8 px limit. Separating the supported state reduced this to 6.63 px. Preserve signed impulses
and the delayed load accumulator. No edits to nearby particle velocities,
pressure projection or to the current flowing through the passage.

Test sealed drops with the actual outer dimensions, a 2 play px jelly
shell and each filling's density. Track particle and mesh kinetic energy
and gravitational energy separately. Strain, internal waves, heat, phase
changes and direct external work are outside this mechanical subtotal.
Compare the late unforced window against an open control. Report a rise
as an investigation signal. A fall also includes ordinary dissipation.

## CPU backport

The CPU fallback has no sealed chambers. If implemented, apply the same
occupied fraction to both the integrated boundary load and the mass used
to compute acceleration. Retain the full inventory on rupture.
