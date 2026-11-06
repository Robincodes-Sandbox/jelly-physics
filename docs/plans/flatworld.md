# Flatworld: the slab loses energy to an implied depth

Ticket pixel-game-4#215, branch `flatworld`. Robin, 6 Nov 2026: *"I dont mean we model the water in 3D at all just
the energy we see in 2D is mitigated by some of it being lost to this 3D world. Flatworld, in a sense!"* The case that
started it: a 64 px (0.96 m) sand pour into the viewer's pool heaves the water to the top of the frame. The sim is a
slab infinitely deep into the screen, so the pour is a wall of sand 0.96 m wide and as deep as the world, and every
joule it brings stays in the slice. The eye reads a 1 m blob.

The rule (`docs/learnings/robin-feedback.md`, 6 Nov): intensive quantities (temperature, pressure, density, speed) need
no correction; extensive ones from a local source take the slice's share of a 3D body as deep as it is wide, capped at
the world's depth; disturbances above rest lose energy to spreading out of the plane; mass stays exact and energy
never rises.

## One world depth

W = `air.depth_m` when set, else the world's height (Robin, 4 Nov, #154: "the world is a 3D box as deep as it is
tall"). The air already uses it (`air.rs` `Scale::of`); the matter takes the same function, so there is one
convention. In metres it follows the pixel size, so the scale picker (#218) carries it: at x10 (15 cm a pixel) the
viewer's world is ten times deeper in metres, and a 1 m pour is a tenth as wide in pixels.

## The law

**What 3D would do.** A local source of width d0 = 2 r0 puts its energy into the water as a ring. A ring of radius r
carries the energy on a circumference 2 pi r, so the slice through the source keeps the share r0 / r of what it had at
the source edge, and the amplitude falls as r^(-1/2) (Lamb 1932, Hydrodynamics, art. 255-256; the geometric spreading
of cylindrical waves). The 2D slab spreads nothing: a plane wave keeps its amplitude to the far wall. Once the ring
reaches the front and back of the box (r = W / 2) it is a plane wave in a channel and spreads no further, so the
slice's share is capped at d0 / W: exactly "as deep as it is wide, capped at the world's depth".

**As a rate.** A packet moving outward at the group speed c_g loses energy at

    dE/dt = -gamma E,   gamma = c_g / r    for r0 <= r < W / 2,   0 otherwise,

which integrates to E(r) = E(r0) r0 / r. Inside the source (r < r0) nothing is lost: the impact zone is what the 2D
slice sees, and Heller and Spinneken find the 3D impact-zone waves as large as 2D for fast slides (below).

**Applied to the vertical velocity of liquid under pressure.** In a gravity wave the energy is half kinetic and half
potential, and the kinetic half is shared equally between horizontal and vertical motion (deep water, circular
orbits). Damping the vertical velocity at 2 gamma takes kinetic energy at 2 (2 gamma) E/4 = gamma E, and the potential
energy feeds the kinetic over each period, so the wave energy falls at gamma. Damping v_y only:

- leaves currents alone. A flow along a floor or down a slope spreads in 3D by thinning, its speed set by its depth
  and slope (intensive); the slab cannot thin, since mass is exact, and slowing it would be wrong.
- leaves deep motion alone: only the wave's own depth, 2 r0 under the surface, is touched; a wave's motion falls as
  exp(-k z) and is under 4 % at half a wavelength (Lamb 1932, art. 229).
- leaves bodies' own flow alone: nothing within two regions (16 to 24 px) of a body's cell. The flow round a body is
  its drag and speed, per slice already; damping it let a brick sink 6 % faster through water (`gpu_bodyvisc`).
- leaves free motion alone. Only particles in cells with pressure above half a cell of hydrostatic head are touched,
  so a falling stream, a crown, a Worthington jet, spray and droplets keep their speed. Jet height is set by impact
  speed (below), an intensive quantity.
- only removes energy: the factor exp(-2 gamma dt) is at most 1, and nothing touches mass or position.

**Liquid only, not grains.** The brief asked about loose grains too. An avalanche or a heap's flank spreading in 3D
also thins rather than slows: its speed is set by slope and friction (intensive), its runout by the angle of repose.
Damping grains would shorten runouts the friction law already gets right, and grains sinking through water would lose
their terminal velocity (intensive) to an extra drag. A grain slide into water hands its energy to the water, and
the water's waves then spread under the law. So the law is the liquid's.

**r, r0 and c_g in the field.** The grid has no notion of "the source", so it is tracked. The domain is cut into the
sleep's 8 px regions (4 by 4 cells); each holds the rms speed of its matter under pressure and that speed's average
over the last second. A region is disturbed when its speed is over the wake speed (`settle.wake_px_s`, the engine's
own line between rest and motion). Each region keeps r (its distance from its disturbance's source), r0 (the
source's half-width) and q (seconds since the source was last driven):

- a region calm for a period of the source's wave forgets them;
- a disturbed region is a source when it is the fastest within 4 regions (32 px), at least twice the wake speed, and
  at least twice the speed of the regions 4 past either end of its row's run (the regions at half its speed or more,
  whose width is 2 r0). Deep-water waves move the water at one speed along their length, so a train or a seiche runs
  to the walls and is never a source. As built, the contrast was first taken at a fixed 4 regions; that sat inside a
  0.96 m pour and missed it until its crater formed;
- and is driven: its speed twice its last second's average (the short-term over long-term onset trigger of seismic
  picking, Allen 1978), or a driven source next to it last tick. A region already in a source's waves, more than a
  region outside its run, cannot be a new one: a crest running into calm water or up a wall has as sharp an onset as
  a strike, and without this rule travelling crests kept resetting q and the pour lost 90 % of its energy, not 50 %;
- any other disturbed region takes the shortest r through disturbed neighbours, one region a tick, and q with it.

The loss stops once c_g q passes W / 2: by then even the last waves from the source are plane between the world's
faces, and what remains (reflections, the seiche) is a 2D motion the slab already gets right.

c_g is the deep-water group speed of the wave the source makes, its length taken as twice the source's width
(lambda = 4 r0): c_g = (1/2) sqrt(g lambda / 2 pi) = (1/2) sqrt(2 g r0 / pi). For the 0.96 m pour, 0.87 m/s. This is the
one assumed number; the harness measures the crest speed between two gauges to check it. A wrong c_g changes the
exponent (E ~ r^(-c_g / c_true)), so it matters. Measured: the crest moves 1.4 to 1.8 m/s between the gauges, the phase
speed sqrt(g lambda / 2 pi) = 1.73 m/s of lambda = 1.92 m, twice c_g as deep water has it; so lambda = 4 r0 holds.

## Sources and numbers

- **Heller and Spinneken 2015**, "On the effect of the water body geometry on landslide-tsunamis: physical insight
  from laboratory tests and 2D to 3D wave parameter transformation", Coastal Engineering 104, 113-134,
  doi:10.1016/j.coastaleng.2015.06.006 (https://eprints.nottingham.ac.uk/31243). Matched granular-slide tests in a
  2D flume and a 3D basin, same slides and water depth. Wave amplitude decays as x^-0.30 in 2D and r^-0.67 (along
  the slide axis) to r^-1.0 (off axis) in 3D: the exponent changes by 0.37 to 0.70. Far from the slide the 2D wave
  is easily an order of magnitude larger; in the impact zone, for large slide Froude numbers, the 3D wave can be as
  large as the 2D. Geometric spreading alone gives an exponent change of 0.5, inside their range. (The paper's own
  2D-to-3D transformation was seen only in a snippet and is not used.)
- **Heller, Bruggemann, Spinneken and Rogers 2016**, "Composite modelling of the influence of geometry on
  landslide-tsunami propagation", Coastal Engineering 109, 20-41, doi:10.1016/j.coastaleng.2015.12.004
  (https://eprints.nottingham.ac.uk/34071/). Wave heights differ by up to a factor of 17 between geometries; a
  channel diverging at 7.5 degrees sits about halfway between 2D and 3D, at 45 degrees it is practically 3D.
  Our cap at W / 2 is the parallel-walled box.
- **Worthington jets and crowns are intensive.** Li and Li 2024 (arXiv 2412.16508, preprint): jet height over
  diameter grows with the Froude number of the drop (h/D ~ Fr); Watson et al. 2018 (and McKown 2011, MIT thesis,
  https://dspace.mit.edu/handle/1721.1/67750): jet height proportional to release height, i.e. set by impact speed.
  Crown height scales with We^(5/7) (Dandekar et al., JFM). Both are set by speeds and the body's size, not by the
  total energy, so the law must leave them; the pressure gate does (a jet and a crown are above the surface, at
  zero pressure). The harness checks the splash height does not move.

## What the harness measures

`crates/harness/examples/flatworld.rs` (GPU, headless, the viewer's sandbox and pool start: 400 by 220 px box at
1.5 cm, water 1.65 m deep). Two strikes, each with the law on and off, three runs each (four other agents share the
GPU: medians with the spread):

1. the 64 px sand pour at the middle, 2.5 s;
2. a round into the water at the middle (`impact.rs` strike, the liquid branch fixed below).

Measured: splash height (highest liquid particle above the starting level), the highest the pool's surface rises
anywhere off the source, the settled level (mass check), wave amplitude at two gauges (1.0 m and 2.0 m from the
source) and the crest's arrival times there (its speed, against c_g), and the liquid's kinetic energy.

## The round into liquid (`impact.rs`)

A round entering liquid gave the slice all of its lost momentum (`extrude: false`), while grains gave only the
slice's column of the 3D sphere (#166). The liquid branch now extrudes too: the slice keeps `p_slice`, the share of
an extruded sphere of the share radius. The out-of-slab energy is counted as `unslab_wet_j`, apart from the grains'
`unslab_j` (their drawn-spray budget), so a round through water into a sandy bed does not throw the water's share
as sand. The droplet spray keeps its budget, all the energy lost in the entry zone (`entry_wet_j`): the drawn spray
stands for the whole 3D splash seen from the front. The crown's back-push is scaled by the slice share too, or the
net forward momentum would go below the slice's `dp`.

Rifle round (4 g, 900 m/s) into water, `laws.rs` `the_matter_is_given_the_momentum_the_round_loses`:

| | slice's momentum | given | clipped by the 2.5 m/s cap | fastest push before the cap | KE the cap cut |
|---|---|---|---|---|---|
| before | 3.481 N s (share 1.000) | 3.137 N s | 0.312 N s | 46.5 m/s | 643 J |
| after | 0.458 N s (share 0.132) | 0.454 N s | 0.000 N s | 16.8 m/s | 79 J |

Grains unchanged (share 0.079). The test now asserts the slice keeps under half in every material.

## Bodies are slabs (assessment only; `crates/bodies` untouched)

A body's mass is density times s^3 a pixel (`mask.rs`), the same slab the matter is, so the coupling is
self-consistent per unit depth. Its weight and buoyancy are both per pixel, so whether it floats or sinks, and how
fast, is decided by intensive ratios. What is off is shape: a grenade is a cylinder through the world, so its
momentum per unit depth is 1.5 times a sphere's averaged over its diameter, and it pushes the whole depth of water.
The waves it makes are a local source in the liquid, and the continuum law spreads them like any other. The body's
own motion is a speed and stays. Recommendation: no change to the bodies; if grenade splashes still read large
after this, the place is the body's coupling share, as `push.rs` does for rounds, in the `objects` agent's files.

## Before and after

`FLAT=0` / `FLAT=1 target/release/examples/flatworld <pour|round> <0|1|2>`, the viewer's sandbox and pool at 1.5 cm,
W = 3.60 m. Three runs each (the strike at -2, 0, +2 px); median, then the range. Four other agents shared the GPU;
each run is deterministic on the device, so the spread is the strike's position, not the load.

64 px sand pour, 2.5 s (the law as committed in d6b6f67; `FLAT=0` reproduces the slab bit for bit):

| | off (2D slab) | on (Flatworld) | on / off |
|---|---|---|---|
| highest water over the start level, m (the wall run-up) | 0.722 (0.697-0.725) | 0.645 (0.632-0.684) | 0.89 |
| highest surface rise, m | 0.717 (0.693-0.721) | 0.637 (0.628-0.678) | 0.89 |
| heave over the pool's median level, m | 0.418 (0.408-0.422) | 0.371 (0.367-0.380) | 0.89 |
| settled level, m (mass) | 0.339 (0.333-0.341) | 0.336 (0.335-0.337) | 0.99 |
| first crest at 1 m, m | 0.2182 (0.2098-0.2228) | 0.2110 (0.2096-0.2145) | 0.97 |
| first crest at 2 m, m | 0.1603 (0.1548-0.1608) | 0.1546 (0.1470-0.1555) | 0.96 |
| crest speed 1 to 2 m, m/s | 1.50 (1.40-1.82) | 1.58 (1.43-1.94) | |
| water KE peak, J | 53.6 (52.7-56.1) | 50.8 (49.4-51.7) | 0.95 |
| water KE at 6 s, J | 21.3 (20.9-24.5) | 16.2 (13.9-20.1) | 0.76 |
| particles first and last | 44000, 44000 | 44000, 44000 | exact |

Grenade-sized round (0.4 kg, 64 mm, 20 m/s, 60 degrees down):

| | off | on | on / off |
|---|---|---|---|
| splash (highest water), m | 0.106 (0.106-0.124) | 0.115 (0.106-0.122) | 1.08 |
| highest surface rise, m | 0.093 (0.093-0.107) | 0.089 (0.089-0.096) | 0.96 |
| rise off the source, m | 0.029 (0.029-0.030) | 0.026 (0.023-0.026) | 0.90 |
| heave, m | 0.044 (0.043-0.046) | 0.040 (0.038-0.041) | 0.91 |
| first crest at 1 m, m | 0.0313 (0.0289-0.0385) | 0.0168 (0.0106-0.0197) | 0.54 |
| first crest at 2 m, m | 0.0164 (0.0120-0.0185) | 0.0139 (0.0138-0.0161) | 0.85 |
| water KE peak, J | 0.791 (0.772-0.827) | 0.651 (0.620-0.864) | 0.82 |
| water KE at 6 s, J | 0.350 (0.331-0.429) | 0.312 (0.290-0.387) | 0.89 |
| level, m; particles | -0.003; exact | -0.003; exact | |

The splash is within the off runs' spread: the law leaves free water. The KE columns are all the water's motion,
currents and the round's plunge included, not only the waves; the law takes only the waves' share. An earlier
version that damped the whole column took the pour's late KE to 0.63 and the round's to 0.14, but it also sped a
brick sinking through water by 6 % (`gpu_bodyvisc`), so it was cut to the wave's depth and kept off bodies' flow.

Against 3D, by the law's own geometry: a source of r0 = 0.48 m keeps 0.69 of the amplitude at 1 m and 0.52 at
W / 2, and never less than r0 / (W / 2) = 0.27 of the energy. Heller and Spinneken's 2D-to-3D exponent change of 0.37
to 0.70 gives 0.64 to 0.43 of the amplitude at 2 m from a 0.5 m source; geometric spreading's 0.5 gives 0.5. The
round's 1 m crest at 0.54 is that; the pour's crests are not, below.

**What did not move, and why.** The pour's first crests (gauges at 1 and 2 m) barely change: the first wave is the
displaced water pushed out in the 0.1 s between the sand landing and the source being seen (the onset needs a peak
twice the speed of the water past its run, and the whole pool moves at first). The splash and surface rise of the
pour are the wall run-up 3.3 s in, on top of the level the sand's volume raises: 0.33 m of the 0.72 m is that level,
mass, which no energy law can or should remove. **The heave that reaches the top of the frame is half
displacement.** In 3D a round stream of the nozzle's width brings (pi / 4)(d0 / W) = 0.21 of the slab's sand into a
body of water W deep; the slab gets all of it. That is the nozzle's mass share, a tool decision, for Robin.

Cost: 0.04 ms a frame in the reference pours, 0.10 in honey on a busy GPU; `jp budget` has it as its own line, 0.05 ms
from the overfill solve (ADR 0096).

## Scale (#218) composes

Read on `origin/scale` (5b14055), not edited. W is the world's height in metres, so in pixels it does not change with
the scale, the rule `docs/plans/scale.md` asks for ("a world depth W that is a length in pixels"). The blocks, SEED and
the run are in pixels; r0, r and W grow as the scale k; c_g as sqrt(k), so the loss time W / c_g goes as sqrt(k), on
Froude's clock. One thing does not: the disturbed and seed thresholds are the sleep's `wake_px_s` (8 px/s), which in
m/s grows as k while Froude speeds grow as sqrt(k). At x10 the law needs disturbances 3.2 times stronger, relative to
the motion, than at x1; at x100, 10 times. Fix when scale merges: thresholds as wake_px_s times s / sqrt(k) (Froude), or
an absolute m/s, decided with the sleep's own threshold.

## Plan and hand-over

1. This plan. Done.
2. The `impact.rs` liquid fix. Done (411ca0e). It touches `crates/play/src/impact.rs` and `laws.rs`; if master's
   impact.rs moves (the `objects` agent's weapons), rebase it by hand: the change is the liquid branch's `extrude`,
   the `unslab_wet_j` count and the crown back-push scaled by the share. Checked 6 Nov against origin/master: it
   already conflicts in `impact.rs` (master took objects' frozen-flight and coated-wall work), and in
   `data/budget.toml` and `docs/branches.md` (both adds, keep both) and the committed wasm (rebuild after merging).
3. The law, harness, `[flatworld]`, ADR 0096, backport row, budget line, before/after. Done (2a9f54d and after).
4. Gate green (197 passed, 5 ignored); `jp cases liquid/ impact/ bodies/ --gpu` as before (bodies/slide WRONG at
   139.1457 with the law on and off alike, the rest PASS); wasm committed (066c9fa); published at
   https://pixel-game-4.projects.localhost/b/flatworld/; viewer-check clean (WebGPU, 134 fps, no page errors).
   Stills at peak rise, run 1: ~/Movies/jelly-flatworld/pour-before.png and pour-after.png.

Open, for Robin: the nozzle's mass share (above); the budget transfer from the overfill solve; the scale thresholds;
`[flatworld] on = true` in `data/settings.toml` (off reproduces the old slab exactly). A follow-up worth having: see the
source earlier (a strike's onset at the first tick, before the bulk moves) so a pour's first crest is damped too.

CPU backport: the CPU path is frozen; the law is GPU only. Row in `docs/backport.md`.
