# 0122 Every edit rect a particle is in applies

2026-11-09, impulses, pixel-game-4#315 (plan `docs/plans/impulses.md`). Amends ADR 0064 (the kick in the eraser) and
the impulse word that followed it (ADR 0066's hand-off, the loose-ground reactions of ADR 0119).

## Context

A tick's edits share one list of rects (`Live::erase`, at most `ERASE_RECTS` = 1024), each with a word: erase, kick,
scorch or impulse, and a scorch level. pour.wgsl `leave_count` applied the first rect holding a particle and no other.
Two impulses over the same grains gave them the first one's change of speed alone, and an impulse under an earlier
kick or stain was lost. The vehicles' reactions overlap that way: the hull's footprint patch lies over each loaded
station's patch, about 1 to 2% of a tank's reaction into sand, up to 9/10 of it on a tick; the figure's bed and weight
shares overlapped wholly and had been sent as one to get round it.

## Decision

`leave_count` walks every rect of the tick, behind the bounds' early out, and applies each one holding the particle in
the order queued:

- a kick sets the velocity (cu and cv zeroed), replacing whatever came before it;
- an impulse adds its change of speed, so impulses over one particle sum;
- the scorch level is the highest any of them carries;
- the sum is bounded at IMPULSE_VMAX once, if an impulse came after the last kick.

`erased` is true under any erase rect. The loop is the one that was there (`i < ERASE_RECTS`, `break` at the count),
the cap and the dispatch count are unchanged, and the frame cost does not move measurably: a grain in no rect walked
the whole list before as well.

## Consequences

Callers may send reactions over the same matter as separate impulses; mass is exact because each grain takes each
rect's dv. A stain queued after a round's push now marks the pushed grains. `Live::edit_overlap` and the
`impulse_overlap` example read how much matter takes more than one rect.

## CPU backport

None: the CPU `Matter` has no impulse (`push` refuses) and its erase is a `Command`, not this list.
