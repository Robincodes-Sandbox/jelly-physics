# 0096 Compaction: a one-way compression line per grain row

2026-11-06, compaction, pixel-game-4#180 (related #165). Amends ADR 0010, which made grains incompressible and
retired the dilation bank.

Robin, 6 Nov: "compression, a big realism win. Sand's not going to compress too much, snow is." 5 Nov: "a deep snow
pile that squishes at the bottom."

## What changes from ADR 0010

Grain volume still belongs to the geometry and the overfill correction (ADR 0012) still packs it. The change is the
volume each particle claims: `s^3 exp(dilation)` instead of `s^3`. `dilation` is `ln(V/V_loose)`. It is 0 at spawn
and never rises again. Mass is untouched, so mass stays exact. A compacted particle fills less than a pixel, so
cells reach occupancy 1 with more particles in them, and the two-sided correction draws enclosed cells in until
they do. That is what shortens the column. The projection stays incompressible, so nothing new enters the
pressure solve.

The underfill side has a deadband: an enclosed cell less than 5 % under full is left alone (`project.rs DEADBAND`,
`grid.wgsl DEADBAND`). Loose cells hold whole quarters, so before compaction an enclosed cell was either full or at
least a quarter under, and the deadband changes nothing for them. A compacted cell sits a few percent under 1 as
particles layer (the 10 px bands of a resting column scatter about 5 %), and without the deadband the correction
kept drawing those cells in, so a resting bed never stopped moving: `flats/water-on-sleeping-island` read
asleep_soil0 0.569 against a band from 0.6. Overfill is corrected as before.

## The law

For each row, a normal compression line in vertical effective stress sigma' (Pa):

    e = e0 - Cc log10(1 + sigma'/sigma_c),   J = V/V_loose = (1 + e)/(1 + e0),   J >= rho_row/rho_dense

`e0` is the row's void ratio at its spawn density, `Cc` the compression index, `sigma_c` the stress where the line
bends, and `rho_dense` the densest the row packs. Each substep, each grain does `dilation = min(dilation, ln J(sigma'))`.
It is one-way: no spring-back on unloading, and no shear dilation back toward loose (Tampubolon et al. 2017). That
would need the plastic shear rate per particle on both paths, so it is not cheap, and it is left out.

sigma' is the overburden: the weight of the column above the grain, buoyant on the GPU where the column holds
liquid (the friction bound's `W`, ADR 0070), dry on the CPU (`granular::overburden`). Oedometer data and Abele & Gow's
pits are sustained vertical stress, which is what a resting column's overburden is.

The first build took the friction bound's larger of the projection's pressure and the overburden. The projection's
pressure has transient peaks at every contact, and a one-way line keeps the deepest of them, so heaps went on
compacting after they stopped and slept late: `flats/turf-heap-rests` read asleep_soil 0.82 from 11 s against
[0.85, 1], and 0.96 with the overburden alone (0.995 at base). The cost: an impact compacts nothing beyond the
weight of what lands once it rests, and a body standing on snow compacts nothing, since a solid cell starts the
column's sum again. Both want a load term of their own (Not done).

The overburden is the mass above. The first build summed each matter cell's density, mass over its grains' volume,
times the cell's height. A column whose grains have compacted but not yet fallen into the room they gave up still
has its old height of cells, each now at the compacted density, so the sum overcounted by up to 1/J. The line is one
way, so it kept that. At 300 the error was about 5 % of the stress and hid inside the bands, but at 210 the bottom
read 7.6 kPa against 6.2 and the law's state 302 against 294, on both paths. A cell with compacted grains now weighs
its mass over the larger of their volume and the lesser of their loose volume and the cell (`grid.rs heft`,
`friction.wgsl heft`): at rest, with the cell full, that is the compacted density; mid-fall, it is the loose one. A
cell without compacted grains weighs as before, so the friction bound of every other scene is unchanged.

Porosity per particle, `n = 1 - 1/((1 + e0) exp(dilation))`, is one function on each side (`jp_matter::compact::porosity`,
`friction.wgsl porosity`). It is the hook for the `wetting` branch: permeability from porosity (Kozeny-Carman), and
friction and cohesion rising with relative density. Neither is done here.

## Per-row numbers (data/materials.toml, sources on the rows)

| row | e0 | Cc | sigma_c | rho_dense | source |
|---|---|---|---|---|---|
| snow 210 | 3.367 | 0.73 | 114 Pa | 830 | Abele & Gow 1975 (CRREL RR 336) oedometer, via Shoop 2001 (ERDC/CRREL TR-01-16) Tables 2-3 |
| sand 1600 | 0.656 | 0.051 | 111 kPa | 1700 | Lambe & Whitman 1969 p155 m_v, loose fine sand, via USACE TM 5-818-1 Table 3-4 |
| gravel 1800 | 0.472 | 0.028 | 168 kPa | 2000 | the same table, uniform gravel, loose |
| soil 1300, loose soil 1200 | 1.038, 1.208 | 0.20 | 38 kPa | 1600 | USACE TM 5-818-1 Table 3-3 (silt Cc); sigma_c fitted to Lambe & Whitman loose silt m_v |
| flour 550 | 1.727 | 0.20 | 135 Pa | 847 | Stasiak et al. 2013 (Czech J Food Sci 31:347), 14.4 % under 12 kPa; Carr packed 847 |
| ice | - | 0 | - | - | K about 8.9 GPa: a 3 m column at 27 kPa shortens by about 5 um |
| salt, turf, bean, basalt, foam, glass | - | 0 | - | - | no source found; Cc 0 and a note on the row |

Snow: the source is Abele & Gow, a static-load (oedometer) test, not Herron & Langway's firn densification, which
is years of sintering. There were 21 tests on natural snow of 200 to 220 kg/m3 at 0 to -3 C. Loading rate between
0.027 and 27 cm/s made no significant difference, so a load is a load. Fitted from 210 kg/m3 with the zero-strain
yield at 114 Pa (Table 3), the line meets the table within 2 % from 50 kPa to 1 MPa: 376/380, 413/410, 459/470,
537/540, 616/620. At 2 MPa it gives 723 against 770, above anything a column here reaches. The row spawns at that
210, fresh snow (Robin, 6 Nov 2026: "so the squish shows"). It spawned at 300 first, settled snow put on the same
line at the 7.1 kPa that takes 210 to 300, and squished a fifth as far. Its Young's modulus went from 5e5 to 3.5e5
with the density, so the wave speed, and the substep count, stay where they were. The snow cases' numbers are
re-derived from the line at 210: the 3 m column's bands, `snow/column`'s top (a 32 px block drops 3.6 px; its cut
height is 4.0 m at 210), the melt cases' water and heat balances, and the soil heap on a snow bed, whose 40 px
bed squishes to 35.1 px under itself and 28.6 px under the heap.

Below 50 kPa the only data point is the yield, so in a 3 m column (up to 9 kPa) the line is interpolation between
the yield and 50 kPa. The 830 limit is pore close-off (Cuffey & Paterson 2010), which no column here reaches.

Expected 3 m (200 px) columns, integrating the line down the depth:

| row | top drop | bottom density | bottom stress |
|---|---|---|---|
| snow 210 | 672 mm (44.8 px) | 296 | 6.2 kPa |
| snow 300 on the 7.1 kPa line (first build) | 142 mm (9.5 px) | 327 | 8.8 kPa |
| sand | 7.5 mm (0.5 px) | 1608 | 47 kPa |
| gravel | 3.6 mm (0.2 px) | 1804 | 53 kPa |
| soil | 50 mm (3.3 px) | 1340 | 38 kPa |
| flour | 366 mm (24 px) | 649 | 16 kPa |

The 400 to 550 kg/m3 of a deep seasonal snowpack does not come from 1 to 2 m of snow's weight, which is 3 to 6 kPa.
Abele & Gow need 0.1 to 0.5 MPa for that, or days of creep and sintering, which this law leaves out.

## Storage

CPU: `Particles::dilation`, already saved and dumped, is now live. `elastoplastic.rs` no longer zeroes it for a
suspended grain: compaction is one-way, so a grain carried off in water stays as dense as it was.

GPU: the dilation's f32 bits go in `Part.r`. That word holds a bean particle's rest place, so a bean particle
(`b != 0`) is never compacted. It reads 0, loose. Every existing constructor already writes 0. The objects branch
(Codex) may change the bean words; whoever merges second keeps the split. A crossing particle (`cross.wgsl`)
spawns loose. p2g applies the dilation only for a material whose bit is in the compaction mask (`cfg.e`, `cfg.d`).
So a snow particle that melts to water carries a stale word that nothing reads.

p2g scatters face weight `wt J` and excess `wt (1 + d - J)`, so weight plus excess is still mass. It also adds the
cell's volume deficit `(1 - J)`, fixed point, to a new plane after the face sums in `acc` (3 nf + nc). A compacted
grain takes its own `scatter_compacted`; everything else keeps the unchanged `scatter`. The first build passed J = 1
through one scatter: the same values, but the shader compiled to different arithmetic, so every GPU scene changed
bit for bit and chaotic ones left their bands (`fire-width/oil-64` flame 2.76 to 3.06 m). `grid.wgsl`
takes occupancy as `(count - deficit) / 4`. `mix.wgsl mixed` copies the deficit to a fourth plane of the cell
buffer (4 nc), for `mix rel_at` and `friction rho`, so the cell density is mass over volume as on the CPU. No module
gains a binding (grid and friction are at ten). The update is a `compact` entry in `friction.wgsl` after `column`,
over particles, reading the cell's law for its buoyant overburden W. The compaction line is a second vec4 per
material in friction's `mats` (now 2 per id). With no grain in the box it is not encoded, as the friction is not.

## Settling (CPU)

The CPU settles still matter into world pixels (ADR 0019), and a pixel is a whole pixel of the row's density: it
cannot hold a compacted grain's smaller volume. A settled compacted column keeps its height, because a grain that
loses its pixel and finds no free one near stays a particle (in the 3 m snow column, 640 of 12 000), awake and at
rest among the settled pixels. A woken pixel comes back loose, dilation 0, and is compacted again by its load. The
GPU path, which the game runs on, does not settle; this is the CPU sandbox only. The cases run with settling off.

## Results

`data/cases/32-compaction.toml`, 3 m columns, mean from 3 s, GPU then CPU against the line integrated down the
column. Snow at 210: the top particle at 154.2 and 154.4 px against 154.7 (from 199.5); density 290.8 and 291.0,
277.1 and 277.0, 252.8 and 252.1 kg/m3 in the 0-50, 50-100 and 100-145 px bands against 290.6, 276.1 and 253.0;
the law's state 294.7 and 294.5 in the bottom 20 px against 294.1, 254.3 and 254.6 in 100-145 against 253.4. Sand:
top 199.2 on both against 199.0, bottom 60 px 1610 and 1609 against 1606.7, the law's state 1607 against 1608.0.
Mass moves by 0 every tick. Suite movement, regressions and frame cost: `docs/plans/compaction.md`.

## Not done

Loads from bodies and impacts (above), shear dilation, rate and creep, sintering, friction and cohesion with density,
permeability with porosity (the `wetting` hook), and spring-back.

## CPU backport

Done in the same change, not deferred. `grid.rs classify` and `transfer.rs particle_to_grid` use the per-particle
volume. `compact::update` runs after `friction`, with the overburden. Determinism: `dmath::ln` and `exp`.
