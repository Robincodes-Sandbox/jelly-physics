# ejecta (pixel-game-4#263, #264)

Branch `ejecta` from `arsenal`, worktree ~/Projects/pixel-game-4-ejecta.

## The ask (Robin, 7 Nov)

> ensuring all ejecta from e.g. weapon hits etc are proper speed, dont ping off too fast etc also that smoke,
> particles, force of weapons etc all scale with e.g. 1x 10x etc. also jelly and slime

## Status

- [x] 1. Measurement: `crates/play/examples/ejecta.rs` fires every gun row, a charge and the laser into sand, soil,
  packed soil, concrete, steel and water at x1, x2.5 and x10. It records each launch by channel: frag, pushed,
  kicked, placed, spark, dust and puff. The grid is shared with the cases (`crates/play/tests/ejecta/scaled.rs`).
  `tools/ejecta-table.py before.csv after.csv` prints the comparison. Series are in `docs/plans/ejecta/`.
- [x] 2. Reference with sources (below).
- [x] 3. Fixes, each with a test or case (below).
- [x] 4. Re-measured; before/after tables (below).
- [x] 5. Gate, web build, branch viewers, checks, stills. See Verification.

## The reference

### The scale law

At world scale k a play pixel is 0.015 k m. The gun rows are Froude-scaled (ADR 0107, guns.rs `by_laws`): lengths go
×k, masses ×k³ and speeds ×√k. Charges go ×k³, so a blast crater keeps the same pixels. Anything thrown at a speed
v rises v²/(2 g s) pixels, where s is the pixel size. Ejecta land in the same pixels at every scale only if v goes as
√(g R) for a crater of R metres, which means ×√k. A speed fixed in m/s rises k times fewer pixels at x10 than at x1.
That was the "pings off too fast" at x1 and the "barely moves" at x10.

### Which matter follows which law

- Cohesionless matter (sand, soil, water) is in the gravity regime. Ejecta speed is a fixed multiple of √(g R)
  (Housen and Holsapple 2011, "Ejecta from impact craters", Icarus 211, 856-875, doi:10.1016/j.icarus.2010.09.017,
  eq. 14 and table 3, as quoted in Hirata and Ikeya, arXiv 2205.06607, table B1). Those matter speeds are made
  scale-free here.
- Matter with strength (concrete, steel, packed soil, rock) is in the strength regime. Speeds go as √(Y/ρ) and stay
  the same in m/s at every scale (Housen and Holsapple 2011, same paper, strength-regime form). This is consistent
  with ADR 0107's real materials. Its throws are left in m/s. Their chips' `EJECT_MAX_M_S` of 6 m/s is unchanged.

### The numbers

For matter launched from distance x of the centre of a crater of radius R:

  v = C1 (H1 (4π/3)^(1/3))^(-(2+μ)/(2μ)) √(g R) (x/R)^(-1/μ) (1 - x/(n2 R))^p

The mass launched inside x goes as x³, so the fastest share f of the ejecta is the matter inside x = n2 R f^(1/3).
This is `crates/play/src/ejecta.rs`.

| row (table B1) | μ | C1 | H1 | n2 | p | median / √(gR) | p95 / √(gR) | fastest 1% |
|---|---|---|---|---|---|---|---|---|
| sand, C4 | 0.41 | 0.55 | 0.59 | 1.3 | 0.3 | 0.367 | 3.34 | 13.2 |
| water, C1 | 0.55 | 1.5 | 0.68 | 1.5 | 0.5 | 0.40 | 2.83 | 8.4 |

The quantiles are my arithmetic from the row; the test `ejecta::tests::the_quantiles_are_the_papers` checks them.
Supporting sources:

- Melosh 1989, *Impact Cratering*, ch. 6: the curtain leaves near 45°, which the spray's curtain angle already uses.
- McGetchin, Settle and Head 1973 (EPSL 20, 226): ejecta thickness falls as (r/R)^-3. This matches the x³ mass law.
- Finney et al. 2013, USDA RMRS-RP-104: rifle sparks are pieces of the bullet or of the face it struck, heated by the
  energy the impact dissipated. The paper gives no fleck speed, so a spark's speed goes with the struck round's.

### The bands (cases, `crates/play/tests/ejecta.rs`)

- A gravity-regime channel's median over √(g R) is within ×/÷2 of the row's median.
- Its p95 is no faster than the row's p95.
- Where the draws are the same at every scale, the median over √(g R) moves no more than 5% across x1, x2.5 and x10.
- A blast heaves all it throws at one speed. Its fastest is at most sand's p95 for its crater.
- The muzzle cloud and the strike's puff are the same radius in pixels at every scale.

### Smoke

The muzzle cloud's radius goes as the cube root of the propellant, a blast's fireball as W^(1/3) (blast.rs
`fireball_m_kg3`). Propellant and charges both go ×k³, so both radii go ×k and stay the same in pixels. The soot and
heat in a puff go ×k³ with the mass that makes them, and `docs/plans/ejecta/after-puffs.csv` confirms this (soot per
k³ is constant). Before this branch, a fixed size in metres made the smoke shrink in pixels as the scale grew, and the
slice of soot that fell inside the play slab moved with it:

- The muzzle cloud was a fixed `CLOUD_R_M`. The rifle's was 10 px at x1, 4 px at x2.5 and 1 px at x10, with soot
  per k³ rising tenfold.
- The muzzle gas's reach was a fixed `BLAST_REACH_M`.
- The strike's puff was a fixed 3 cm: 2 px, 0.8 px and 0.2 px.

### Sparks are drag-limited

The overlay's sparks are 0.3 to 1 mm (public/viewer/sparks.js `D_M`) and fly through real drag (motion.js,
Schiller-Naumann with Cd at least 1). A sub-mm fleck at 10 to 30 m/s is drag-limited within a few metres, so its flight
is fixed in metres and shrinks in pixels with k. That is physical: a real spark is that size at every scale. Scaling
the fleck size ×k was rejected, because cooling time goes as d² and that breaks #206's rule that sparks are "gone in
under 1 to 2 s". What is fixed:

- Spark speed goes with the round's speed at the face. A pistol's sparks are slower than a rifle's, and a Froude-scaled
  row's are √k faster.
- The count is capped at the overlay's 120. One rifle shot on steel at x10 used to throw 47,000.

### Jelly and slime

Neither is on this branch. Both are on `gels` (e4b09d3, ADR 0100), as real materials:

- Jelly has a shear modulus of 1 kPa and tears at a strain of 1.
- Slime has a viscosity of 745 Pa s and relaxes in 0.48 s.

For a body L pixels tall, the strain under its own weight is ρ g L s / G:

| 20 px of jelly | x1 | x2.5 | x10 |
|---|---|---|---|
| ρ g L s / G | 3.1 | 7.8 | 31 |

So at every scale a block is past its tear strain under its own weight, and the larger the scale, the more it slumps.
Slime's gravity-viscous time μ / (ρ g L) shortens ×1/k while the gravity time √(L/g) grows ×√k. So at x10 slime runs
about 30 times more freely, relative to how things fall, than at x1.

Making either scale-free would mean a modulus ×k, a viscosity ×k^1.5 and a relaxation time ×√k, which would be toy
materials like the `unscaled` rows. ADR 0107 keeps materials real, so this is a decision for Robin. It is listed under
What's left, not done here.

## The fixes

1. **Grain sprays** (`impact/spray.rs`). The drawn fragments' median is at most `SAND.median() × √(g R)`, with R the
   radius of the half-disc the strike pushed (`push::pushed_radius_px`). Energy the median leaves unspent stays
   dissipated, and mass stays exact.
   - Before: a fixed 2.2 to 2.7 m/s, so 1.6 √(gR) at x1 and 0.48 at x10, rising 74 px against 7 px.
   - After: 0.37 at every scale.
   - Tests: `spray::tests::ample_energy_leaves_at_the_papers_median` and the case
     `a_rounds_spray_in_sand_leaves_at_the_papers_speeds_at_every_scale`.
2. **Droplets** (`impact/spray.rs`, `impact.rs` `sprays`). Droplets take `WATER.median() × √(g R)` outright. When
   energy is short they are fewer, not slower: the last drawn are dropped until the rest carry no more than the budget.
   The liquid's mass is the pushes', since droplets are drawn only. The splash's mass budget is set for that speed, and
   the old `DROP_MAX_M_S` is gone.
   - Before: 0.38, 0.24 and 0.12.
   - After: 0.40 at every scale.
   - Tests: `spray::tests::droplets_short_of_energy_are_fewer_not_slower` and the case
     `a_rounds_splash_leaves_at_the_papers_speeds_at_every_scale`.
3. **Pushed liquid** (`impact/push.rs` `hand_over`). The outward (radial) part is held to `WATER.median() × √(g R)`,
   and what is cut is counted as `radial_clipped_j`. The forward part is the round's momentum carried on into the water
   and keeps the wake's 2.5 m/s cap. Capping it too broke
   `laws::the_matter_is_given_the_momentum_the_round_loses` (1.5 of 3.5 N s given), so it stays.
   - Before: 1.37, 0.87 and 0.44.
   - After: 0.75, 0.65 and 0.41, all in the band but not scale-free, because the forward part is in m/s.
   - Case: `the_pushed_water_is_in_the_band`.
4. **Blasts** (`blast.rs` `detonate`). A crater that is mostly loose matter throws no faster than
   `SAND.p95() × √(g R_c)`. Broken ground stays on its old caps (calm, `HEAVE_MAX_M_S`).
   - Before: a charge into sand went 14.4 to 15 m/s at every scale, which is 11.6 √(gR) at x1.
   - After: 3.34 at every scale.
   - Case: `a_blast_throws_no_faster_than_the_curtain`.
5. **Sparks** (`impact/cells.rs`, `hits.rs`). Speed goes ×(struck speed / 900 m/s) and the count is capped at
   `SPARKS_MAX` = 120.
   - Tests: `cells::tests::sparks_leave_at_the_rounds_pace` and
     `cells::tests::a_strike_throws_no_more_sparks_than_the_page_holds`.
6. **Smoke** (`impact/puff.rs`, `impact/muzzle.rs`).
   - Muzzle cloud radius: `CLOUD_R_M × ∛(propellant / 3 g)`, where 3 g is the rifle row's charge (data/guns.toml).
   - Muzzle gas reach: by the same cube root.
   - The strike's puff: 2 px.
   - Case: `the_smoke_is_the_same_pixels_at_every_scale` (rifle 10 px and 2 px, pistol 5.1 px and 2 px, at every
     scale).

Not changed:

- The laser's 3 m/s eject. That is vapour recoil, not gravity.
- Strength-regime chips and frags in concrete, packed soil and steel, which keep their speeds in m/s.
- `HEAVE_MAX_M_S`.

## Verification

- Gate green at 2aa8df87: fmt, clippy, clippy-wasm, 273 tests passed, 0 failed, 6 ignored.
- Web build committed in 3d63fede. `tools/branch-viewers.sh ejecta` published it at
  https://pixel-game-4.projects.localhost/b/ejecta/. cmp of gpu/jp_webgpu_bg.wasm, jp.wasm and mt/jp_web_bg.wasm
  against `origin/ejecta`: identical.
- viewer-check: exit 0.
- pad-check: exit 1. 80 ok, 5 MISS. The root miss is "X resumes": the viewer's runaway guard paused the world after
  the RPG blast ("paused: runaway, 170 m/s"), and the four menu misses follow from that because the world is still
  paused. The same check on the artillery viewer (a259dc26, which carries the 4c96853 backout) misses the same way at
  157 m/s, so this is not ejecta's. It is the arsenal regression the coordinator flagged, and 4c96853 did not clear
  it.
- tank-check `?scale=10&start=tankfield`: exit 0. 19 ok, 0 miss; Tank 1 drives dx 62.6 px and Tank 2 dx -66.6 px.
- mount-check `?scale=10&start=tankfield`: exit 0. 23 ok, 0 miss, no page errors.
- Stills, `tools/guns-stills.mjs <url>?scale=1|10 sand|water <out> rifle 10 2`, in
  file:///Users/robin/Movies/jelly-ejecta/. The x1 pair shows the spray off the sand pile and the splash. At x10 the
  round strikes the scene's floor before the poured material, so the x10 stills do not make the comparison; the
  measured table above is the evidence for scale.

## What's left

- `HEAVE_MAX_M_S` (15 m/s) binds the blast curtain above about x14 (3.34 √(g R) for a 10 px crater reaches 15 m/s
  there). Grain frag energy budgets bind above about x17. Neither binds at the game's scales.
- The forward part of a liquid push keeps its 2.5 m/s cap in m/s, so the pushed water's median over √(gR) drifts from
  0.75 to 0.41 between x1 and x10. It is in the band, but not scale-free.
- Sparks are drag-limited and therefore not scale-free (above).
- Charges into water are energy-limited at a constant 6.1 m/s, because charges ×k³ keep energy per mass fixed. That
  gives 2.62, 1.66 and 0.83 √(gR): under the curtain, but not scale-free. A gravity-regime blast crater really grows
  slower than W^(1/3). The charge law keeps the crater in pixels instead, which is ADR 0107's choice.
- The grenade and launcher shell fragments into water make many small secondary splashes. Against the main crater
  their median reads 0.31 (0.13 for the toy launcher at x1). Each is on the row for its own crater.
- Jelly and slime (above), a decision for Robin on the gels branch.

## Before and after, every weapon, target and channel

Columns:

- Median speed in m/s at x1, x2.5 and x10.
- p95 apex in pixels through the overlay's drag. Drawn pieces only; the solver's matter shows 0.
- Median and p95 over √(g R).
- The crater radius R in pixels.

Spark rows on steel show `inf` because steel has no crater. Generated by
`tools/ejecta-table.py docs/plans/ejecta/before-summary.csv docs/plans/ejecta/after-summary.csv`. Before is the
`arsenal` code at 2250836, after is this branch.

| weapon | target | channel | | v med m/s x1 / x2.5 / x10 | apex p95 px (drag) | v/sqrt(gR) med | v/sqrt(gR) p95 | R px |
|---|---|---|---|---|---|---|---|---|
| rifle | sand | frag | before | 2.24 / 2.24 / 2.24 | 74 / 29 / 7 | 1.58 / 0.98 / 0.48 | 7.46 / 4.64 / 2.25 | 13.7 / 14.2 / 15.1 |
| | | | after | 0.52 / 0.84 / 1.73 | 10 / 9 / 6 | 0.37 / 0.37 / 0.37 | 1.90 / 1.91 / 1.91 | 13.7 / 14.2 / 15.1 |
| rifle | sand | pushed | before | 0.90 / 1.30 / 1.96 | 0 / 0 / 0 | 0.63 / 0.57 / 0.42 | 0.98 / 0.95 / 0.91 | 13.7 / 14.2 / 15.1 |
| | | | after | 0.90 / 1.30 / 1.96 | 0 / 0 / 0 | 0.63 / 0.57 / 0.42 | 0.98 / 0.95 / 0.91 | 13.7 / 14.2 / 15.1 |
| rifle | soil | frag | before | 2.73 / 2.73 / 2.73 | 80 / 32 / 8 | 1.89 / 1.17 / 0.56 | 8.94 / 5.52 / 2.67 | 14.1 / 14.8 / 15.9 |
| | | | after | 0.53 / 0.86 / 1.77 | 10 / 9 / 6 | 0.37 / 0.37 / 0.37 | 1.91 / 1.91 / 1.91 | 14.1 / 14.8 / 15.9 |
| rifle | soil | pushed | before | 0.95 / 1.23 / 1.81 | 0 / 0 / 0 | 0.66 / 0.52 / 0.37 | 1.07 / 1.02 / 0.96 | 14.1 / 14.8 / 15.9 |
| | | | after | 0.95 / 1.23 / 1.81 | 0 / 0 / 0 | 0.66 / 0.52 / 0.37 | 1.07 / 1.02 / 0.96 | 14.1 / 14.8 / 15.9 |
| rifle | packed soil | frag | before | 1.83 / 1.84 / 1.85 | 56 / 24 / 6 | 2.63 / 1.43 / 0.57 | 12.50 / 6.13 / 3.01 | 3.3 / 4.5 / 7.2 |
| | | | after | 1.83 / 1.84 / 1.85 | 56 / 24 / 6 | 2.63 / 1.43 / 0.57 | 12.50 / 6.13 / 3.01 | 3.3 / 4.5 / 7.2 |
| rifle | packed soil | placed | before | - / 4.86 / 4.36 | - / 39 / 10 | - / 3.76 / 1.34 | - / 4.50 / 1.77 | - / 4.5 / 7.2 |
| | | | after | - / 4.86 / 4.36 | - / 39 / 10 | - / 3.76 / 1.34 | - / 4.50 / 1.77 | - / 4.5 / 7.2 |
| rifle | concrete | frag | before | 2.38 / 2.27 / 2.48 | 92 / 32 / 7 | 3.93 / 2.03 / 0.87 | 17.32 / 9.37 / 3.45 | 2.5 / 3.4 / 5.5 |
| | | | after | 2.38 / 2.27 / 2.26 | 92 / 32 / 8 | 3.93 / 2.03 / 0.80 | 17.32 / 9.37 / 3.53 | 2.5 / 3.4 / 5.5 |
| rifle | concrete | spark | before | 8.19 / 9.40 / 8.92 | 65 / 50 / 12 | 13.52 / 8.39 / 3.14 | 13.52 / 11.90 / 4.74 | 2.5 / 3.4 / 5.5 |
| | | | after | 8.30 / 14.75 / 29.48 | 66 / 67 / 23 | 13.71 / 13.17 / 10.38 | 13.71 / 18.92 / 15.08 | 2.5 / 3.4 / 5.5 |
| rifle | concrete | placed | before | - / - / 4.35 | - / - / 11 | - / - / 1.53 | - / - / 2.04 | - / - / 5.5 |
| | | | after | - / - / 4.43 | - / - / 9 | - / - / 1.56 | - / - / 2.00 | - / - / 5.5 |
| rifle | steel | spark | before | 8.20 / 8.95 / 9.00 | 217 / 96 / 24 | inf / inf / inf | inf / inf / inf | 0.0 / 0.0 / 0.0 |
| | | | after | 8.31 / 13.80 / 27.61 | 216 / 146 / 57 | inf / inf / inf | inf / inf / inf | 0.0 / 0.0 / 0.0 |
| rifle | water | frag | before | 0.69 / 0.69 / 0.69 | 16 / 6 / 2 | 0.38 / 0.24 / 0.12 | 1.76 / 1.11 / 0.56 | 22.6 / 22.6 / 22.0 |
| | | | after | 0.73 / 1.16 / 2.28 | 19 / 14 / 7 | 0.40 / 0.40 / 0.40 | 2.07 / 2.07 / 2.07 | 22.6 / 22.6 / 22.0 |
| rifle | water | pushed | before | 2.50 / 2.50 / 2.50 | 3 / 1 / 1 | 1.37 / 0.87 / 0.44 | 1.37 / 0.87 / 0.44 | 22.6 / 22.6 / 22.0 |
| | | | after | 1.36 / 1.88 / 2.34 | 0 / 0 / 0 | 0.75 / 0.65 / 0.41 | 1.37 / 0.87 / 0.44 | 22.6 / 22.6 / 22.0 |
| pistol | sand | frag | before | 2.24 / 2.24 / 2.24 | 74 / 29 / 7 | 1.69 / 1.04 / 0.51 | 7.97 / 4.93 / 2.40 | 12.0 / 12.6 / 13.3 |
| | | | after | 0.49 / 0.79 / 1.62 | 9 / 8 / 6 | 0.37 / 0.37 / 0.37 | 1.91 / 1.90 / 1.91 | 12.0 / 12.6 / 13.3 |
| pistol | sand | pushed | before | 0.66 / 0.95 / 1.74 | 0 / 0 / 0 | 0.49 / 0.44 / 0.39 | 0.69 / 0.66 / 0.63 | 12.0 / 12.6 / 13.3 |
| | | | after | 0.66 / 0.95 / 1.74 | 0 / 0 / 0 | 0.49 / 0.44 / 0.39 | 0.69 / 0.66 / 0.63 | 12.0 / 12.6 / 13.3 |
| pistol | soil | frag | before | 2.73 / 2.73 / 2.73 | 80 / 32 / 8 | 2.05 / 1.26 / 0.61 | 9.69 / 5.95 / 2.87 | 12.0 / 12.8 / 13.7 |
| | | | after | 0.49 / 0.79 / 1.65 | 9 / 8 / 5 | 0.37 / 0.37 / 0.37 | 1.91 / 1.90 / 1.90 | 12.0 / 12.8 / 13.7 |
| pistol | soil | pushed | before | 0.73 / 1.04 / 1.79 | 0 / 0 / 0 | 0.55 / 0.48 / 0.40 | 0.78 / 0.73 / 0.69 | 12.0 / 12.8 / 13.7 |
| | | | after | 0.73 / 1.04 / 1.79 | 0 / 0 / 0 | 0.55 / 0.48 / 0.40 | 0.78 / 0.73 / 0.69 | 12.0 / 12.8 / 13.7 |
| pistol | packed soil | frag | before | 1.83 / 1.83 / 2.10 | 56 / 22 / 5 | 3.24 / 1.74 / 0.78 | 15.44 / 8.27 / 3.35 | 2.2 / 3.0 / 4.9 |
| | | | after | 1.83 / 1.83 / 2.10 | 56 / 22 / 5 | 3.24 / 1.74 / 0.78 | 15.44 / 8.27 / 3.35 | 2.2 / 3.0 / 4.9 |
| pistol | packed soil | placed | before | - / - / 4.72 | - / - / 10 | - / - / 1.76 | - / - / 2.13 | - / - / 4.9 |
| | | | after | - / - / 4.72 | - / - / 10 | - / - / 1.76 | - / - / 2.13 | - / - / 4.9 |
| pistol | concrete | frag | before | 2.38 / 2.31 / 2.38 | 92 / 31 / 9 | 4.89 / 2.55 / 1.02 | 21.53 / 9.91 / 4.51 | 1.6 / 2.2 / 3.7 |
| | | | after | 2.38 / 2.31 / 2.48 | 92 / 31 / 10 | 4.89 / 2.55 / 1.06 | 21.53 / 9.91 / 5.25 | 1.6 / 2.2 / 3.7 |
| pistol | concrete | spark | before | - / 10.45 / 9.00 | - / 47 / 12 | - / 11.50 / 3.88 | - / 13.93 / 5.80 | - / 2.2 / 3.7 |
| | | | after | - / 6.61 / 11.35 | - / 31 / 14 | - / 7.28 / 4.87 | - / 8.73 / 7.36 | - / 2.2 / 3.7 |
| pistol | concrete | placed | before | - / - / 5.26 | - / - / 10 | - / - / 2.27 | - / - / 2.47 | - / - / 3.7 |
| | | | after | - / - / 4.62 | - / - / 9 | - / - / 1.98 | - / - / 2.53 | - / - / 3.7 |
| pistol | steel | spark | before | 7.84 / 8.64 / 8.98 | 233 / 94 / 23 | inf / inf / inf | inf / inf / inf | 0.0 / 0.0 / 0.0 |
| | | | after | 3.10 / 5.49 / 11.04 | 69 / 56 / 30 | inf / inf / inf | inf / inf / inf | 0.0 / 0.0 / 0.0 |
| pistol | water | frag | before | 0.69 / 0.69 / 0.69 | 16 / 6 / 2 | 0.38 / 0.24 / 0.13 | 1.76 / 1.11 / 0.59 | 22.6 / 22.6 / 19.8 |
| | | | after | 0.73 / 1.16 / 2.16 | 19 / 14 / 6 | 0.40 / 0.40 / 0.40 | 2.07 / 2.07 / 2.07 | 22.6 / 22.6 / 19.8 |
| pistol | water | pushed | before | 2.50 / 2.50 / 2.50 | 4 / 2 / 1 | 1.37 / 0.87 / 0.46 | 1.37 / 0.87 / 0.46 | 22.6 / 22.6 / 19.8 |
| | | | after | 0.88 / 1.20 / 2.49 | 0 / 0 / 0 | 0.48 / 0.42 / 0.46 | 0.93 / 0.87 / 0.46 | 22.6 / 22.6 / 19.8 |
| shotgun | sand | frag | before | 2.38 / 2.38 / 2.38 | 70 / 28 / 7 | 2.20 / 1.39 / 0.70 | 9.53 / 6.03 / 3.02 | 8.0 / 8.0 / 8.0 |
| | | | after | 0.40 / 0.63 / 1.26 | 4 / 4 / 3 | 0.37 / 0.37 / 0.37 | 1.59 / 1.59 / 1.59 | 8.0 / 8.0 / 8.0 |
| shotgun | sand | pushed | before | 0.66 / 1.04 / 2.07 | 0 / 0 / 0 | 0.61 / 0.61 / 0.61 | 0.72 / 0.72 / 0.72 | 8.0 / 8.0 / 8.0 |
| | | | after | 0.66 / 1.04 / 2.07 | 0 / 0 / 0 | 0.61 / 0.61 / 0.61 | 0.72 / 0.72 / 0.72 | 8.0 / 8.0 / 8.0 |
| shotgun | soil | frag | before | 2.90 / 2.90 / 2.90 | 75 / 30 / 8 | 2.67 / 1.69 / 0.85 | 11.59 / 7.33 / 3.66 | 8.0 / 8.0 / 8.0 |
| | | | after | 0.40 / 0.63 / 1.26 | 4 / 4 / 3 | 0.37 / 0.37 / 0.37 | 1.59 / 1.59 / 1.59 | 8.0 / 8.0 / 8.0 |
| shotgun | soil | pushed | before | 0.74 / 1.17 / 2.33 | 0 / 0 / 0 | 0.68 / 0.68 / 0.68 | 0.81 / 0.81 / 0.81 | 8.0 / 8.0 / 8.0 |
| | | | after | 0.74 / 1.17 / 2.33 | 0 / 0 / 0 | 0.68 / 0.68 / 0.68 | 0.81 / 0.81 / 0.81 | 8.0 / 8.0 / 8.0 |
| shotgun | packed soil | frag | before | 1.97 / 1.90 / 1.91 | 61 / 21 / 5 | 3.86 / 1.99 / 0.78 | 17.96 / 9.58 / 3.54 | 1.8 / 2.5 / 4.0 |
| | | | after | 1.97 / 1.90 / 1.91 | 61 / 21 / 5 | 3.86 / 1.99 / 0.78 | 17.96 / 9.58 / 3.54 | 1.8 / 2.5 / 4.0 |
| shotgun | packed soil | placed | before | 4.25 / 4.59 / 4.60 | 98 / 40 / 10 | 8.31 / 4.79 / 1.89 | 11.13 / 6.04 / 2.39 | 1.8 / 2.5 / 4.0 |
| | | | after | 4.25 / 4.59 / 4.60 | 98 / 40 / 10 | 8.31 / 4.79 / 1.89 | 11.13 / 6.04 / 2.39 | 1.8 / 2.5 / 4.0 |
| shotgun | concrete | frag | before | 2.31 / 2.17 / 2.31 | 87 / 35 / 8 | 5.21 / 2.62 / 1.09 | 22.90 / 13.06 / 4.74 | 1.3 / 1.9 / 3.0 |
| | | | after | 2.31 / 2.17 / 2.36 | 87 / 35 / 8 | 5.21 / 2.62 / 1.12 | 22.90 / 13.06 / 5.03 | 1.3 / 1.9 / 3.0 |
| shotgun | concrete | placed | before | 5.38 / 4.72 / 4.58 | 118 / 44 / 10 | 12.16 / 5.70 / 2.16 | 13.30 / 7.09 / 2.72 | 1.3 / 1.9 / 3.0 |
| | | | after | 5.38 / 4.72 / 4.52 | 118 / 44 / 10 | 12.16 / 5.70 / 2.14 | 13.30 / 7.09 / 2.76 | 1.3 / 1.9 / 3.0 |
| shotgun | concrete | spark | before | 11.33 / 9.22 / 8.93 | 103 / 48 / 12 | 25.62 / 11.15 / 4.23 | 25.62 / 15.94 / 6.39 | 1.3 / 1.9 / 3.0 |
| | | | after | 5.04 / 6.41 / 12.65 | 44 / 36 / 15 | 11.39 / 7.75 / 5.98 | 11.39 / 11.32 / 8.93 | 1.3 / 1.9 / 3.0 |
| shotgun | steel | spark | before | 8.33 / 8.96 / 9.00 | 202 / 96 / 24 | inf / inf / inf | inf / inf / inf | 0.0 / 0.0 / 0.0 |
| | | | after | 3.72 / 6.33 / 12.63 | 66 / 63 / 32 | inf / inf / inf | inf / inf / inf | 0.0 / 0.0 / 0.0 |
| shotgun | water | frag | before | 0.71 / 0.71 / 0.71 | 19 / 8 / 2 | 0.66 / 0.42 / 0.21 | 3.03 / 1.91 / 0.96 | 8.0 / 8.0 / 8.0 |
| | | | after | 0.43 / 0.69 / 1.37 | 8 / 7 / 4 | 0.40 / 0.40 / 0.40 | 1.79 / 1.79 / 1.79 | 8.0 / 8.0 / 8.0 |
| shotgun | water | pushed | before | 2.50 / 2.50 / 2.50 | 7 / 3 / 2 | 2.31 / 1.46 / 0.73 | 2.31 / 1.46 / 0.73 | 8.0 / 8.0 / 8.0 |
| | | | after | 1.34 / 2.11 / 1.44 | 1 / 1 / 0 | 1.24 / 1.23 / 0.42 | 2.04 / 1.46 / 0.73 | 8.0 / 8.0 / 8.0 |
| coax | sand | frag | before | 2.24 / 2.24 / 2.24 | 74 / 29 / 7 | 1.53 / 1.15 / 0.58 | 7.23 / 5.45 / 2.72 | 14.6 / 10.3 / 10.3 |
| | | | after | 0.54 / 0.71 / 1.43 | 11 / 7 / 5 | 0.37 / 0.37 / 0.37 | 1.90 / 1.91 / 1.91 | 14.6 / 10.3 / 10.3 |
| coax | sand | pushed | before | 1.11 / 0.03 / 0.05 | 0 / 0 / 0 | 0.76 / 0.01 / 0.01 | 1.45 / 0.01 / 0.01 | 14.6 / 10.3 / 10.3 |
| | | | after | 1.11 / 0.03 / 0.05 | 0 / 0 / 0 | 0.76 / 0.01 / 0.01 | 1.45 / 0.01 / 0.01 | 14.6 / 10.3 / 10.3 |
| coax | soil | frag | before | 2.73 / 2.73 / 2.73 | 80 / 32 / 8 | 1.83 / 1.40 / 0.69 | 8.66 / 6.62 / 3.26 | 15.1 / 10.3 / 10.7 |
| | | | after | 0.55 / 0.71 / 1.45 | 11 / 7 / 4 | 0.37 / 0.37 / 0.37 | 1.91 / 1.91 / 1.90 | 15.1 / 10.3 / 10.7 |
| coax | soil | pushed | before | 1.18 / 0.03 / 0.06 | 0 / 0 / 0 | 0.79 / 0.01 / 0.01 | 1.56 / 0.02 / 0.02 | 15.1 / 10.3 / 10.7 |
| | | | after | 1.18 / 0.03 / 0.06 | 0 / 0 / 0 | 0.79 / 0.01 / 0.01 | 1.56 / 0.02 / 0.02 | 15.1 / 10.3 / 10.7 |
| coax | packed soil | frag | before | 2.04 / 1.95 / 1.83 | 61 / 18 / 6 | 2.60 / 6.46 / 2.33 | 12.15 / 27.99 / 11.09 | 4.2 / 0.2 / 0.4 |
| | | | after | 2.04 / 1.95 / 1.83 | 61 / 18 / 6 | 2.60 / 6.46 / 2.33 | 12.15 / 27.99 / 11.09 | 4.2 / 0.2 / 0.4 |
| coax | packed soil | placed | before | 4.90 / - / - | 102 / - / - | 6.23 / - / - | 7.35 / - / - | 4.2 / - / - |
| | | | after | 4.90 / - / - | 102 / - / - | 6.23 / - / - | 7.35 / - / - | 4.2 / - / - |
| coax | concrete | frag | before | 2.38 / 2.40 / 2.38 | 92 / 40 / 9 | 3.48 / 9.26 / 3.50 | 15.37 / 51.54 / 15.46 | 3.2 / 0.2 / 0.3 |
| | | | after | 2.38 / 2.40 / 2.38 | 92 / 40 / 9 | 3.48 / 9.26 / 3.50 | 15.37 / 51.54 / 15.46 | 3.2 / 0.2 / 0.3 |
| coax | concrete | spark | before | 7.93 / - / 7.93 | 65 / - / 6 | 11.61 / - / 11.68 | 12.00 / - / 12.07 | 3.2 / - / 0.3 |
| | | | after | 7.39 / - / 7.39 | 62 / - / 6 | 10.82 / - / 10.88 | 11.35 / - / 11.42 | 3.2 / - / 0.3 |
| coax | steel | spark | before | 8.42 / - / 8.42 | 195 / - / 20 | inf / - / inf | inf / - / inf | 0.0 / - / 0.0 |
| | | | after | 7.90 / - / 7.90 | 178 / - / 18 | inf / - / inf | inf / - / inf | 0.0 / - / 0.0 |
| coax | water | frag | before | 0.69 / 0.69 / 0.69 | 16 / 6 / 2 | 0.38 / 0.30 / 0.18 | 1.76 / 1.37 / 0.84 | 22.6 / 14.9 / 9.9 |
| | | | after | 0.73 / 0.94 / 1.52 | 19 / 11 / 5 | 0.40 / 0.40 / 0.40 | 2.07 / 2.07 / 2.07 | 22.6 / 14.9 / 9.9 |
| coax | water | pushed | before | 2.50 / 0.40 / 0.17 | 1 / 0 / 0 | 1.37 / 0.17 / 0.04 | 1.37 / 0.67 / 0.65 | 22.6 / 14.9 / 9.9 |
| | | | after | 2.46 / 0.40 / 0.17 | 0 / 0 / 0 | 1.35 / 0.17 / 0.04 | 1.37 / 0.40 / 0.41 | 22.6 / 14.9 / 9.9 |
| grenade | sand | frag | before | 2.37 / 2.36 / 2.38 | 31 / 12 / 7 | 1.74 / 1.13 / 0.57 | 7.73 / 5.05 / 2.56 | 12.6 / 11.8 / 11.9 |
| | | | after | 0.32 / 0.50 / 1.00 | 1 / 1 / 2 | 0.23 / 0.24 / 0.24 | 1.04 / 1.07 / 1.07 | 12.6 / 11.8 / 11.9 |
| grenade | sand | pushed | before | 0.00 / 0.00 / 0.00 | 0 / 0 / 0 | 0.00 / 0.00 / 0.00 | 0.11 / 0.02 / 0.01 | 12.6 / 11.8 / 11.9 |
| | | | after | 0.00 / 0.00 / 0.00 | 0 / 0 / 0 | 0.00 / 0.00 / 0.00 | 0.11 / 0.02 / 0.01 | 12.6 / 11.8 / 11.9 |
| grenade | soil | frag | before | 2.88 / 2.88 / 2.90 | 37 / 15 / 8 | 2.11 / 1.34 / 0.70 | 9.39 / 6.00 / 3.16 | 12.6 / 12.5 / 11.8 |
| | | | after | 0.32 / 0.50 / 1.00 | 1 / 1 / 2 | 0.23 / 0.23 / 0.24 | 1.04 / 1.05 / 1.08 | 12.6 / 12.5 / 11.8 |
| grenade | soil | pushed | before | 0.00 / 0.01 / 0.00 | 0 / 0 / 0 | 0.00 / 0.00 / 0.00 | 0.13 / 0.13 / 0.01 | 12.6 / 12.5 / 11.8 |
| | | | after | 0.00 / 0.01 / 0.00 | 0 / 0 / 0 | 0.00 / 0.00 / 0.00 | 0.13 / 0.13 / 0.01 | 12.6 / 12.5 / 11.8 |
| grenade | packed soil | frag | before | 1.99 / 1.94 / 1.96 | 55 / 24 / 6 | 4.44 / 2.73 / 1.38 | 19.68 / 12.62 / 6.60 | 1.4 / 1.4 / 1.4 |
| | | | after | 1.99 / 1.94 / 1.96 | 55 / 24 / 6 | 4.44 / 2.73 / 1.38 | 19.68 / 12.62 / 6.60 | 1.4 / 1.4 / 1.4 |
| grenade | packed soil | placed | before | 4.92 / 3.98 / 4.38 | 84 / 32 / 9 | 10.95 / 5.59 / 3.08 | 12.58 / 7.07 / 4.10 | 1.4 / 1.4 / 1.4 |
| | | | after | 4.92 / 3.98 / 4.38 | 84 / 32 / 9 | 10.95 / 5.59 / 3.08 | 12.58 / 7.07 / 4.10 | 1.4 / 1.4 / 1.4 |
| grenade | concrete | frag | before | 2.28 / 2.22 / 2.29 | 87 / 33 / 8 | 5.90 / 3.64 / 1.88 | 27.61 / 16.93 / 8.56 | 1.0 / 1.0 / 1.0 |
| | | | after | 2.28 / 2.22 / 2.29 | 87 / 33 / 8 | 5.90 / 3.64 / 1.88 | 27.61 / 16.93 / 8.56 | 1.0 / 1.0 / 1.0 |
| grenade | concrete | spark | before | 11.04 / 8.41 / 9.02 | 86 / 46 / 12 | 28.62 / 13.80 / 7.39 | 28.62 / 21.57 / 11.07 | 1.0 / 1.0 / 1.0 |
| | | | after | 8.59 / 6.51 / 6.96 | 69 / 38 / 10 | 22.27 / 10.68 / 5.71 | 22.27 / 16.78 / 8.56 | 1.0 / 1.0 / 1.0 |
| grenade | concrete | placed | before | - / 4.65 / - | - / 29 / - | - / 7.62 / - | - / 8.25 / - | - / 1.0 / - |
| | | | after | - / 4.65 / - | - / 29 / - | - / 7.62 / - | - / 8.25 / - | - / 1.0 / - |
| grenade | steel | spark | before | 10.96 / 8.63 / 9.02 | 261 / 89 / 23 | inf / inf / inf | inf / inf / inf | 0.0 / 0.0 / 0.0 |
| | | | after | 8.56 / 6.70 / 6.96 | 199 / 67 / 16 | inf / inf / inf | inf / inf / inf | 0.0 / 0.0 / 0.0 |
| grenade | water | frag | before | 0.75 / 0.75 / 0.75 | 9 / 4 / 1 | 0.67 / 0.42 / 0.21 | 3.02 / 1.91 / 0.96 | 8.6 / 8.6 / 8.6 |
| | | | after | 0.35 / 0.55 / 1.09 | 2 / 2 / 2 | 0.31 / 0.31 / 0.31 | 1.38 / 1.38 / 1.38 | 8.6 / 8.6 / 8.6 |
| grenade | water | pushed | before | 0.51 / 0.80 / 1.49 | 2 / 2 / 1 | 0.46 / 0.45 / 0.42 | 2.22 / 1.41 / 0.70 | 8.6 / 8.6 / 8.6 |
| | | | after | 0.41 / 0.64 / 1.23 | 0 / 0 / 0 | 0.36 / 0.36 / 0.35 | 0.45 / 0.45 / 0.45 | 8.6 / 8.6 / 8.6 |
| launcher | sand | frag | before | 2.35 / 2.35 / 2.34 | 48 / 12 / 7 | 1.75 / 1.12 / 0.58 | 8.07 / 5.00 / 2.61 | 12.3 / 12.1 / 11.1 |
| | | | after | 0.32 / 0.50 / 1.00 | 1 / 1 / 2 | 0.24 / 0.24 / 0.25 | 1.07 / 1.06 / 1.12 | 12.3 / 12.1 / 11.1 |
| launcher | sand | kicked | before | 14.40 / 13.65 / 14.78 | 129 / 0 / 13 | 10.72 / 6.48 / 3.65 | 10.72 / 7.01 / 3.65 | 12.3 / 12.1 / 11.1 |
| | | | after | 3.96 / 1.30 / 2.83 | 10 / 0 / 0 | 2.94 / 0.62 / 0.70 | 3.02 / 0.67 / 0.70 | 12.3 / 12.1 / 11.1 |
| launcher | sand | pushed | before | 0.00 / 0.00 / 0.00 | 0 / 0 / 0 | 0.00 / 0.00 / 0.00 | 0.02 / 0.00 / 0.00 | 12.3 / 12.1 / 11.1 |
| | | | after | 0.00 / 0.00 / 0.00 | 0 / 0 / 0 | 0.00 / 0.00 / 0.00 | 0.02 / 0.00 / 0.00 | 12.3 / 12.1 / 11.1 |
| launcher | soil | frag | before | 2.89 / 2.86 / 2.92 | 52 / 15 / 8 | 2.16 / 1.36 / 0.72 | 9.66 / 6.08 / 3.26 | 12.3 / 12.1 / 11.1 |
| | | | after | 0.32 / 0.50 / 1.00 | 1 / 1 / 2 | 0.24 / 0.24 / 0.25 | 1.04 / 1.06 / 1.08 | 12.3 / 12.1 / 11.1 |
| launcher | soil | kicked | before | 14.40 / 13.65 / 13.26 | 508 / 0 / 7 | 10.72 / 6.48 / 3.28 | 10.72 / 7.01 / 3.68 | 12.3 / 12.1 / 11.1 |
| | | | after | 3.74 / 1.30 / 2.54 | 33 / 0 / 0 | 2.79 / 0.62 / 0.63 | 2.87 / 0.67 / 0.70 | 12.3 / 12.1 / 11.1 |
| launcher | soil | pushed | before | 0.00 / 0.00 / 0.00 | 0 / 0 / 0 | 0.00 / 0.00 / 0.00 | 0.03 / 0.00 / 0.00 | 12.3 / 12.1 / 11.1 |
| | | | after | 0.00 / 0.00 / 0.00 | 0 / 0 / 0 | 0.00 / 0.00 / 0.00 | 0.03 / 0.00 / 0.00 | 12.3 / 12.1 / 11.1 |
| launcher | packed soil | frag | before | 1.99 / 2.05 / 1.94 | 55 / 23 / 6 | 4.43 / 3.38 / 1.60 | 19.16 / 14.75 / 7.37 | 1.4 / 1.0 / 1.0 |
| | | | after | 1.99 / 2.05 / 1.94 | 55 / 23 / 6 | 4.43 / 3.38 / 1.60 | 19.16 / 14.75 / 7.37 | 1.4 / 1.0 / 1.0 |
| launcher | packed soil | placed | before | 4.56 / - / - | 82 / - / - | 10.17 / - / - | 13.17 / - / - | 1.4 / - / - |
| | | | after | 4.56 / - / - | 82 / - / - | 10.17 / - / - | 13.17 / - / - | 1.4 / - / - |
| launcher | concrete | frag | before | 2.28 / 2.79 / 2.25 | 83 / 47 / 8 | 5.94 / 19.03 / 7.68 | 26.08 / 84.68 / 35.54 | 1.0 / 0.1 / 0.1 |
| | | | after | 2.28 / 2.79 / 2.25 | 83 / 47 / 8 | 5.94 / 19.03 / 7.68 | 26.08 / 84.68 / 35.54 | 1.0 / 0.1 / 0.1 |
| launcher | concrete | spark | before | 13.47 / - / 11.37 | 128 / - / 11 | 35.08 / - / 38.85 | 35.08 / - / 38.85 | 1.0 / - / 0.1 |
| | | | after | 10.25 / - / 8.85 | 104 / - / 9 | 26.69 / - / 30.22 | 26.69 / - / 30.22 | 1.0 / - / 0.1 |
| launcher | steel | spark | before | 9.32 / - / 10.20 | 237 / - / 23 | inf / - / inf | inf / - / inf | 0.0 / - / 0.0 |
| | | | after | 7.15 / - / 7.59 | 173 / - / 17 | inf / - / inf | inf / - / inf | 0.0 / - / 0.0 |
| launcher | water | frag | before | 0.75 / 0.75 / 0.75 | 14 / 4 / 1 | 0.32 / 0.42 / 0.21 | 1.45 / 1.91 / 0.96 | 37.4 / 8.6 / 8.6 |
| | | | after | 0.30 / 0.55 / 1.09 | 2 / 2 / 2 | 0.13 / 0.31 / 0.31 | 0.59 / 1.38 / 1.38 | 37.4 / 8.6 / 8.6 |
| launcher | water | kicked | before | 6.24 / 11.01 / 11.01 | 131 / 157 / 39 | 2.66 / 6.19 / 3.10 | 2.66 / 6.19 / 3.10 | 37.4 / 8.6 / 8.6 |
| | | | after | 6.24 / 3.21 / 6.42 | 131 / 13 / 13 | 2.66 / 1.80 / 1.80 | 2.66 / 1.80 / 1.80 | 37.4 / 8.6 / 8.6 |
| launcher | water | pushed | before | 1.39 / 0.01 / 0.01 | 13 / 0 / 0 | 0.59 / 0.00 / 0.00 | 1.07 / 0.18 / 0.14 | 37.4 / 8.6 / 8.6 |
| | | | after | 0.46 / 0.01 / 0.01 | 0 / 0 / 0 | 0.20 / 0.00 / 0.00 | 0.28 / 0.18 / 0.14 | 37.4 / 8.6 / 8.6 |
| rpg | sand | frag | before | 2.36 / 2.40 / 2.34 | 31 / 33 / 8 | 1.42 / 1.24 / 0.59 | 6.38 / 5.61 / 2.76 | 18.6 / 10.2 / 10.5 |
| | | | after | 0.32 / 0.50 / 1.00 | 1 / 4 / 3 | 0.19 / 0.26 / 0.25 | 0.86 / 1.18 / 1.16 | 18.5 / 10.2 / 10.5 |
| rpg | sand | kicked | before | 14.40 / 15.00 / 15.00 | 675 / 0 / 71 | 8.70 / 7.73 / 3.81 | 8.70 / 7.73 / 3.81 | 18.6 / 10.2 / 10.5 |
| | | | after | 5.52 / 2.87 / 4.97 | 99 / 0 / 8 | 3.34 / 1.48 / 1.26 | 3.34 / 1.48 / 1.46 | 18.5 / 10.2 / 10.5 |
| rpg | sand | pushed | before | 0.41 / 0.02 / 0.02 | 0 / 0 / 0 | 0.25 / 0.01 / 0.01 | 1.00 / 0.03 / 0.02 | 18.6 / 10.2 / 10.5 |
| | | | after | 0.41 / 0.02 / 0.02 | 0 / 0 / 0 | 0.25 / 0.01 / 0.01 | 1.01 / 0.03 / 0.02 | 18.5 / 10.2 / 10.5 |
| rpg | soil | frag | before | 2.92 / 2.87 / 2.82 | 39 / 35 / 8 | 1.82 / 1.48 / 0.72 | 8.08 / 6.91 / 3.35 | 17.5 / 10.3 / 10.5 |
| | | | after | 0.32 / 0.50 / 1.00 | 1 / 4 / 3 | 0.20 / 0.26 / 0.26 | 0.85 / 1.17 / 1.17 | 17.5 / 10.3 / 10.5 |
| rpg | soil | kicked | before | 14.40 / 15.00 / 15.00 | 678 / 0 / 74 | 8.97 / 7.72 / 3.82 | 8.97 / 7.72 / 3.82 | 17.5 / 10.3 / 10.5 |
| | | | after | 5.37 / 2.87 / 4.97 | 94 / 0 / 8 | 3.34 / 1.48 / 1.27 | 3.34 / 1.48 / 1.27 | 17.5 / 10.3 / 10.5 |
| rpg | soil | pushed | before | 0.53 / 0.03 / 0.03 | 0 / 0 / 0 | 0.33 / 0.01 / 0.01 | 1.17 / 0.03 / 0.02 | 17.5 / 10.3 / 10.5 |
| | | | after | 0.53 / 0.03 / 0.03 | 0 / 0 / 0 | 0.33 / 0.01 / 0.01 | 1.17 / 0.03 / 0.02 | 17.5 / 10.3 / 10.5 |
| rpg | packed soil | frag | before | 1.93 / 1.96 / 1.96 | 47 / 24 / 6 | 1.14 / 2.04 / 1.02 | 5.28 / 9.82 / 4.75 | 19.5 / 2.5 / 2.5 |
| | | | after | 1.93 / 1.96 / 1.96 | 47 / 24 / 6 | 1.14 / 2.04 / 1.02 | 5.28 / 9.82 / 4.75 | 19.5 / 2.5 / 2.5 |
| rpg | packed soil | placed | before | 14.40 / 15.00 / 15.00 | 223 / 0 / 0 | 8.50 / 15.64 / 7.82 | 8.50 / 15.64 / 7.82 | 19.5 / 2.5 / 2.5 |
| | | | after | 14.40 / 15.00 / 15.00 | 223 / 0 / 0 | 8.50 / 15.64 / 7.82 | 8.50 / 15.64 / 7.82 | 19.5 / 2.5 / 2.5 |
| rpg | concrete | frag | before | 2.25 / 2.28 / 2.22 | 76 / 34 / 8 | 1.96 / 3.76 / 1.83 | 9.24 / 16.82 / 8.36 | 9.0 / 1.0 / 1.0 |
| | | | after | 2.25 / 2.28 / 2.22 | 76 / 34 / 8 | 1.96 / 3.76 / 1.83 | 9.24 / 16.82 / 8.36 | 9.0 / 1.0 / 1.0 |
| rpg | concrete | placed | before | 14.40 / - / - | 152 / - / - | 12.51 / - / - | 12.51 / - / - | 9.0 / - / - |
| | | | after | 14.40 / - / - | 152 / - / - | 12.51 / - / - | 12.51 / - / - | 9.0 / - / - |
| rpg | concrete | spark | before | 8.54 / 13.02 / 10.00 | 101 / 49 / 12 | 7.42 / 21.47 / 8.24 | 11.54 / 21.47 / 10.59 | 9.0 / 1.0 / 1.0 |
| | | | after | 7.60 / 11.58 / 8.89 | 91 / 44 / 11 | 6.60 / 19.08 / 7.33 | 10.26 / 19.08 / 9.42 | 9.0 / 1.0 / 1.0 |
| rpg | steel | spark | before | 8.73 / 5.82 / 9.49 | 234 / 10 / 20 | inf / inf / inf | inf / inf / inf | 0.0 / 0.0 / 0.0 |
| | | | after | 7.41 / 5.13 / 8.06 | 190 / 7 / 17 | inf / inf / inf | inf / inf / inf | 0.0 / 0.0 / 0.0 |
| rpg | water | pushed | before | 2.50 / 0.15 / 0.33 | 20 / 0 / 0 | 2.22 / 0.09 / 0.09 | 2.22 / 0.18 / 0.19 | 8.6 / 8.6 / 8.6 |
| | | | after | 1.02 / 0.15 / 0.33 | 0 / 0 / 0 | 0.91 / 0.09 / 0.09 | 2.22 / 0.18 / 0.19 | 8.6 / 8.6 / 8.6 |
| micromissile | sand | kicked | before | 14.40 / 15.00 / 15.00 | 264 / 0 / 0 | 9.50 / 24.73 / 12.37 | 9.50 / 24.73 / 12.37 | 15.6 / 1.0 / 1.0 |
| | | | after | 4.54 / 2.03 / 4.06 | 27 / 0 / 0 | 2.99 / 3.34 / 3.34 | 3.38 / 3.34 / 3.34 | 15.6 / 1.0 / 1.0 |
| micromissile | sand | pushed | before | 0.00 / - / - | 0 / - / - | 0.00 / - / - | 0.00 / - / - | 15.6 / - / - |
| | | | after | 0.00 / - / - | 0 / - / - | 0.00 / - / - | 0.00 / - / - | 15.6 / - / - |
| micromissile | soil | kicked | before | 14.40 / 15.00 / 15.00 | 231 / 0 / 0 | 9.28 / 24.73 / 12.37 | 9.28 / 24.73 / 12.37 | 16.4 / 1.0 / 1.0 |
| | | | after | 4.45 / 2.03 / 4.06 | 23 / 0 / 0 | 2.86 / 3.34 / 3.34 | 3.36 / 3.34 / 3.34 | 16.4 / 1.0 / 1.0 |
| micromissile | soil | pushed | before | 0.00 / - / - | 0 / - / - | 0.00 / - / - | 0.00 / - / - | 16.4 / - / - |
| | | | after | 0.00 / - / - | 0 / - / - | 0.00 / - / - | 0.00 / - / - | 16.4 / - / - |
| micromissile | packed soil | placed | before | 14.40 / 15.00 / 15.00 | 0 / 0 / 0 | 9.77 / 24.73 / 12.37 | 9.77 / 24.73 / 12.37 | 14.8 / 1.0 / 1.0 |
| | | | after | 14.40 / 15.00 / 15.00 | 0 / 0 / 0 | 9.77 / 24.73 / 12.37 | 9.77 / 24.73 / 12.37 | 14.8 / 1.0 / 1.0 |
| micromissile | concrete | placed | before | 14.40 / - / - | 0 / - / - | 13.17 / - / - | 13.17 / - / - | 8.1 / - / - |
| | | | after | 14.40 / - / - | 0 / - / - | 13.17 / - / - | 13.17 / - / - | 8.1 / - / - |
| micromissile | water | pushed | before | 0.26 / 0.01 / 0.02 | 0 / 0 / 0 | 0.23 / 0.01 / 0.01 | 0.43 / 0.01 / 0.01 | 8.6 / 8.6 / 8.6 |
| | | | after | 0.26 / 0.01 / 0.02 | 0 / 0 / 0 | 0.23 / 0.01 / 0.01 | 0.36 / 0.01 / 0.01 | 8.6 / 8.6 / 8.6 |
| micromissile | water | kicked | before | - / 9.10 / 9.10 | - / 110 / 27 | - / 5.12 / 2.56 | - / 5.12 / 2.56 | - / 8.6 / 8.6 |
| | | | after | - / 3.79 / 7.59 | - / 19 / 19 | - / 2.13 / 2.13 | - / 2.55 / 2.13 | - / 8.6 / 8.6 |
| charge | sand | kicked | before | 14.40 / 15.00 / 15.00 | 0 / 0 / 0 | 11.58 / 7.63 / 3.82 | 11.58 / 7.63 / 3.82 | 10.5 / 10.5 / 10.5 |
| | | | after | 4.16 / 6.57 / 13.15 | 0 / 0 / 0 | 3.34 / 3.34 / 3.34 | 3.34 / 3.34 / 3.34 | 10.5 / 10.5 / 10.5 |
| charge | soil | kicked | before | 14.40 / 15.00 / 15.00 | 0 / 0 / 0 | 11.87 / 7.82 / 3.91 | 11.87 / 7.82 / 3.91 | 10.0 / 10.0 / 10.0 |
| | | | after | 4.06 / 6.42 / 12.83 | 0 / 0 / 0 | 3.34 / 3.34 / 3.34 | 3.34 / 3.34 / 3.34 | 10.0 / 10.0 / 10.0 |
| charge | packed soil | placed | before | 14.40 / 15.00 / 15.00 | 0 / 0 / 0 | 11.87 / 7.82 / 3.91 | 11.87 / 7.82 / 3.91 | 10.0 / 10.0 / 10.0 |
| | | | after | 14.40 / 15.00 / 15.00 | 0 / 0 / 0 | 11.87 / 7.82 / 3.91 | 11.87 / 7.82 / 3.91 | 10.0 / 10.0 / 10.0 |
| charge | concrete | placed | before | 14.40 / 15.00 / 15.00 | 0 / 0 / 0 | 16.01 / 10.55 / 5.27 | 16.01 / 10.55 / 5.27 | 5.5 / 5.5 / 5.5 |
| | | | after | 14.40 / 15.00 / 15.00 | 0 / 0 / 0 | 16.01 / 10.55 / 5.27 | 16.01 / 10.55 / 5.27 | 5.5 / 5.5 / 5.5 |
| charge | water | kicked | before | 6.12 / 6.12 / 6.12 | 0 / 0 / 0 | 2.62 / 1.66 / 0.83 | 2.62 / 1.66 / 0.83 | 37.0 / 37.0 / 37.0 |
| | | | after | 6.12 / 6.12 / 6.12 | 0 / 0 / 0 | 2.62 / 1.66 / 0.83 | 2.62 / 1.66 / 0.83 | 37.0 / 37.0 / 37.0 |
| laser | packed soil | placed | before | 3.00 / 3.00 / - | 23 / 9 / - | nan / nan / - | nan / nan / - | nan / nan / - |
| | | | after | 3.00 / 3.00 / - | 23 / 9 / - | nan / nan / - | nan / nan / - | nan / nan / - |
| laser | concrete | placed | before | 3.00 / 3.00 / - | 23 / 9 / - | nan / nan / - | nan / nan / - | nan / nan / - |
| | | | after | 3.00 / 3.00 / - | 23 / 9 / - | nan / nan / - | nan / nan / - | nan / nan / - |
