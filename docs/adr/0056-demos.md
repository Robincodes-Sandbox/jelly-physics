# 0056 Demos: a scene from life, scaled into the box, with every number it should hit

Status: proposed, 2026-10-08, on branch `reactions`. GPU path (ADR 0035). Extends ADR 0018 (cases).

## Context

Robin, 2026-10-08: more demos, and harnesses that cover everything that happens in them and whether it is accurate.
His example: a pool of 1000 gallons, 25 kg of lava dropped in. How quickly does it cool, how much gas escapes as
bubbles, how does the lava harden, how does the heat reach the water?

## Decision

A demo is a case (ADR 0018) in `data/cases/18-demo-*.toml`, category `demo`, set up the way Robin would set it up in
the viewer. The rules for writing one:

- **Scale by the ratio, not the size.** The box is 6 x 3.4 m and one pixel (1.5 cm) deep, so 1000 gallons doesn't
  fit. The demo keeps the dimensionless numbers that decide the outcome:
  - the mass ratio, which sets the final temperatures;
  - the conduction length against the body's size, which sets whether a semi-infinite answer holds;
  - the subcooling and the depth, which decide whether steam reaches the surface.

  The comment at the head of the file gives the real scene's numbers and the box's, side by side.
- **Every expectation is a law with its working.** The `basis` says which law, the inputs, and the number it gives
  for the real scene as well as the box's. Where the answer lies between two limits, as with film boiling against
  pure conduction, the band is the two limits.
- **Slow things run with the heat capacities cut together.** Times scale by the factor and temperatures don't
  (as `phase/freeze-top` does for Stefan problems), so an hour of cooling is a few minutes of a case.
- **A missing mechanism shows as WRONG, with its numbers.** The demo is written for what should happen, not for what
  the sim does.

## The lava pool (`data/cases/18-demo-lava.toml`)

25 kg of basalt at 1150 C in 3785 kg of water is 1:151 by mass. In the box: a 6 x 6 px block (0.328 kg) over a pool
200 x 74 px (49.95 kg, 1.1 m deep), dropped from 0.15 m.

What should happen, and the numbers. kappa = k / (rho c) = 1.5 / (2700 x 1200) = 4.63e-7 m2/s.

1. **Entry.** It sinks (2700 against 1000 kg/m3). For the second it is at the surface, film boiling (about 3e5
   W/m2 at 1000 K of excess) can send up at most 0.18 g of steam in the box.
2. **Quench.** A vapour film forms at once (Leidenfrost). Under it, with h 300 to 1700 W/m2 K, the skin reaches
   800 C in 8.9 to 0.28 s. Real basalt in water forms a glassy rind at once, black within seconds. The glow shows
   only through cracks, and the rind shatters into glass fragments (hyaloclastite): that is the crackling.
3. **Bubbles.** In a pool 80 K below boiling and 1.1 m deep, the vapour condenses within centimetres. What you'd see
   is a shimmer and small bubbles collapsing at the lava's surface, and hot water rising above it, not steam at the
   surface. Bubbles reach the top only once the water near the lava nears 100 C, which 1:151 never allows.
4. **Heat to the water.** Conduction inside the lava limits the rate once film boiling gives way. In 60 s the
   conduction length is 5 mm, far inside the block, so each face acts as a semi-infinite slab. The share of the heat
   lost lies between film boiling at h 300 (12.4 %) and the surface held at 100 C (24.6 %) by 60 s, and between 20.8
   and 34.7 % by 120 s.
5. **Cooling through.** The square's slowest mode, tau = a^2 / (2 pi^2 kappa), is 886 s for 9 cm. The lava's mean
   falls below 100 C at 33 min in the box.
   - The real 25 kg sphere (R 0.13 m): 2.2 h, or 2.9 h with basalt's latent heat of crystallisation (about
     400 kJ/kg), which the material doesn't carry yet.
   - Its centre stays molten for the first hour.
6. **The water at the end.** 2.1 K warmer, 2.8 K with the latent heat: 20 C to about 22 C, in the box and in the
   real pool alike.

## Measured

First run, 2026-10-08 (`jp cases demo/ --gpu`, 10 ms a tick on the GPU for 15k particles). Both cases WRONG:

| | theory | measured |
|---|---|---|
| lava sinks to the floor | yes | yes, centre at the floor in 1 s |
| heat lost by 60 s | 12.4 to 24.6 % | 3.4 % |
| heat lost by 120 s | 20.8 to 34.7 % | 6.5 % |
| skin at 800 C | 0.28 to 8.9 s | never in 120 s; coldest lava 1070 C at 120 s |
| lava's spread of temperature at 60 s | a crust, 1150 C inside to about 100 C at the skin | 1105 to 1114 C, near uniform |
| steam reaching the air | at most 0.18 g | 0 |
| hottest liquid water, real c | 102.6 C at most | 42.6 C |
| hottest liquid water, c cut tenfold | 102.6 C at most | 193 C |
| lava mean below 100 C (cut c) | 158 to 237 s | still 219 C at 300 s |
| water's rise at the end (cut c) | 1.7 to 2.1 K | 1.66 K at 300 s, still rising |

Two missing mechanisms account for all of it:

1. **No skin.** Heat crosses the lava-water face as conduction between two 1.5 cm cells, 0.86 W/m K over 1.5 cm,
   about 57 W/m2 K. The real face carries film boiling (300 to 1700 W/m2 K) into a skin millimetres thick, so the
   lava's surface drops to near 100 C while its inside stays molten. With the face as the bottleneck, the block
   cools as one lump, slowly, and never crusts. This is the same gap as `heat/lava-crust`'s physics band.
2. **No boiling under water.** Water boils only at an open surface (ADR 0052). Water touching the lava heats past
   its boiling point as a liquid, which is impossible: 193 C when the cooling is fast enough to show it. In reality
   it flashes to vapour at the face. In a subcooled pool the vapour condenses at once and gives its heat to the water
   around it, and in water near 100 C it rises as bubbles.

The design both want, for the next step:

- **A face law for a liquid at a hot surface:** the boiling curve (natural convection, nucleate, transition, film,
  Nukiyama 1934) by the surface's excess over the liquid's boiling point, in place of plain conduction where it is
  larger.
- **A skin per particle at an interface:** the semi-infinite contact solution from the two effusivities and the
  contact's age, so a cell's face can sit far from its mean temperature.
- **Submerged boiling:** a liquid particle past its boiling point at its depth's pressure becomes vapour. It either
  condenses into cooler liquid beside it, giving back its latent heat, or rises as a bubble to the surface and the
  air.

These would also fix "lava into water does little" (Robin, 2026-10-08 midday) and `heat/lava-crust`.

## The ice tub (`data/cases/18-demo-ice.toml`)

2 kg of ice at -10 C into 40 L of water at 30 C, 1:20 by mass: 240 ice particles on 4800 of water, closed to the air,
latent heat and specific heats cut a hundredfold. First run, 2026-10-08, WRONG on four counts of six:

| | theory | measured |
|---|---|---|
| heat kept | to 0.1 % | yes |
| ice's top, 3 to 8 s | 43.0 px, 1.2 px proud of the water (Archimedes) | 42.1 px, level with it |
| ice's centre, 3 to 8 s | 35.5 px, a 15 px block | 38.3 px: slumped into a raft about 7 px thick |
| all melted | 19 to 49 s (natural convection, h 300 to 600) | none of 240 in 120 s |
| water at the end | 24.55 C (the box's balance) | 28.64 C, still falling |
| coldest water | not below 0 C | 12.8 C |

Two gaps, both known: ice is a granular material (ADR 0048, crushed ice with cohesion for sintering), so a block
slumps into a raft rather than floating as a block; and water has no thermal buoyancy, so heat reaches the ice by
conduction alone, about a hundred times slower than the convection that melts a real one. Thermal buoyancy (a
density falling with temperature, and water's maximum at 4 C, which makes meltwater sink only once it passes 4 C)
would fix the second and also lift the hot water above the lava in the pool.

## CPU backport

Cases are path-agnostic; the demo runs on the CPU once it has heat (ADR 0035). Nothing to port.
