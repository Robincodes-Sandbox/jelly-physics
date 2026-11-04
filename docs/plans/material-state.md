# Material state: matter that remembers

Robin, 4 Nov 2026, on snow (#165, #169, pore water #160/#153): a pixel isn't full; snow compacts under load and at the
nozzle; wetness changes how it piles, compacts and breaks; it layers, slides off a windscreen in chunks, piles
differently when shovelled; "at the moment essentially snow looks like foam". Asked how this applies to other materials.

## The idea

Every particle is a parcel of many grains (ADR 0038, the cornflour brief), so it can carry the state of those grains.
Three numbers beyond temperature do most of the work:

| state | means | raised by | lowered by |
|---|---|---|---|
| packing | density against the loose density | load, impact, nozzle pressure, tapping | shear dilation, aeration, shovelling |
| wetness | pore saturation and which fluid (one field for all granular rows, Robin 4 Nov) | soaking, melting, the slider | drainage, evaporation, freezing |
| bond | grain-to-grain strength | time in contact, wetness, heat, pressure, curing | strain past a limit (damage), drying, melting |

A fourth, set at the pour rather than by history: **grain size**, each particle's size drawn from the pour's
distribution (median and spread, two hose sliders; Robin 4 Nov on gravel: all small, all large, a mix, in between). It
replaces discrete fine/coarse variant rows (#152) and drives friction, packing, permeability (Hazen, d10), capillary
cohesion (1/d), settling and texture. Mixed pours segregate on a heap (Makse et al. 1997). Stones over a pixel are bodies
or bonded clumps.

A row then gives curves, not code: a compaction curve, how fast bonds grow and from what, what breaks them, and what
pore liquid does to friction and cohesion. History does the rest: layers are pours with different ages, chunks are
where damage localises, debris size follows bond strength.

Bonds are a per-particle strength and damage value, the way MPM snow does it (Stomakhin et al. 2013), not a graph of
pair bonds: a pair graph costs memory and passes the GPU path can't afford. Chunks come from damage localising.

## Per material

| material | packing | wetness | bond | what you'd see |
|---|---|---|---|---|
| snow | powder 50-150 to packed 500-600 kg/m3 | dry to slush (Fierz 2009 classes) | sinters with time, faster wet | layers, slabs, windscreen slides, snowballs, powder clouds |
| sand | small (loose 1.4 to dense 1.7 t/m3), dilates under shear | damp sand stands, saturated flows | capillary only, gone when dry or soaked | sandcastles that crumble as they dry |
| soil | large (footprints, ruts) | crumbly to mud (#139) | clods; drying crust cracks | desiccation cracks, clods when dug or shot |
| flour, cornflour | sifted 450 to tapped 700 kg/m3 | paste, oobleck (#163) | packs into a brick, holds a print | puffs when sifted, cracks when packed |
| ice | none | melt film | strong (drawn ice V0, #151) | blocks that crack under a shot |
| gravel | little; well-graded mixes pack denser | darker and glistening, drains fast, barely sticks | with cement, curing over time | concrete poured wet, setting |
| lava | none | none | forms on cooling: the crust-as-solid fix for #161 is this | crust that cracks and plates |
| salt | little | caking with damp | from moisture | clumps |

## On water

Bonded layers float and feel the water's motion (Robin 4 Nov). A sheet bends with the waves and cracks where the
flexural stress passes its strength, so floe size follows wavelength and thickness; floes jostle, raft and grind into
brash. Snow soaks from below into slush, weakening as it floats. Freezing in moving water gives frazil and pancake ice,
in still water a sheet. Nothing new beyond bonds, damage and wetness: the water's motion supplies the strain. #172.

## Order and the blocker

Cohesion on the GPU friction step keeps a heap creeping (#140: soil cohesion went to 0). Every row above leans on
cohesion settling, so that has to be solved first, measured with the jitter tools and the instability hunt (#162).
Then: per-particle state slots (State.w, State.s look free on grains; verify), pore water stage 1, packing (#165),
bonds and damage (#169), then the rows one at a time.
