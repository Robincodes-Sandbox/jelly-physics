# 0030 Matter states: cohesion first, then heat, phase change and moisture on the tick clock

Status: proposed, 2026-10-06, branch `matter-states`. Plans brief 5.4 (moisture), 5.7 (heat and phase change) and
6.5 (conversions) for the solver as it now stands. Survey: `docs/research/2026-10-06-matter-states.md`.

## Context

Robin wants the existing matter to interact realistically, and lean. Today materials meet only through density
(layering, terminal-speed slip). Enthalpy and moisture ride on every particle and pixel unread. Cohesion does not
hold (`snow/column` WRONG; `docs/learnings/snow.md`).

## Decision

Five stages. Each is narrow, has its cases written first, gets its own ADR when built, and is merged when its bands
hold.

1. **Cohesion that holds.**
   - Corner shear rows leave out faces with air on both sides (snow's variant B).
   - Cohesionless grains get a traction-free surface, so variant B does not stiffen sand.
   - Judged by `snow/column`, `granular/column-collapse`, and the sand and gravel pours.
   - Wet sand, ice and crust all build on this.
2. **Heat.**
   - Enthalpy per particle and pixel; temperature from each material's curve.
   - One explicit pass a tick over pixel faces, with fluxes from the old values, threaded by rows.
   - k/d within a material; a contact coefficient from data between materials and to ambient air (convection, and
     radiation linearised per tick).
   - Lava's viscosity follows temperature, through the per-cell viscosity the grid already has.
   - Cases: energy accounted to a band; lava in air crusts on time; a hot slab cools at the analytic rate.
3. **Phase change.**
   - A material lists its transitions in `materials.toml`: water to ice, ice and snow to water, lava to basalt.
   - Crossing a latent plateau changes the particle's material id, keeping mass and position. Mass is exact and
     energy is accounted.
   - Frozen and solidified matter are sintered grains (cohesive granular) in the matter solver, so ice floats and
     crust breaks without the rigid-body path.
   - Boiling holds water at 100 C until stage 5.
   - Cases: lava into a pool makes a crust and warm water, with energy accounted; snow on lava melts; a pond freezes
     from the top.
4. **Moisture.**
   - Water particles are absorbed into neighbouring grains' pores, up to the porosity.
   - Moisture wicks and drains on the tick clock, in integer units of 1/1024 of a water pixel, so mass stays exact.
   - Cohesion follows saturation, peaking at low water content (Pakpour et al. 2012). Saturated soil yields to mud.
   - Cases: a damp sand column stands, dry and saturated ones slump; a pour onto dry sand soaks in; mass is exact.
5. **The air grid** (own ADR, brief 5.6): 4 x 4 px, steam as a species, condensation back to water. Smoke, fire and
   air drag for snow follow on it.

**Lean, as a rule of the feature:**
- Stages 2 to 4 run once a tick, never per substep.
- They share one pixel map of awake particles with settle.
- They skip tiles at ambient and dry.
- Sleeping heat steps on the slow clock with a parity test.

**Cost budget:** a scene with none of these effects pays under 1 % of a tick. A scene with them pays under 10 %.
`jp bench sandbox` checks both.

## Consequences

- PHYSICS_VERSION bumps at each stage.
- Moisture turns from f32 to an integer count: a format change for snapshots, recorded in stage 4's ADR.
- Basalt and ice join `materials.toml` as granular materials with cohesion.

## Amendment, 2026-10-07: the plan as agreed with Robin

Robin: "note down this plan for materials", after asking about pressure, which properties show, state changes and
steam engines. The GPU solver goes first (ADR 0032, order amended the same day); the stages below follow it and are
written for the GPU and the CPU together.

**Stage 0, the material contract** (own ADR, before stage 1). A material is a family (which law moves it), properties
in SI with sources, its state (enthalpy, moisture, damage) and a transition table. A new material is a row in
`materials.toml`, never code. Every stage after adds to this shape.

**Stage 1 grows two checks.**
- *Wake on load:* a settled heap that is undercut slumps. Today a settled heap is rigid (gravel 44 deg asleep against
  35 awake). Judged by an undercut case and by gravel repose matching asleep and awake.
- *Load against strength* for settled solids. The projection's pressure on a settled piece's faces is set against its
  tensile strength across its thinnest section, with the beam rule for spans (stress grows as span squared over
  thickness squared). Past it, the piece breaks off as a body or as grains. One check covers cave roofs, dams, crust
  over magma and bursting vessels. A stress field inside rock is not simulated: it costs much and shows little.

Stage 1's friction fix lands on the CPU before grains are ported to the GPU, so the port takes the corrected rows.

**Stage 3 adds freezing's 9 % expansion.** Confined, it splits rock (frost wedging) through the strength check.

**Stage 5's air grid is compressible.** The ideal gas law means steam in a sealed pocket holds pressure and pushes on
walls and bodies. Water flashing to steam (about 1,700 times its volume) against hot rock or lava is the violent case.
This choice is made now because the incompressible projection cannot store gas pressure.

**Bodies gain joints** (hinge, crank; rapier has them), alongside ADR 0029's coupling.

With these, a steam engine needs nothing extra: heat, boiling, compressible gas, gas pressure on a body's face, joints,
and the vessel's strength. Its band is a law: work out stays under the Carnot bound for heat in.

**What is simulated, ranked by what shows:**

| worth it | why |
|---|---|
| temperature as glow (black-body colour) | the largest visual gain for its cost; the renderer reads enthalpy |
| viscosity with temperature | lava slows, wrinkles, crusts |
| density | layering, floating; done |
| friction angle, cohesion | whether a cliff stands; shapes the world |
| moisture | wet sand darkens and stands, mud, drying clay cracks |
| strength and fracture | things break into chunks |
| gas and steam | plumes, pressure, bursts |

Kept rough or out:
- conductivity and specific heat beyond a factor of two (they only set a timescale);
- liquid compressibility, rock elasticity, Poisson's ratio (invisible wave speeds);
- surface tension (water's capillary length is 2.7 mm, under the 15 mm pixel; it acts only as wicking);
- exact radiation;
- slow chemistry.

**State changes in scope:**
- water to ice and back, and water to steam and back;
- lava to basalt, and rock to lava (pillow lava under water);
- wood to charcoal to ash, with smoke;
- snow to firn to ice;
- soil with water to mud, then cracked clay as it dries;
- salt with water to brine, and back by evaporation;
- sand to glass at about 1,700 C;
- later, ore to metal, if engines need a strong vessel.

The inspector and metrics show the projection's pressure (cheap; it is computed already).
