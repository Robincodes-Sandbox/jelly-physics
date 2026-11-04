# Draft: pore water in grains (pixel-game-4#160 with #153)

Status: draft, 2026-11-04, branch `pockets`. Not built. Numbers from `docs/plans/pockets.md`. Values marked
"(check)" are from memory and need the source opened before they go in `materials.toml`.

## Context

Robin, 4 Nov: oil or water poured into a sand pile rises to the surface and churns the pile. In reality the sand's
weight compacts it and traps pockets of oil; water partly soaks in and partly stays on top. He wants liquid and sand
to share a pixel (sand poured into a jar of marbles), wet sand drawn darker and glistening, waterlogged sand as a
state, and a water-content slider on the pour (#160 notes, #153, variants.md V2).

What the code does now, and the numbers from `pk-oil-sand` and `pk-water-sand` (inspect, high detail):

- A grain particle has the volume of a liquid particle (p2g weights by count; the density correction fills each cell
  to its count). A sand particle is counted full at its bulk density, 1600 kg/m3, pores and all. A liquid particle
  among grains has no pore to go into: it is an extra particle in a full cell, and the cell is pushed apart.
- `g2p.wgsl` `slip`: a particle in a mixed cell moves at the Newton drag terminal speed of a blob a pixel across,
  sqrt(4/3 g s |dr| / (Cd rf)), Cd 0.44. Oil (830) in a cell half sand (1600) by count: rf 1.215, dr -0.385, at
  s = 7.5 mm that is 0.27 m/s upward. Water (1000): 0.22 m/s upward, because the bulk sand density includes air.
- Real: water drains down through sand. Saturated conductivity of sand is about 1e-4 m/s (Carsel and Parrish 1988:
  8.25e-5; Rawls, Brakensiek and Miller 1983: 6.5e-5), so gravity flow is 1e-4 m/s down and buoyant oil in saturated
  sand rises at K (drho / rho_w)(mu_w / mu_o) = 8e-5 x 0.17 x 0.33 = 5e-6 m/s. The model is wrong in sign for water
  and four to five orders too fast for oil.
- Measured: the dry heap's interior settles to 2 to 11 % of sand over 5 cm/s from 8 s. With oil poured in at 5 to
  8 s, 20 to 42 % of the sand still moves at 20 s and 80 % of the oil; the oil ends on top (mean height 0.99 m, its
  10th centile 0.89 m, against the sand's mean 0.48 m and 90th centile 0.97 m). Water: 14 to 32 % of the sand moving
  at 12 to 20 s.

So the churn has two causes, both in the model, not in a solver: the liquid cannot occupy pore space, and the slip
law floats it through grains a pixel at a time. The first is what Robin asks for; the second alone makes the churn.

## Decision (proposed)

One pore fluid per grain particle, held as a saturation S in [0, 1] of its pore volume (porosity n from the
material). Liquid enters pores and leaves them; while in, it is part of the grain particle, not a particle of its own.

### Values (sand; other grains get theirs from the same tables)

| quantity | value | source |
|---|---|---|
| porosity n | 0.43 | Carsel and Parrish 1988, sand theta_s; Freeze and Cherry 1979 Table 2.4, sand 0.25-0.50 |
| residual water theta_r | 0.045 | Carsel and Parrish 1988 |
| van Genuchten alpha, n_vg | 14.5 /m, 2.68 | Carsel and Parrish 1988 |
| K_sat | 8.25e-5 m/s | Carsel and Parrish 1988 (7.128 m/day) |
| Green-Ampt wetting front suction psi_f | 4.95 cm | Rawls, Brakensiek and Miller 1983, Table 1 (sand) |
| field capacity (drained, ~1 m above a water table) | S about 0.15-0.2 | from the van Genuchten curve above at 0.3-1 m suction |
| residual oil saturation, vadose sand | 0.1-0.2 of pores | Mercer and Cohen 1990 (check) |
| saturated bulk density | 1600 + 0.43 x 1000 x S | the pore water's mass; 1990 at S = 1 (Terzaghi; ADR 0038 Later) |
| capillary cohesion, damp sand | about 1 kPa, near constant from a few % to most of saturation, gone at 0 and 1 | Richefeu, El Youssoufi and Radjai 2006; Scheel et al. 2008 (check the magnitude for 0.3 mm grains) |
| wet darkening | reflectance falls by roughly half when the pores fill; specular film only when saturated | Lekner and Dorf 1988, "Why some things are darker when wet", Applied Optics 27(7) |

### Mechanisms

1. **Absorption (infiltration).** A liquid particle in a cell whose grains have room is retired into them at the
   Green-Ampt rate f = K_sat (1 + psi_f dtheta / F), F the depth already infiltrated (approximated by the cell's
   saturation below), capped by the room left. Its mass goes into the cell's grain particles' S by the #149 running
   balance (whole mass units, as boiling does), so mass is exact. A pool on sand loses its water at about 1e-4 m/s:
   a 1 cm puddle soaks in over a couple of minutes, so on a beach some stays on top for a while, some sinks in.
2. **Drainage (Darcy).** Per cell, S moves down to the cell below at q = K(S) (unit gradient), K(S) by Mualem-van
   Genuchten, until field capacity. Sideways and capillary rise left out at first. Speeds are 1e-4 m/s or slower, so
   this runs once a tick (or every few) on the grid, not per substep.
3. **Release.** S over 1 (absorbed faster than it drains, or a saturated heap compacted) puts liquid back as
   particles at the grain's top face. Needs a GPU spawn path, shared with #158.
4. **Mechanics.** Grain density follows S (buoyancy right: saturated sand sinks in water, dry sand on oil is no
   longer "heavier than its pore fluid"). Capillary cohesion c(S) in the friction bound, zero dry and saturated,
   peaking damp; this brings back damp-soil cohesion that #140 zeroed for dry soil. Effective stress (ADR 0038)
   reads pore pressure where S is 1.
5. **One fluid a grain.** The pore fluid's material sits with S. Oil in sand stays at residual saturation (trapped
   ganglia) and only drains above it. A grain holding oil does not take water. No two-phase displacement at first.
6. **Slip.** A liquid particle in a grain-majority cell moves relative to the grains at the Darcy speed, not the
   Newton drag of a pixel blob (one law per family, as ADR 0038 did for grains). This is stage 0 below.
7. **Look.** Grain colour darkened by S (Lekner and Dorf); a specular film term where S is 1 and the grain is at a
   surface.

### Particle record

`Part` is 12 words (x, v, cu, cv, m, d, b, r) and `State` 4 (h, w, s, q). Grains do not boil and are not solvents, so
`State.w` (mass units boiled) and `State.s` (salt units) look free on grain particles: S and the pore fluid's id would
fit in one of them (16 bits of S in mass units, 8 of fluid id). To check before stage 1: every reader of `w` and `s`
gates on the material being a liquid or solvent.

## Stages, cheapest useful first

| stage | what | GPU cost (estimate) | case that judges it |
|---|---|---|---|
| 0 | slip of a liquid among grains at the Darcy speed (one branch in `slip`) | none | `pk-oil-sand` as a case: sand over 5 cm/s at 15-20 s within 2x of the dry heap; oil not above the heap's 90th centile |
| 1 | S on grains, absorption by Green-Ampt, mass balance, density from S, darker draw | one pass over liquid particles in grain cells, ~0.05 ms | water poured on a sand bed: infiltration rate within 30 % of Green-Ampt; mass exact |
| 2 | drainage to field capacity, once a tick | a column scan, ~0.02 ms | a wetted column drains to theta at field capacity; its front speed against K(S) |
| 3 | release (GPU spawn, with #158) | in the spawn path | a saturated heap under load sheds liquid; mass exact |
| 4 | capillary cohesion and saturated slump | in the friction bound, none | damp heap steeper than dry (repose up 10-30 deg); saturated slumps |
| 5 | one fluid a grain, oil trapping | none | oil into sand: at least the residual saturation stays in after 20 s |
| 6 | water-content slider on pour and draw (sets S at spawn) | none | viewer check |
| 7 | specular film | view pass, small | look case |

Stage 0 alone removes the measured churn and the oil floating out, but liquid then ponds on top and runs off, since
it still cannot enter the pores.

Stage 0 built (branch `pockets`, 4 Nov): `permeability_m2` on granular rows, the cell's least k from `friction.wgsl`
`gather`, the Darcy branch in `g2p.wgsl` `slip`. data/cases/29-pore-flow.toml: sand churn over 15-20 s 0.041 -> 0.002
(oil) and 0.021 -> 0 (water), liquid churn 0.34 -> 0.07; pk-oil-sand sand at 16-20 s 0.52 -> 0.08 against the dry
heap's 0.05, within the 2x bar. Oil still ponds above the sand, as expected before stage 1. A pore cell is a
grain-majority cell with over a quarter of a pixel's mass that is not grain. Cost: liquid kept in a grain cell is
extra volume until stage 1, and flats/gravel-summit, water-on-sleeping-island (settle) and cross-grain-sub turn WRONG
while island-sleeps and turf-heap-rests turn PASS (docs/plans/pockets.md step 4). Stage 1 is the one Robin will see as "water soaks in".

## Open for Robin

- Stage 0 first as a stopgap, or straight to stage 1? Stage 0 is a day; it changes how liquids look on sand at once.
- Mud (#139) and soil: the same S, with soil's own porosity and conductivity (much lower, 1e-6 m/s for loam), so mud
  is soil at S near 1. Agree before stage 1 so soil is not a special case later.

## CPU backport

The CPU path has none of this; S, absorption and drainage port as a per-particle field and a column scan. Row in
`docs/backport.md` when built.
