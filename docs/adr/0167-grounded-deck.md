# 0167 · Support the pressure boundary of a grounded body

16 December 2026 · #484

Cut a 192 by 5 Workshop bridge in the middle. With cold water and
no heat source, all 7,840 particles survive the fall. In one run
1,866 gather in the first pressure row over the fallen halves. The
rigid solver holds the deck at y 4 but the fluid solver assumes it can
accelerate downwards under gravity and pressure on every substep.
Constraining the speculative motion in a replay removed the pile-up.

For a full-depth body already on fixed ground on both sides of its
centre of mass, constrain the vertical and spin components of the
fluid solver's response. Do this only at rest, within 1 cm/s at the
rim. Leave horizontal coupling active. Re-evaluate support from
current pixels each tick. Keep sending all forces and moments to the
rigid solver, which can lift, slide and tip the body. On losing support
skip stale vertical predictions from the supported ticks. Leave pins,
partial sections and articulated gelatin on their existing paths.

## CPU backport

The CPU solver has no speculative GPU body history.
