# Draft: one mixture model for any liquid in any porous row (pixel-game-4#193)

Status: draft, 6 Nov 2026, branch `wetting` at 659f371. Not built. Extends `docs/adr/draft-pore-water.md` (stages
0-7; stage 5 "one fluid a grain" is replaced by this). Values marked "(check)" are from memory and need the source
opened before they go in `materials.toml`.

## Context

Robin, 5 Nov (#193 voice notes): oil should seep into sand and soil, water into snow, water poured on oily sand
should soak in, mercury should not wet; one approach across every material, never a sand special case. A coloured
liquid through snow leaves some of itself behind and tints it (orange juice, orange snow).

What the code does at 659f371:

- Pore water is per grain particle, not per cell: units in the low 24 bits of `State.w`, the top byte the pore fluid,
  hard-wired to 1 = water (`pore.wgsl` `WATER`, `pore.rs` `WATER_BYTE`, `pour.wgsl` writes `0x01000000u | u`,
  `view.wgsl` `wetted` tests the byte against 1).
- `pore.rs` `rows` finds `table.id("water")` and builds one row per pore grain with water's numbers baked in:
  Ks = k rho_w g / mu_w, field capacity from Ks, rho_w / rho_ref.
- The shader reads porosity, residual, n_vg, suction psi_f and Ks. It never reads alpha (row word 3): the retention
  curve's scale enters only through psi_f (Green-Ampt) and field capacity comes from Twarakavi et al. 2009, which takes
  n_vg and Ks, not alpha.
- Stage 0 slip (`g2p.wgsl` `slip`) is already liquid-general: Darcy speed k g rho / mu from each liquid's own
  `fluidity` (`friction.rs`), so oil, honey and mercury already drain through grain cells at their own speed.
- The #194 "grains in liquid fill at once" rule and the front stop (front slower than a pixel in 2 s) use the row's
  numbers only; neither knows which liquid it is.
- `State.s` (salt units) is read only on solvents (`heat.wgsl`, `m.solute != 0`) and as a refusal in `pore.wgsl`
  `role` for liquids; on a pore grain it is free.

## The proposal on the ticket, tested against the code

| claim | verdict |
|---|---|
| Rate from k rho g / mu (Darcy) | Holds, and is already built: stage 0 slip and `pore.rs` Ks use it. Only the choice of liquid is hard-wired. |
| Suction and held fraction scaled by sigma cos theta (Leverett) | Half holds. Suction psi_f scales by sigma cos theta / rho relative to water (same pore geometry, so Leverett's sqrt(k/n) cancels). The held fraction does not: field capacity under unit-gradient drainage is where K(theta) becomes negligible, which depends on n_vg, theta_r and the liquid's Ks (viscosity and density), not on surface tension. The code already computes it that way. |
| theta over 90 degrees stays out | Holds only below an entry head. Scaling water's air-entry head 1/alpha by Leverett gives mercury's entry into sand at about 2.6 cm of mercury (6.9 cm x (485 x 0.766 / 72.8) x (1000 / 13534)); soil 5 cm, loam 10.5 cm. A mercury pool two pixels deep would start to enter sand in life (mercury spills do migrate down through soils). Stage 1 keeps the wall; stage M5 is the entry head, for Robin to choose. |
| The wetting liquid displaces the other | Holds, and needs no pair number. With one angle per liquid against air on mineral, Young's equation gives each liquid's adhesion tension A = sigma cos theta = gamma_SA - gamma_SL, and the liquid with the larger A wets in preference (the adhesion-tension ranking, Bartell and Osterhof 1927, check). Water 72.8 mN/m against diesel 26: water displaces oil, as water-wet sand does. Crude oil ageing sand oil-wet (asphaltenes) is not modelled. |
| Oil trapped at residual | Holds without a new grain number: oil drained in sand stops at its own field capacity, theta 0.075 (17 % of pores), inside Mercer and Cohen 1990's 10-20 % for oil in the vadose zone (check). Snap-off trapping under water (15-50 % of pores in the saturated zone, same source) is higher and not modelled. |
| Staining from the held liquid keeping its identity | Holds if a grain's slot carries its fluid id and the draw reads it. Miscible liquids (juice then water) are kept apart, so a stain never rinses; flagged below. |
| (not on the ticket) the instant fill is liquid-blind | A pixel of sand dropped in honey would fill at once today if honey were a pore fluid; Green-Ampt from the parcel's faces says 8.5 hours. The fill has to become a per-pair test, below. |

## Decision (proposed)

Every number is a property of one row. The grain row keeps what it has (porosity, theta_r, alpha, n_vg, psi_f, k),
all measured with water, so water is the reference liquid by the data's units, named once
(`pore_reference = "water"` in `settings.toml`), not a branch in the code. The liquid row gains two numbers:
`surface_tension_n_m` and `contact_angle_deg` (against air, on silicate). A liquid with both and an angle under 90
degrees is a pore fluid; a liquid without them never enters pores. Every (grain, liquid) pair's working numbers are
derived on load into a table the shader reads; nothing about a pair is written by hand.

### Per pair, derived (pore.rs, at load)

With A_L = sigma_L cos theta_L and r = A_L / A_ref x rho_ref / rho_L (r is exactly 1.0 for the reference: x / x is
1 in IEEE f32, and the derivation multiplies by r only after computing water's expression as today):

| number | formula | water in sand | diesel in sand |
|---|---|---|---|
| Ks | k rho_L g / mu_L (as now) | 8.24e-5 m/s | 2.28e-5 m/s |
| psi_f | psi_f,row x r | 4.95 cm | 2.13 cm |
| alpha | alpha_row / r (kept for stage 4 cohesion and M5) | 14.5 /m | 33.7 /m |
| field capacity | Twarakavi with Ks_L (as now) | 0.067 | 0.075 |
| rho_L / rho_ref | as now | 1.0 | 0.83 |
| fills at once | t_fill <= T_once | yes (3.0 s) | yes (24.9 s) |
| rank | A_L, for slot order and displacement | 72.8 | 26 |

t_fill is Green-Ampt sorption from a parcel's faces to its middle, suction-dominated:
t_fill = (n s / 2)^2 / (2 Ks psi_f n), s the pixel (1.5 cm). Today every water pair fills at once; for that to stay
true T_once must be at least loam's 47.8 s. Proposed T_once = 120 s (a game choice in the spirit of Robin's "no soaking
that takes an hour"). A pair over it neither fills at once nor soaks under a pond: its Green-Ampt front is already
past the 1 px / 2 s stop before it starts, so the slow liquid sits on the grains, as honey on sand does.

| t_fill (s) | sand | soil | loam |
|---|---|---|---|
| water | 3.0 | 8.5 | 47.8 |
| brine | 3.5 | 10.2 | 56.8 |
| diesel (`oil`) | 24.9 | 71.7 | 402 |
| crude | 3720 | (hours) | (hours) |
| honey | 30800 | (days) | (days) |

So at T_once 120 s: water and brine everywhere, diesel into sand and soil, not loam; crude and honey nowhere.

### What a grain particle stores

| word | contents | when |
|---|---|---|
| `State.w` | slot 1: fluid slot id (8 bits) and units (24 bits), as today | M1 |
| `State.s` | slot 2: the same layout, for a second liquid | M3 |
| `Part.d` | dry base + u1 / U rho_1 / rho_ref + u2 / U rho_2 / rho_ref (the second term only when slot 2 is set) | M1, M3 |

Fluid slot ids run 1..F with the reference first, so `0x01` stays water and every word written today means the
same. Invariants: u1 + u2 <= floor(n U); when both are set, slot 1's rank is the larger; a grain holds at most two
liquids, a third is refused by that grain (the cell's other grains may take it).

### Two liquids in one grain

Allowed, two at most, because Robin's cases need exactly two (water into oily sand, juice then water in snow) and
`State.s` holds the second for nothing. Rules, in rank order:

1. Absorption of liquid L into a grain: into the slot already holding L, else a free slot (re-sorted so slot 1 is
   the more wetting). Room is the air left, cap - u1 - u2, whichever liquids hold the rest.
2. Drainage: each slot drains at its own Mualem K_L(theta_L) down to its own field capacity. The two are independent
   (no three-phase relative permeability, Parker and Lenhard 1987); good enough at a pixel in minutes.
3. Displacement (needs release, M4): a liquid of higher rank into a grain with no air left pushes the lower-rank
   liquid down to that liquid's field capacity, its trapped part; the excess leaves as particles at the grain's top.
4. Equal rank never displaces (juice and water: the stain stays).

### The pass

One pass of the four kernels per pore fluid present, in rank order, each with its own header row (the fluid's slot
id, already reserved as header word 2) and its own column credit. In pass L: `role` takes liquid particles of L
(still refusing ones boiled or salted, as now); grains count in G as today; ROOM counts grains that can take L;
HELD and SUR are L's units; `row(id, w)` reads the pair row (grain id, L). Budgets are per pass, so each liquid's
balance is exact on its own: count_L x U + held units of L + lost_L is constant for every L. With water the only
fluid there is one pass on the same arithmetic.

The stop rule generalises by reading the pair's Ks, psi_f and porosity. Its dtheta stays the porosity (the dry-bed
assumption today) so water is unchanged; a damp bed or one holding another liquid should use its room instead
(open question 7). The pond head counts only L's particles, so oil floating on a water pond adds nothing to the
water's head (open question 8).

### Water gives today's results exactly

- Pair rows for (grain, water) are computed by today's expressions, then multiplied by r = 1.0; a unit test asserts
  them bit-equal to 659f371's `rows` output for sand, soil and loam.
- A world with only water dispatches one pass with fluid slot 1; slot 2 stays 0, so ROOM, d and every budget are
  the same integers.
- `column` is deterministic given the gathered sums (integer atomic adds and maxes), while `apply`'s claims depend on
  thread order (the sandsink reruns already vary). So the parity check compares the cells buffer after `column`,
  old shader against new, on recorded states from darcy, sandsink, sandstream and pondfront, byte for byte.
- The tint below rounds down to 1/32 steps; water's weight is 0.006, so its pixels are unchanged and
  `crates/render/tests/wet.rs` and `gpu_picture.rs` keep their expected values.

### What the viewer shows

- Darkening by the total held theta (u1 + u2), Lekner and Dorf's half at saturation, as now for every liquid.
- A stain per slot toward the liquid's `deep_rgb`, weight 1 - exp(-absorption_per_m x theta_L x s), rounded down to
  1/32: crude 0.15 (4/32), honey 0.11 (3/32), diesel and water 0. One function in jp_render, its WGSL twin, the
  parity test reading both. Whether s is the right optical path is a game choice (open question 4).
- `take_pore` JSON per grain becomes `[x, y, S1, fluid1, S2, fluid2]` read from the state words (not back from d,
  which cannot tell two liquids apart); `holds_water` becomes `holds(material, liquid)`, so the wetness bar names the
  liquid it fills with.

### GPU memory

| what | today | proposed |
|---|---|---|
| per grain particle | `State` 16 B, always allocated | no new bytes (`State.s` reused) |
| per cell, pore scratch | NW 10 words, 40 B | 40 B through M3; 44 B from M4 (a displaceable-units word) |
| per column | 4 B credit | 4 B per pore fluid |
| table | 40 rows x 48 B | 40 x F x 48 B (F = 6: 11.5 KB) |
| time | one pass, not visible in frame cost | one pass per pore fluid present (four dispatches each) |

For a 1024 x 576 px world (512 x 288 cells): 5.9 MB of scratch today, 6.5 MB from M4, shared by every fluid's pass.

### Liquid numbers

| row | sigma (N/m) | theta (deg) | A (mN/m) | rho / mu (exist) | source |
|---|---|---|---|---|---|
| water | 0.0728 | 0 | 72.8 | 1000 / 0.001 | sigma at 20 C, CRC Handbook (IAPWS 72.74 mN/m); clean quartz is wetted, 0-20 deg measured by cleanliness, 0 taken as the reference |
| brine | 0.0735 | 0 | 73.5 | 1100 / 0.0012 | sea water at 20 C about 73.5 mN/m (Nayar et al. 2014, check) |
| oil (diesel) | 0.026 | 0 | 26 | 830 / 0.003 | kerosene and diesel 23-30 mN/m (check); light oils spread on clean silica in air |
| crude | 0.029 | 0 | 29 | 900 / 0.5 | crude oils 24-32 mN/m in air (check) |
| honey | 0.055 | 20 | 52 | 1420 / 7.4 | unchecked: no measured value found (a 2025 PMTF paper, DOI 10.15372/PMTF202415497, measured honey; not read) |
| mercury | 0.485 | 140 | -372 | 13534 / 0.0015 | sigma at 20 C, CRC Handbook; 140 deg is the angle mercury porosimetry assumes (ISO 15901-1; 130-150 measured) |
| galinstan | 0.534 or 0.718 | over 90, clean | - | 6440 / 0.0024 | Liu, Sen and Kim 2012 (0.534, check) against the Geratherm sheet (0.718); its oxide skin sticks to glass and most solids, so "does not wet" is true only oxide-free. Left without numbers |
| molten glass | about 0.3 | small | - | 2350 / 2000 | soda-lime melt 0.3 N/m (Scholze, Glass, check). t_fill is years at 2000 Pa s and absorbing it would need heat handed over (a gap below). Left without numbers |

Rows left without the two numbers (lava, tar, oobleck, baked beans, liquid nitrogen, bromine, clerici solution) stay
out of pores until someone gives them numbers; the contract, not a list, decides. Liquid nitrogen and bromine would
need held liquid to boil first.

### Snow as a porous row

Snow (300 kg/m3 settled, ice 917) gets a `pore` row from Yamaguchi et al. 2012 (Annals of Glaciology 53(61),
doi 10.3189/2012AoG61A001, eqs 6 and 7, read): alpha = 4.4e6 (rho/d)^-0.98, n = 1 + 2.7e-3 (rho/d)^0.61, theta_r 0.02,
theta_s 10 % under the porosity. With d = 1 mm (rounded grains 0.5-1 mm, a game choice) and rho/d in kg/m3 over m (the
units as SNOWPACK uses them, check): porosity 1 - 300/917 = 0.67, theta_s 0.61, alpha 18.9 /m, n 6.9. psi_f from the
van Genuchten numbers by Morel-Seytoux et al. 1996's effective capillary drive, 0.82 / alpha = 4.4 cm (formula from
memory, check). Water's Ks in snow at the row's k 2e-9 m2 is 2e-2 m/s, so it fills at once and drains to near theta_r
within seconds; juice through snow leaves theta 0.02 of itself. Yamaguchi's samples ran 360-630 kg/m3, so 300 is just
outside; the row's k is unchecked (Calonne et al. 2012's fit gives about 1.5e-8 m2 for 0.5 mm radius at 300 kg/m3).

## Stages, each with its check

| stage | what | check |
|---|---|---|
| M0 | `surface_tension_n_m`, `contact_angle_deg` on the contract (ranges 0-1 N/m, 0-180 deg); the numbers above on water, brine, oil, crude, honey, mercury; `pore_reference`; pair rows built in `pore.rs` but the shader still runs water only | unit test: water pair rows bit-equal to 659f371's; gate green; darcy, sandsink, sandstream, pondfront numbers as in docs/plans/wetting.md |
| M1 | any pore fluid, one per grain: fluid slot ids, one pass per fluid, `role`/ROOM/HELD per pass, fills-at-once per pair, `pour.wgsl` and `wet_spawn` take the fluid, density from the slot's liquid, darkening for any fluid byte | `column` parity byte for byte on recorded water states; mass exact per fluid every tick; `pondfront -- oil` against Green-Ampt with diesel's Ks and psi_f; a mercury pond on sand holds 0 units every tick; pk-oil-sand holds at least diesel's field capacity in the heap after 20 s |
| M2 | snow `pore` row; stain tint per fluid; an orange juice liquid row (water's numbers, its colour and absorption) | water on snow fills at once and drains to theta_r + a little within 10 s; juice through a snow bed leaves every grain it passed at S >= 0.02/0.61 and drawn orange; water's pixels unchanged (render parity tests) |
| M3 | second slot in `State.s`: two liquids per grain by rank, no displacement | water on sand drained of diesel (oil at fc) soaks in to the same depth as on dry sand less the oil's room; diesel units constant to the unit; juice then water in snow keeps the juice units |
| M4 | release (draft stage 3, with #158's spawn path) carrying fluid identity; displacement by rank; a grain changing form (snow melting) releases its held liquid instead of tallying it lost | water onto diesel-saturated sand: oil above fc released within 10 s and floating; per-fluid mass exact; `LOST` stays 0 when snow melts |
| M5 (optional) | entry head for theta over 90: a non-wetting pond deeper than its h_e enters as the low-rank slot | mercury pool on sand: none in at 2 cm, entering at 4 cm (h_e 2.6 cm) |

Stage 4 of draft-pore-water.md (capillary cohesion) then scales by the same r, with alpha_L: one more column in the
pair row, no new data.

## Decided (Robin, 6 Nov 2026)

Robin accepted the draft's assumptions on questions 1, 2 and 4 and left mixing to us:

1. T_once is 120 s.
2. Mercury and other non-wetting liquids meet a wall; the entry head (M5) stays optional.
3. Mixing: liquids keep separate identities. A stain stays until a more wetting liquid displaces it (M4), the
   grain dries, or snow melts. No dilution or blending between liquids for now; revisit if a rinse looks wrong.
4. Stain strength: one tint and strength number per liquid row, so clear liquids (diesel) can still show.

## Field capacity, checked (6 Nov 2026)

Source opened: Twarakavi, N. K. C., Sakai, M. and Šimůnek, J. (2009), "An objective analysis of the dynamic nature of
field capacity", Water Resources Research 45, W10410, doi 10.1029/2009WR007944 (authors' copy,
https://www.pc-progress.com/Documents/Jirka/Twarakavi_et_al_WRR_2009_Field_Capacity.pdf, p. 8, read from the rendered
page). Field capacity is the water content at which unit-gradient drainage falls to a negligible flux q_fc (their eq. 5,
q_fc = Ks Se^l (1 - (1 - Se^(1/m))^m)^2). The empirical fit to it is

    eq. 6:  S_fc = (theta_fc - theta_r) / (theta_s - theta_r) = n^(0.60 log10(q_fc / Ks))
    eq. 7:  S_fc = n^(-0.60 (2 + log10 Ks)),   Ks in cm/d, q_fc = 0.01 cm/d

`Pores::field_capacity` is eq. 7 term for term (theta_r + (theta_s - theta_r) n^(-0.60 (2 + log10 Ks)), Ks converted
from m/s to cm/d), so nothing changes: water's field capacity moves by 0 in sand (0.0669), soil and loam.

The mHM issue (git.ufz.de/mhm/mhm/-/issues/21, Marx 2018, read through the GitLab API) is about mHM's own code, not the
paper: mHM computes theta_s n^x, which is eq. 7 with theta_r taken as 0 (its docstring says so); the reporter replaced
it with n^x alone, which is S_fc, a saturation, not a water content. mHM's current `field_cap`
(github.com/mhm-ufz/mHM, src/MPR/mo_mpr_soilmoist.f90) still has theta_s n^x. Neither discrepancy touches ours, which
keeps theta_r as the paper does.

Note for other liquids: eq. 7 fixes q_fc at 0.01 cm/d of the liquid's own volume flux, and Ks is the liquid's own
(k rho_L g / mu_L), so a pair's field capacity comes from the same equation with no new number. The paper's credit
belongs to Twarakavi, Sakai and Šimůnek; van Genuchten is the retention model, not an author.

## M0 and M1 as built (6 Nov 2026, branch `wetting`)

- `wetting = { surface_tension_n_m, contact_angle_deg, stain_rgb, stain }` is an inline table on the liquid row (one
  key, so the contract lists it once), not two loose keys. `[pore] reference = "water"`, `fill_once_s = 120.0` in
  settings.toml.
- The fill-at-once test is t_fill <= max(T_once, the reference's own t_fill in that grain). The max keeps water in
  every water grain at any pixel: settings.toml's default pixel is 10 cm, where loam's water t_fill is far over 120 s,
  while the sandbox runs at 1.5 cm. A pair over it gets no row in the liquid's block, so it never enters at all; a
  liquid with no pair anywhere gets no slot. At 1.5 cm: water and brine enter sand, soil and loam; oil (diesel) sand
  and soil, not loam; crude, honey and mercury nothing.
- Slots: water 1, then the liquids some grain takes, more wetting first (brine 2, oil 3); at most 8. One table block
  of (materials + 1) rows per slot, header [dt, px, slot]; one bind group per slot with cfg a/b the block, c the slot,
  d its column credit. A grain dry or holding the pass's liquid is the pass's; one holding another counts in G with no
  ROOM, and apply leaves it alone. Density uses the slot's liquid (row word 9).
- Parity (retired 7 Nov 2026 with the even share-out, ADR 0109 addendum, pixel-game-4#287): `JP_PORE_PARITY=1` ran 7d201c7's shader (`shaders/pore_7d201c7.wgsl`) and slot 1's clear, gather and
  column into their own cells every tick and compares the words. 0 of 5.6e9 words differed over darcy (all its
  cases), sandsink (600 ticks), sandstream (300) and pondfront sand (2 x 660). The unit test
  `water_pairs_are_the_rows_bit_for_bit` covers the table at 1.5 and 10 cm. The extra passes for brine and oil in a
  water-only world change nothing (no liquid of theirs, no grain holding it, so every budget is 0); they cost a gather
  over every particle each.
- `pondfront --liquid oil sand soil` (front at 5 s / 10 s in px, against Green-Ampt with the pair's Ks and psi_f):
  sand 2 cm 3/3 (GA 0.32/0.47), sand 1 m 4/4 (GA 1.56/2.22), soil 2 cm 3/3 (GA 0.16/0.23), soil 1 m 3/3 (GA
  0.62/0.88). Mass exact every tick; held oil after 10 s 80, 120, 80, 80 px of oil. Water at the same settings: sand
  1 m 5/5 (GA 3.03/4.31), 160 px held. The floor of 3 px is the at-once fill of the surface cell, as for water.
- Mercury and crude on sand, 2 cm and 1 m: 0 units held every tick, mass exact.
- Not yet: `take_pore`/the wetness read-out reads S with water's density ratio; pour.wgsl's water-content slider
  stays water; pk-oil-sand's field-capacity check; per-world fluid presence (the passes are per table fluid).
- After M1 (6697e4e, 7c6cec9): `take_pore` reads each grain's liquid and S from its state word (`[x, y, S, liquid]`),
  with the liquid's own density for the read-back from d. Slots 2 and up run only for liquids in the world: slot 1's
  gather marks a later slot present when it sees its liquid or a grain holding it (row word 10), a one-thread `arm`
  kernel turns the marks into indirect dispatch args, and slots 2+ dispatch indirectly. A water-only world runs one
  pass. sandstream, GPU-waited ms a tick: run 7.18 to 7.37 before, 6.51 to 6.65 after (settle 3.82 to 4.10, 3.52 to
  3.84). Parity 0 differ after it.

## M2 as built (6 Nov 2026, branch `wetting`)

- Snow's `pore` row from Yamaguchi et al. 2012 (Ann. Glaciol. 53(61), 6-12), read from the paper: theta_r 0.02 and
  theta_s 10 % under the porosity "for all samples" (section 2.3), so 0.9 x (1 - 300/917) = 0.605; Eqns 6 and 7,
  alpha = 4.4e6 (rho/d)^-0.98 and n = 1 + 2.7e-3 (rho/d)^0.61 with rho in kg/m3 and d in m (alpha per m), at rho 300 and
  d 1 mm: alpha 18.9 /m, n 6.92. The fit is over the screened samples, 424 to 594 kg/m3 and d 0.5 to 5.8 mm, so
  rho/d 7e4 to 1.2e6; 3e5 is inside it though 300 kg/m3 is under the samples. d 1 mm is a game choice (the paper's
  rounded grains 0.5 to 1 mm, melt forms 1 to 4 mm). psi_f by Morel-Seytoux et al. 1996's effective capillary drive,
  (0.046m + 2.07m^2 + 19.5m^3) / (1 + 4.7m + 16m^2) / alpha with m = 1 - 1/n: 0.82 / alpha = 4.36 cm (the polynomial as
  Ghezzehei et al. cite it; the 1996 paper not opened).
- Snow's permeability is Calonne et al. 2012's fit (The Cryosphere 6, 939; the abstract's K = 3.0 r_es^2
  exp(-0.0130 rho_s)), r_es = d/2 for spheres: 1.52e-8 m2, was an unchecked 2e-9. Water's Ks in snow 0.147 m/s. A side
  effect: crude (0.5 Pa s) now fills snow at once, so it has a slot (water 1, brine 2, orange juice 3, crude 4, oil 5)
  and enters snow only.
- Orange juice: water's numbers (density, viscosity, heat, wetting), its own colour, absorption 6 /m and a stain
  ([232, 128, 16], 0.8), all game choices. It neither freezes nor boils (as brine), so it never becomes water's ice.
  Equal adhesion to water: neither displaces the other (rule 4). On the palette at alt+0.
- The stain: view.wgsl `wetted` draws the grain toward its liquid's `stain_rgb` by `stain` x (1 - exp(-theta /
  WET_THETA)), the darkening's own curve, rounded down to 1/32, then darkens it as before. The stains sit after the
  slopes in the look table, a word per slot byte (pore.rs `stains`: rgb and strength in 255ths). jp_render `stained`
  is the CPU twin; `crates/render/tests/wet.rs` checks the formulas match and that strength 0 is `wet` exactly. Water
  and brine have no stain, so their pixels are unchanged.
- A pore grain that changes into a liquid that boils (snow melting into water) clears its pore word in heat.wgsl; the
  liquid read the word as its boiling state. What it held is lost, as for sand melting, until M4.
- `snowsoak` (6 px of liquid laid once on a 60 px snow bed at 1.5 cm, 10 s): see the numbers in
  `docs/plans/wetting.md`.

## Open questions

1. T_once = 120 s for "fills at once". It sets which liquids soak where (diesel into soil at 72 s is the one near
   the line). Any value from 48 s keeps water as today.
2. Mercury: a wall (M1) or an entry head (M5)? Physically it enters sand under 2.6 cm of itself. Separately, stage 0
   slip already moves mercury particles through grain cells at Darcy speed as if it wetted; whether slip should obey
   the same wall is the same decision.
3. Miscible liquids keep separate identities, so juice stains never rinse out and a grain with juice and water holds
   two "liquids". Fine for the game, or should same-carrier liquids merge?
4. Stain strength: optical path s per unit theta, and `deep_rgb` as the stain colour, are game choices. Oil-soaked
   sand in life is much darker than the 0 tint diesel gets; a refractive-index number per liquid (Lekner and Dorf's
   darkening grows as the liquid's index nears the grain's) would cover it, one more liquid number.
5. Snow at -5 C: water soaking in should freeze; heat is not handed over on absorption (known gap) and pore water
   does not freeze. Also d = 1 mm and the unchecked k.
6. Twarakavi et al. 2009's field-capacity formula: checked against the paper, 6 Nov; see "Field capacity, checked"
   below. The code was already right.
7. Green-Ampt's dtheta is the porosity (dry bed). Using the room left is right for damp beds and two liquids but
   changes water on beds spawned damp by the slider.
8. A pond of two liquids: each pass sees only its own liquid's head.
9. Saves: chunks store `moisture` as one f32 a pixel with no fluid, so a saved oily heap reloads dry or as water.
   A fluid byte per pixel in the world format, or held liquid not saved.
10. Honey's sigma and theta, galinstan's sigma and angle, and the oil numbers are unchecked; none changes the
    stage plan (honey and crude are far over T_once either way).

## CPU backport

The CPU sim has no pore liquid; the two slots and the pair table port as per-particle fields and a column scan. Row
in `docs/backport.md` when M1 is built.
