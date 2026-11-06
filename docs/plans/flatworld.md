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
sleep's 8 px regions (4 by 4 cells). A region is disturbed when the mean speed of its matter under pressure is over
the wake speed (`settle.wake_px_s`, the engine's own line between rest and motion, so it follows whatever the scale
work does to it). Each region keeps the distance r from its disturbance's source and the source's half-width r0:

- a region that stops being disturbed forgets them;
- a disturbed region keeps the shortest of its own r and each disturbed neighbour's r plus the step between them
  (a distance through the disturbance, so a continuous pour stays the source while its waves spread from it);
- a disturbed region with neither is a new source. The run of new sources along its row, all disturbed this tick
  with no disturbed neighbour last tick, is the source: r0 is half its width, r the distance from its middle.

c_g is the deep-water group speed of the wave the source makes, its length taken as twice the source's width
(lambda = 4 r0): c_g = (1/2) sqrt(g lambda / 2 pi) = (1/2) sqrt(2 g r0 / pi). For the 0.96 m pour, 0.87 m/s. This is the
one assumed number; the harness measures the crest speed between two gauges to check it. A wrong c_g changes the
exponent (E ~ r^(-c_g / c_true)), so it matters.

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

## Plan and hand-over

1. This plan. Done.
2. The `impact.rs` liquid fix. Done.
3. Harness, before numbers; the law (`crates/gpu/src/flatworld.rs`, `shaders/flatworld.wgsl`: mark, spread, copy, damp,
   once a tick in `tick_ops`), a `[flatworld]` setting, ADR, CPU backport note, budget; after numbers; stills.
4. Gate, wasm, publish, viewer-check.

CPU backport: the CPU path is frozen; the law is GPU only. Row in `docs/backport.md`.
