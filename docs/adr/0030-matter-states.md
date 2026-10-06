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
