# 0151 Resolve the material at both shoulders

16 December 2026 · TEST-W3 · #458–462

The single-plane viewer has two separate sources of colour. The column
pass propagates liquid identity down a column through the filtered rim.
The grain pass places individual seeds. A pixel at the contact can
therefore be a carry from the *upper* liquid or a piece in a suspension.
A single disagreement there used to cancel the whole horizontal run.
The LOW water/oil pair left eleven blank pixels in a ring. The cream
and kernel pair left whole stripes. A shallow powder row also deferred
to contact shading even when the narrow contact search missed the sprite.

Keep span ownership and the full-ground stop of ADR 0150. If the lips
disagree over a silhouette, check the actual shoulders at the same height.
Use the same material on both sides or a declared carrier and its pieces.
A piece alone must still behave as a grain. Look up the carrier from the
material table, without naming individual recipes in the shader. Use the
grain palette for pieces and the liquid path for their carrier. Respect
the prior contact pass only where it actually wrote a pixel. No changes
to the pressure solve or to the saved format.

A reset test after a reaction also exposed air from the previous world.
Initial air quantities, velocity and visible gas slots are zero. Restore
them with queue-ordered clears on reset. Include setup replacement since
the saved slice has no air field. Keep ordinary frame work unchanged.

## CPU backport

The fallback does not implement these optical spans. If ported, retain
a pre-composite material and colour per cell, pair grain and carrier IDs
from the catalogue and classify terrain provenance before scanning.
Clear transient fields when replacing the world.
