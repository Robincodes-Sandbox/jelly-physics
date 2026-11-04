# Variants: drawn ice, grades and water content

Robin, 2026-11-04: "when drawing ice, draw it as ice. maybe we should have options to e.g. have ice hose as either e.g.
slush or ice cubes or whatever. maybe some interesting variants for different things e.g. fine or coarse sand (dustier,
flows different) and water content for e.g. soil or sand". Then: "should we have snow connected to ice or water some
way?" Tickets pixel-game-4#151 to #153. This file is the order of work.

## Why ice can't be drawn now

Ice is a granular row (ADR 0048: cohesive grains, so it can melt). The pen only takes the solid family
(`toolFor`, public/viewer/viewer.js:439), so picking ice with the pen sends you back to the hose, and ice always pours
as grains. The solid family can't melt, because a solid row is a terrain tile with no thermal state. So drawing ice as
a solid row would lose melting, and pouring it loses the block.

## Stages

**V0: drawn ice is a block of ice (#151).** The pen takes granular materials too. A stroke places grains packed at
rest, rather than poured. They're held by a bond strength in the row (ice's real tensile strength is about 1 MPa; the
row has 10 kPa now). So a drawn block stands, cracks under load or a shot, and still melts. This is cheap: the
placement path exists (`view.paint`), and only the row's cohesion and the tool rule change. Check it with recorded
data: a drawn ice slab spanning a gap holds, and a heavy load or a rifle shot breaks it into pieces. Gravel, salt and
snow get the pen the same way. A drawn sand block slumps, as real sand does.

**V1: grades of one material (#152).** A variant picker on a palette tile, shown as a small row of choices under the
tile, not new tiles, since the palette is already at seven rows (the 1366x768 limit, see `melting`). Each variant is
its own row in materials.toml, sharing the parent's name and colour family. Row budget: 36 of 64 ids are used.

| Variant | What changes, from measured values | What you see |
|---|---|---|
| fine sand | grain 0.1 mm: friction a little lower, permeability far lower, fines lift into the air grid as dust | flows smoother, dusty when dropped or shot |
| coarse sand | grain 1 to 2 mm: friction higher, no dust | steeper piles, rattly |
| crushed ice | ice grains as now | as now |
| ice cubes | clumps of a few pixels bonded as V0 | tumbling chunks |
| slush | a mixture of ice and water (needs mixtures, below), or a soft row until then | a wet heap that slumps and drains |

Dust needs the granular-to-air coupling. If that isn't there yet, fine sand ships without dust and says so.

**V2: water content (#153).** Damp sand stands steep (capillary cohesion, peaking at about 1 to 5 kPa at 5 to 10 % water),
saturated sand slumps and flows, and soil goes from crumbly to mud. This is the moisture work already designed (F12 in
MATERIALS.md, BRIEF 5.4, ADR 0030 stage 4, mud #139): a per-particle water content that soaking raises and heat or
drying lowers, with cohesion, density and conductivity read from it. The hose then offers dry, damp and wet presets of
the same state, rather than separate rows. That way damp sand dries out and wet soil drains, which fixed rows never
would. It comes after `melting` and `new-materials` merge, together with mud.

## Snow, ice and water

- Snow melts to water (#150, in progress on `melting`). Mass is conserved (#149), so 1 kg of snow at 300 kg/m³ becomes
  1 kg of water at about 30 % of the volume.
- Water freezes to ice, as now. Real water never freezes to snow, since snow forms from vapour.
- Snow that has partly melted and then cools refreezes as ice. This is melt-refreeze, the crust on old snow, and it's
  the realistic route from snow to ice in a game's time span.
- Packing snow: pressure densifies snow quickly to about 500 to 600 kg/m³ (a trodden path, a snowball), raising its
  cohesion. True ice by pressure alone takes years (firn). This needs a variable density, so it waits for V2's
  per-particle state; until then, snow under load stays snow.
