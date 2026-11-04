# Jelly Physics v4: the brief

Written 2026-10-05, from Robin's direction and three earlier attempts. This is the only thing v4 inherits from them:
no code, no file layout, no identifiers, no data formats, no decisions. Where this brief recommends a method, it gives
the reasons so it can be judged on its merits, and a spike can overturn it.

**Read order.** Parts 1 to 3 at the start of the first session; part 4 before designing any architecture; the
family in part 5 before working on it; parts 6 to 9 before building the harness, the renderer or the tick; part 10
for the plan. Later sessions search it by heading.

1. What we are making (Robin's vision)
2. The scope, in full
3. Why three attempts stalled, and the principles that follow
4. Structure: layers, data, the tick, determinism
5. The physics, family by family: model, constants, algorithm, pseudocode
6. Couplings and conversions between families
7. Rendering
8. Interaction: tools, editor, weapons, machines, life
9. Verification: how we know it is right
10. Performance budgets
11. Plan: spikes and milestones
12. Open questions for Robin
13. Sources

---

## 1. What we are making

A 2D physics toy where the pixel is the building block of everything, and every material behaves like the material it
is. Robin's words, collected:

- "Each type of material needs to look like that material." Water sloshes, with actual liquid mechanics. Rock does rock
  mechanics. Soil does soil mechanics. Fire has turbulence: it licks sideways, it puffs, it burns until its fuel or its
  air runs out, and it does that slowly.
- "Rather than just treating everything as pixel simulations, a broader understanding of how everything works."
- The pixel is still what you see. World pixels are axis-aligned. Pixels that belong to a thing are drawn rotated with
  it and stay crisp.
- Things are objects: a rock, a plank, a tree, a creature. They stack, topple as a whole, roll, and break down,
  finally to single pixels that join the world.
- Nothing hangs in the air that should fall. No pillars where there should be heaps. Broken rock lies in irregular
  piles, like shale.
- Later: solid jelly creatures with skeletons and muscles, driven by life graphs; a cursor that is a weapon; machines.
- The game it grows into is a tower-defence game. **Native is the game; web is a showcase of the engine.**

The test of all of it is Robin's eye: a scene that looks wrong is wrong, whatever the numbers say, and when that
happens a check is missing.

The reference for the creature look is `docs/reference/jelly-toy.png`: a glossy, translucent green jelly toy with five
rounded lobes (two arms, two legs, a head lobe) and a single grumpy eye with a heavy brow line. It is smooth, lit like
a 3D object, and soft-looking.

---

## 2. The scope, in full

Everything Robin has asked for across three versions, restated as outcomes. Nothing here prescribes how. Milestones
are in part 11; items marked *later* are in scope but not early.

### 2.1 Matter and the world

- **Two kinds of pixel.** World pixels sit on the grid, never rotated. Object pixels belong to a body and are drawn
  rotated with it, nearest-neighbour, so they stay crisp at any angle.
- **Pour or drop, by material.** Matter with no shape of its own (water, oil, lava, brine, sand, gravel, dirt, snow,
  ash, salt, gunpowder, gases) is poured as world pixels. Things (stone, brick, wood, ice, glass, metal; later trees,
  grass, creatures) are dropped as objects. Pouring must look like a continuous stream, not a spray of dots.
- **Dropping things.** Hold to grow the object; drag to outline a custom shape; a modifier anchors it as fixed terrain.
- **Things behave as wholes.** A stack topples as a whole. A thing rolls, slides, tips, rests at its contact points.
  Damage edits its pixels and its shape follows. Breaking makes smaller objects, and a single pixel becomes a world
  pixel.
- **Collisions look right at the pixel scale.** A rock on rubble touches the rubble's actual pixels. No visible gaps,
  no sinking into the ground.
- **Nothing floats.** A thing painted in the air falls. Ground undermined from below fails.
- **Compressibility per material.** Snow compacts, sand barely, rock not at all.
- **The world is sparse and as big as needed.** You can zoom in and out. Cost follows activity and object count,
  never world size. A settled world of any size costs almost nothing.
- **No silent throttling.** When there is more work than time, simulated time slows down. Work is never dropped,
  because dropping it would change the outcome.
- **The camera never changes the physics.** A replay gives the same result wherever you looked.

### 2.2 Liquids

- Liquids have pressure. A pool levels. A U-tube equalises and oscillates on the way. Water released from a dam runs
  out across the floor at the speed real water does, and a released column collapses in about a second, not ten.
- Water sloshes: a disturbed tank rocks back and forth for many periods and settles.
- Liquids layer by density. Oil sits on water. Brine sinks.
- Viscosity is per liquid. Lava creeps; water does not.
- Wood floats at its draft and bobs. A body sinks or floats by its density.
- Splashes scale with impact. A rock dropped into a pool throws a splash and a wave.
- Water weight pushes stacks over. A dam fails under a high enough head.
- Gas rises through liquid as bubbles.
- Liquids are drawn as liquid: a continuous surface, depth darkening, foam where it breaks. Never as noise.

### 2.3 Granular matter and soil

- Each material heaps at its own angle: sand, gravel, dirt and ash differently. Never one angle for everything, never
  spires.
- Sand streams from a pour. An hourglass of sand drains at a constant rate.
- Damp sand clumps and stands steeper; saturated sand slumps.
- Snow drifts in the wind and compacts under load: snow to firn to ice.
- Gunpowder is a dust that burns fast and pushes.
- Grains carry their colour as they move: a striped pour folds and shears, it is not repainted.

### 2.4 Rock, ground and geology

- Load, compaction, undermining and collapse. An overhang holds up to a span its rock allows and then fails.
- A cut in soil stands to a height its soil allows and slumps above it.
- Erosion: flowing water picks up grains and drops them where it slows. A lake that overtops its rim cuts a channel
  and drains.
- Saturated soil is weak.
- Rock breaks into irregular pieces, biased to where it was struck. Fresh faces look fresh.

### 2.5 Heat, fire, air

- Heat everywhere: conduction, phase changes with latent heat (melt, freeze, boil, condense), thermal shock that
  cracks brittle things.
- Ambient defaults to a sane 20 C; water does not freeze on spawn. Temperature falls with height.
- Fire is turbulent, licks sideways, puffs, and burns until its fuel or its air runs out, slowly. An oil pool fire
  burns for minutes.
- Quenching a fire heats the water and makes steam.
- Wood chars and burns through; a branch falls when its joint burns away.
- Wind exists and moves light matter, snow, smoke and flame.
- Lava pools crust over as they radiate.

### 2.6 Things in the world (*later*, after the defining scenes)

- **Trees**: trunk and branches joined so they can break; rooted, and falling when their footing goes; burning
  through pixel by pixel.
- **Grass and small plants**: sway in the wind, bend when something passes, cheap until cut, burnt or blown loose.
- **Machines**: wheels, conveyors, platforms, hinges, motors, springs, pistons, doors, seesaws, pulleys.

### 2.7 Jelly creatures (*later*)

- A jelly is a sculpted soft continuum with a skeleton and muscles.
- It burns, scorches, freezes and shatters, melts and droops, bursts, tears, can be cut.
- Damage limits how it moves. Trapped jelly fights to get free.
- The creature preset is the reference toy: five lobes, one grumpy eye, glossy translucent green.
- **Life graphs** drive it: sensors, oscillators, reflexes, actuators, wired as a graph. Evolution comes later still.

### 2.8 Weapons and tools (*later*)

- The cursor is the weapon. Recoil, magazines, reloads, spread that blooms under sustained fire and recovers.
- Projectiles are swept: they never tunnel through thin things.
- Weapons are composed from data (trigger, feed, barrel, projectile, payload), not coded one by one.
- A click that lands during cooldown still fires when the weapon is ready (a short press buffer, about 0.12 s).
  Actions fire on the input event, never by polling button state per frame; a click can press and release inside one
  frame.
- Pointer jumps (entering the window, teleports) are not motion and must not swing the aim.
- Editor tools: pour, drop, outline, anchor, erase, heat, cool, inspect, explain.

### 2.9 Look

- Rendering by phase: liquids as surfaces, grains as grains, solids as crisp pixels, gas as soft volume, flame by its
  temperature.
- A lit world: light and shadow, light shafts through smoke and water.
- Bodies drawn as lit 3D volumes, not flat sprites.
- UI: terse inspector text, sharp corners, no emojis, nothing that looks generated.

### 2.10 Engineering outcomes

- Deterministic: the same inputs give the same result, bit for bit, on the same build. Replays. A physics version
  stamped on saves and replays.
- Conservation: nothing is deleted to stand in for physics. Mass is exact; energy is accounted.
- Every tunable is data with a unit.
- A level and scene harness that runs headless, records series and judges them; a viewer that shows the same scenes.
- **Explain**: point at anything and the engine says why it is doing what it does (which forces, which state, which
  rule of its family).
- Native first. Web runs the same mechanisms at smaller scale, with the same behaviour bands.

---

## 3. Why three attempts stalled

Each attempt got further than the last and stopped on a deeper version of the same problem. This part is the
analysis, written as causes and principles. None of the earlier code or structure is to be consulted.

### 3.1 v1: a falling-sand prototype in two languages

A TypeScript and AssemblyScript cell sim with a WebGPU renderer. It got far and then stalled. The causes, by cost:

1. **No spec.** Behaviour was added by conversation and lived in code. Nobody could say what the system was supposed
   to do, so nothing could be tested against intent.
2. **Two physics worlds.** Cells in one runtime, creatures as point bodies in another, poking the grid through a few
   hooks. Liquids did not flow around bodies; bodies did not sit in liquids. Every interaction was a special case.
3. **Data copied by hand across a language boundary.** Layouts duplicated between the host and the shaders broke
   silently.
4. **Verification by screenshot.** Tuning loops looked at pictures; regressions in feel went unnoticed.
5. **God objects.** One class owned tools, input, sim, renderer, weapons and UI. A 2,000-line sim file.
6. **Magic constants** edited in place, their reasons lost.
7. **Context bloat.** The project notes grew until every session paid for them.
8. **Performance found late,** after the hot paths were built around closures.
9. **The creature did not look like the reference.** A union of circles, not a smooth lobed toy.
10. **The core mechanics were deferred forever:** objects that topple and rotate, bodies in the grid, projectiles
    that cannot tunnel.

### 3.2 v2: a disciplined cell engine that imitated objects

v2 fixed the process (specs, determinism, data tunables, small files, recorded series) and stalled on the model.

1. **Objects imitated by cell rules.** Seven separate rules tried to make cells behave like rocks; a stack still could
   not topple as a whole, and a stone pour built a spire four times taller than wide.
2. **No liquid pressure.** Water moved by local swaps, so U-tubes never equalised and buoyancy was faked.
3. **Deletion standing in for physics.** Matter vanished to resolve situations the rules could not.
4. **Rules multiplying.** Each new rule had to step around the old ones.
5. **Sleeping changed physics.** Heat stopped in sleeping regions.
6. **Green tests overstated the engine.** Measures were trusted before anyone checked them against the recorded
   series.
7. **A method chosen on cost,** whose look Robin then rejected.
8. **One crate of nearly 6,000 lines.**
9. **The hardest mechanism was deferred** while easier ones were polished, which was v1's lesson 10 again.

### 3.3 v3: objects became bodies, loose matter stayed dice rolls

v3 made every thing a rigid body and kept loose matter as a cell automaton whose behaviour came from probabilities:
"chance per scan that sand slides diagonally", "chance per scan that water holds still". Frame-by-frame review of its
scenes showed:

- water mounded and slumped like jelly: one second after release a 4 m column was still 80 percent of its height;
- every powder heaped at 45 degrees whatever it was, and a held pour grew a 50 to 70 degree spire;
- oil heaped like a powder beside the water instead of floating on it;
- liquids were drawn as noise, because each pixel chose its own colour variant at random;
- a liquid-pressure patch (cells exchanging mass down a pressure difference) levelled a pool in 22 seconds where real
  water takes about one.

The plan was to fix these one family at a time, a rule per symptom, which is how v2 stalled.

### 3.4 The root cause

**The pixel is the right unit for what you see and for counting matter, and the wrong unit for deciding how matter
moves.** Water moves by pressure across the whole body at once. Sand moves by friction between grains under load.
Rock fails by stress through the solid. Fire is hot gas rising and the air it stirs. A pixel looking at its eight
neighbours can see none of that, and no tuning of local rules will make it.

A second cause sits under all three: **each version started from the last one's structure.** v2 copied v1's
assumptions about cells; v3 kept v2's grid, scan and data formats and bolted bodies on. v4 starts from physics and
from this brief, and from nothing else.

### 3.5 Principles

These are binding. A proposal that breaks one needs an ADR and Robin's agreement.

1. **Mechanics by family.** Every material belongs to a family (liquid, granular, rigid, gas, jelly; heat applies to
   all). The family names the mechanics; the material gives the constants, in SI units, from measured values. No
   behaviour is a probability per pixel.
2. **The pixel is the unit of matter, not of motion.** Pixels are what is drawn, counted and stored at rest. Motion
   comes from the family's solver.
3. **Physical laws are the tests.** Every family is banded against a known law or experiment (part 9). A scene that
   passes its law looks right; one that looks wrong with every check green has a missing check, and that check is
   written before anything is fixed.
4. **The defining scenes come first.** A stack topples, a dam breaks, a tank sloshes, wood floats, sand heaps at its
   angle, oil burns down. No breadth of materials until these pass.
5. **One mechanism, one contract.** Each solver reads named state and writes named state. A new behaviour that needs a
   special case for an older one is a design smell: stop and write an ADR.
6. **Conservation.** Nothing is deleted to stand in for physics. Mass is exact in integer units; energy is accounted
   and banded. Every conversion between families conserves both.
7. **Sleeping is exact.** Sleeping is an optimisation. A parity test runs every scene with sleeping off and compares.
8. **Determinism.** The simulation has no clock, no GPU, no platform maths, no thread-count dependence.
9. **Data, with units.** Every tunable lives in data with its unit and its source. No magic constants.
10. **Small modules, one-way dependencies.** Soft limit 400 lines a file, hard 600. Layers depend downwards only.
11. **Measure early.** Each solver has a benchmark with a committed budget from the moment it exists.
12. **Show the look early.** A choice that affects the look gives Robin a filmstrip before it is built on.
13. **Decisions do not sit open.** A decision blocking the next milestone gets a spike and an ADR inside that
    milestone, and Robin gets one clear question.
14. **Honest reporting.** The verdict shown to Robin is the worst of everything judged. A known failure is shown as
    wrong, with its numbers.

---

## 4. Structure

High-level guidance. Names here describe roles; choose the actual crate and module names fresh.

### 4.1 Language and platform

**Recommended: Rust, with wgpu for rendering, compiled natively and to wasm.** Reasons on the merits:

- one language for simulation, tools, harness and both platforms, so no data crosses a language boundary by hand
  (v1's lesson 3);
- predictable performance with data-oriented layouts and no garbage collector;
- floating-point semantics that can be made deterministic (no implicit fused multiply-add; a pure-software maths
  library for transcendentals);
- wgpu runs on Metal, Vulkan, DX12 and WebGPU, with WebGL2 as a fallback;
- a native build needs no C toolchain if dependencies are pure Rust, which was Robin's condition for the solver
  choice.

The alternatives considered: C++ (stronger physics libraries, a harder web build and a second toolchain), Zig (young
ecosystem), a game engine such as Bevy or Godot (their frame loops and ECS shapes fight a deterministic, headless,
fixed-step simulation; use libraries, not an engine). Record the choice in the first ADR.

### 4.2 Layers

Dependencies point downwards only. Each layer is its own crate or package, and the edges are tested.

```
app shells        native window, web page; input to commands; no logic
game & tools      editor tools, weapons, life graphs, levels; produce commands
render            reads a snapshot; never touches live simulation state
harness           headless runner, scenes, measures, bands, realism checks, contact sheets, report
tick              thin orchestrator: runs solvers in a fixed order, owns nothing else
couplings         one module per pair of families that exchange force, mass or heat
solvers           rigid | matter (liquid + granular) | air & combustion | heat | ground | jelly
world store       sparse chunks of world pixels, particles, bodies, air patches, activity
materials         the material table loaded from data, with units; family per material
foundation        units, deterministic maths, counter-based random, hashing, fixed-step time
```

Rules:

- **The simulation (everything from `tick` down) is a library with no clock, no GPU, no I/O, no platform.** It
  compiles and tests headless on every target.
- **Commands are the only input.** Every user action is a command stamped with a tick. A replay is an initial state
  plus a command log. The harness drives scenes through the same commands the player uses, never by writing state
  directly, so a scene replays what Robin does.
- **The renderer reads a snapshot,** published once per tick. It may interpolate bodies between snapshots for
  display; it never writes back.
- **One owner per piece of state.** Each solver owns its state; couplings read one and write the other through named
  calls. No solver reaches into another's arrays.
- **The orchestrator is thin.** It calls stages in order; it holds no physics.

### 4.3 The world store

**Space.** The world is a sparse map of fixed-size chunks keyed by integer coordinates; a chunk exists only where
there is matter. Chunks group into regions that load and save as units. Coordinates are 32-bit integers in pixels;
floating-point positions are kept relative to a region origin, because an `f32` loses sub-pixel precision a few
hundred thousand pixels from the origin.

**World pixels**, per chunk, in struct-of-arrays form:

- material (16 bits)
- colour seed (8 bits), fixed when the pixel is made and carried wherever its matter goes
- enthalpy, from which temperature and phase follow (part 5.7)
- moisture, for granular and porous materials
- small flags (anchored, burning, fresh face)

Every operation that moves a pixel moves all of its state, as one unit.

**Particles** are the moving form of loose matter: one particle per pixel, struct-of-arrays. Position, velocity, the
affine velocity matrix (part 5.2), material, colour seed, enthalpy, moisture, a stillness counter, a stable id.

**Bodies** are things: a pixel mask in body space (material, colour seed and enthalpy per pixel), a fitted collision
shape, a pose and velocities, and joints.

**Air** is a coarse grid over the awake regions (part 5.6).

**Activity.** Each chunk is asleep, awake, or on a slow clock (for slow processes such as heat soaking into rock and
compaction). It wakes on events: matter or a body arriving, a pixel changing, a heat gradient over a threshold, a
scheduled slow tick. It never wakes because the camera looked at it.

### 4.4 The tick

A fixed step of 1/60 s, with substeps inside solvers where stability needs them. One tick:

```
tick(world, commands):
    apply commands                         # tools, weapons, editor: all as commands
    mobilise                               # resting pixels touched by motion become particles;
                                           # ground that fails its stability check becomes particles or bodies
    rigid step                             # bodies, joints, contacts; forces from last tick's fluids
    matter step (substeps by CFL)          # liquid and granular particles on their grid,
                                           # bodies as moving solid boundaries
    air step                               # flow, buoyancy, turbulence, species, combustion
    heat step                              # conduction, radiation, latent heat; phase changes queued
    phase changes                          # move matter between families, mass and energy exact
    fracture and connectivity              # break bodies over their strength; detach unsupported ground
    settle                                 # still particles become world pixels; resting bodies may sleep
    activity bookkeeping                   # wake and sleep chunks; nothing depends on the camera
    sample and hash                        # harness measures, state hash
```

The order is a decision with consequences (for example, rigid before matter means a body sees the fluid's force one
tick late, which is stable and standard). Record it in an ADR and test it.

**When the work is more than the time budget,** the tick still completes; the display shows simulated time running
slower than real time. Nothing is skipped.

### 4.5 Determinism

The simulation is bit-for-bit deterministic on a given build and target. Aim for identical results between native
and wasm as well; a spike decides whether that holds or whether hashes are kept per target with shared behaviour
bands.

The discipline:

- `f32` throughout the simulation, with explicit operations only. No fused multiply-add unless written explicitly on
  every target. No fast-math.
- Transcendentals (`sin`, `cos`, `exp`, `pow`, `atan2`) from a pure-software library that compiles the same on every
  target, never the platform's. Square root is correctly rounded by IEEE 754 and safe.
- **A fixed order of every reduction.** Floating-point sums depend on order. Iterate chunks, particles, bodies and
  contacts in a stable order (by key or id). Never iterate a hash map with a random hasher.
- **Threads with fixed partitioning.** Work is split into fixed tiles, independent of the thread count. Scatter
  operations (particle to grid) write into per-tile buffers that are merged in a fixed order, or tiles are coloured
  so neighbours never write together. The hash must not change with the number of threads; a test runs with 1 and N.
- **Random numbers are counter-based:** a hash of (seed, tick, entity id, purpose). A result never depends on the
  order in which things asked for random numbers.
- **The state hash** covers every piece of simulation state, quantised where needed, and is recorded every tick by
  the harness.
- **Physics version.** A number bumped whenever behaviour changes, stamped on saves and replays.

### 4.6 Data

- Materials, solver settings, tools and weapons are data files with units in field names or comments, and a source
  for each measured constant. Choose the format fresh; it needs comments, typed loading with errors that name the
  field, and hot reload in development builds.
- Saves are versioned; replays are (physics version, initial state, command log).

### 4.7 Code rules

- No `unwrap` or `expect` in non-test code; no printing from libraries.
- Files: soft limit 400 lines, hard 600.
- Dependencies: established crates only, pinned, each with an ADR saying why and what the alternatives were.
- Every behaviour test names the spec id it covers. A behaviour change changes the spec in the same commit.
- Benchmarks with committed budgets from the moment a solver exists.

---

## 5. The physics, family by family

Every constant below is a typical published value to be checked against a source before it becomes a band. Where a
value is cited from memory it says so in part 13.

### 5.1 Units, scale and the third dimension

**SI throughout:** metres, kilograms, seconds, kelvin internally (Celsius only in the UI), pascals, joules.

**The pixel size sets how fast everything looks.** Gravity-driven motion scales with the square root of length:
a wave's period, a dam break's run-out time, a falling rock's time to land all go as sqrt(L / g). A world of 0.2 m
pixels is 128 m across at 640 pixels, and water in it moves with the slow majesty of a reservoir; a world of 0.05 m
pixels is 32 m across and water moves like a bathtub's. Neither is wrong, but they look very different, and the pixel
size is the first look decision. Candidates: 0.05, 0.1 and 0.2 m. The first spike films a dam break and a sand pour at
each for Robin (part 11). Whatever is chosen, the pixel size is data, not a constant in code.

**The world is one pixel thick.** Each pixel is a cube of side s. A pixel's mass is density times s cubed; forces,
areas and flows per unit depth use s as the depth. This makes 2D numbers comparable with real 3D ones (a pool fire of
width D behaves roughly like one of diameter D) and is the assumption every band states.

**The grids.** Three resolutions, each chosen for its job:

| what | resolution | why |
|---|---|---|
| world pixels, particles | 1 pixel | what you see and count |
| matter grid (liquid and granular) | 2 x 2 pixels | four particles a cell at rest, the standard density for particle-grid methods; four times cheaper than per pixel |
| air grid (gas, smoke, fire, wind) | 4 x 4 pixels | flame and smoke structure is larger than a pixel; vorticity confinement restores the small swirls |

### 5.2 The matter solver: particles on a grid

Liquids and granular matter share one solver. It is the core of the engine, so it is described in full.

**Why this method.** A particle-grid (hybrid Lagrangian-Eulerian) method keeps matter on particles, so mass is exact
and nothing smears, and computes forces on a grid, where pressure is one linear solve that acts across the whole body
at once. The alternatives and why not:

- *Cell automata* (v1 to v3): local rules cannot produce pressure, friction or momentum.
- *SPH*: incompressibility needs many iterations or tiny steps, and water compresses visibly; pressure noise; costly
  neighbour search. Good for splashes, poor for still pools.
- *Pure grid (Eulerian) with level sets*: loses volume, smears thin sheets and droplets, and the pixel look needs
  particles anyway.
- *FLIP*: lively but noisy; particles jitter, and the jitter is visible at pixel resolution.
- *PIC*: stable but dissipative: water turns to honey, sloshing dies in one period.
- **APIC** (Jiang et al. 2015): each particle carries an affine velocity matrix, so rotation and shear survive the
  transfer. As lively as FLIP without the noise, and it conserves angular momentum. Chosen.
- *MPM with explicit stress*: excellent for elastoplastic solids (snow, sand), but water as a stiff explicit solid
  needs very small steps or it bounces like jelly. Considered for granular in 5.4.

**State.** Particle: position x, velocity v, affine matrices c_u and c_v (one 2-vector each, for the two velocity
components), mass m (density times pixel volume), material, colour seed, enthalpy, moisture, stillness counter, id.
Grid: a MAC (staggered) grid with spacing h = 2 pixels: horizontal velocity u on vertical faces, vertical velocity v on
horizontal faces, pressure and cell type at centres.

**Kernel.** Quadratic B-spline. For a coordinate in grid units with the face or cell offset removed:

```
weights(fx):                      # fx = particle coordinate in grid units, minus the node's offset
    base = floor(fx - 0.5)
    d = fx - base
    w0 = 0.5 * (1.5 - d)^2
    w1 = 0.75 - (d - 1)^2
    w2 = 0.5 * (d - 0.5)^2
    return base, [w0, w1, w2]
```

**One substep.**

```
matter_substep(dt):
    # 1. particle to grid (P2G), per velocity component; u shown, v the same with its offsets
    clear face mass m_f, face momentum p_f, face volume V_f
    for each particle p (fixed order, or per tile with ordered merge):
        for each face f in the 3x3 stencil of p:
            w = wx * wy
            m_f[f] += w * m_p
            V_f[f] += w * V_p                              # V_p = pixel area (times depth)
            p_f[f] += w * m_p * (u_p + dot(c_u_p, x_f - x_p))
    u_f = p_f / m_f        where m_f > 0
    rho_f = m_f / V_f      # face density: oil faces are light, brine faces heavy, mixed faces between

    # 2. external forces
    u_f.v += dt * -g on vertical faces

    # 3. classify cells
    cell is SOLID if a body or terrain covers it (with an open-fraction per face, see 6.1)
    cell is MATTER if its particle volume is above a fraction of the cell (about 0.5 of rest)
    otherwise AIR

    # 4. pressure projection with variable density
    for each MATTER cell c:
        div_c = (1/h) * sum over faces of open_f * (u_f - u_solid_f) . n_f  +  solid inflow terms
    build A p = -div:
        for each MATTER cell c, for each face f with neighbour n:
            k = open_f * dt / (rho_f * h^2)
            if n is MATTER:  A[c][c] += k; A[c][n] -= k
            if n is AIR:     A[c][c] += k / max(theta, 0.01)   # ghost fluid: theta = surface position along the face
            if n is SOLID:   nothing (open_f is 0)
        b[c] = -div_c
    solve with preconditioned conjugate gradient, warm-started from last substep's p
    for each face f between MATTER cells or MATTER and AIR:
        u_f -= dt / (rho_f * h) * (p_n - p_c)

    # 5. family stresses on the grid
    granular frictional stress and rigid-cell detection (5.4)
    implicit viscosity per material (5.3)

    # 6. solid velocity on solid faces, then extrapolate velocities a few cells into AIR
    # 7. grid to particle (G2P)
    for each particle p:
        u_p = sum w * u_f
        c_u_p = (4 / h^2) * sum w * u_f * (x_f - x_p)       # APIC affine term for the quadratic kernel
        same for v
    # 8. advect
    x_p += dt * v_p, then push out of solids along the solid's distance field
```

**Substeps.** CFL: dt_sub <= C * h / max|v|, with C about 1 (APIC tolerates more, but a particle should cross at most
one cell per substep for clean pixel snapping). Typically 1 to 4 per tick; a violent splash more. Substep count is
deterministic because it comes from state.

**The linear solve.** Start with incomplete Cholesky, MIC(0), preconditioned CG (Bridson's book): simple, robust, and
good to a few hundred thousand cells. Move to a multigrid preconditioner (MGPCG, McAdams et al. 2010) when the spike
shows the solve dominating; it converges in a handful of iterations whatever the size and parallelises by tiles. Both
are deterministic if every dot product is reduced in a fixed order.

**Density drift.** Particles crowd and leave gaps over time. Correct it with a second projection on density error,
pushing particles from over-full cells to under-full ones (Kugelstadt et al. 2019, or the simpler position-correction
variants). Without this a pool slowly compresses at the bottom and the pixel texture shows holes.

**Settle and wake.** The cheap form of resting matter is world pixels.

```
settle():
    for each particle p with |v_p| < v_settle and |c_p| small:
        p.still += 1
    for each matter-grid region whose particles all have still >= settle_ticks:
        snap each particle to the nearest free pixel:
            candidates sorted by (pixel, distance, id); ties and losers search a fixed neighbourhood order,
            downward first; a particle with no free pixel nearby stays a particle
        the pixel takes the particle's material, colour seed, enthalpy, moisture

mobilise():
    pixels of loose matter within a margin of moving particles, moving bodies, or a changed pixel
    become particles at the pixel centre with zero velocity and zero affine matrix
```

**Resting liquid next to moving liquid.** Pressure acts across connected liquid instantly, but waking a whole lake
for one pebble is too costly. Wake a margin around the disturbance; on the margin's edge, use a hydrostatic pressure
boundary (pressure = density times g times depth below the surface), with a short absorbing layer so waves leave
instead of reflecting. The margin grows while wave energy reaches it. The sleeping-parity test (part 9) catches any
visible difference: a wave crossing a half-asleep lake must match the fully awake run within its band. If it cannot,
the fallback for large distant water is a shallow-water heightfield (5.3).

### 5.3 Liquids

**Model.** Incompressible flow with variable density and per-material viscosity: the solver of 5.2 as it stands.

**Viscosity.** Water's is negligible at pixel scale: skip it and let the grid's own dissipation stand in. Thick
liquids need it, implicitly (an explicit step is unstable for lava): solve (I - dt (mu / rho) Laplacian) u* = u per
velocity component with CG, over the cells of that liquid, using the variational form of Batty and Bridson (2008) so
that free surfaces and solid walls behave. Viscosity varies with temperature for lava (crusting) and oil.

**Mixing and layering.** Each particle keeps its material. Density per face comes from the particles (5.2 step 1), so
oil rises through water at the right speed and sits on top. Miscible liquids (fresh and salt water) diffuse slowly
between particles of the same family by exchanging a concentration, not by swapping particles.

**Surface tension** is negligible at 0.05 to 0.2 m pixels (the capillary length of water is 2.7 mm). Do not add it.

**Whitewater.** Spray, foam and bubbles are secondary particles (Ihmsen et al. 2012), spawned where trapped air is
likely (relative velocity between neighbouring particles), where crests break (high surface curvature with motion
along the normal), and where kinetic energy is high. Spray flies ballistically, foam rides the surface and fades over
a few seconds, bubbles rise. They are visual, carry no mass, and are not hashed; they can run on the GPU.

**Large distant water (fallback, native tier).** A shallow-water heightfield (depth and depth-averaged velocity per
column, solved with a well-balanced finite-volume scheme) for lakes far from the action, handing over to particles
where something enters.

**Constants (typical; check before banding):**

| material | density kg/m3 | viscosity Pa s | other |
|---|---|---|---|
| water | 1000 | 0.001 | c_p 4186 J/kg K, k 0.6 W/m K, freezes 0 C (latent 334 kJ/kg), boils 100 C (latent 2257 kJ/kg) |
| brine | 1025 to 1200 | 0.0012 | freezes about -2 to -20 C by salinity |
| oil (diesel or kerosene type) | 800 to 850 | 0.002 to 0.005 | heat of combustion 43 MJ/kg; pool burning flux 0.035 to 0.05 kg/m2 s; heat of gasification 0.6 to 0.8 MJ/kg |
| crude or heavy oil | 850 to 950 | 0.05 to 1 | burning flux about 0.035 kg/m2 s |
| basalt lava | 2600 to 2800 | 100 to 1000 at eruption, rising sharply as it cools | solidus about 1000 C, liquidus about 1200 C, latent about 400 kJ/kg, c_p about 1200 |
| mud (saturated soil) | 1500 to 1900 | Bingham: yield stress 10 to 1000 Pa, plastic viscosity 0.1 to 10 | from moisture, 5.4 |

The burning flux gives a pool regression rate of flux over density: 0.04 / 850 kg/m3 is about 2.8 mm a minute, the
"slowly" Robin asked for.

### 5.4 Granular matter and soil

**Model.** A heap holds its shape while the shear in it is under the Mohr-Coulomb limit and flows with friction above
it:

    tau <= c + sigma_n tan(phi)

phi is the internal friction angle (the repose angle of a dry heap is close to it), c the cohesion, sigma_n the normal
stress. Grains carry no tension unless cohesive: they separate freely in flight.

Two candidate methods. **The granular spike decides between them** on the bands of part 9 and on Robin's eye.

**Candidate A: frictional yield on the incompressible solver** (Zhu and Bridson 2005; Narain, Golas and Lin 2010).
Sand is the liquid solver with a frictional stress. Shares all of 5.2.

```
granular_stress(dt):                       # after the projection, on granular cells
    p_c = max(pressure from the projection, 0)            # grains do not pull
    for each granular cell c:
        D = symmetric part of the velocity gradient (from face velocities)
        sigma_rigid = -rho * h^2 * D / dt                 # stress that would stop all deformation this step
        limit = sqrt(3) * sin(phi) * p_c + c_coh           # Drucker-Prager fit to Mohr-Coulomb
        if |dev(sigma_rigid)| < limit:
            mark c rigid
        else:
            sigma_c = -limit * D / |D|                     # sliding friction, opposing the shear
    rigid cells: group by connectivity; replace their velocities with the best-fit rigid motion of each group
    other cells: u += dt / rho * div(sigma)
    unilateral: cells under-full of grains (flight, a falling stream) are AIR in the projection, so grains separate
```

The exact constants in the limit and in sigma_rigid are from the papers; check them before coding. Strengths: one
solver for liquid and grain, implicit pressure, large steps, sand-water coupling in one place. Known weakness: sand
can creep slowly at rest; the repose band held for 60 s catches it.

**Candidate B: elastoplastic MPM with a Drucker-Prager yield surface** (Klar et al. 2016; the MLS-MPM transfer of Hu
et al. 2018). Each particle carries an elastic deformation gradient F_E. Stress from a Hencky (log) strain energy;
after each update, the singular values of F_E are projected back to the Drucker-Prager cone (the return mapping),
with cohesion as a shift of the cone.

```
mpm_granular_substep(dt):
    P2G with stress: p_f += w * (m_p * v_p + (m_p * C_p - dt * V_p * 4/h^2 * tau_p) * (x_f - x_p))
    grid update: v = p / m, gravity, solid boundaries
    G2P: v_p, C_p as APIC
    F_E = (I + dt * C_p) * F_E
    U S V^T = svd(F_E); e = log(S)                         # Hencky strain
    project e to the Drucker-Prager cone:
        alpha = sqrt(2/3) * 2 sin(phi) / (3 - sin(phi))
        if trace(e) > 0 (pulling apart): S = identity (fully relaxed, grains separate)
        else if deviatoric |e_hat| exceeds the cone: shrink e_hat onto the cone
    F_E = U exp(e) V^T
```

Explicit, so the step is bounded by the elastic wave speed sqrt((lambda + 2 mu) / rho). Sand's real stiffness is far
higher than needed; a softened Young's modulus of a few hundred kPa gives a wave speed near 15 to 20 m/s, so on a 0.4 m
grid 2 to 3 substeps a tick suffice (more at smaller pixels). Strengths: cohesion, compaction and snow (Stomakhin et
al. 2013: plastic hardening with density) come naturally; very good-looking sand. Weaknesses: a second solver beside
the liquid's, explicit stiffness limits, and sand-water mixing across two methods.

**Lean:** A for its shared code, unless the spike shows creep or a poor look; B for snow either way, if A cannot
compact.

**Moisture** (both candidates). A granular particle carries a water content (mass fraction of its pore space).
Water taken into pores leaves the liquid, and the mass is exact.

- **Damp:** capillary bridges add cohesion, peaking at a few percent saturation (damp sand stands vertical: a
  sandcastle).
- **Wet:** near saturation, cohesion falls to nothing and pore pressure u lowers the effective stress,
  sigma' = sigma - u (Terzaghi), so friction drops. Saturated slopes slide.
- **Mud:** past saturation the particle switches to a Bingham (viscoplastic) liquid on the same solver: it stands under
  a yield stress and flows above it.
- **Drainage:** water moves through pore space by Darcy's law, slowly, from wet to dry and downward.

**Snow** is compressible. Fresh snow is 50 to 200 kg/m3; under load it densifies toward firn (550 to 830) and ice
(917), with cohesion and stiffness rising with density. At ice density it becomes a rigid body or ground. Wind lifts
fresh snow (5.6) and drops it in the lee: drifts.

**Constants (typical; check before banding):**

| material | bulk density kg/m3 | friction angle phi | cohesion | notes |
|---|---|---|---|---|
| dry sand | 1500 to 1700 | 30 to 35 | 0 | grain 0.1 to 2 mm |
| damp sand | 1600 to 1800 | 30 to 35 | 1 to 5 kPa peak | at a few percent saturation |
| gravel | 1600 to 1900 | 35 to 40 | 0 | |
| dirt, loam (in place) | 1200 to 1600 | 25 to 30 | 5 to 20 kPa | poured dirt starts loose, nearly cohesionless |
| clay (in place) | 1600 to 2000 | 15 to 25 | 10 to 50 kPa | very weak when saturated |
| ash | 500 to 1000 | 35 to 40 | small | light; wind-borne |
| salt | 1150 to 1300 | 30 to 35 | 0 | |
| fresh snow | 50 to 200 | 30 to 50 | rises with density | compressible |
| gunpowder (black powder) | 900 to 1000 | about 30 | 0 | fuel, 5.6 |

**Cut height.** A vertical cut in cohesive soil stands to H_c = (4 c / gamma) tan(45 + phi/2), gamma = rho g. For
c = 10 kPa, phi = 25 degrees, rho = 1500: about 4.3 m. A band, not a rule: it emerges from the solver.

### 5.5 Things: rigid bodies

**What a body is.** A pixel mask (each pixel with its material, colour seed and enthalpy), a pose, linear and angular
velocity, and a collision shape fitted to the mask. The mask is truth for mass, rendering, heat, burning and damage;
the shape is only for contact.

**Mass from the mask, exactly.** Sum over pixels: mass m_i = rho_i s^3; centre of mass the weighted mean; inertia the
sum of m_i |r_i|^2 plus each pixel's own m_i s^2 / 6. A body of mixed materials (a stone with an iron band) is right
for free.

**Fitting the shape.**

```
fit_shape(mask):
    contour = marching squares on the mask's occupancy
    contour = Ramer-Douglas-Peucker simplify, tolerance about half a pixel
    if small (a few pixels): one circle or capsule
    else: convex decomposition of the simplified polygon (Bayazit, or ear-clip then Hertel-Mehlhorn merge),
          capped at a small number of pieces; pieces under a pixel's area dropped
```

Re-fit only when the mask changes.

**Ground as colliders.** Static ground (anchored pixels, settled terrain) gives bodies their contact surface: per
chunk, a marching-squares contour of solid pixels, simplified to segment chains, rebuilt when the chunk's solid pixels
change. Loose matter does not collide as rigid geometry; bodies meet it through the matter solver (6.1).

**The solver: decide by spike.** Requirements: tall stacks and piles stable at rest and toppling as a whole when
pushed; joints with limits and motors (hinges, wheels, pistons, pulleys, springs); continuous collision for fast
bodies; sleeping islands; determinism; a native build with no C toolchain preferred. Candidates on their merits:

- **rapier2d**: pure Rust, complete joint set, CCD, a cross-platform determinism feature, SIMD and parallel options,
  an f64 build. The easy native and wasm build.
- **Box2D v3** (Catto, 2024): the soft-step solver with relaxation and restitution passes; the most robust stacking
  available, large piles, cross-platform determinism by design, very fast. C, so it needs a C compiler for wasm and a
  binding.
- **A purpose-built solver**: a substepped soft-constraint solver after Box2D v3's design (Catto's Solver2D write-up
  compares the options). Full control over coupling with fluids and pixel contacts, at the cost of building and
  maintaining contacts, manifolds, islands and CCD.

The spike's tests are in part 11.

**Fracture by material type.** Each solid material has a failure mode and SI strengths.

- **Brittle** (stone, brick, glass, ice). Contact stress from an impact: sigma = J / (dt_c * A_c), with impulse J from
  the solver, contact time dt_c about one step, contact area the contact length times s. It fractures when sigma
  exceeds the tensile strength, scaled by size (Weibull: larger pieces are weaker, sigma_eff = sigma_t (V_ref / V)^(1/m),
  m about 5 to 15 for rock). The energy above the threshold sets the number of pieces.
- **Fibrous** (wood). Strong along the grain, weak across it. Stress is resolved into the body's grain direction;
  cracks run along the grain, so wood splits into planks and splinters and does not shatter.
- **Ductile** (metal). Yields before it breaks: a dent moves pixels inward at the contact (count conserved, displaced
  pixels pushed to free neighbours); tears when accumulated strain passes a limit.
- **Thermal shock.** A temperature difference across a brittle body beyond Delta_T_c = sigma_t (1 - nu) / (E alpha)
  cracks it: glass at about 50 to 100 K; rock higher.

```
fracture(body, impact_point, energy):
    n = pieces from energy above the threshold (clamped)
    seeds = n points sampled with density falling with distance from impact_point
    metric = euclidean, stretched along the bedding or grain direction for layered rock and wood
    assign every mask pixel to its nearest seed under the metric, with a small deterministic noise
        (so edges are irregular, like shale, not straight Voronoi lines)
    split each region into connected components
    each component of at least min_body pixels becomes a body with the parent's velocity at its centre
    smaller components become granular particles (rubble, gravel) with that velocity
    mark pixels on new faces as fresh (drawn lighter)
```

A piece that breaks down to a single pixel becomes loose matter (a grain) or, at rest, a world pixel.

**Constants (typical; check before banding):**

| material | density | tensile strength | friction | restitution | notes |
|---|---|---|---|---|---|
| granite (intact) | 2650 | 7 to 25 MPa | 0.6 to 0.7 | 0.2 to 0.4 | rock masses are jointed: effective 0.1 to 1 MPa |
| sandstone | 2200 to 2400 | 1 to 5 MPa | 0.5 to 0.7 | 0.2 | bedded: weak across beds |
| shale | 2400 to 2700 | 2 to 10 MPa along, much less across | 0.5 | 0.2 | splits into plates |
| brick | 1800 to 2000 | 1 to 3 MPa | 0.6 | 0.2 | |
| glass | 2500 | 30 to 90 MPa practical | 0.4 to 0.9 | 0.5 | low toughness, about 0.7 MPa m^0.5 |
| ice | 917 | about 1 MPa | 0.02 to 0.1 | 0.1 | melts at 0 C |
| pine | 400 to 600 | 40 to 100 MPa along, 1 to 5 across | 0.3 to 0.5 | 0.3 | chars 0.5 to 0.8 mm/min; ignites about 300 C piloted; 17 to 20 MJ/kg |
| steel | 7850 | yield 250, ultimate 400 MPa | 0.5 to 0.8 | 0.3 to 0.6 | ductile |

### 5.6 Air, gas and fire

**Model.** Air is a fluid, incompressible apart from the expansion sources below, driven by buoyancy. It carries a
velocity, a temperature and a mass for each species: oxygen, fuel vapour, smoke (soot), steam, and inert products.
Gas, smoke and flame are fields on this grid, drawn at pixel resolution. They are not pixels.

**Grid.** 4 x 4 pixels, over the awake regions plus a margin, with an open boundary (ambient air, ambient temperature
falling with height at a lapse rate that is data) and wind as a boundary and body force. Air under ground, liquid or
bodies is solid for the air solve; matter and air exchange heat and species at their interface.

**Why this method.** Stable fluids (Stam 1999) is unconditionally stable, cheap on a coarse grid, and the standard
for smoke and fire. Its weakness, numerical damping of small swirls, is answered by less diffusive advection and by
vorticity confinement (Fedkiw, Stam and Jensen 2001), which re-injects the small-scale rotation a coarse grid loses.
That is where flames that lick and curl come from. Alternatives: lattice Boltzmann (good, but harder to couple with
species and heat exactly), particle smoke (no pressure), a compressible solver (only needed for shocks; not worth it).

```
air_step(dt):
    # advection: semi-Lagrangian with a MacCormack or BFECC correction (clamped), much less smearing than plain
    u = advect(u, u, dt)
    T = advect(T, u, dt)                                  # temperature: advected, energy fixed up by conduction terms

    # buoyancy (Boussinesq, with the physical coefficient)
    f_up = g * (T - T_ambient(y)) / T_ambient(y)  -  g * soot_density_fraction
    u.v += dt * f_up

    # vorticity confinement
    w = curl(u)                                           # scalar in 2D, at cell centres
    N = grad(|w|) / (|grad(|w|)| + tiny)
    f = epsilon * h * (N_y * w, -N_x * w)
    u += dt * f

    # wind and drag from bodies and falling matter (6.3)

    # projection, with expansion sources
    div_target = volume expansion per cell this step       # combustion, boiling, explosions
    solve Laplacian p = (div(u) - div_target) / dt; u -= dt * grad(p)

    # species: flux-form (finite-volume) advection in integer mass units, with a limiter (van Leer or similar)
    for each species s: mass_s = advect_conservative(mass_s, u, dt)
    combustion (below)
```

Species advection is flux-form so mass is exact: each face moves an integer amount from one cell to its neighbour,
never more than the donor holds. Semi-Lagrangian advection is not conservative and must not carry species mass.

**Fire is a reaction, not a material.** It is a loop, and it lasts as long as fuel and oxygen last:

1. **Gasification.** A fuel surface (an oil pool's top pixels, a burning wood pixel, gunpowder) receives heat from the
   air beside it and radiation from the flame. It gives off fuel vapour at mdot = q_net * A / L_g, with L_g the heat of
   gasification. The pixel's remaining mass falls; when it reaches zero the pixel is gone, its mass in the air as vapour.
2. **Combustion.** In each air cell above the ignition temperature with fuel vapour and oxygen, fuel burns:
   burned = min(fuel, oxygen / s, rate * dt), with s the stoichiometric oxygen-to-fuel mass ratio (about 3.4 for
   hydrocarbons). Products go to steam, inert gas and soot (a soot yield of 1 to 10 percent; more for heavy fuels).
   The heat of combustion goes into the cell's temperature, minus a radiant fraction (about 30 percent) that goes to
   surfaces in view.
3. **Feedback.** Hot gas rises, draws fresh air in at the base, and radiates back to the fuel, which drives step 1.

What follows from the loop, without extra rules:

- **A pool burns down slowly.** Its regression rate is the burning flux over density, about 2 to 6 mm a minute.
- **It goes out properly.** Water cools the fuel below gasification and steam dilutes the oxygen. A closed room
  starves the fire. A fire burns until fuel or air runs out.
- **It puffs.** Pool fires puff at f = 1.5 / sqrt(D) Hz (D in metres; Cetegen and Ahmed): 0.75 Hz for a 4 m pool.
- **Flame height** follows Heskestad: L = 0.235 Q^(2/5) - 1.02 D (L and D in m, Q in kW). Both are bands.

**Wood burning.** Wood pixels heat, dry (moisture boils off first, 100 C plateau), pyrolyse above about 300 C into
vapour and char, and char burns at the surface more slowly. Charring advances 0.5 to 0.8 mm a minute into a large
section; small pieces burn through fast. A burnt-through pixel breaks the body's connectivity (fracture 5.5), so a
branch falls when its joint burns away.

**Gunpowder and explosions.** Black powder burns very fast without air (it carries its own oxidiser), releasing about
3 MJ/kg and a large volume of gas. The gas appears as a divergence source in the air projection (Feldman et al. 2003),
which pushes air outward; the push reaches bodies and loose matter through pressure and drag. Incompressible air
gives a convincing shove, not a shock front; that is accepted.

**Steam, smoke, methane.** Steam is a species that condenses back to water (liquid particles) where it cools below
100 C, with its latent heat. Smoke is soot, carried and slowly settling. Methane and other fuel gases are fuel species
with their own density: buoyant if lighter than air, pooling if heavier.

**Bubbles.** Gas inside liquid (boiling, a gas leak under water) is a bubble particle in the matter solver: very low
density, rising by buoyancy, merging, and releasing its gas into the air grid when it reaches the surface.

### 5.7 Heat and phase change

**Model.** Each pixel, particle, body pixel and air cell carries enthalpy (energy content). Temperature and phase
follow from enthalpy through each material's curve: sensible heat c_p times temperature, then a flat plateau of
latent heat at each transition. This is the enthalpy method; it conserves energy exactly through melting and boiling,
which a temperature-only method cannot.

```
heat_step(dt):
    # conduction between neighbours of any kind (pixel, particle, body pixel), through shared faces
    for each pair (a, b) sharing a face, in fixed order:
        k = harmonic_mean(k_a, k_b)                       # contact conductance, lower across body contacts
        q = k * (T_a - T_b) * face_area / distance * dt
        H_a -= q; H_b += q                                # exact: integer or fixed-point energy units
    # surface to air: natural convection, h about 5 to 25 W/m2 K
    # radiation from hot surfaces: epsilon * sigma * (T^4 - T_surround^4); lava crusts over because of this
    # radiation from flames to surfaces in view (5.6)
    # temperature and phase from enthalpy; crossings queue phase changes
```

Explicit conduction is stable here: the limit dt < h^2 / (4 alpha) is minutes for every common material at pixel
scale (even copper, alpha about 1e-4 m2/s, allows about 90 s at 0.2 m).

**Phase changes move matter between families,** with mass and energy exact: ice (rigid) melts to water (liquid
particles); water freezes to ice (a body or ground, grown from the frozen pixels); water boils to steam (air species)
and condenses back; lava (liquid) solidifies to rock (ground or body); wood pyrolyses (5.6); snow compacts to ice
(5.4). Freezing happens near 0 C with a spread (nucleation), not at once; lava solidifies decisively.

**Sleeping heat.** Heat keeps moving in sleeping regions on the slow clock: a sleeping chunk with a gradient above a
threshold is stepped at a lower rate with a proportionally larger step (still stable), so a cooling lava field cools
on time whether anyone is watching or not. The sleeping-parity test checks it.

### 5.8 Ground in place

Ground is anchored: bedrock, rock and soil that has not moved. It costs nothing until something changes near it.

**Connectivity.** Union-find over solid ground pixels, rooted at anchored bedrock. When ground changes, recompute
locally (a flood fill from the changed pixels). A component that no longer reaches an anchor becomes a body (or
several, split by the fracture of 5.5) and falls.

**Rock that is still connected can still fail.** An overhang is a cantilever under its own weight. For a slab of
thickness t sticking out L, the bending stress at the root is

    sigma = 3 rho g L^2 / t

At an effective rock-mass strength of 1 MPa, a 1 m stone slab holds about 3.6 m out; intact granite at 10 MPa would
hold about 11 m. A general check that also handles arches and odd shapes: when ground changes, run a coarse static
linear-elastic solve (a few hundred elements over the disturbed region, CG, event-driven, not every tick) and crack
where the principal tensile stress passes the material's strength. The cantilever formula is its band.

**Soil slopes.** In-place soil is cohesive granular matter at rest. A cheap screen decides where to wake it: the
infinite-slope factor of safety

    FS = (c + (gamma z cos^2(beta) - u) tan(phi)) / (gamma z sin(beta) cos(beta))

for depth z, slope beta, pore pressure u. Where FS falls below about 1.2 near a change, mobilise the soil into the
granular solver, which then decides whether it stands. The solver is the check; the screen only limits cost.

**Undermining.** Removing support (erosion, digging, a blast) changes connectivity and stress; both checks run on
the change.

**Erosion and deposition.** Flowing liquid exerts bed shear tau_b = rho C_f |u|^2 (C_f about 0.003 to 0.01). Grains
move when the Shields number theta = tau_b / ((rho_s - rho) g d) passes its critical value (about 0.03 to 0.06);
cohesive beds erode at E = M (tau_b / tau_c - 1). Eroded matter rides in the liquid as sediment mass carried by liquid
particles; where the flow slows it settles (at the grain's settling velocity) and accumulates until it makes a whole
grain particle. A lake that overtops its rim erodes the outlet, which deepens and speeds the flow: it cuts a channel
and drains. That is a band.

### 5.9 Jelly

**Model.** A soft elastic continuum: a triangle mesh sculpted to the creature, with a skeleton and muscles.

**Why this method.** Candidates:

- **XPBD with Neo-Hookean triangle constraints** (Macklin, Muller and Chentanez 2016; Macklin and Muller 2021, "A
  constraint-based formulation of stable Neo-Hookean materials"): stable at large steps, simple, unconditionally
  robust to inversion, cheap. Damage, cutting and tearing are mesh operations.
- *Projective dynamics*: fast with a prefactored matrix, but topology changes (cuts, tears) mean refactoring.
- *MPM soft bodies*: could share a solver with sand, and actuated MPM creatures exist (ChainQueen), but surfaces,
  cutting and a rendered skin are hard.
- *Implicit FEM (Newton)*: most accurate, costly per step.

Recommended: XPBD Neo-Hookean, decided by the jelly spike.

```
jelly_step(dt, substeps):
    h = dt / substeps
    for each substep:
        for each vertex: v += h * (gravity + external); x_pred = x + h * v
        reset lambdas
        for a fixed number of iterations (or one, with many substeps):
            for each triangle (graph-coloured, fixed order): Neo-Hookean deviatoric and volume constraints
            for each muscle fibre: target length = rest length * activation from the life graph
            for each bone: stiff constraints holding skeleton vertices to the bone's frame
            volume (pressure) constraint per closed chamber: bursting when it exceeds strength
            contacts: vertices against ground SDF, bodies, and each other
        v = (x_pred - x) / h; x = x_pred
    fluid coupling: the boundary is a moving solid for the matter and air solvers; pressure on boundary edges pushes back
```

**Damage and state per triangle.** Each triangle carries temperature, a damage scalar and a burn level.

- Damage lowers stiffness and the muscle force through it: damage limits movement.
- **Tear:** a triangle whose strain passes its limit is removed, with vertices duplicated along the tear.
- **Cut:** a cut line splits triangles and duplicates vertices along it.
- **Burn and scorch:** colour darkens, stiffness rises, and the surface chars.
- **Freeze:** stiffness rises and the jelly turns brittle. It then shatters by strain like 5.5.
- **Melt:** stiffness falls and the rest shape relaxes toward the current one (plastic flow), so it droops.
- **Burst:** the pressure constraint passes its limit, and the body tears from the weakest triangle.

**Trapped jelly fights.** When the life graph's sensors read sustained contact force and blocked motion, a struggle
reflex drives the muscles in alternating bursts.

**Shape.** The creature preset is the reference: five rounded lobes (head, two arms, two legs) on a soft body, one
eye with a heavy brow.

---

## 6. Couplings and conversions

Every place two families meet is a named coupling module with one contract. This is where v1 and v2 grew special
cases, so it gets its own part.

### 6.1 Bodies and matter (liquid and granular)

**Bodies are moving solid boundaries in the matter grid.** Each substep, each body's shape is rasterised into the
matter grid as an open fraction per face (the fraction of the face not covered by solid, from the body's signed
distance at sub-cell samples) and a solid velocity per face, v + omega x r at the face centre. The projection then
uses the variational weights of Batty, Bertails and Bridson (2007): the open fraction scales each face's coefficient,
so a body pushing into water pushes it away smoothly, without the stair-step leaks of a binary mask.

**Matter pushes bodies back.** The force and torque on a body are the projected pressure integrated over its
boundary: for every face the body covers, pressure times covered area along the face normal, at the face position.
Buoyancy, drag, the push of a wave, a splash and water weight toppling a stack are all this one sum. Granular cells add
their frictional stress the same way.

**Explicit or monolithic.** Start explicit: the rigid step uses the pressure force from the last matter substep. Heavy
bodies are fine this way. Light bodies (wood, ice) can oscillate, because the force lags. If the float spike shows
jitter, move to monolithic coupling: the body's velocity enters the pressure solve as three extra unknowns per body
(Batty 2007 gives the form), and the force is consistent by construction.

**Resting bodies in still water.** A sleeping lake has no projection. Its pressure is hydrostatic, rho g times the
depth below the surface, and a body resting in it gets the same boundary integral with that pressure. A band checks
that the two agree: the same body floating at the same draft in awake water and in sleeping water.

**Particles never enter bodies.** After advection a particle inside a body (by the body's distance field) is pushed out
along the gradient to the surface, and its normal velocity relative to the body is removed.

### 6.2 Matter and ground

Ground is solid in the matter grid, with open fractions from its pixels. Particles come to rest on it and settle into
world pixels beside it. Erosion (5.8) turns ground into sediment or particles; deposition turns sediment back into
grains.

### 6.3 Air with matter and bodies

- **Drag** on particles, whitewater, embers and bodies: F = 1/2 rho_air C_d A |u_rel| u_rel. Light grains, snow and
  ash are carried by wind; rocks are not.
- **Lift-off by wind.** Loose surface grains move when the wind's friction velocity passes a threshold that grows with
  grain size and density (Bagnold), which gives drifts and dunes.
- **Bodies and matter are solid in the air grid,** moving solids with their velocity, so a falling rock pushes air and a
  pour stirs it.
- **Gas in liquid** is the bubble particle of 5.6; liquid in air is spray.

### 6.4 Heat across everything

Conduction between any two things that share a face (pixel, particle, body pixel, jelly triangle, air cell), with a
contact conductance where they are different objects. Convection is the solvers' own transport: particles carry their
enthalpy, the air grid advects its temperature.

### 6.5 Conversions

Mass is counted in integer units, with a pixel's worth of matter a fixed number of units (for example 1024), so a
partly burnt, evaporated or eroded pixel is exact. Every conversion conserves mass and energy and has a band.

| from | to | when | where |
|---|---|---|---|
| world pixel (loose) | particle | motion nearby, a body arrives, heat | mobilise, 5.2 |
| particle | world pixel | still for long enough | settle, 5.2 |
| body | smaller bodies and grains | strength exceeded | fracture, 5.5 |
| ground | body | disconnected, or cracked by stress | connectivity, 5.8 |
| ground (soil) | particles | slope screen fails, erosion, a blast | 5.8 |
| solid | liquid, and back | melting and freezing | phase change, 5.7 |
| liquid | air species, and back | boiling, evaporation, condensation | phase change, 5.7 |
| fuel (pixel or particle) | vapour, then products | gasification and combustion | 5.6 |
| granular plus water | damp grain, mud | moisture uptake | 5.4 |
| snow | firn, ice | compaction | 5.4 |
| anything | anchored ground | the anchor tool only | 8.1 |

Whether long-resting bodies ever merge into ground is open (part 12). Sleeping makes it unnecessary for cost.

---

## 7. Rendering

The renderer reads the snapshot and draws by phase. It never changes the simulation.

**World pixels and ground.** Chunk textures of material and colour seed, coloured through a palette per material.
Each chunk keeps a mip chain rebuilt when it changes, so a zoomed-out world costs by the screen, not by its size.

**Granular particles.** Drawn as pixels at their rounded positions in their own colour, so colour travels with the
grain. A pour is a continuous stream: at four particles per matter cell a falling stream has no gaps; if it thins,
draw it as a ribbon from particle density.

**Liquids** are drawn as a surface, never pixel by pixel:

1. Splat particle density into a pixel-resolution field; smooth it over about one matter cell.
2. Threshold it to a surface, snapped to the pixel grid so it keeps the pixel look.
3. Colour by depth below the surface (Beer-Lambert absorption per material: water darkens to blue-green, oil to amber).
4. Draw a lighter surface line, and foam from the whitewater particles.
5. Refract the background slightly through the surface.

**Bodies** are their masks drawn rotated with nearest-neighbour sampling, so the pixels stay crisp at any angle. They
are lit as volumes: a height field from the distance to the mask's edge (a dome or bevel by material) gives normals,
lit with diffuse and specular by material. Fresh fracture faces draw lighter.

**Gas, smoke and flame.**

- Smoke: soot density gives absorption.
- Steam: scatters white.
- Flame: drawn from temperature through a black-body colour (Planck, tabulated from about 800 to 2000 K), additive and
  emissive.
- Embers and sparks: particles carried by the air.
- Everything is sampled at pixel resolution from the 4 x 4 air grid with smooth interpolation, then quantised to
  the pixel grid.

**Jelly.** A smooth surface from the mesh, translucent, with a subsurface tint, specular highlights that sell the
gloss of the reference, and the eye as a decal in rest space, so it squashes with the body.

**Lighting.** 2D global illumination with radiance cascades (Sannikov 2023):

- cost is independent of the number of lights;
- soft shadows and bounce light;
- flames, lava and glowing metal light the world as emissive pixels.

Light shafts come from the radiance through the gas and the water as participating media. The fallback, for web or
weaker GPUs, is shadowed point lights by ray marching a jump-flood distance field.

**Display rate.** Bodies interpolate between the last two snapshots. Particles and fields draw as of the latest
snapshot.

**Web.** WebGPU where available, WebGL2 otherwise, with the expensive passes (cascades, refraction) dropped behind a
capability check. Every optional feature has a fallback, and the fallback is tested.

---

## 8. Interaction

### 8.1 Commands and tools

Input becomes commands, on the event, never by polling button state per frame. The tools:

- **Pour:** a stream of the chosen loose material at a rate in kg/s, with an initial velocity, as particles.
- **Drop:** a thing, grown while the button is held. Drag to outline a custom shape. A modifier anchors it as ground.
- **Erase, heat, cool:** heat and cool are a heat flux in watts, not a temperature set.
- **Inspect:** terse text showing material, temperature, phase, density, velocity, and family state (flowing or
  rigid for a grain, stress margin for a body, fuel, oxygen and burn rate for a fire).
- **Explain:** for the thing under the cursor, the forces and states that decide its motion:
  - a grain: its pressure, its friction state and the limit it is under;
  - a body: its contacts, its buoyancy and its strength margin;
  - a fire: its fuel supply, oxygen and heat balance.

  Built from the solvers' own intermediate values, not a separate model.

### 8.2 Machines

Machine parts are bodies with masks like any other thing, so they burn and break. Plan and stages:
`docs/plans/machines.md` (pixel-game-4#123). The rule that orders the work: **a machine adds nothing to the matter
physics that a body does not already have.** Every part goes into the pressure solve (ADR 0042) through the numbers it
already reads per body, centre `com`, inverse mass `im`, inverse inertia `ii` and the weights `wm`, `wi`. A machine
changes those numbers and what the motor adds to the spin; it never adds a pass.

- **An attachment is one body.** Drawing a solid onto a rotor merges it into the rotor's mask, so mass, centre and
  inertia stay exact from the mask (5.5) and no joint is needed. Separate parts with joints come later.
- **A driven axle is a kinematic body** (`im = ii = 0`, weights 0). It is an infinitely heavy moving boundary, which the
  solve already handles as it handles the floor. It turns at the speed the motor sets, and the water and sand get out of
  its way. The pressure torque the bodies pass already sums is the load on the motor.
- **A free axle is a pinned body.** Its reference point is the pivot instead of the centre of mass: `im = 0`,
  `ii = 1 / I_pivot` (I_cm + M d^2), r measured from the pivot in the coupling entries, and gravity as a torque about the
  pivot. That gives water wheels driven by a current, pendulums and seesaws, and a motor with real inertia, all solved
  implicitly with the water, with no in-tick drift off the axle.
- **The motor** is a permanent-magnet DC motor from a datasheet table (`data/machines.toml`, sourced):
  I = (V - k omega) / R and torque k I, a straight line from stall torque to no-load speed. The winding heats by
  I^2 R into its own heat capacity and cools to its case. Copper's resistance rises 0.39 % per kelvin, so a hot motor
  is weaker. Past the insulation class (B 130, F 155, H 180 C) it fails open and the axle runs free. A stall turns all
  of V^2 / R into heat, so a motor jammed in sand burns out without a rule for it.
- **Stress in a part** comes from the one rotor body: shaft shear 16 T / (pi d^3); bending at an arm's root from the
  face pressures outboard of it; and spin stress rho omega^2 (L^2 - r^2) / 2 in an arm of length L, so a rotor spun
  too fast flies apart. Each is set against the material's strength (the table in 5.5), and the break goes through
  the fracture path. The strength data is shared with load against strength (pixel-game-4#122).
- **Later, with care:** joints between two moving bodies (a motor on a cart, hinges, pistons, springs, pulleys) and
  limbs (chains of servos, IK from the character). Their coupling to matter takes the late push the way contacts do,
  which is the coupling's weakest path (ADR 0042 Open), so they come after single rotors are measured. Propellers in
  air need bodies coupled to the air grid (6.3), which is not built yet. Conveyors are a tangential surface velocity in
  their contacts, and platforms are kinematic bodies on paths, both by the same kinematic rule as a driven axle.

### 8.3 Weapons

A weapon is composed from data:

- **trigger:** semi, auto, burst, charge;
- **feed:** magazine size, reload time;
- **barrel:** spread, bloom per shot, recovery rate, recoil;
- **projectile:** mass, speed, drag;
- **payload:** impulse, heat, fire, explosion, a spray of matter.

Projectiles are swept every step, so they cannot tunnel. Against pixels the sweep is a grid traversal (Amanatides and
Woo 1987); against bodies it is a shape cast. An impact hands its impulse and energy to fracture (5.5), its heat to
5.7, and an explosion to the air projection (5.6).

Recoil kicks the aim, and a click inside cooldown fires when the weapon is ready (press buffer about 0.12 s). Pointer
jumps are not motion.

### 8.4 Life graphs

A creature's behaviour is a typed graph, evaluated once a tick in a fixed topological order; a cycle reads the
previous tick's value. Node types:

- **Sensors:** touch force per body region, temperature, light, ground contact, own velocity, damage, an eye ray.
- **Processors:**
  - oscillators (central pattern generators with frequency and phase);
  - thresholds, integrators and gates;
  - reflex arcs.
- **Actuators:** muscle activation, eye direction, skin colour.

The graph is data, editable in the editor, deterministic, and shaped so it can later be evolved: the genome is the
graph plus the body sculpt.

### 8.5 The game

Tower defence, built on the toy once the engine holds: levels made in the editor, run headless by the harness like
any scene.

---

## 9. Verification

Robin's rule: **the harness must see what he sees.** If a scene looks wrong while every check is green, a check is
missing. Write that check first, watch it fail, then fix the engine.

### 9.1 The layers of checks

1. **Unit tests** per solver, and tests at every crate edge.
2. **Physical-law bands** (9.2): the engine against a known law or experiment, so a wrong look fails a number.
3. **Conservation bands** for every mechanism and conversion: mass exact, energy within a stated drift.
4. **Determinism:**
   - the same replay gives the same hash every tick;
   - hashes match at 1 thread and at N threads;
   - native against wasm, if the determinism spike decides they share hashes.
5. **Sleeping parity.** Every scene also runs with sleeping off, and the two runs are compared within a band.
6. **Realism checks.** These measure what the eye sees, from recorded frames and state, each with a numeric band:
   - things floating with no support for longer than a fall time;
   - pillars and spires: the height-to-width ratio of a heap against what its friction angle allows;
   - noise in a still liquid: high-frequency colour variance across the pool;
   - mounding: surface flatness after the settle time;
   - layer order: oil above water;
   - slump speed: the height fraction of a released column at 1 s;
   - fire persistence: still burning while fuel and air remain.
7. **Measures are checked before they are trusted.** Each measure has a probe scene built to make it fail if it lies
   (for example, particles still in flight counted as resting). A band whose measure has not been probed is not
   evidence.

### 9.2 Physical-law bands

| scene | law or experiment | band |
|---|---|---|
| dam break | Ritter: front at up to 2 sqrt(gH); depth at the gate 4H/9 | front speed and gate depth in the early phase; collapsed in about a second for a 4 m column, flat by 5 s |
| slosh | T = 2 pi / sqrt(g k tanh(k d)), k = pi / L | period within 10 percent (4.8 s for a 10 m tank 2 m deep); more than 5 visible cycles |
| U-tube | T = 2 pi sqrt(L / 2g) | period, then both arms level |
| tank jet | Torricelli: v = sqrt(2 g h) | jet speed and its fall as the tank drains |
| layers | density | oil on water within seconds; a level interface |
| float | Archimedes | draft within 0.1 of the density ratio; bobbing decays |
| splash | momentum | splash height rises with impact speed; mass conserved |
| stack topple | rigid dynamics | the stack rotates as one before it separates; no block passes through another |
| repose | angle of repose equals phi | within 3 degrees, per material; held for 60 s (no creep) |
| column collapse | Lube et al. 2005 | run-out against aspect ratio |
| hourglass | Beverloo for sand (2D: Q = C rho sqrt(g) (W - k d)^1.5), Torricelli for water | sand rate constant; water rate falling as sqrt(h) |
| cut | H_c = (4c / gamma) tan(45 + phi/2) | stands below, slumps above |
| damp and dry | capillary cohesion | damp stands steeper than dry; saturated slumps |
| overhang | cantilever, sigma = 3 rho g L^2 / t | fails within 20 percent of the predicted span |
| breach | erosion feedback | an overtopped rim cuts a channel and the lake drains |
| pool fire | burning flux | burns the whole run; level falls 2 to 6 mm/min |
| puffing | f = 1.5 / sqrt(D) | dominant frequency of the flame height within 20 percent |
| flame height | Heskestad | mean flame height within 30 percent |
| quench | energy balance | fire out; the water's heat gain equals the heat removed |
| conduction | semi-infinite solid, erf solution | temperature profile within 5 percent |
| freezing | Stefan: thickness = sqrt(2 k dT t / (rho L)) | ice thickness on a cooled pond |
| lava crust | radiation and conduction | surface cools and crusts while the core stays liquid |
| compaction | snow densification | density rises with load toward firn |
| brittle | tensile strength | a slab breaks above a drop height, not below |
| grain | fibrous fracture | wood splits along its grain |

Several of these are from memory (part 13). Check each against its source before it becomes a band.

### 9.3 Scenes are processes

- **Built through the tools.** A scene is built with the player's tools (pours and drops as commands), never by
  writing state directly, so the harness replays what Robin does. A viewer session can be saved as a replay and
  becomes a harness scene.
- **Recorded every tick:**
  - the series each band reads;
  - the hash;
  - the frames for the realism checks.
- **Contact sheets.** The first second every 0.2 s, then every second. They are for review, the way Robin reviews:
  frame by frame, asking whether this looks like the real thing.
- **Filmstrips.** Any decision that affects the look gives Robin a filmstrip before anything is built on it.

### 9.4 The report

One page per run. Each scene shows its contact sheet, its bands, its realism checks and its worst failure.

- **The headline is the worst of everything judged.** A scene with any failing realism check is WRONG, whatever its
  bands say.
- **A known failure is still shown as WRONG,** with its numbers. The known list exists only to keep verify from going
  red, never to soften the headline.

### 9.5 The viewer

The viewer runs the same scenes and the same tools interactively, with the inspector and explain, at the URL of
the web build. Native has the same viewer. After any simulation change Robin may look at, rebuild the web build and
say which commit is live.

---

## 10. Performance budgets

These are targets, and the spikes measure the truth. Cost follows activity and object count, never world size.

**Native** (a recent 8-core laptop, 60 frames a second):

| what | budget |
|---|---|
| typical busy scene: 50,000 moving particles, 200 awake bodies, an air grid over the screen, one fire | simulation within 8 ms a tick, threaded |
| render at 1440p with lighting | within 4 ms |
| settled world, any size | under 0.5 ms a tick |
| 2,000 sleeping bodies beside one active screen | within 10 percent of the active screen alone |
| zoomed out to 1/16 | render within 4 ms |

**Web:** one thread by default, with threads where cross-origin isolation allows. The caps are lower: about 20,000
moving particles and 50 awake bodies, with simulation within 10 ms. Showcase scenes are built to fit.

**Estimates to check:**

- **Matter solver transfers:** 30 to 60 ns per particle per substep on one thread.
- **Projection:**
  - MIC(0)-PCG: 30 to 80 iterations;
  - multigrid-preconditioned CG: 5 to 10.
- **Typical scene:** 1 to 3 ms for 20,000 to 50,000 particles.
- **Whole screen in motion** (640 x 360 pixels, about 230,000): about 10 ms on one thread, which is why native threads
  by fixed tiles.
- **Air grid:** 160 x 90 cells for that screen, cheap.

Each solver gets a benchmark with a committed budget as soon as it exists, and a regression fails verify. Over
budget, time slows (2.1); nothing is skipped.

---

## 11. Plan

### 11.1 Spikes

Each spike produces numbers and, when it affects the look, a filmstrip for Robin. Each ends in an ADR.

1. **Scale.** A dam break and a sand pour at 0.05, 0.1 and 0.2 m pixels, side by side.
   - Cheap: the liquid spike's code at three settings.
   - Robin picks the pixel size from the filmstrips.
2. **Liquid.** APIC with projection on the 2 x 2 grid. Passes when:
   - dam break, slosh and U-tube are within their bands;
   - oil layers on water;
   - mass is exact;
   - the hash is the same at 1 and N threads;
   - native and wasm agree (or the ADR says why not).

   Records its cost at 50,000 and 230,000 particles. Robin gets the dam break and slosh filmstrips.
3. **Rigid.** The candidates of 5.5. Passes when:
   - a 20-box stack stands for 60 s;
   - a 100-box pyramid stands;
   - a tall stack pushed at the top topples as one;
   - a hinge and motor drive a wheel;
   - a fast bullet does not pass through a thin plank;
   - the run is deterministic at 1 and N threads, and between native and wasm (or the ADR says why not);
   - 2,000 sleeping bodies stay within the cost budget.

   Robin gets the topple filmstrip.
4. **Granular.** Candidates A and B of 5.4, in the liquid spike's code. Passes when:
   - sand, gravel and dirt each repose within 3 degrees of phi for 60 s;
   - the hourglass rate is constant;
   - column collapse run-out matches Lube;
   - a cut stands and fails at H_c;
   - a box rests on sand.

   Robin gets filmstrips of A and B side by side.
5. **Air and fire.** Passes when:
   - an oil pool burns at its rate for 10 simulated minutes;
   - the flame puffs at the predicted frequency;
   - water puts it out and makes steam;
   - a smoke plume rises and curls.

   Robin gets a filmstrip.
6. **Large world.** A sparse world of 16,384 x 4,096 pixels, with 2,000 sleeping bodies and one active screen. Passes
   when:
   - the tick costs within 10 percent of the active screen alone;
   - the render zoomed out to 1/16 takes under 4 ms;
   - the hash is identical with the camera in two places;
   - positions keep their precision 10,000 pixels from the origin.

**Order.** Scale first, because it is cheap and sets every number after it. Then liquid and rigid, in parallel
(they touch different files). Then granular, air and fire, and large world.

### 11.2 Milestones

| milestone | contents | exit |
|---|---|---|
| M0 foundation | repo, layers, determinism core, commands, sparse world store, headless runner, series and hashes, bands, contact sheets, the report page, a viewer shell with the web build; the spikes | the spikes' ADRs; verify green; the report live |
| M1 the defining world | the matter solver (liquid and granular), bodies and their coupling, pour and drop, sleeping with parity, camera and zoom, rendering by phase for liquid, grain and bodies | topple, level, slosh, float, splash, repose, hourglass bands; realism checks green; Robin has looked |
| M2 heat and fire | enthalpy and phase change, the air grid, combustion, wood burning, quench, steam, lava crust, wind | pool fire, puffing, flame height, quench, conduction, freezing bands |
| M3 ground and geology | connectivity, the stress check, slopes and moisture, mud, erosion, breach, snow, fracture by type | cut, overhang, damp and dry, breach, compaction, brittle, grain bands |
| M4 the look | radiance cascades, light shafts, bodies lit as volumes, whitewater, flame and smoke look | Robin's eye on filmstrips |
| M5 things | trees, grass, machines | machines run, trees burn and fall |
| M6 jelly | soft bodies, damage states, the creature preset | the reference look; burn, freeze, melt, tear, cut, burst scenes |
| M7 life | life graphs, struggle reflex | a creature walks by its oscillators; trapped jelly fights |
| M8 weapons and editor | composed weapons, swept projectiles, the full tool set | weapon scenes; no tunnelling |
| M9 the game | tower defence | Robin plays it |

No new material breadth before M1's exit. Each milestone's exit includes Robin looking at the contact sheets.

---

## 12. Open questions for Robin

1. **Pixel size.** From the scale spike's filmstrips. It sets how fast everything looks.
2. **Gas and fire as fields.** They are drawn at pixel resolution, but they are not pixels in the grid. This follows
   from mechanics by family; confirm.
3. **Native and web.**
   - Option 1: shared hashes (identical results).
   - Option 2: shared behaviour bands only (each platform deterministic on its own).

   The determinism spike says what is possible.
4. **Resting bodies.**
   - Option 1: rubble stays as sleeping bodies forever.
   - Option 2: long-buried bodies may merge into ground.
5. **Language.** Rust is recommended (4.1). Confirm or redirect.

---

## 13. Sources

Physical laws, experiments and data:

- Pool fire puffing, f = 1.5 / sqrt(D) (Cetegen and Ahmed 1993), via https://arxiv.org/pdf/1803.10400
- Beverloo's law in 2D silos: https://arxiv.org/pdf/0707.4550
- Babrauskas, "Estimating Large Pool Fire Burning Rates", Fire Technology 1983, via
  https://www.aidic.it/cet/13/31/143.pdf
- Lube et al., "Collapses of two-dimensional granular columns", Phys. Rev. E 72 (2005)
- Ritter (1892), dam break on a dry bed; any open-channel hydraulics text
- Heskestad, flame height correlation; SFPE Handbook of Fire Protection Engineering
- Terzaghi, effective stress; Shields, incipient motion; Partheniades, cohesive erosion; Bagnold, wind-blown sand: any
  soil mechanics or sediment transport text
- Weibull, size effect in brittle strength

Methods:

- Bridson, *Fluid Simulation for Computer Graphics*, 2nd ed., 2015: MAC grids, projection, MIC(0)-PCG, ghost fluid
  free surfaces
- Jiang et al., "The Affine Particle-In-Cell Method", SIGGRAPH 2015
- McAdams, Sifakis and Teran, "A Parallel Multigrid Poisson Solver for Fluids Simulation on Large Grids", SCA 2010
- Batty, Bertails and Bridson, "A Fast Variational Framework for Accurate Solid-Fluid Coupling", SIGGRAPH 2007
- Batty and Bridson, "Accurate Viscous Free Surfaces for Buckling, Coiling, and Rotating Liquids", SCA 2008
- Kugelstadt et al., "Implicit Density Projection for Volume Conserving Liquids", TVCG 2019
- Ihmsen et al., "Unified spray, foam and bubbles for particle-based fluids", CGI 2012
- Zhu and Bridson, "Animating Sand as a Fluid", SIGGRAPH 2005:
  https://www.cs.ubc.ca/~rbridson/docs/zhu-siggraph05-sandfluid.pdf
- Narain, Golas and Lin, "Free-flowing granular materials with two-way solid coupling", SIGGRAPH Asia 2010:
  https://history.siggraph.org/?p=197300
- Klar et al., "Drucker-Prager Elastoplasticity for Sand Animation", SIGGRAPH 2016
- Hu et al., "A Moving Least Squares Material Point Method", SIGGRAPH 2018
- Stomakhin et al., "A Material Point Method for Snow Simulation", SIGGRAPH 2013
- Granule-in-cell, sand and water mixtures (2025), for moisture: https://arxiv.org/pdf/2504.00745
- Stam, "Stable Fluids", SIGGRAPH 1999
- Fedkiw, Stam and Jensen, "Visual Simulation of Smoke", SIGGRAPH 2001
- Selle et al., "An Unconditionally Stable MacCormack Method", J. Sci. Comput. 2008
- Feldman, O'Brien and Arikan, "Animating Suspended Particle Explosions", SIGGRAPH 2003
- Macklin, Muller and Chentanez, "XPBD: Position-Based Simulation of Compliant Constrained Dynamics", MIG 2016
- Macklin and Muller, "A Constraint-based Formulation of Stable Neo-Hookean Materials", MIG 2021
- Catto, Box2D v3 and the Solver2D comparison of soft-step solvers, box2d.org blog, 2024
- Sannikov, "Radiance Cascades", 2023
- Amanatides and Woo, "A Fast Voxel Traversal Algorithm for Ray Tracing", Eurographics 1987

Everything without a URL is cited from memory, including every constant in the tables of part 5. Check each source
before its numbers become a band, and record the check beside the band.
