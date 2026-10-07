# 0048 Materials that change: phase change, solubility, shear thickening; the temperature tool and view

Status: proposed, 2026-10-07; stage A in progress on branch `reactions`. ADR 0030 stages 3 to 5 in the shape ADR
0043 and 0045 set. GPU first (ADR 0035).

## Context

Robin, 2026-10-07: start on how materials react together (wood in lava catches fire, sand caught in tar, oil that
burns, salt that dissolves and changes the water for good while being used up, freezing, gases and bubbles), a tool
that adds or removes heat with a way to see temperature, and three new materials, each bringing one property that
applies to many others. Nothing already built may get worse.

## Decision

Three materials, one general property each:

| material | property | keys | also applies to |
|---|---|---|---|
| ice | **phase change**: a transition temperature, latent heat, the forms either side | `melt_c`, `latent_j_kg`, `frozen`, `melted` | water freezing, snow melting, lava setting to basalt, tar and wax hardening; boiling to steam with the air grid |
| salt | **solubility**: dissolves into a liquid as a carried concentration, used up as it goes; the concentration diffuses like heat and sets the liquid's density | `soluble_in`, `solubility_kg_kg`, `dissolve_rate_kg_m2_s` | sugar into syrup, dye; the carried-species channel is what smoke and moisture use later |
| oobleck (cornflour slurry) | **shear thickening**: viscosity follows the shear rate, mu = K gamma^(n - 1) | `flow_index`, `consistency_pa_sn` | n < 1 thins: mud, ketchup, paint; n = 1 is every Newtonian liquid today |

Fire is a reaction row in the same table (`[[reaction]]`: a material above its ignition temperature, open to air,
releases its heat of combustion and becomes its products at a rate). Its gases need ADR 0030's air grid, so it
follows that stage: wood and oil glow and char first, then smoke and flame.

**Stages**, each with cases first, merged when its bands hold:

- **A. Temperature tool and view; phase change; ice.**
  - The tool: a brush that adds or removes heat at a power from data (W), clamped to a range (-50 C to 1200 C).
  - The view: a temperature overlay, a diverging colour scale, cold blue through ambient to hot.
  - Phase change in the heat pass: T(h) gets a plateau at `melt_c` `latent_j_kg` wide. Particles cross the plateau's
    end and take the other form's id and density, keeping position, velocity and enthalpy per kg. The hand-back
    already shares heat by capacity, so a cell on the plateau holds its temperature while its enthalpy moves.
    The particle count is the integer mass unit: kg change by the density ratio (917 against 1000), and the 9 %
    expansion is not modelled until volume per particle is.
  - Ice is a cohesive granular material, as ADR 0030 planned for frozen matter. Cases: a pool freezes from the top
    at the rate its heat loss gives (Stefan); ice floats; ice in warm water melts and the water cools by the latent
    heat; energy accounted.
- **B. Multigrid viscosity** (ADR 0047, Next). Tar and oobleck need a solve that converges at any stiffness.
- **C. Oobleck.** The per-cell viscosity reads the cell's shear rate from the last substep's faces.
- **D. Salt.** A per-particle concentration beside enthalpy, gathered, diffused and handed back as heat is, and the
  density excess from it. A salt grain loses mass into the liquid cell it touches up to saturation, and the grain
  goes when it is used up.
- **E. Fire**, on the air grid.

## Results so far

**The heat tool and the temperature view** (stage A, first part). `heat.wgsl` `warm` changes the temperature of each
particle within the brush by `tool_k_s` a second times a smooth falloff, held to `tool_min_c`..`tool_max_c`
(`data/settings.toml`); one tool a tick. `view.wgsl` `thermal` colours each drawn particle by its temperature, 80 %
over its own colour, when the view's `mode` is 1. In the viewer: mode `heat` (H), warm or cool, and the `temperature`
box (T). `cargo run --release -p jp-harness --example heattool` checks it headless and writes `public/heat/tool.png`.

**The hand-back kept no particle inside the maximum principle.** The tool's range became the heat pass's clamp, and
with the clamp no longer at the spawn temperatures, look/lava-water read hottest 1163 C (lava spawns at 1150) and
coldest 15.7 C (nothing below 20). Every particle took its cell's change of temperature, so a particle hotter than its
cell's mean rose past anything around it. Now each particle goes to the cell's new temperature plus its own difference
from the cell's old one, shrunk by the share s of the cell exchanged this tick (the conductances times the tick over
the capacity, at most 1): T' = T + dT - s (T - T_cell). Since dT is at most s times the largest difference, no
particle passes the extremes. The difference is measured in the gather's rounded units, so within a cell of one
material the differences sum to zero exactly and energy stays exact (heat/newton's `kept` band holds; measured from
the fixed-point mean instead, it drifted 1 %).

| case | before | after |
|---|---|---|
| look/lava-water hottest, coldest | hidden by the clamp; 1163, 15.7 with it widened | inside, PASS |
| look/lava-water coldest lava | 1111 C | 1077 C (band under 800, still WRONG) |
| look/lava-air crust settles | 100 s | 80 s (band 47 to 70, still WRONG) |
| heat/slabs, heat/newton | PASS | PASS |

The view's kernel is one dispatch over the picture's pixels, returning at once when the view is off; the tool runs
only while it is held. Neither touches the substep, so `data/budget.toml` is unchanged.

## CPU backport

Each stage gets its row in `docs/backport.md`. The CPU's heat is not built, so the bounded hand-back, the tool and phase change port with it; the temperature view needs the CPU renderer to read enthalpy.
