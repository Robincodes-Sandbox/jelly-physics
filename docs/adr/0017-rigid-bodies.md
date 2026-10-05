# 0017 Rigid bodies of pixels: rapier2d, rectangle contact, tolerances in pixels

Status: accepted, 2026-10-05. Settles the solver choice of brief 5.5 and amends 5.5's shape fitting and one test of
11.1 item 3.

## Context

Robin's direction for the restart: rock and wood tumble and fall as objects and break back into pixels and particles,
with behaviour from material properties. Brief 5.5 gives three solver candidates and the 11.1 spike tests. The play
pixel is 1.5 cm (ADR 0015), so a hand-sized stone is 8 px and a plank 2 to 4 px thick.

## Decision

1. **Solver: rapier2d `=0.35.3`**, `default-features = false`, features `dim2, f32, std, block-solver,
   enhanced-determinism`. Pure Rust, so native and wasm build with no C toolchain. `enhanced-determinism` forces
   libm maths through simba, parry and glamx, which is ADR 0004's rule. There is no `parallel` feature, so thread
   count cannot change a result. 0.36.0 is younger than the 14-day install guard. Box2D v3 needs a C compiler for
   wasm and a binding. A purpose-built solver means owning contacts, manifolds, islands and CCD before any toy exists.
   Either stays possible behind `jp-bodies`' API if rapier fails a later test.
2. **A new crate `jp-bodies`**, rank 3 beside the matter solver. A body is a pixel mask in its own frame: row 0 is
   the bottom, the origin the bottom-left corner of pixel (0, 0). Mass, centre and inertia come from the mask in
   f64 (5.5). rapier gets them as additional mass properties. Its colliders have density 0, so the mask is the only
   source of mass.
3. **Contact shape: rectangles, not contours.** Maximal runs along each row, merged up while the ends match, one
   compound per material, so each keeps its own friction (tan of its friction angle) and restitution. This is exact
   to the mask rather than within half a pixel. No flat top or bottom face has an internal seam, and it needs no
   decomposition step. Static ground is the anchored world pixels as the same rectangles, one compound per material
   and chunk (64 px), rebuilt for a chunk when that chunk's pixels change (`Chunk::revision`, bookkeeping, not
   hashed). Brief 5.5's marching squares plus decomposition stays the option if rectangle counts get large for
   ragged masks.
   - Per chunk, an edit costs its chunk, not the world, and wakes only bodies touching that chunk's ground. Rebuilt
     whole, the first fill anywhere woke all 2,014 bodies in the sleeping bench.
   - Rectangles side by side leave seams, at chunk edges and between ground materials, and a sliding body catches
     on them. A contact hook drops any ground contact that leaves through an internal face, one where the pixel
     across it is ground too (`seams.rs`). The pixels decide, as a chain shape's ghost vertices would.
4. **Tolerances from the pixel, in metres.** `length_unit` 1. Slop 0.02 px, speculative margin 4 and contact reuse
   10 times that. The speed cap is 400 m/s. Eight substeps a tick (480 Hz). Contact spring 120 Hz with damping
   ratio 10, the same for dynamic and static pairs.
   - rapier's defaults (30 Hz, 60 Hz on fixed) let a 20-stack of 8 px rock boxes compress 8.8 px. Stiffer springs
     at 4 substeps topple it.
   - The stiffest spring that holds the stack is about a quarter of the substep rate: 120 Hz at 480 Hz stands; 240
     Hz at 480 Hz and 120 Hz at 240 Hz both topple.
   - At 120 Hz the whole stack compresses 0.57 px, settled within the first tick and still from then on.
   - Real rock would compress by nanometres. What is left is the solver's compliance and is reported as that.
5. **Continuous collision per tick.** rapier sweeps every fast body against fixed ground. A body flagged for CCD (a
   bullet) also sweeps against dynamic bodies, but never against another bullet.
   - Flagging every body therefore let a 100 m/s stone pass through a plank. A body is now flagged only on a tick it
     crosses more than half its thinnest side.
   - A bullet also wakes every sleeping body its path may reach before the step. A body woken during a step does not
     have its resting contacts in that step's solve, so a struck sleeping plank fell 16 px into its posts while an
     awake one held.
6. **Commands.** `Body { material, rect, launch }` makes one solid rectangle a free body. `Push { point, force,
   ticks }` is a steady force at a point fixed in whichever body covers it: a finger, a gust, a board. Forces are
   cleared after each step, and torque is taken about the mask's centre, which a body added this tick already has.
   `Family::Fixed` is renamed `Solid`: painted, a solid is anchored world pixels; spawned or broken off, it is a
   body.
7. **The tick (ADR 0007):** commands, pours, pushes, rigid step, matter step, leaving the world. A body whose centre
   falls below y = 0 leaves, and its mass goes to `outflow_kg`.
8. **Brief 11.1's "a tall stack pushed at the top topples as one" is recast.**
   - Pushed only at the top, the joint below the top block needs the least force, so the top block tips first. Real
     blocks do the same.
   - Loaded along its height (a board against its side, or wind), the base joint has the largest moment. The whole
     stack tips at f per block = m g w / (n h); the joint k blocks from the top needs n / k times that. The stack
     goes as one, and that is the test.

9. **The hand.** `Grab`, `Hand` and `Release` commands: the pointer holds a point of a body and pulls it with a
   critically damped 4 Hz spring on the body's own mass, plus its weight. The pull is capped at 300 N, a person
   lifting with both arms. A stone follows the pointer and can be thrown; a 33 kg boulder (322 N) stays down and
   can only be dragged. Erase removes bodies whose centre is in the rectangle. In the viewer, a solid makes a body
   (drawn as a rectangle) or ground, chosen beside the palette, and pressing on a body takes hold of it.

10. **Per-tick work follows the awake set.** Our own loops (bullet flags, clearing forces, bodies leaving the world)
    walk rapier's awake bodies plus those added since the last step, and take a body mutably only to change it.

## Consequences

- `tests/rigid.rs`, all at 1.5 cm, all pass:
  - a 20-box stack moves under 0.5 px and stays upright for 60 s, then sleeps;
  - a 105-box pyramid moves under 1 px in 20 s;
  - a 8 by 64 px block stands at 0.9 of the tipping force F h = m g w / 2 and falls at 1.1 without its pivot
    sliding;
  - an evenly loaded 8-block stack keeps every block within sin 0.035 of the base's tilt at 20 degrees;
  - a 2 px stone at 100 m/s stays above a sleeping 2 px wood plank on two posts, and the plank sinks under 1 px;
  - the topple scene repeats bit for bit;
  - the hand lifts an 8 px stone to 0.3 m within 3 cm and leaves a 60 px cube on the floor;
  - an 8 px rock box at 5 m/s slides across two chunk seams and stops 0.9 percent short of v^2 / (2 mu g), lifting
    0.001 px. Without the seam hook it flipped over at the first seam.
- Topple scene hashes match native and wasm: `186d96d4bb08e798` at 300 ticks, `36bf2ca6f9d21c6e` at 600 (they
  changed with the per-chunk ground; before, `a0750bc7e51745d7` and `193bc0f1569728c5`).
- **2,000 sleeping bodies (brief 10), `jp bench bodies 2000 5`: PASS.** The active screen is the sandbox in use: the
  topple scene's first 2.5 s with a 40 px water pour, about 6.4 ms a tick. Beside 2,000 sleeping rock boxes it is
  0.9 percent slower, and 3.6 percent beside 4,000. Machine noise on this scene is of the same size, about 10
  percent between runs. The rigid solver alone is shown too: the topple goes from 0.011 to about 0.04 ms a tick, 15
  ns a sleeping body, all of it rapier's contact-graph upkeep while anything is awake. With everything asleep the
  2,000 cost nothing measurable. Before this work they cost 65 us a tick even when asleep, and the first ground
  edit cost 5.5 ms and woke them all.
- Particle-only hashes are unchanged (dam break, sand pour and strata at 0.05 m, 200 ticks). Wood (500 kg/m^3,
  22 degrees) and brick (1900 kg/m^3, 31 degrees) are appended to the table. Rock gains restitution 0.3 and its
  brief 5.5 friction angle, 33 degrees.
- The topple filmstrip went to Robin (ROBIN-TODO 6): `jp film 4 0.015 6 public/report/restart/topple.mp4 0.05 3`.
- Still open for item 3: a hinge and motor driving a wheel. Contacts between bodies still have internal faces
  where a ragged mask splits into rectangles; the seam hook covers the ground only.
- **Fracture (not built) needs its own ADR.** Brief 5.5's sigma = J / (dt_c A_c), with dt_c one step, ties strength
  to the tick rate. The proposal is the elastic transit time instead, dt_c = 2 L / c with c = sqrt(E / rho): a
  material property, not a solver one.
