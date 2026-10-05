# 0012 The density correction works both ways inside the body

Status: accepted, 2026-10-05.

## Context

The position correction (brief 5.3, after the pressure solve) pushed matter out of overfilled cells only. Nothing
pulled it into underfilled ones, so FLIP drift opened voids inside a liquid that never closed. At 50k particles
the dam break at 3 s covered 71k pixels: 42% more area than it started with. The renderer draws each interior
void as a pale vertical streak, which is the striation in the 2M GPU film. CPU and GPU did the same, so the cause
was the method, not the port.

Measured with the new `holes` measure (empty cells enclosed by the body, as a fraction of enclosed cells) and area
per particle, dam break at scale 2.33, 180 ticks:

| version | holes | spread | area per particle |
|---|---|---|---|
| overfill only | 0.0069 | 0.304 | 1.42 by 3 s |
| two-sided in enclosed cells | 0.0021 | 0.213 | 1.008 |
| two-sided everywhere, B-spline fill | 0.0024 | 0.222 | 1.00 |

The B-spline variant was rejected: its fill reads low beside solid walls, so it sucks liquid onto them, and the
column hung on the back wall (0.89 H at T = 1.57 against 0.79).

## Decision

1. The right-hand side is `density_correction * (occupancy - 1) / dt` in a MATTER cell when it is overfilled, or
   when none of its four neighbours is AIR. A surface cell only ever pushes out: pulling it in would drag the
   free surface inward and the body would shrink.
2. The correction solve is a nudge, not a constraint: capped at `correction_max_iterations` (4), from zero, and
   left out of the reported solve iterations. What it leaves is seen the next substep. Uncapped it ran to the
   pressure solve's tolerance every substep and cost a quarter more wall time; capped, strata at 0.2 m is a third
   faster than before the change.
3. New bands on the dam break, windowed until the front reaches the far wall (after that, spray between droplets
   reads as enclosed holes): area per particle within 5% of one pixel (conservation) and empty enclosed cells
   at most 0.5% (realism).

## Consequences

- The GPU path (`grid.wgsl` `rhs`) takes the same rule (ADR 0011: one set of mechanics), at its fixed 3 correction
  iterations: dam break 50k holes 0.0052 to 0.0026, area per particle 1.006; at 0.1 m the holes band reads 0.0132,
  WRONG, as on the CPU.
- Gate depth and roughness stay WRONG; the back-wall depth moves from 0.54 H to 0.73 H (0.1 m) and 0.75 H (0.05 m), now WRONG against 0.7. Martin and Moyce's
  measured value is still to be checked, so the band is unchanged.
- Strata layer order regresses at 0.1 m: PASS before; 1 pair out of order before the drop and 2 at the end
  uncapped, 1 and 4 capped. At 0.2 m it was already 1 pair, now 2 and 3. Shown WRONG; the cause is open (the
  underfill pull moves particles regardless of density, which may stir the interfaces).
- Report wall time: strata 0.2 m 24 s before, 29 s uncapped, 16 s capped; whole `jp report` 149 s.
