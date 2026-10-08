# 0058 Contacts and skins: how materials act on each other

Status: proposed, 2026-10-08, on branch `reactions`. The next stage of the materials plan (ADR 0048, after its stages
A to C). GPU first (ADR 0035). Not built.

## Context

Robin, 2026-10-08: lava barely heats the water it falls into. That led to the general question: how should materials
act on each other, for heat and for everything else, and where else would a skin help?

Robin, the same day, on the boiling fix (ADR 0057): no rules keyed to what sits beside a cell. Heat moves whatever is
there, and each material does what its own properties say with what it receives.

The lava's trouble is resolution, not temperature. A lava pixel holds enough heat to bring 11 pixels of water to the
boil. But the grid passes heat between two 1.5 cm cells as if each were at its mean temperature, so the lava-water
face carries about 57 W/m2 K and a lone lava pixel in water takes about 3.5 minutes to give up most of its heat. A
real 1.5 cm piece of lava gets most of its heat out in 20 to 30 s. What the grid misses happens in a layer
millimetres thick at the contact: the skin.

## The principle: three parts, no pair tables

Every interaction between materials is one of three things:

1. **State a particle carries.** Its enthalpy (done), and in time the species it holds: water as moisture, dissolved
   salt (done, ADR 0053), fuel volatiles, char. Each material has a capacity for each, and a diffusivity.
2. **Fluxes across contacts.** Each carried quantity moves across every contact by its difference times a transfer
   coefficient. The coefficient comes from the two sides' properties and from how long the contact has existed.
   Nothing asks what material is on the other side.
3. **A material's own rules on its own state.** These cover phase plateaus (melting, ADR 0048; boiling, ADR 0057),
   ignition and pyrolysis, dissolving up to its solubility, setting, and drying. Each rule reads only the particle and
   its cell.

A new interaction comes from adding a property, never from a pair. Pair data stays only where the physics itself is
pairwise. That means solubility (a solute names the species it dissolves in, as now) and later wetting (a contact angle
against water). Even then it is keyed to a species, not to a material pair.

## The skin: one law for every diffusive exchange

When two bodies meet, the exchange between them starts fast and slows as a layer of changed material grows from the
contact. The layer's depth is sqrt(pi D t), where D is the diffusivity of the quantity and t is the contact's age. The
same mathematics describes three exchanges:

| quantity | D | law at the contact | source |
|---|---|---|---|
| heat | kappa = k / (rho c) | q = (T1 - T2) e1 e2 / (e1 + e2) / sqrt(pi t), e = sqrt(k rho c) the effusivity; the face sits at Ti = (e1 T1 + e2 T2) / (e1 + e2) | Carslaw and Jaeger 1959 |
| a dissolved species | its diffusivity in the liquid | flux = (c_sat - c) 2 sqrt(D / (pi t)) | Higbie 1935, penetration theory |
| momentum | nu | the shear layer of Stokes' first problem | Stokes 1851 |

The grid already resolves momentum (the projection and viscosity). Heat and species are where it fails, because their
layers are far thinner than a cell for the times that matter. The table gives how long each material's layer takes to
reach half a cell, (h/2)^2 / (pi kappa) at 1.5 cm. Before that time, the grid underestimates the exchange:

| material | effusivity, W s^0.5 / m2 K | layer reaches half a cell |
|---|---|---|
| rock | 2398 | 13 s |
| ice | 2058 | 16 s |
| lava | 2205 | 39 s |
| sand | 631 | 79 s |
| water | 1585 | 125 s |
| wood | 319 | 127 s |
| oil | 499 | 198 s |

Almost everything a player watches happens inside those windows.

**Surface renewal.** Motion keeps a contact young (Danckwerts 1951). Water running over hot lava keeps meeting it
fresh, so it cools the lava faster than a still pool does. Stirring dissolves salt faster. Wind dries a surface
faster. With a contact age, these come out without a convection model: the age is capped at the time to slide a
pixel, h / |v_rel|.

## Decision

- **A contact age per particle.** One f32 in `state`: seconds since its surroundings last changed. It is reset when
  it moves a pixel relative to its neighbours, and after a jump in the temperature of the cell beside it (a new
  contact). Gather takes each cell's youngest age (`atomicMin`).
- **Face law.** Across a face, the exchange is the larger of the grid's steady conductance (two half cells in series,
  as now) and the contact law, the effusivities over sqrt(pi t). The face's age is the younger of its two cells'
  ages, so both sides compute the same flux and the transfers cancel exactly. A face's first tick uses t = dt / 2, the
  mean of 1 / sqrt(t) over the tick. The existing cap (a quarter of what would equalise the pair) still bounds every
  face, so nothing handed to the GPU is unbounded as t goes to 0.
- **The skin temperature.** From the same numbers, Ti = (e1 T1 + e2 T2) / (e1 + e2) is the temperature of a particle's
  surface, as opposed to its mean. Rules that happen at a surface read it: ignition, freezing, the crust's
  stiffness, and the glow drawn on screen. The mean still sets everything that happens through the bulk.
- **The same age for species.** Dissolving (ADR 0053) and moisture use the Higbie flux with the species'
  diffusivity, in place of the rate that is now fixed from the grain size.

## Where it matters, most first

1. **Lava.**
   - Quenching in water, and its crust in air and on the ground. Lava against water starts at a face of 677 C,
     against rock 561 C, and against sand 898 C.
   - The crust as it should look: a black skin with glowing cracks, drawn from Ti rather than from the mean.
   - A crust that stiffens while the inside flows, which gives ropy lava and lava running in tubes under its own
     skin. This would use viscosity from the skin temperature, as ADR 0045 already makes viscosity follow temperature.
   - Closes: `heat/lava-crust`, `demo/lava-pool`.
2. **Ignition.**
   - A solid ignites when its surface reaches the ignition temperature, long before its core does. The thermally thick
     ignition time is t = (pi / 4) k rho c (T_ig - T0)^2 / q^2 (Quintiere, Fundamentals of Fire Phenomena). For wood
     at 25 kW/m2 this is about 14 s. Real tests run 30 to 100 s, from absorptivity and losses. The grid as it is
     heats the whole 1.5 cm cell first, which takes about 170 s.
   - Wood touching lava has a face at 1007 C at once, so it should catch on contact.
   - Oil's surface reaches its flash point ahead of the flame (ADR 0055, rule 3).
   - Char: a skin that is already pyrolysed insulates the wood below it, so burning wood slows itself down.
3. **Freezing and melting.**
   - A pond skins over with ice while the water below stays liquid.
   - Ice melts faster in stirred water than in still water (renewal).
   - Snow on lava has a face at 991 C and goes at once.
   - Frost forms on the coldest surfaces first.
4. **Dissolving and mixing.**
   - Salt and sugar dissolve at the Higbie rate, faster when stirred.
   - Dye fronts.
   - This puts ADR 0053's grain-size rate on the same law as heat.
5. **Moisture**, once water is carried as a species:
   - wet sand darkens and turns cohesive from the contact inwards;
   - mud dries from its surface into a crust that cracks;
   - soil takes rain at its surface.
6. **Surface chemistry:**
   - char burns at the rate oxygen diffuses to it (Spalding's B number);
   - sand smothers a fire by cutting renewal at the fuel's surface;
   - rust, and cement setting where water reaches it.

Not used for momentum or for granular contact. The grid and the friction solve already handle both.

## Order of work

Each step gets cases with theory bands before it is built:

1. **The contact age and the heat face law.**
   - Cases: `heat/contact-temperature`, two half-spaces whose face sits at Ti within 10 % for t under the
     half-cell time; `heat/lava-crust`; `demo/lava-pool`.
   - A new `heat/ignition-time` case, a slab of wood under a fixed flux, with the band from Quintiere's thick-body
     time.
2. **Ti in the view: the lava crust.** A filmstrip for Robin before anything is built on it (the look rule).
3. **Ti in a material's own rules:** ignition, freezing, and the crust's viscosity.
4. **Species with the same age:** dissolving on the Higbie rate, then moisture as a carried species.
5. **Renewal by relative motion.** Cases: lava cooled in moving water against still water; salt dissolving stirred
   against still.

## Cost

- **Memory:** one f32 a particle (the state stride goes from 16 to 20 bytes) and one word a cell (CS 8 to 9; ADR 0057
  took the last spare).
- **Work:** an `atomicMin` per particle in gather, and a sqrt per face in conduct.
- **Budget:** expected under 0.1 ms on the water budget pour, to be measured with `jp budget` and taken from the
  reserve.
- **Other code:** saves (ADR 0031) and the state readback carry the new word.

## Rejected

- **Raising conductivities so the lava looks busier.** It is wrong at every other time and in every other pairing.
  It is a constant in place of a law.
- **A finer grid near contacts.** It costs far more, and it still misses the first seconds.
- **Pair tables** (lava with water, lava with wood). They are the special cases this design exists to avoid.
- **A second temperature stored per particle** (a two-node skin). The contact law gives the face temperature from
  the two sides and the age, so storing it adds state without adding physics.

## CPU backport

None: the CPU path has no heat (ADR 0035). Once it does, the age is a particle field and the face law is a local
term. It ports as written; a row goes in `docs/backport.md` when it is built.
