# 0029 Bodies in matter: moving held faces, impulses back to the body

Status: proposed, 2026-10-06; parked by Robin for matter states (ADR 0030). Applies brief 6.1 to the solver as it now
stands. Research in `docs/research/2026-10-06-speed-3.md`.

## Context

Bodies (ADR 0017) and matter do not touch. Water passes through a brick, and sand ignores a falling stone. Bodies are
pixel masks of any shape, concave or holed, so the shape needs no restriction. What is missing is the coupling.

## Principle

A body is terrain that moves. The matter solver already treats terrain as faces held at zero velocity, in the
projection and in the friction rows. A body is the same faces held at the body's own velocity, and the solver's
impulse on those faces is the body's force. Buoyancy, drag, a wave's push, and the weight of sand on a plank are all
that one sum, with no rule per effect.

## Decision, when it resumes

1. **Cases first:**
   - a brick sinks;
   - wood floats at its density ratio and stops bobbing;
   - a brick pushed into a sand heap displaces grains and stops;
   - mass is exact throughout;
   - a timed wall of awake bricks.
2. **Each matter substep:**
   1. Write each awake body's mask into the grid as solid cells.
   2. Hold their faces at `v + w x r`.
   3. Sum the projection's pressure impulse and the friction rows' impulses on those faces.
   4. Hand the sums to rapier as force and torque for the body's next step.

   This is explicit and partitioned. It costs the body pixels that overlap the grid's span, and nothing for bodies in
   air or asleep.
3. **If light bodies gain energy** (the added-mass instability), use the reduced monolithic system of Akbay et al.
   2018. Rapier stays a black box. Batty, Bertails and Bridson 2007 (the body's 3 degrees of freedom in the pressure
   solve) is the fallback; it costs the multigrid preconditioner its structure.
4. **Particles never end inside a body.** After advection, push them out along the mask's distance and remove their
   normal velocity relative to the body.

## Sources

- [Batty, Bertails, Bridson 2007](https://cs.uwaterloo.ca/~c2batty/papers/Batty07.pdf)
- [Akbay, Nobles, Zordan, Shinar 2018](https://www.cs.ucr.edu/~shinar/papers/2018_xpm.pdf)
- [Hu et al. 2018, MLS-MPM with CPIC](https://yuanming.taichi.graphics/publication/2018-mlsmpm/)
