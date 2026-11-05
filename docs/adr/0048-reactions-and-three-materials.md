# 0048 Materials that change: phase change, solubility, shear thickening; the temperature tool and view

Status: proposed, 2026-10-07; stage A in progress on branch `reactions`. ADR 0030 stages 3 to 5 in the shape ADR
0043 and 0045 set. GPU first (ADR 0035).
Next stage: ADR 0058, contacts and skins.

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
    end and take the other form's id and density, keeping position and velocity. The enthalpy is one J/kg curve across
    the change, the same for both rows, so a kg carries its heat with it. The hand-back adds c dT to the enthalpy, so a
    cell on the plateau holds its temperature while its enthalpy moves.
    Mass is kept (pixel-game-4#149). A particle's mass is its material's density times the pixel volume, so changing
    row to a denser form (sand to glass, snow to water) retires particles: each changing particle owes (1 - ratio) of a
    particle, a running balance per row in the heat pass's `out` buffer collects it in 16.16 fixed point and the particle
    that carries it over a whole unit is retired, its heat going to the `heat_mass_j` ledger. The count is exact to a
    particle; which one goes follows atomic order, as the dissolve pass's does. Into a less dense form (water to ice)
    nothing can be added on the GPU, so the count is kept and mass falls by the ratio (8 %); a melt-freeze round trip
    of water loses that. The CPU solver and `?gpu=0` have no phase change at all.
  - Ice is a cohesive granular material, as ADR 0030 planned for frozen matter. Cases: a pool freezes from the top
    at the rate its heat loss gives (Stefan); ice floats; ice in warm water melts and the water cools by the latent
    heat; energy accounted.
- **B. Multigrid viscosity** (ADR 0047, Next). Tar and oobleck need a solve that converges at any stiffness.
- **C. Oobleck.** The per-cell viscosity reads the cell's shear rate from the last substep's faces.
- **D. Salt.** A per-particle concentration beside enthalpy, gathered, diffused and handed back as heat is, and the
  density excess from it. A salt grain loses mass into the liquid cell it touches up to saturation, and the grain
  goes when it is used up. Built in ADR 0053, without the diffusion between pixels (40 hours a pixel at D = 1.5e-9 m2/s).
- **E. Fire**, on the air grid.

## Results so far

**The heat tool and the temperature view** (stage A, first part). `heat.wgsl` `conduct` gives each matter face open to the air within the brush a
heat flux, `tool_low/medium/high_w_m2` W/m2 times a smooth falloff, held to `tool_min_c`..`tool_max_c`
(`data/settings.toml`); one tool a tick. (Changed 2026-11-04, #136: it was `tool_k_s` K a second on every particle, which
boiled a whole pool at once; the air in the brush is no longer warmed directly either.) `view.wgsl` `thermal` colours each drawn particle by its temperature, 80 %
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

**Phase change and ice** (stage A, second part). `crates/materials/src/phase.rs`: a liquid row with `melt_c`,
`latent_j_kg` and `frozen`, and the row it names with `melted` back, share one curve. Each row keeps enthalpy in J/kg
of itself from 20 C; T = Tm + (h - clamp(h, h_lo, h_hi)) / c, so a row without a pair is still 20 + h / c. The
liquid's plateau is [h_m - L, h_m] with h_m = c_l (Tm - 20); the solid's is the same in its own units, times
rho_l / rho_s, so a particle's energy is the same either side of a change and a particle that freezes and melts comes
back where it was. Hysteresis is the plateau: the liquid freezes only below it, the solid melts only above it.
`Material::temperature_at` and `enthalpy_at` are the one implementation the spawn, the measures and the viscosity
curve use; `heat.wgsl` `temp` and `view.wgsl` `thermal` are the same line.

On the GPU, `Mat` grew to 16 words (`heat::ROW`): the melting point, the plateau's ends, the forms below and above,
the enthalpy factor and the forms' density excess. `hand_back` adds c (T' - T), and past a plateau's far end rewrites
the particle's material bits (the colour seed stays), its density excess and its enthalpy. `warm` adds the same way.
The gather's conductivity on the plateau is the enthalpy method's mushy zone, liquid to solid by the share frozen:
with the liquid's 0.6 W/m K across the cell still freezing, the front's second cell froze at 17.8 s, against 13 to
15 s from Stefan; with the mix, at 11 s. The change is not read back, so `freezable` turns the friction on once heat
is on and any particle could become a grain (no cost for water at ambient). The harness reads each particle's
material back with its position (`read_particles`), with the other form's pixel mass.

| case | result |
|---|---|
| phase/freeze-top: pool at 0 C under -20 C air, Ste 0.126 | ice 80 at 5 s (band 77 to 115), 160 at 20 s (157 to 236), on top; count and heat kept exactly (1.0000); PASS |
| phase/ice-floats: a block of ice at the bottom of a pool | rises to 24 to 32 px, none melts at 0 C; PASS |
| phase/ice-melts: ice at -5 C in a closed box of water at 20 C, 5 mm pixels | all melted by 8 s; the box at 12.44 C, as the balance gives; heat kept exactly; PASS |
| heat, look/lava, thick on the GPU; all cases on the CPU | as before: the same WRONGs at the parent commit (lava cooling, tar-on-puddle, honey spray, the heaps' flicker, sand repose) |
| `jp budget` | heat 0.04 ms (allocation 0.10); OK |

The front moves a matter cell (2 px) at a time: the cell's particles share its temperature, so they cross the plateau
together. A finer front needs per-particle conduction within the cell; the bands hold at this size. Count is kept, not
mass: an ice particle melts into a particle of water's pixel mass, 9 % heavier, and takes that water's latent heat, so
a melt's energy balance counts water's mass for the melted ice (`phase/ice-melts`, 12.44 C; with the ice's own mass
it would be 13.01). Water has no thermal buoyancy, so heat reaches floating ice by conduction alone; at 1.5 cm pixels
a pool 10 px deep takes minutes to give up its heat. In the viewer, ice
from the cold tool floats as a crust of grains with dark gaps between them
(`public/filmstrips/ice-freeze.png`); its look waits on Robin.

## CPU backport

Each stage gets its row in `docs/backport.md`. The CPU's heat is not built, so the bounded hand-back, the tool and phase change port with it; the temperature view needs the CPU renderer to read enthalpy.
