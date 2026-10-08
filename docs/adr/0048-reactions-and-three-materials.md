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
    end and take the other form's id and density, keeping position and velocity, and energy (mass times enthalpy:
    the enthalpy is scaled by the density ratio). The hand-back adds c dT to the enthalpy, so a cell on the plateau
    holds its temperature while its enthalpy moves.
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

**Multigrid viscosity** (stage B). The red-black sweeps are gone; the viscous rows are solved by the pressure
solve's MGPCG (`solve.rs`: Galerkin aggregation, Jacobi smoothing, fixed-tree dot products, active tiles), a second
`Solver` on its own lattice. Both velocity components share it: the lattice is nx + 1 wide, the u faces in rows
0..ny - 1 at their own index, the v faces from row `gap` = ny rounded up to the tile (16), so the two never share a
tile and the aggregation never couples them. `viscosity_mg.wgsl` `rows` writes each solved face's row in the
solver's coefficient format: rho + k (sum of the couplings) + the wall's pull on the diagonal, k (mu_f + mu_g) / 2 to
each neighbour face, the right-hand side rho u_n, and u_n as the warm start; a face not solved is outside the matrix.
`record_coarse_levels` coarsens from those rows, `record` runs the iterations, `out` writes x back to the faces.
`viscosity_lattice.wgsl` holds what the faces and the rows share (the face's kind and the lattice's indexing).

| case, `jp cases thick --gpu` | sweeps (ADR 0047) | 2 iterations | 3 | 4 | 8 | 16 |
|---|---|---|---|---|---|---|
| tar-on-puddle, water mean height (band 1.5 to 3.0) | 8.0, WRONG | 2.4, PASS | PASS | PASS | PASS | PASS |
| tar-on-puddle, tar mean height | spread | 16.8 | | 18.25 | 18.11 | 17.47 |
| honey-slump 7.4 and 740 Pa s, gravel-on-tar, water-under-tar | PASS | PASS | PASS | PASS | PASS | PASS |

Three iterations, warm from the last substep: at two, look/lava-air's heat kept drifts to 1.2 % (band 0.1 %), at
three it holds. look/lava-air's crust now settles at 100 s (band 47 to 70 s, WRONG). It passed at the parent only
because the under-converged sweeps let the pool spread thin, so it cooled faster. The case's own note says a cell mean
takes about 300 s, and ADR 0047 had it at 120 to 140 s, so the band is left alone and the case stays WRONG for its
own reason (ADR 0045's skin). Every other GPU case reads as at the parent: honey-pour's spray and the existing WRONGs
are unchanged.

**Cost.** A V-cycle is about 36 dispatches and 0.19 ms; a CG iteration one V-cycle and two reductions. The CG used to
run a V-cycle, a reduction and a direction after its last step that nothing read. Cut for every solve, which leaves
the answer bit for bit: pressure 9 V-cycles a substep to 8, overfill 5 to 4, viscosity 4 to 3. `jp budget` on a busy
machine (Chrome on the GPU, 50 to 90 %): viscosity 1.04 ms honey, 1.08 mix (the sweeps were 0.42 to 0.55); overfill
1.44 to 1.27. In `data/budget.toml` viscosity goes 0.6 to 1.2: 0.25 from pressure, 0.2 from overfill (both made
cheaper by the cut), 0.15 from the reserve, now 0.15. Dispatches at worst (mix) 1913 of 2200.
POTENTIAL: the viscous lattice spans the canvas and its coarse levels are rebuilt each substep; a hierarchy capped at
the depth the coupling reaches (sqrt(k mu / rho), about 21 faces for tar) would cut the deep levels' dispatches.

**Parked, 2026-10-08: the converged solve shows the split is wrong for tar.** Put live by mistake, it gave tar towers
on a thin stem and piles undercut at the floor (Robin: "the way it settles is absolutely not realistic").
`examples/tarpour.rs` pours tar 4 s through 32 px at 1.5 cm and rests it 10 s:

| | width at 4 s | at 14 s | top at 14 s | fastest while pouring |
|---|---|---|---|---|
| sweeps (ADR 0047, live) | 203 px | 358 px | 30 px | 5.6 m/s |
| MGPCG, 3 iterations | 66 | 109 | 90 | 2.5 |
| MGPCG, 16 iterations | 66 | 108 | 89 | 0.7 after 1 s |

Three and sixteen agree, so the solve converges; the equations are what is wrong. The sweeps left tar as runny as
honey by not converging. Converged, two splitting errors show. (1) The viscous rows leave out a neighbour outside the
liquid, which is du/dn = 0 on each component at a free surface: at a column's side du/dx = 0, so by
incompressibility dv/dy = 0 there, and the skin cannot shorten. The true condition is sigma n = 0 with sigma =
-p I + tau, where the surface pressure is 2 mu du_n/dn (half the hydrostatic head down a slender column), not zero.
With k nu about 3600 the wrong condition reaches about 60 cells in: the 30 px stem stands rigid while the bulb above
it grows. (2) ADR 0047's projection weight 1 / (rho + 4 k mu) is a one-cell mobility; a load spread over L cells
moves tar about (L / h)^2 more easily. Robin, 09:18: a large sand pile on tar does not press it down. Larionov, Batty
and Bridson 2017 (Variational Stokes) give both as the cost of splitting and solve pressure and stress together. The
next step is the cases that catch them: a slender tar column shortening at rho g H^2 / (8 mu), and a load squeezing
tar out from under it.

## CPU backport

Each stage gets its row in `docs/backport.md`. The CPU's heat is not built, so the bounded hand-back, the tool and phase change port with it; the temperature view needs the CPU renderer to read enthalpy.
