# 0162 · Stop projected liquid at the outside of a vessel

16 December 2026 · #479

## Measurement

Use the 07684bfe W3 series. Rank all cases by the sum of filtered seam
and strand pixels. Group by recipe material and scenario kind, folding
both directions and densities together. Also report each axis separately.
A mixed recipe uses its named test material, not the identity of an
individual pixel. Keep the original four-connected drop filter from
0158, sample ticks, quality settings, and unweighted raw counts.

Vessel pulses contribute 237,209 of 316,613 marked pixels. The top
five pairs are creamed corn, baked beans, galinstan, bromine and
purple sea in this scenario. Replaying with the inspector shows long
horizontal lines across open air. On the water pulse at HIGH the
separate inspection run has 3,733 strand pixels in 36 frames.

## Decision

In bridge(), the two outside clearance tests previously applied only to
granular endpoints. Liquid at the far wall could supply a foreground
row across a deep trough. A suspension can supply either kind of endpoint.
Use the same four-play-pixel contact reach for both. Count air separately
at the entrance and exit. Keep the inside of the hollow vessel exempt.
Do not touch the physical surface, liquid pressure, particle integration,
other shapes, inspection threshold or the ordinary close-contact blend.

Before coding, applying only this change in a diagnostic shader reduced
the water replay to 533 strand pixels with unchanged downstream count.
Check the five leaders at identical ticks in separate inspector replays
and score all 1,248 physical cases again. Keep an independent check on
supported rows and transport. Inspector captures include other pink
classes. Only the original seam and strand bits count in the totals.
The comparison is a picture test. Extra draws invalidate timing.

## CPU backport

The CPU renderer has no vessel depth pass. No change required.
