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
- Pen blocks of a soft material: up to 120 particles (a 10 px square at 1.5 cm) one piece; a bigger block is cut
  into lumps of at most 10 px a side round a jittered grid of seeds. A game choice: a big set jelly with cracks
  already in it, so a dropped one parts along them rather than needing a fracture model, and no piece past the
  hold's safe size.

The rows:

- Jelly: granular, 1060 kg/m3, friction 10 deg, cohesion 100 Pa (only the wet cut faces' stickiness, a guess), clumps
  1.3 to 2 times the nozzle with irregularity 0.3; pieces G = 1 kPa (E 1.5 to 5 kPa for 2.5 to 3 wt% gelatin, Pansino
  and Taisne 2020 table 1, so G = E / 3), tear strain 1 (Baumberger, Caroli and Martina, arXiv cond-mat/0605395). The
  gel's own strength is in its pieces; between pieces it is a weakly sticky grain, so torn jelly heaps rather than
  re-setting. The first version had cohesion 1 kPa standing in for the gel, and a dropped block stayed one lump: in
  MPM's single velocity field touching lumps share a velocity, and cohesion re-bonds them with no memory of the break.
  A heap of torn jelly stands steeper than 10 deg (#238: below about 25 deg a heap does not hold its angle).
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

Runs on this machine with four other agents on the GPU. Three runs of `jp cases gels`: every measure bit for bit the
same each time (the solver is deterministic); ms a tick spread by up to 35 % between runs, from the sharing.

Mass out of the nozzle, particles at the end over the plain stream's, the plain stream counted from water through the
same hose and tap (1920, 3200, 3840, 5760):

| case | nozzle | mass / plain | lumps in the air (median) | mean lump, px | nearest-lump spacing, px |
|---|---|---|---|---|---|
| jelly-tap, 1.5 cm | tap 8 px, 4 s | 0.94 | 2 | 130 | 53 |
| slime-tap, 1.5 cm | tap 8 px, 4 s | 1.00 | 2 | 101 | 48 |
| jelly-hose, 1.5 cm | hose 8 px at 2 kPa, 3 s | 0.91 | 4 | 104 | 30 |
| jelly-tap-fine, 0.75 cm | tap, 4 s | 0.96 | 4 | 129 | |
| slime-tap-ultra, 0.5 cm | tap, 4 s | 0.99 | 6 | 118 | |

Lump pixels are the flat's own (a 0.75 cm flat has twice the pixels a side). Jelly's irregular draws come out a few
percent short of the stream (a small clump's length plus its gap outruns its particles over the nozzle); slime's
rounder ones keep it. Every clump leaves the nozzle one piece (`held_air`, the share of particles above 40 px held in
a piece, 1.0 throughout the pour). Jelly landing from the tap at about 6 m/s, six times its shear wave speed,
shatters: 0.3 of it is still held once down, as a dropped gel would. Slime keeps 0.7 to 1.0.

The shapes:

- `flats/jelly-stand`, a 10 px block on the floor for 5 s: height 7.9 px against 7.4 from the elastic self-weight
  sag (PASS); width 15.4 px against at most 15.0 (WRONG). The block squats and its foot spreads, creeping from 14.3
  px at 0.25 s to 15.4 at 3 s and still there at 5 s, one piece and nothing torn. A loose heap would spread to 47 px.
  The spread is the grain's own pressure pushing the foot out against the hold; the band stays where it was set.
- `flats/jelly-drop`, a 16 px block dropped 0.45 m: one lump in the air, three on landing, two at 4 s; 0.39 of it
  still held in pieces (PASS).
- `flats/slime-drop`, a 10 px blob dropped 0.15 m: lowest height 8.5 px over the first half second (it holds the
  knock, PASS), then spreads to 17.1 px wide by 3 s, where the settle rule puts it to sleep (ADR 0019: slower than
  2 px/s for half a second). In the viewer slime stops there too.
- `flats/slime-slump`, the same blob set on the floor, settling off: 25.2 px at 10 s against Huppert's 26 (PASS).

Older rows, against master 3bc9518 built beside it:

- Bit for bit where the path is deterministic. CPU state hashes (`jp hash`, scenes 0 to 4, 200 ticks) equal.
  The batch GPU cases equal hash for hash: `beans/sauce-slump/gpu` (the rigid bean path through the changed
  `beans.wgsl`), `dense-foam/liquids-stratify`, `foam-floats-water` and `foam-heap` on CPU and GPU, and
  `heat-tool/sand-torch/gpu`. Foam is unchanged there: its clumps are the live hose and tap's only.
- The live (flats) path is not run-to-run deterministic (ADR 0059): master against itself gave different hashes in
  all five flats cases run twice, so it is compared by values. Nine flats cases (beans, hoses, pours, gravel,
  turf, the water block): pass and fail the same on both. `flats/hose-down-wall` sits on its band edge on master
  (vmax 41.5, 41.6 and 49.1 against 50 in three runs); on this branch one run of three gave 50.9 and 8 substeps,
  WRONG, the others 37.7 and 45.3 (#239). `flats/pour-stream-look` and `flats/gravel-on-dry-soil` are WRONG on
  master too, the same values on both.
- Frame budget (ADR 0040): no pass is added to the reference pours; the beans passes run only while pieces are in
  the box, as before. `jp budget` read busy (load 4, GPU 80 %, other agents), not a verdict. A clumped jelly pour
  costs 4.6 ms a tick against water's 2.9 from the same tap on a shared GPU; most of that is the grain's friction.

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
