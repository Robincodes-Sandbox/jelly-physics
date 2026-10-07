# 0036 Structures on the GPU: bodies that feel the matter and each other

Status: proposed, 2026-10-07. Section 1 and section 3 are built in a first form by ADR 0041, with the rigid step on
the CPU (rapier) rather than the GPU; the rest is a plan. Builds on ADR 0017 (bodies as pixel masks), ADR 0029 (bodies in
matter, proposed and never built on the CPU), ADR 0032 (the GPU solver) and ADR 0035 (GPU first).

## Context

Robin, 2026-10-07:
- "if we want structures, you have to build an actual structure ... build a rock pillar, put a platform on it";
- "that platform should also react realistically e.g. if you pour a stream of water on one side, it dips due to the
  force etc, and what it's sitting on might tilt too. unless it's sitting in a bed of sand for support";
- "COMPLEX I guess but start planning all that out please, how can our gpu solver help".

These scenes need four things. Drawn solids must become bodies shaped like the stroke. Bodies must feel the matter,
both pressure and grain stress, and the matter must feel them back. Bodies must stack on each other. And all of it
must run fast enough to play with a pointer.

## What the GPU solver already gives

- **Pressure everywhere, every substep.** The projection solves for p on the whole grid. The force of water on a body
  is the sum of p·n·area over the body's faces, and the torque is the same sum taken with r ×. This covers buoyancy,
  a jet's push on one side of a platform, a wave and drag. All of them are that one sum, with no rule per effect
  (ADR 0029's principle).
- **Contact stress in grains.** The frictional solve (ADR 0020) produces the impulse on terrain faces. Once grains
  run on the GPU, the sand's hold on a bedded pillar is the same face impulse, summed the same way. Passive earth
  pressure comes out of it, with nothing written for it.
- **Deterministic reductions.** Sums per body use fixed-point integer atomics, the same pattern as the scatter
  (ADR 0011). That keeps the GPU path deterministic per device.
- **Cost in proportion to contact.** Only body pixels inside the grid's active tiles cost anything. A body in air
  costs its own integration, and a sleeping body costs nothing.
- **Pixels as the unit.** A body is a cluster of its pixels, and that cluster maps naturally to GPU threads: writing
  masks into the grid, contacts by pixel, and later stress per pixel for fracture.

## Decision (proposed)

### 1. Bodies as moving terrain, on the GPU, every substep

Each substep:
1. Write each awake body's mask into the grid's solid cells and pixels, with the body's velocity on its faces
   (`v + ω × r`). Masks are drawn into world pixels by inverse mapping, as ADR 0017 does on the CPU.
2. Solve the projection and the friction with those faces held at the body's velocity rather than at zero.
3. Sum the face impulses into each body's force and torque, by fixed-point atomics.
4. Integrate the body on the GPU in a small kernel, with gravity, those sums, and body contacts (step 2 below).
5. Push out any particle left inside a body along the mask's distance field, and remove its normal velocity relative
   to the body (ADR 0029 item 4).

Body state lives in a GPU buffer: position, angle, v, ω, mass and inertia from the mask's pixels and the material's
density. Nothing is read back for the coupling, so it runs every substep in the browser too.

**Added mass.** A light body in water (wood) can gain energy when coupled explicitly. The guard is a case: a bobbing
float must lose amplitude. If it fails, the body's three degrees of freedom join the pressure solve as extra unknowns
(Batty et al. 2007). The cheaper alternative from ADR 0029, the reduced monolithic system of Akbay et al. 2018,
is tried first.

### 2. Body against body: a spike, two candidates, judged by cases

Stacking is the hard part. A platform on a pillar has to sit still for minutes and tip at the right angle.

- **A. Rapier on the CPU at the tick, the matter's sums read back one tick late.** It is proven at stacking.
  But a readback in the browser lands one or two frames late. The coupling then lags, which hurts most for light
  bodies and for fast jets.
- **B. Contacts on the GPU, between pixel clusters.** The broadphase is the grid's cells, already built each substep.
  Contacts are pixel pairs, solved by a red-black sweep with shock propagation (Guendelman et al. 2003), the
  same ordering as our friction (ADR 0028), plus a velocity solve and position correction. Nothing is read back,
  and the same contacts later carry the stress that fracture needs. The risk is that it stacks less well than rapier
  until it is tuned.

The spike builds the cases below for both candidates and keeps the one that passes them. My expectation is B: it is
the only one with no readback, and fracture wants it anyway. Rapier stays the CPU path's engine.

### 3. Drawn solids become bodies

A stroke of a solid becomes a body with the stroke's mask, with anchoring as a modifier:
- the brief 8.1 drop modifier;
- or a drawn solid touching the scene's own ground, if Robin prefers.

A dropped stone (ADR 0034's hold-to-grow) is the same body with a seeded round mask.

### 4. Then fracture (later, own ADR)

The contact and face impulses give each body pixel a stress. Where it passes the material's strength (data with
units), bonds break and the cluster splits into connected components. A pillar overloaded at its base then cracks,
it does not topple whole. This is brief part 1's "break down to pixels".

## Cases (the laws as tests, written first)

| case | law | band |
|---|---|---|
| wood floats | Archimedes: submerged fraction = ρ_body/ρ_water | within 3 %, bobbing amplitude decays |
| brick sinks | net weight minus buoyancy; terminal speed by drag | sinks, rests on the floor, no jitter over 1 px |
| jet on a plate | momentum flux F = ρ Q v | measured reaction within 10 % |
| platform under a jet on one side | torque = F · arm; it dips toward the jet | sign and magnitude within 15 % of the statics |
| stack of 10 bricks | static equilibrium | drift under 1 px in 60 s |
| block on a tilted base | tips at tan θ = b / h; slides at tan θ = μ | within 2 degrees |
| pillar and platform, load stepped up | tips when the resultant leaves the base | load at tipping within 10 % of the moment balance |
| pillar bedded in sand | passive earth pressure: lateral hold ~ ½ K_p γ H² per unit width, K_p = (1 + sin φ)/(1 − sin φ) | holds where unbedded tips; resistance within 25 % |
| mass | integer units | exact throughout |

## Order

1. Liquids of several densities (in progress). Bodies need the density-weighted projection anyway: a body is a
   very dense, rigid region.
2. Bodies as moving terrain with water (section 1), and the cases that need only water: float, sink, jet, platform.
   Body against static ground only.
3. The body contact spike (section 2): stack, tilt, pillar and platform.
4. Grains on the GPU (ADR 0020 and 0028), then the bedded pillar.
5. Drawn solids and dropped stones as bodies (section 3).
6. Fracture (section 4), with its own ADR.

## CPU backport (ADR 0035)

- Shared, and free: masks, mass and inertia from the material table, and the cases as data.
- A port: section 1 is ADR 0029 on the CPU, which was always the plan there. Section 2B would be a second contact
  path beside rapier, so the CPU keeps rapier and does not take it.

## Sources

- [Batty, Bertails, Bridson 2007](https://cs.uwaterloo.ca/~c2batty/papers/Batty07.pdf): rigid bodies in the
  pressure solve.
- [Akbay, Nobles, Zordan, Shinar 2018](https://www.cs.ucr.edu/~shinar/papers/2018_xpm.pdf): reduced monolithic
  coupling.
- [Guendelman, Bridson, Fedkiw 2003](https://physbam.stanford.edu/~fedkiw/papers/stanford2003-01.pdf): contact
  graphs and shock propagation for stacking.
- [Hu et al. 2018, MLS-MPM with CPIC](https://yuanming.taichi.graphics/publication/2018-mlsmpm/): rigid bodies in a
  particle-grid solver.
- [Harada 2007, GPU Gems 3 ch. 29](https://developer.nvidia.com/gpugems/gpugems3/part-v-physics-simulation/chapter-29-real-time-rigid-body-simulation-gpus):
  rigid bodies as particle clusters on the GPU.
