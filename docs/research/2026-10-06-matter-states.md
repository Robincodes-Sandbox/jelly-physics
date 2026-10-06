# Matter states: heat, phase change, moisture, cohesion

Dated 2026-10-06. Robin: "I want the matter we have currently, liquids etc to interact more realistically ... figure
out cleanest way to implement this while keeping performance lean." Bodies are parked (ADR 0029). The plan is ADR
0030; this is the survey behind it. Sources come from search abstracts; constants marked *check* are still to be
verified before they become a band.

## What interacts today

| pair | today | in life |
|---|---|---|
| oil, brine, water | layer by density, sink or rise at terminal speed (`slip.rs`) | the same, plus slow mixing of brine into fresh water |
| grains in liquid | sink at terminal speed and heap under water | the same, plus wetting: damp sand stands, saturated soil turns to mud |
| lava and water | pass each other as two liquids of different density | quench: steam, a glassy crust, lava under a crust it keeps breaking |
| lava and snow | the same | snow melts, then boils |
| snow | spreads like dry sand (`snow/column` WRONG) | stands in blocks, compacts, melts |

Particles and pixels already carry `enthalpy_j_kg` and `moisture`. Settle and wake copy both, but nothing reads
them. The matter grid has a viscosity and a cohesion per cell, filled from the material table.

## The field

- **Heat in particle-grid methods.** Stomakhin et al. 2014 ("Augmented MPM for phase-change and varied materials")
  carry temperature on particles, solve heat on the MPM grid, and drive material parameters from it, so melting
  ice softens through a range rather than switching. They use a MAC-style projection like ours.
  [Disney page](https://disneyanimation.com/publications/augmented-mpm-for-phase-change-and-varied-materials/),
  [PDF](https://www.math.ucla.edu/~cffjiang/research/melt/paper.pdf)
- **Sand and water as two species.** Tampubolon et al. 2017 run sand and water on two MPM grids, coupled by a
  momentum-exchange (drag) term. Sand's cohesion varies with water saturation. This is the reference for wet sand,
  debris flows and pore water.
  [PDF](https://math.ucdavis.edu/~jteran/papers/PGKFTJM17.pdf)
- **Sediment in a flow.** Gao et al. 2018 couple Drucker-Prager sediment to a multigrid-preconditioned fluid solver
  through a momentum-exchange force.
  [PDF](https://pages.cs.wisc.edu/~sifakis/papers/MPM-particle-laden-flow.pdf)
- **Granule-in-cell.** Tang et al. 2025 drive DEM granules through a PIC fluid with density projection, preserving
  volume exactly.
  [arXiv 2504.00745](https://arxiv.org/abs/2504.00745)
- **Wet sand strength.** Pakpour et al. 2012: sand is strongest at about 1 % water by volume, and a column's height
  grows as the 2/3 power of its base radius. Cohesion comes from capillary bridges. It peaks at low saturation and is
  gone when the sand is fully saturated (the shear-strength literature agrees).
  [Scientific Reports](https://pmc.ncbi.nlm.nih.gov/articles/PMC3412320),
  [Richefeu et al., arXiv](https://arxiv.org/pdf/cond-mat/0604368)
- **Lava cooling.** Lava models track enthalpy per cell with a solid-fraction threshold for crust, and a viscosity
  that rises steeply as temperature falls. Radiation from the surface dominates the loss in air. Hot lava breaks
  through its own crust.
  [EGU 2024 abstract](https://meetingorganizer.copernicus.org/EGU24/EGU24-16851.html)
- **Lava and water.** A vapour film forms at contact (Leidenfrost). The heat transfer coefficient is about 400
  W/m2 K in film boiling and about 4000 once the film collapses. Lava-water experiments report up to 1.7e3. *check*
  [Leidenfrost effect](https://en.wikipedia.org/wiki/Leidenfrost_effect),
  [Mudawar 2004, quench](https://engineering.purdue.edu/mudawar/files/articles-all/2004/2004_5.pdf)
- **Evaporation and condensation.** Hochstetter and Kolb 2017 simulate the air phase on a coarse grid coupled to
  particle liquid, with liquid particles that shrink as they evaporate. This is the brief's air grid (5.6).
  [Eurographics library](https://diglib.eg.org:443/xmlui/handle/10.1145/3099564-3099580?show=full)

## What it means here

**Cohesion is the keystone.** Wet sand, snow, soil, an ice floe and a lava crust are all grains whose contacts carry
tension up to a strength. Today cohesion does not hold: snow's diagnosis (`docs/learnings/snow.md`) found the
corner shear rows reading air faces. Fixing that once fixes snow and soil, and is what every later state builds on.
One mechanism, so frozen and sintered matter need no rigid-body path while bodies stay parked. A big connected solid
becoming a body is ADR 0029's business, later.

**Heat at pixel resolution, on the tick clock.** Timescales at a 1.5 cm pixel, from SI constants (*check*):

| process | time |
|---|---|
| lava pixel crusting under one water face, film boiling | about 20 s |
| water pixel boiled off one lava face | about 35 s |
| lava's conduction time constant, pixel to pixel | about 500 s |
| conduction stability limit for every material | over a second |

All of these are far slower than a tick, so heat needs no substeps: one explicit pass a tick, over pixel faces,
fluxes from the old values (Jacobi). That is order-free, so it threads by rows and stays bit-identical. Between
different materials the face uses a contact coefficient from data (film boiling, convection to air) rather than k/d.
That coefficient is what makes lava quench in seconds and not minutes.

**Phase changes move a particle between materials, not between solvers.** The enthalpy curve per material (sensible
heat, then a latent plateau) gives the phase. Crossing a plateau changes the particle's material id, keeping its mass
and position:

- water to ice;
- ice and snow to water;
- lava to basalt, as a sintered grain.

The matter solver already reads the family per particle each substep. Boiling waits on the air grid. Until then
water holds at 100 C partly vaporised: energy is accounted and the renderer can draw bubbles.

**Moisture as water held in a grain's pores.** A water particle beside dry grains is absorbed into their moisture
up to the pore volume (porosity about 0.4, *check*). Moisture wicks between grains and drains down. Cohesion follows
saturation: it rises to a peak near 1 to 10 % and falls to zero at full saturation. Saturated soil above a strain
becomes mud (the brief's Bingham liquid). Mass stays exact only if the exchange is in integer units, so moisture
becomes an integer count of water units (1/1024 of a water pixel) rather than a float.

**The air grid is a separate step.** Steam, smoke, fire and wind on snowflakes all need it (brief 5.6). It is cheap
at 4 x 4 px (5,700 cells for the whole viewer), but it is a solver of its own and gets its own ADR.

## Keeping it lean

- Heat, phase and moisture run once a tick, not once a substep. That is 4 to 13 times fewer passes than the matter
  solver.
- One pixel map of the awake particles a tick, shared by settle, heat and moisture. Settle already builds part of
  one.
- Per-material constants go in lookup tables built once, as the friction coefficient `mu` is.
- A tile with nothing far from ambient and no moisture gradient does no heat or moisture work. Liquid-only scenes
  pay nothing.
- Sleeping heat runs on the slow clock (brief 5.7) with a parity test: a cooling lava field cools on time without
  waking matter.
