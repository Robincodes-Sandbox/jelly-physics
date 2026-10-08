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

## Review: what the sixteen materials lack (2026-10-08)

Read from `data/materials.toml`, the shaders and the last full `jp cases --gpu` run. Three things this review turned up
are data or structure, not missing physics. They are cheap and come first:

- **Snow spawns at 20 C and has no `melted`.** It is warm snow that can never melt. It should be ice at 300 kg/m3:
  `melted = "water"`, melt at 0 C, and spawned at -5 C like ice.
- **Lava has no frozen form.** It cools to 20 C and stays a liquid of 1e6 Pa s. Basalt sets between its liquidus,
  about 1200 C, and its solidus, about 1000 C, giving out about 400 kJ/kg as it does (from memory, unchecked).
- **Salt water exists twice.** There is the `brine` material at a fixed 1100 kg/m3, and there is water carrying
  dissolved salt (ADR 0053). That is one mechanism with two contracts. `brine` should become a pour preset: water
  carrying salt at 14 %.

By material, what each has and what the scene below needs from it:

| material | has | lacks |
|---|---|---|
| rock | conduction, emissivity | thermal expansion; fracture from thermal stress; it can't be a product (lava setting) |
| water | ice below 0, boiling plateau (0057), salt as a species | thermal buoyancy and the 4 C maximum; boiling point by depth; evaporation below boiling; condensation back from the air; freezing point lowered by salt; wetting other materials |
| ice | melts to water | rigid blocks (it is granular, so a block slumps into a raft); frost growing from vapour |
| snow | a granular at 300 kg/m3 | melting (see above); compaction to firn and ice |
| lava | viscosity by temperature (0045) | the skin (this ADR); setting into rock; latent heat of crystallisation; glass when quenched; thermal expansion |
| sand, gravel, soil | friction, heat | moisture: cohesion when damp, mud when wet, drainage through pores at their permeability; drying |
| wood | heat, emissivity | pyrolysis into volatiles and char; ignition from its surface; moisture; char as a material |
| oil, crude | boil to fuel vapour | evaporation below boiling, which is what gives a flash point (0055 rule 1); spreading as a film thinner than a pixel |
| tar | viscosity by temperature, fuel above 400 C | none the scene depends on, apart from the thick-liquid failures below |
| honey | viscosity by temperature | mixing with water: it is sugar dissolved in water, and a drop in a pond should dissolve, not stay a separate liquid |
| salt | dissolves into water (0053) | freezing-point depression, which is how salt melts ice |
| brick | conduction | thermal stress (spalling), nothing urgent |
| rigid bodies | contact, friction | heat of any kind: `bodies.wgsl` carries no temperature, so a plank in a fire stays at 20 C |

Every material lacks two things: **radiation between surfaces** (an open face radiates only to the ambient, so a lava
flow can't ignite a wall across a gap), and **thermal expansion** (density never depends on temperature).

The failing cases, by cause:

| cause | cases |
|---|---|
| no skin | `heat/lava-crust`, `demo/lava-pool`, `demo/lava-pool-cools`, `look/lava-air` |
| maximum principle broken | `look/lava-water`: hottest 1200 C when nothing started above 1150 C. A bug, separate from the skin |
| no thermal buoyancy | `demo/ice-tub` (melt time, the water at the end) |
| ice is granular | `demo/ice-tub` (raft) |
| granular rest | `rest/*`, `diag/heap-*` flicker, `settle/heap` peak and voids, `settle/pour-on-sleeping`, `settle` awake, `snow/column` top |
| density sorting and thick flow | `settle/sand-on-water` (sand floats), `thick/sand-on-tar`, `thick/tar-on-puddle`, `thick/tar-column`, `thick/tar-u-tube`, `settle/drain`, `settle/gate`, `impact/gravel-into-pool` |
| fire look | `look/fire-pool`, `look/fire-spread` (ADR 0055) |
| cost | `cost/*`, `bodies/slide` (friction against the bands) |

## The scene: a winter eruption above a croft

Every material in one place, each doing what it would do there. It runs in the viewer as a preset and as the case
`demo/croft`. The box is 400 x 227 px, 6 x 3.4 m, so this is a diorama: the distances are short, and as in ADR 0056 it
keeps the ratios that decide outcomes, not the sizes.

```
 vent                                                                          air -5 C
 [lava]~~ snow ~~~~                                     shed
 soil ~~~~~~~~~~~ gravel scree     brick  [wood: oil vessel, honey jar]
 rock ~~~~~~~~~~~~~~~~~~~~~~~~~~~~ wall ~~~~~~~~~~~~~~~ tar road, ice glaze, salt pile  sand  ~ crude slick ~
 rock ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~ ice skin / water 0 to 4 C
 rock ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~ salt water at the bottom
```

- **Bedrock** slopes about 18 degrees from y 150 at the left to y 20 at the right, under 10 px of **soil**.
- A **snowbank** covers the upper slope (x 40 to 110, 15 px deep), and **gravel scree** the middle (x 110 to 170).
- A **brick** wall, 6 px thick and 60 px high, stands at x 200 in front of a **wooden** shed (x 215 to 265, walls 3 px).
  Inside the shed are a vessel of kerosene (**oil**, 20 x 30 px, in a brick cup) and a jar of **honey**.
- A **tar** road (x 265 to 310) is glazed with 2 px of **ice**, with a pile of road **salt** at its edge.
- A **sand** beach leads to a pond (x 320 to 400, 40 px deep). The pond is fresh **water** over a layer of salt water,
  the stratification of a tidal pool, with 3 px of **ice** on top and a **crude** slick from a seep at its far edge.
- Air at -5 C, the pond at 0 C under the ice and 4 C at the bottom of the fresh layer, the rock at 2 C.
- The vent pours **lava** at 1150 C for 20 s.

What should happen, in order, with the law for each step. Every row is a cut-out case of its own before it is a
moment in the whole scene:

| step | what should happen | law and number | today |
|---|---|---|---|
| 1 | Lava runs down the soil, crusting | Jeffreys sheet flow, u = rho g sin(theta) h^2 / (3 mu): 3 cm/s for 6 cm of lava at 300 Pa s and 18 degrees, slowing as the crust stiffens. The face with soil is at 922 C | flows; no crust (skin) |
| 2 | It meets the snow; the snow goes, and the meltwater flashes or soaks downslope | face at 991 C. Each kg of lava down to 20 C melts 3.9 kg of snow from -5 C (2.1 kJ/kg K x 5 K plus 334 kJ/kg) | snow can't melt |
| 3 | Meltwater runs into soil and gravel. The soil turns to mud and slumps; the water drains straight through the gravel | Kozeny-Carman permeability k = d^2 e^3 / (180 (1 - e)^2): gravel (1 cm, e 0.35) 5.6e-8 m2, drains as fast as it arrives; sand (0.5 mm) 1.4e-10 m2, about 1.4 mm/s; loam about 1e-6 m/s | no moisture |
| 4 | Lava ponds behind the wall; the brick heats from the lava side | brick kappa 4.4e-7 m2/s: 9 cm takes L^2 / kappa, about 5 h, to warm through. The shed is safe from conduction | holds; no skin |
| 5 | Lava glows over the wall top and the shed's wall starts to char | the lava's surface radiates sigma eps T^4, about 210 kW/m2 at 1150 C. Wood ignites under 12 kW/m2 with a pilot (Babrauskas, Ignition Handbook, from memory) | no radiation between surfaces |
| 6 | Wood touching lava catches at once; the shed burns and chars inwards | face at 1007 C, far over wood's surface ignition at 300 to 400 C. Char front 0.65 mm/min (Eurocode 5, softwood), so 23 min through a pixel; volatiles about 75 % of the mass at 18 MJ/kg | wood never burns |
| 7 | The kerosene's surface passes its flash point and the vessel flashes, then burns; water thrown on it flares | flash point 38 to 72 C. ADR 0055's rules 1 to 4 | no flash point (0055 unbuilt) |
| 8 | The honey thins and runs out of a cracked jar | the data's own slope: a tenfold fall in viscosity per 20 K | thins; no jar to crack |
| 9 | Lava reaches the road. The tar thins and gives off vapour, which burns; the ice glaze melts | tar face 921 C | tar works; no skin |
| 10 | Meltwater meets the salt pile. The brine it makes stays liquid in -5 C air and eats the rest of the glaze | at -5 C, salt melts ice until the brine falls to about 8 % NaCl. Down to -21.1 C at 23.3 % (eutectic) | salt dissolves; no freezing-point depression |
| 11 | Lava crosses the beach, drying the wet sand above the waterline | sand face 898 C | no moisture |
| 12 | Lava enters the pond. The ice skin goes, steam bursts at the entry, the lava quenches to a black glassy rind that crackles into shards, and it sinks | film boiling, h 300 to 1700 W/m2 K (ADR 0056); skin to 800 C in 0.3 to 9 s | no skin, so no rind |
| 13 | Warm water rises from the lava and spreads under the ice; the salt layer stays put | thermal buoyancy. Salt water at 1100 kg/m3 would need over 300 K of excess to float on fresh water (beta about 3e-4 / K), so the halocline holds and the heat stays trapped under it | no thermal buoyancy |
| 14 | The crude slick spreads and may catch from the shed fire | Fay's spreading, gravity then viscous then surface tension; crude flash point -35 to 90 C | stays a lens |
| 15 | Steam rises into the -5 C air, condenses into fog, and rimes the snow and the cold rock as frost | saturated vapour over ice at -5 C is about 3 g/m3, so nearly all of it comes out | fog drawn; vapour never returns as matter |
| 16 | Hours later: a cracked basalt tongue with a glassy toe in the pond, a burnt shed, a mud fan, the pond warmer under its ice | the lava's heat, 1.36 MJ/kg above 20 C plus 0.4 MJ/kg of crystallisation, summed against the pond and the air: the energy band | lava never sets |

The scene judges the whole on the same terms as every case: mass and energy kept, every safety bound held, and each
cut-out's bands holding in place.

## What has to be added

**Properties.** Each is a column in `data/materials.toml` with a source, and each is used by one rule:

| property | materials | used by |
|---|---|---|
| thermal expansion beta, with water's 4 C maximum | the liquids, then the solids for stress | thermal buoyancy (Boussinesq); thermal stress |
| liquidus, solidus, latent heat of crystallisation, and the product (`sets_to`) | lava, then any melt | setting |
| glass cooling rate | lava | rind and shards when quenched |
| pyrolysis range, volatile fraction, heat of combustion, char yield, `chars_to` | wood, later others | burning solids |
| permeability (Kozeny-Carman from grain size and voids), field capacity, saturation | sand, gravel, soil, snow, char | moisture |
| cohesion and friction by moisture | sand, soil | damp sand stands, mud flows |
| a freezing-point slope per species | salt in water, sugar in water | freezing-point depression |
| a contact angle against water | the granulars, wood, oil | wetting, film spreading |
| tensile strength, Young's modulus | rock, brick, the set lava | fracture from thermal stress |
| Leidenfrost temperature, and the vapour's conductivity | water, the oils | film boiling at a hot face |

**Interactions.** Each comes from the three parts at the top of this ADR, with no pair rule:

- **Thermal buoyancy.** A force per particle from its density at its temperature. Everything that convects gets it.
- **Setting.** A material's own rule: past its solidus it becomes `sets_to`, keeping its enthalpy and mass. The
  latent heat goes on a plateau spread over the solidus-to-liquidus range, the plateau ADR 0048 already uses, widened.
- **Pyrolysis and char.** The volatiles leave as fuel units into the air's fuel word, the same path oil's vapour takes.
  The particle becomes char at its char yield, char burns at its surface (step 6 of the skin list), and ash is left.
- **Moisture** as a carried species: a word per particle, moving by the contact law and by gravity through the
  permeability, and read by the friction and cohesion. This is step 4 of the order of work.
- **Condensation.** The air's vapour above saturation (Clausius-Clapeyron, the same curve as 0055 rule 1) condenses.
  It goes to fog in the air, and to dew or frost on the coldest face, by the skin temperature. Once a cell gathers a
  particle's worth, a drop is emitted through the pour path.
- **Solutes generalised.** A solute names its solvent and carries a freezing-point slope and a density slope. Salt
  already has the solvent and the density; sugar joins it. Honey becomes water carrying sugar at 82 %, with its
  viscosity from the concentration. Brine becomes water carrying salt.
- **Radiation between surfaces.** Each open face sends sigma eps T^4 along its normal and receives from the first
  matter it sees. This is a bounded march of a few cells, done at the air grid's resolution.
- **Fracture.** A rule on the particle's own state: it cracks when the skin and the mean differ by more than
  sigma_t (1 - nu) / (E alpha), about 20 K for basalt. First the cracks are drawn; later the cracked cells break into
  grains.

## Problems we will meet, and what to do about each

1. **The contact law fails where the liquid boils.** The effusivity law assumes liquid touches the hot surface. When
   the face temperature is past the liquid's Leidenfrost point, a vapour film insulates it and the exchange falls to
   film boiling, about 300 W/m2 K. The solution is still the liquid's own properties: if Ti is past its Leidenfrost
   point, its side of the face is the vapour film's conductance (Bromley 1950), and the boiling curve sits between.
   Water, lava and the oil fire all need it.
2. **Timescales span nine orders.** A quench takes milliseconds, a freezing pond hours, salt diffusing through the
   halocline days. The contact law takes care of the fast end analytically within a tick, under the existing cap.
   The slow end is left slow, as it is in life. Demos cut heat capacities together (ADR 0056). There is no global time
   warp, which would break the couplings between the fast and the slow.
3. **Words per particle and per cell.** Moisture, volatiles, sugar and the age would each take a word. The fix is
   species slots, not a word per species: two slots a particle, each a species id and an amount in integer units, and
   the material says which species it can hold. The cell then grows by a fixed 2 x 2 words, however many species
   there are. Packing amounts as u16 halves that, if `jp budget` asks.
4. **What a liquid sets into.** Granular is easy and wrong for a block (the ice tub's raft). A fixed solid can't fall
   or float. A rigid body is right, but turning a connected set of pixels into one needs connected components on the
   GPU: label propagation by atomicMin with a fixed number of sweeps a tick, finishing over several ticks. Then cells
   whose labels agree become a body (ADR 0041). The same machinery gives ice blocks that float, lava that sets into a
   slab that can slide, and later, rock that breaks into bodies.
5. **Films thinner than a pixel.** A crude slick, a water film on rock, frost and dew are all far under 1.5 cm. Particles
   can't hold them. Instead they are a species on the surface particle (oil on water, water on rock), spread by the
   contact law and drawn by amount. They become a particle when a cell holds a particle's worth, the same threshold
   condensation uses.
6. **Conservation through conversions.** Every conversion (pyrolysis, setting, condensing, dissolving) moves integer
   units with their latent heat attached, so mass is exact and energy comes back to the joule. Each one gets a band in
   its first case. The broken maximum principle in `look/lava-water` must be found and fixed before any of this,
   because it means energy is created somewhere today.
7. **Machine safety.** Three new hazards come with this work:
   - the contact law's 1 / sqrt(t) is capped by the quarter-equalise limit;
   - the radiation march has a fixed ceiling;
   - steam bursts must not become explosions. Vapour stays heat rising at bubble speed (ADR 0057), not a gas volume
     pushing on the matter. If a burst is wanted for the look (a littoral blast, the grease-fire flare), it is a
     bounded impulse, held under the speed cap, and a look device per ADR 0055.
8. **Two dimensions.** The box is a pixel deep. Plumes and convection cells in 2D are tidier and slower to break up
   than in 3D, and a slick can't spread round a corner. The bands come from 2D or line-source forms of the laws where
   they exist (Heskestad's line fire, 2D Rayleigh-Benard), and the rest are marked as 3D values. They aren't widened to
   fit.
9. **The budget.** The scene has about 90k particles of matter at 1.5 cm, and the frame budget is 10 ms. Every rule
   above is per particle or a stencil, except the connected components and the radiation march. Those two run at the
   air grid's resolution, or every few ticks, and are timed by `jp budget` before they land. The `cost/*` failures
   are already over: make the existing lines cheaper before taking more from the reserve.
10. **Granular rest under heat.** Sleeping is exact (the brief's rule), but heat wakes things. If the snowbank's
    temperature changes slightly every tick, it can't sleep. A particle wakes only when its own rule fires (a melt, a
    phase change, a moisture threshold crossed). Heat keeps flowing through sleeping matter, since the heat pass reads
    cells, not motion. The `rest/*` flicker has to be fixed first anyway, or the scene never settles.

## The next phase, in order

1. Fix the maximum-principle bug (`look/lava-water`), and the data and structure findings: warm snow, brine as water
   carrying salt.
2. This ADR's steps 1 to 3: the contact age, the face law with film boiling (problem 1), and Ti for the crust, for
   ignition and for freezing.
3. Thermal buoyancy, with water's 4 C maximum. This closes the ice tub and step 13.
4. Lava sets (sets_to, the widened plateau), first as granular, then as bodies once connected components land
   (problem 4).
5. Pyrolysis and char, then ADR 0055 in its own order: the shed fire, the kerosene.
6. Species slots (problem 3), then moisture, then generalised solutes: mud, damp sand, salt on ice, honey in water.
7. Condensation and frost, then radiation between surfaces.
8. `demo/croft` as a case and a viewer preset. Its cut-outs are written as cases with their bands as each mechanism
   lands, so the scene is red row by row and goes green the same way.

## CPU backport

None: the CPU path has no heat (ADR 0035). Once it does, the age is a particle field and the face law is a local
term. It ports as written; a row goes in `docs/backport.md` when it is built. The same holds for the rules in the
review: each is per particle or a stencil. The exceptions are connected components and the radiation march, which
port as loops over the same bounded counts.
