# The wisp (pixel-game-4#247)

What the small orange square above a molten-glass pour is: Robin saw it on the master viewer at
https://pixel-game-4.projects.localhost/?scale=10&start=tankfield (forest backdrop, HIGH, x10). It is a lit square
about 7 screen px (about 4 world px), hovering, drifting off and diving back into the pour.

## Status (hand-over, 6 Nov 2026)

Investigation part-way; no fix yet. Stopped at the usage cap with disk at the 8 GB floor. Branch `wisp`, worktree
`~/Projects/pixel-game-4-wisp`. Nothing in the engine or viewer has changed.

## Ruled out, with data

- Gun debris (`debris.js`) and impact sparks (`sparks.js`): 0 fragments, 0 hot sparks, 0 sparks, 0 dust in every
  sample of three pour runs with no gun fired (`docs/plans/wisp-run3.csv`), yet run 3 ends with two orbs on screen.
  A debris piece is also under 1 px at x10 HIGH.
- The cursor badge (`cursor.js`): a 32 px dark tile beside the pointer; in Robin's 20:13:14 frame the orb is at
  (1440,531) and the pointer at about (1120,470).
- A single gas pixel: fire lives 0.25-0.6 s, sparks 0.6-1.4 s (`gas.wgsl`); the orb lasts tens of seconds.

## Found

Run 3 (`tools/wisp-probe.mjs`, HIGH, forest, 120 s pour sweeping x 0.3-0.9 at brush 48, then 120 s watching; world
816 x 448 px, y up) ends with two orbs on screen (screen 541,555 and 357,358, canvas 343..1503 x 57..695):

- Orb B, world (10, 237): a real molten-glass cluster (materials 37/38) stuck on the left wall about 130 px above
  the pour, from t = 119 s to the end (120 s), within 1.4-2.2 px of the same spot (`nearest_cluster_to_orbB_px`).
  The pour never came within 150 px of that wall. So matter got there through the air and stays on the wall
  against gravity.
- Lone particles fly far faster than anything in the pool: watch samples 43-45 show one particle rising
  (154,98) -> (181,377) at 39-52 m/s, and samples 67-68 one at (525,373) -> (538,213) at -34 to -38 m/s, both
  well after the pour ended, with the pool's clusters moving under 2 m/s. 50 m/s upward would carry a particle
  127 m; the world is 34 m tall. That is a spurious net force on a lone particle, and is the leading candidate
  for how matter reaches orb B's wall and for the orb's "mouse-like" motion.
- Orb A, world (139, 98): no particle within about 90 px in the copy at the end. Either the copy (a few frames old,
  small clusters only) misses it, or it is drawn by something other than particles (the gas/air ring, an object).
  Unresolved.
- Particle count falls while nothing pours: 98514 -> 97422 over the 120 s watch (1.1%), and 41774 -> 41594 in
  run 2. Cause unknown (glass solidifying into ground? deletion at the box edge?); worth its own check, since mass
  should stay exact.
- Robin's 20:13:14 and 20:13:21 frames show the pause button as play (paused) while the orb moved between nearby
  frames. If that holds, part of what he saw moves without engine ticks (only the backdrop and DOM overlays
  animate while paused). Not yet reconciled with orb B being real matter.

## Pass 2 (6 Nov, wisp-agent)

Corrections from Robin's caller: his frames do not show the sim paused (the pour surface changes between them), and
debris.js is out (0 debris in the pour runs).

Headless cases, `data/cases/33-wisp.toml`, `jp cases wisp --gpu [--scale 10] --print`:

- `wisp/glass-pour`, `wisp/glass-sweep` (three spouts, 8 s each, 40 s, 11520 particles): at 7.5 mm the fastest
  particle is 3.0 m/s (fall from the spout 3.4); at x10 (7.5 cm) 13.8 m/s while pouring (fall 14.4 m/s) and under
  1.2 m/s from 2 s after the pour stops; `detached` under 0.5 % throughout, air at most 3.4 m/s. No spurious force on
  the jp-sim GPU path, air on. So the 34-52 m/s lone particles of run 3 come from something the headless cases lack:
  the live path (jp-webgpu), the tankfield terrain, the viewer's hose pour (live/pour.rs `jet`, Bernoulli speed), or
  the size of the pool.
- `wisp/drop-on-wall`: a 3x3 px drop on the left wall slides 10 px in 4 s at 7.5 mm and 20 px in 10 s at x10, cooling;
  it never rises or leaves the wall. At 7.5 mm it freezes to glass by 9 s.

#249 (1.1 % particle loss): the drop case shows the mechanism. Freezing molten glass (2350 kg/m3) into glass (2500)
retires 1 - 2350/2500 = 6 % of the particles that change (heat.wgsl, the `ratio < 1` branch, pixel-game-4#149), so the
mass is kept: 9 particles become 8 the moment the last freezes. Run 3's 98514 -> 97422 (1092 fewer) needs about
18,000 particles frozen over the 120 s watch, about 18 % of the glass. Not a loss of mass; the count falls by design.
To confirm in the viewer: count the glass and molten glass separately across the watch (run 4 records materials).

### Exact duplicates: the wisp is a stack of particles at one point

`tools/wisp-probe.mjs` now records `dup` (groups of particles with bit-identical x, y, vx, vy) and `fast` (over
10 m/s or under 3 neighbours) per sample. In the viewer's tankfield at x10 (`?scale=10&start=tankfield`, HIGH):

- run 4 (90 s pour, 60 s watch): groups of thousands at one position and velocity, e.g. 9893 particles at
  (204.42, 138.47) moving (-1.93, -47.1) m/s, 5321 at (117, 52) at (15.22, 0), one group at vx 235 m/s.
- run 5 (60 s pour, 60 s watch): the first duplicates appear at 21.8 s (15 groups, 51 particles) and grow to 3143
  particles in 226 groups by 120 s; the biggest, 323 particles at about (104, 60), holds from 45 s; another of 258 at
  about (714, 108). The two tanks (starts.js TANKFIELD, x 35 and 363) are roughly at both places if the probe coordinates are
  at d = 2; not checked against the body pixels.

Two particles at the same point with the same velocity get the same grid weights, so they move identically for ever:
an MPM stack never spreads. A few hundred stacked particles are one point mass of a few hundred particles' weight,
which pushes through the glass and the air like a heavy bead, the "doesn't follow the air, dives back under" orb.
The fast entries in run 3 (34-52 m/s, "alone") are very likely the same stacks (not checked particle by particle): `detached` counts neighbours by pixel, and a
stack has none but itself.

Where they are made: bodies.wgsl `push` (line 119) puts every particle a body overlaps at the centre of the nearest
open pixel, at the body's velocity there:

    p.x = vec2<f32>(P.ox, P.oy) + (vec2<f32>(vec2<i32>(x, y) + best) + 0.5) * P.s;
    p.v = point_v(word - 2u, p.x);

Every particle in one body pixel lands on one point with one velocity: an exact duplicate, made every substep a
body moves into fluid (a tank's hull and tracks in a glass pool). cross.wgsl spawn also places at pixel centres and
is a second possible source (below). The case harness's bodies do not plough fluid (`wisp/glass-on-body` settles
its bodies within 1.25 s and `coincident` stays 0), so the reproduction is a GPU test on the coupled path,
`crates/harness/tests/gpu_wisp.rs`: a brick disc (radius 8 px) sinking through a pool 160 px deep at 1.5 cm pixels,
64000 particles, counting particles that share a bit-identical position every 0.5 s.

| push | molten glass, 2 s | water, 2 s |
|---|---|---|
| pixel centre (master) | 203 -> 208 | 211 -> 318, growing as it sinks |
| whole pixels, own offset | 194, flat | 194, flat |
| own offset turned by an index hash (the fix) | 0 | 0 |

The 194 left with the offset alone are particles filled at pixel centres: they all have the same offset, so two body
pixels sending to one open pixel still merge them. The fix (5cd1cf2) keeps the particle's place within the pixel,
turned by a hash of its index (PCG's multiplier 747796405 and increment 2891336453), and still lands it in the same
open pixel at the body's velocity. It adds no clamp and no speed limit.

Other placements, read for the same fault (6 Nov):

- cross.wgsl `spawn` (the flats' exchange): puts particles at pixel centres, the k-th of a tick k rows above the
  column's surface, so within a tick none coincide. Across ticks a new one can land on the centre where an
  earlier one still sits at rest. That is a possible source, unconfirmed, and it applies only to the overhead flats.
- live/pour.rs `pour_rows` and `jet` (the pour and the hose): one particle per pixel per row, with rows a pixel
  apart along the stream and moving, so they do not coincide.
- shapes on origin/shapes, `shape::spots`: n particles in a pixel go to distinct cells of a g by g grid, with a stride
  coprime to the cell count, so they do not coincide. Before this fix, though, push would have merged all n of them
  into one point the moment a body overlapped a packed pixel.

## Next steps

0. Find the second, smaller source of stacks by the right-hand tank (results below), then rerun the probe.

### Results of the fix (6 Nov)

- Gate green at be11c1f: 240 passed, 0 failed, 5 ignored. That needed `gpu_bodyvisc`'s water sink reference moved
  from 1.462 to 1.595 m/s (separate commit, band unchanged at 0.0715). With the fix off on this base it reads 1.432;
  with it on, 1.595, nearer the inertial terminal 1.67. Worth a look before merging.
- Suites liquid, granular, rest, settle, melt and bodies with the fix off and on: identical PASS/WRONG lists, no
  flips. The WRONGs (rest heaps' flicker and us_pixel, settle heap/gate/drain/sand-on-water, granular sand-repose,
  flour/water, soil-on-snow, phase/sand-melts-to-glass, bodies/slide) are there with the fix off too.
- build-web --single: only the GPU wasm changed (jp.wasm identical, so the CPU path is unchanged). Published as
  /b/wisp/ at 3cab08c, both wasm files cmp-identical, viewer-check clean.
- Probe run 6 on https://pixel-game-4.projects.localhost/b/wisp/?scale=10&start=tankfield (60 s pour, 60 s watch,
  HIGH), against run 5 on master:

| | run 5, master | run 6, fix |
|---|---|---|
| first duplicates | 21.8 s, during the pour | 63.1 s, after the pour |
| at the pour's end (63 s) | 903 particles in 70 groups | 0 |
| at 126 s | 3143 in 226 groups, biggest 323 | 175 in 46 groups, biggest 74 |

  What is left is a second source, all by the right-hand tank (x 700-765, y 70-110 world pixels): sand (material 3)
  at rest at (705.00, 77.36), growing from 2 at 63 s to 74, and molten glass (37) at (759, 105) and (761, 100), at
  v about 0. Run 5 had its largest stacks in the same place (258 at (714.15, 107.89)). Not push: push now gives
  every particle its own place. Unread suspects: how the vehicle's tracks and hull meet the matter (vehicle.rs, off
  limits to this branch), and whatever puts particles on exact pixel corners at rest.
1. Re-run `tools/wisp-probe.mjs` with the cluster filter widened to the walls and the full per-particle record of
   any particle over 10 m/s in the watch phase (id-less, so track by nearest neighbour between samples); find
   where the fast ones start (the pool's surface, the tank, the wall) and what is under them (`Field.code`).
2. At the start point, read the engine's forces: likely suspects are the wall/ground contact of a lone particle
   (one particle's grid cell has no neighbours, so APIC's affine term or the contact projection can blow up),
   surface tension or cohesion on an isolated particle, and the viscosity FUDGE (2000 Pa s) on a particle with
   no partners. Compare with the runaway guard's threshold, which these speeds stay under.
3. For orb A, add a gas/air readback or toggle `temperature_view` and `clear_air` while it is on screen.
4. Pause the sim with an orb on screen and take two frames 2 s apart: if it moves, it is not engine matter.
5. Then fix at the cause, with a `tools/*-check.mjs` that pours, waits 60 s and fails on any particle over a
   sourced speed bound (free fall from the pour height) or any cluster resting on a wall above the pour.

## Keeping it as a deliberate effect

Robin likes it ("some sort of insane emergent little wisp"). If it is fixed as a bug, keep the look as a feature:

- An ember that rides a liquid's flow: a visual-only piece in the viewer layer (beside `sparks.js`), seeded from a
  hot liquid's surface where the surface velocity is high, moved by `motion.js` with the liquid's velocity sampled
  from the copy (`view.copy()`) plus a small curl-noise wander, so it hovers and drifts rather than following
  the wind.
- Drawn as the engine draws hot glass (a lit top row, a darker bottom), 3-4 world px, 'lighter' blend, cooling
  colour by its own temperature; it dives back when its temperature falls below the liquid's or after a sourced
  life (a glass droplet's cooling time at that size).
- One at a time per pour, rare, so it stays a moment rather than a particle system.
- Never real matter: it carries no mass, so the mass rule and the guards are untouched.
