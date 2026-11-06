# 0100 Jelly and slime: clumped pours and soft pieces

Status: accepted on the branch `gels`, 2026-11-06 (ticket pixel-game-4#237).

## Context

Robin, 6 Nov: "oh let's add jelly and slime, jelly should sort of come out of the nozzle in irregular clumps. similar
for slime but rounder. figure out properties of those and if similar can be applied to any other materials".

Two materials, and a way for matter to leave a nozzle that is not a stream of rows. What the sim had:

- The GPU's grains are frictional stress rows (`friction.wgsl`, Mohr-Coulomb with a shear-only cohesion), not
  elastoplastic. `elastoplastic.rs` is CPU only and off; a row's `youngs_modulus_pa` is read only on the CPU. So
  there is no elastic solid on the GPU to make a jelly of, and a gel cannot be had by setting E low.
- The GPU's liquids have a viscosity (the viscous solve) and no elastic memory.
- Shape-matched pieces (ADR 0086, `beans.wgsl`): a piece id and a rest offset ride in every `Part`, and four passes
  hold each piece rigid. Built for two-pixel beans; nothing in them needs two.
- The hose (`jet`), the tap (`pour_rows`) and the pen (`place`) all spawn in Rust on the live path.

## Decision

Two optional row keys, read on the GPU path only, absent on every row that predates them (`crates/materials/src/gel.rs`):

- `pour = { kind = "clumps", width_share = [lo, hi], irregularity }`. The hose and the tap let the material out as
  whole clumps, each one connected piece, lo to hi times the nozzle across. Wider than the nozzle because an extruded
  gel swells on leaving it (die swell, the Barus effect); past 4/pi the clumps at the stream's own mass a second leave
  gaps. The outline is a circle whose radius strays by the 2nd to 4th harmonics, at most `irregularity` of it. A
  clump is due once the stream has run its spacing, the larger of its particles over the nozzle's width (the plain
  stream's mass a second) and its length along the aim plus a pixel (so there is a gap). Diameter 3 to 40 px: a
  bigger nozzle makes clumps no bigger, more often. `crates/gpu/src/live/clumps.rs`.
- `piece = { shear_modulus_pa, tear_strain, relax_s }`. A clump, and a pen block cut into lumps, is held in pieces
  by `beans.wgsl` as soft rather than rigid: each particle's velocity relative to the piece's rigid motion is pulled
  towards its fitted place by an implicit damped spring of rate c_s / R (c_s = sqrt(G / rho), the shear wave speed;
  R the piece's radius of gyration), damping ratio 0.3 (a look choice). A particle further than `tear_strain` radii
  from its place leaves the piece for good. With `relax_s` the rest shape follows the held shape at dt / relax_s a
  substep: a Maxwell gel forgets its shape over its relaxation time. Pieces stay at 120 particles at most and under
  12 px radius, where the fixed-point sums are safe; a bigger clump is cut round farthest-point seeds.
- A per-material table (`soft`, binding 6) carries [c_s, tear, 1 / relax, 1]; zero for every other row, and the
  rigid path is the old code untouched, so beans and everything else are bit for bit as before.
- Pen blocks of a soft material are set in lumps half the block's smaller side across, 4 to 10 px, a jittered
  Voronoi. A game choice: a set jelly with cracks already in it, so a dropped block parts along them rather than
  needing a fracture model.

The rows:

- Jelly: granular, 1060 kg/m3, friction 10 deg, cohesion 1 kPa (G times a fracture strain near 1), clumps 1.3 to 2
  times the nozzle with irregularity 0.3; pieces G = 1 kPa (E 1.5 to 5 kPa for 2.5 to 3 wt% gelatin, Pansino and
  Taisne 2020 table 1, so G = E / 3), tear strain 1 (Baumberger, Caroli and Martina, arXiv cond-mat/0605395). It holds
  together by cohesion and wobbles by its pieces.
- Slime: liquid, 1015 kg/m3, 745 Pa s; clumps 1.45 to 1.7 times the nozzle, irregularity 0.06; pieces G = 1546 Pa,
  relaxation 745 / 1546 = 0.48 s (Bharadwaj and Ewoldt, arXiv 2203.09983, a near single-mode Maxwell fluid), tear
  strain 2 (a guess). Elastic over a knock shorter than half a second, a liquid over seconds.
- Foam takes clumped pour too, 1.3 to 1.8 times the nozzle, irregularity 0.25 (shaving foam leaves a can as dollops);
  it has no `piece`, so its clumps are not held and spread as the foam always did once out.

Why not a viscoelastic stress row on the GPU: the friction shader's stress is plastic, and adding an elastic
deformation gradient to it is the elastoplastic model the GPU does not have, at a word of state per particle
per component and a new solve. Shape matching per piece already exists, costs four cheap passes only while pieces are
in the box, and gives the wobble and the memory; the price is that a piece is an approximation of a continuum, its
stiffness felt at the scale of the piece and not below.

## Results

(Filled in from the runs below.)

## CPU backport

The CPU path is frozen (ADR 0035). There the two keys are ignored: jelly is a cohesive grain (the CPU's
elastoplastic option would read its E of 3 kPa if switched on), slime a 745 Pa s liquid, both poured as rows. A port
would need piece ids on the CPU particle (ADR 0086's backport), the clump spawn in the CPU pour, and the soft hold;
not worth it while the CPU is frozen. Plain `jp cases --gpu` pours from the CPU fill and has neither.

## Consequences

- Saves and readback to the CPU drop the pieces, as for beans: a reloaded jelly is cohesive grains.
- The flats crossing (ADR 0071) moves particles as loose ones; a clump that crosses comes apart.
- No rebound to speak of from slime: the viscous solve damps the relative motion the spring would give back. What
  it keeps over a knock is its shape, not its momentum.
- Jelly does not melt (30 to 35 C); not modelled.
- Other materials, proposed, not built:
  - clumped emission suits mud and wet soil, wet snow, cottage cheese, mashed potato, porridge and whipped cream:
    anything with a yield stress that leaves a nozzle in dollops;
  - soft pieces with a relaxation time suit silly putty (a Maxwell fluid like slime, seconds), bread dough (a
    weak gel, relaxation of seconds to minutes) and chewing gum; rubber is a piece with no relaxation and a high
    G, near the 1e6 Pa the hold allows.
