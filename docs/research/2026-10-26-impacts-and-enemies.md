# Research: impacts by force, and an enemy that breaks by parts (2026-10-26)

For ADR 0066 (impacts by force, #36) and ADR 0067 (the enemy, #37). Robin, 2026-10-26: *"when a projectile hits
e.g. particle matter it has to react realistically, not just a simulated force, actually simulate the force of that
projectile ... this is an entirely force-based world we're building here. even enemies will react similarly."*

Each claim is marked **checked** (read in the source, or the source's abstract or text), **secondary** (read in a
source that quotes the original), or **estimate** (my calculation or memory, to be confirmed before it becomes a
test's band). The calculations are in the last section and can be rerun.

## 1. Penetration as a force

### The law

Every penetration model in use for rigid projectiles at ordnance speeds has the same shape: the target pushes back
on the nose with a stress that has a strength part and an inertial part,

    F = A (R_t + B v + ½ C ρ v²)

- `A` the presented area, `ρ` the target density, `v` the speed.
- `R_t` the target's resistance at zero speed, a stress in Pa.
- `B v` a term linear in speed, present in some fits.
- `C` a drag coefficient for the inertial term.

Poncelet (1829) is `B = 0`. Forrestal's cavity-expansion models derive `R_t` and `C` from the target's strength
and compressibility rather than fitting them. Young's empirical equations (Sandia, the S-number) fit soil, rock and
concrete depths to a soil index. Integrated over distance with `m v dv/ds = -F` and `B = 0` the depth is closed form:

    P = (m / (A C ρ)) ln(1 + C ρ v0² / (2 R_t))

The force acts on the round, and an equal and opposite force acts on the target. Nothing in the law is an energy
budget; the energy lost, `F ds`, follows from it.

### Where R_t and C come from

- **Concrete and rock (Forrestal):** `R_t = S f'c`, with `f'c` the unconfined compressive strength.
  `S = 82.6 f'c^-0.544` (f'c in MPa) is Frew, Hanchak, Green and Forrestal 1998. **Estimate, from memory; the
  constant and exponent need checking against the paper.** At 30 MPa it gives S 13 and R_t 390 MPa. Sjøl and Teland,
  FFI 2000 (https://kudos.dfo.no/documents/50941/files/33389.pdf), refit S for strengths up to 200 MPa with an
  exponent near -0.43 (**secondary**). Cavity expansion is accurate for concrete under 800 m/s (PLOS ONE 2017,
  PMC5413032, **checked**, abstract).
- **Metals (cavity expansion):** for an elastic-perfectly-plastic target the quasi-static cavity pressure is
  `R_t = (2/3) Y (1 + ln(E / 3Y))`, the textbook spherical-cavity result (Hill; Bishop, Hill and Mott 1945).
  **Checked as a formula; the numbers below are my calculation.** Mild steel (Y 250 MPa, E 200 GPa): 1.1 GPa.
  6061-T6 aluminium (Y 276 MPa, E 69 GPa): 1.0 GPa.
- **Sand:** Moxnes et al. 2016, Defence Technology 12(2):159-170, doi 10.1016/j.dt.2015.12.004: spheres in sand
  follow a quadratic drag with C 0.65 plus a linear velocity term, and codes without the linear term overpredict
  depth (**checked**, abstract). Bless and Omidvar (APS 2017 abstract) find two drag values, with and without grain
  crushing, varying with relative density (**checked**, abstract). GeoPoncelet (Omidvar et al. 2024, Granular
  Matter 26(3), doi 10.1007/s10035-024-01440-4) takes strength from CPT tip stress and adds a crushing drag
  coefficient (**checked**, abstract; numbers not retrieved). Eglin sand data are in AFATL-TR-76-122 (DTIC ADA038055),
  not retrieved.
- **Ballistic gelatin and flesh:** Wen et al. 2013, IJIE 62:142-151, *Impact of steel spheres on ballistic gelatin
  at moderate velocities*: compressive strength rises from about 3 kPa quasi-static to about 6 MPa at a strain rate
  near 3200/s (**checked**, paper text). Moxnes 2016 gives gelatin C 0.30 from 50 to 850 m/s with a linear term
  (**checked**, abstract). 10% gelatin is about 1040 kg/m³, soft tissue about 1060 (**estimate**, common values).
- **Water:** no strength. `C` near 0.3 for a stable nose, about 1 for a round going sideways. Speed then falls
  exponentially with distance, with a decay length `L = 2m / (C ρ A)`.

### Measured depths to calibrate against

| Round | Target | Depth | Status |
|---|---|---|---|
| 7.62x51 M80 ball, 9.65 g, 845 m/s | dry beach sand | 126 mm, by X-ray | checked: *Simulation of Bullet Fragmentation and Penetration in Granular Media*, Materials 2020 13(22):5243, https://pmc.ncbi.nlm.nih.gov/articles/PMC7699796/ |
| 7.62x51 M61 AP, 9.75 g | same sand | about 198 mm | checked, same paper |
| 5.56 M193 | sand | "no deeper than about 6 in" (15 cm) | estimate, anecdote: https://naturalbuildingblog.com/?p=75 ; FM 5-103's table not found |
| 7.62 ball and AP, 12.7 mm | dry and wet sand, gravel, crushed rock | depth strongly affected by deviation in the bed | checked, abstract: Børvik, Dey, Olovsson 2015, IJIE 75:123-139, doi 10.1016/j.ijimpeng.2014.07.016 ; numbers not retrieved |
| 5.56 / 7.62 underwater | water | effective travel about 11 ft / 15 ft if stable; spitzer rounds go unstable | secondary, DTIC AD0713445 via search |
| 5.8 mm projectile at 600 m/s | water | loses 55.6% of its speed in 3 ms | secondary, J. Applied Fluid Mechanics 2023 |

The ball and AP rounds in the same sand differ by 1.6 times in depth. The AP core is hardened steel and stays
rigid; the ball round's lead core and copper jacket deform and yaw. That is the projectile's own strength at work,
and the model needs it (next section).

### Calibration of sand, and why the projectile's strength matters

A rigid fit to the ball round alone with C 0.65 needs R_t near 400 MPa, which would leave a grenade on sand
floating. Fitting the rigid AP round instead, with a bearing strength R_t of 1 MPa and Moxnes's linear term,
gives **B ≈ 6.5e5 Pa s/m** (my fit, **estimate**). That term is about 550 MPa at 845 m/s and 14 kPa at 22 m/s, so
the same row holds a rifle round to 20 cm and lets a grenade dent the surface by a few millimetres.

The ball round then needs a larger presented area. Tate and Alekseevskii's eroding-rod model rests on the round's
strength `Y_p`: when the stress on the nose exceeds it, the nose flows. Giving the round `Y_p` 0.2 GPa (lead and
gilding metal, **estimate**) and letting its area grow over one round length towards a cap gives:

| Area cap (x frontal) | 7.62 ball | 5.56 M855 (4.0 g, 940 m/s) | 5.56 M193 (3.56 g, 990 m/s) |
|---|---|---|---|
| 1.0 (rigid) | 197 mm | 167 mm | |
| 1.5 | 141 mm | 119 mm | 110 mm |
| 1.7 | about 128 mm | about 108 mm | about 100 mm |
| 2.0 | 113 mm | 95 mm | 87 mm |

With a cap of 1.7 the ball round lands on the measured 126 mm, and both 5.56 loads fall inside the anecdotal
"under 15 cm". The cap stands for mushrooming and yaw together. ADR 0064's tuned model buried a rifle round about
30 cm, which is too deep by a factor of two.

### Other derived values (all estimates, by the same integrator)

- 5.56 into 30 MPa concrete, C 1.0, area cap 1.7: about 6 cm. Reported ball-round craters in concrete are 3 to
  5 cm across (**estimate**, from memory); the round mostly shatters, which this model does not do.
- 5.56 into mild steel: 2 cm rigid, about 1.5 cm deformed. Under one 3 cm pixel, so steel stops it, as G9 asks.
- Water decay length at C 0.3: 5.56 1.05 m, 7.62 1.34 m. The JAFM figure implies 1.4 m for its projectile, which
  agrees. ADR 0064's 0.3 m is too short for a stable round and about right for one that has gone sideways.
- 0.5 g steel fragment at 1500 m/s into sand: about 5 cm. Its decay length in water is 6 cm.
- Gelatin at R_t 3 MPa and C 0.3: a rigid 5.56 goes about 50 cm. Real gel shots of 5.56 reach 30 to 40 cm
  (**estimate**) because the round yaws after a neck of about 12 cm. Yaw is not modelled at first; flesh in the
  game is a tougher invented material anyway (ADR 0067).

## 2. Momentum into granular media

### Ejecta speeds

Housen and Holsapple 2011 (Icarus 211:856-875) scale ejecta speed with launch distance `x` from a point source of
radius `a` and speed `U`:

    v(x) / U = C1 [ (x/a) (ρ/δ)^ν ]^(-1/μ) (1 - x / (n2 R))^p

Dry sand (their C4): μ 0.41, C1 0.55, H1 0.59, n1 1.2, n2 1.3, p 0.3 (**checked**, quoted in Hirata and Ikeya,
arXiv 2205.06607, eq. 1). Tsujido et al. find quartz sand at 24 to 217 m/s agrees with the scaling (**secondary**).
For a 5.56 entry (a 2.85 mm, U 900 m/s), ignoring the density ratio and the rim factor:

| Pixel centre from the entry | 1.5 cm pixel | 3 cm pixel |
|---|---|---|
| first ring | 0.75 cm: 47 m/s | 1.5 cm: 8.6 m/s |
| second ring | 2.25 cm: 3.2 m/s | 4.5 cm: 0.6 m/s |

These are **estimates**: the scaling is for crater-forming impactors, and a penetrator's entry is a small crater.
They give the right order, and they say the first ring of pixels at 1.5 cm moves faster than the solver can carry
(section 3), while at 3 cm everything fits.

### Momentum balance

Ejecta thrown back out of the entry carry momentum against the round's direction, so the bed takes more than the
round lost: the momentum enhancement factor β (DART measured about 3.6 at asteroid scale, **checked** as a reported
result; Neiderbach et al., arXiv 2207.02897, measure the surface motions of a low-speed impact into a granular bed).
The sum is still the round's loss. A model that hands `Δp` to the pixels on the path and then throws ejecta must
add the ejecta's back-momentum to the bed in front, or momentum is created.

### Energy

Of a round's kinetic energy, the ejecta carry a small share; the rest heats and compacts the bed and crushes grains.
Energy given out as motion must be at most the energy lost, and the remainder is dissipation, which can be counted.

## 3. GPU stability

What this engine has already shown (ADR 0064 revision, docs/learnings/grains.md, docs/learnings/gpu-hangs.md):

- A chip placed in a cell the grid still sees as solid (a cell is 2 by 2 pixels and stays solid while 2 of 4
  pixels are ground) was thrown at 76 to 425 m/s by the projection. Fixed by breaking a whole cell at once and
  placing chips only where they broke from.
- Cohesive debris blows up the local Gauss-Seidel friction step: soil chips reached 2145 m/s. Debris is
  cohesionless until the jam (GPU sleep) lands.
- Matter must not move more than `cfl` cells a substep. The substep count is set by the fastest matter, and the
  frame budget (10 ms, ADR 0040) caps how many substeps can be afforded. So the fastest speed matter may carry is a
  derived bound:

      v_solver = n_substeps_affordable × cfl × cell_m × tick_hz

  With cfl 4, 2-pixel cells and 4 affordable substeps: 58 m/s at a 3 cm pixel, 29 m/s at 1.5 cm. Both are my
  arithmetic (**estimate** for the affordable count; data/budget.toml holds the measured substep costs).

So the hand-off must not create a pixel speed above `v_solver`. A physical way to stay under it is to spread the
same impulse over more pixels; whatever still cannot be placed has to go to a ledger rather than vanish.

## 4. Ricochet

- Water: Johnson and Reid 1975, J. Mech. Eng. Sci. 17:71-81: a sphere skips when the grazing angle is below about
  `18° / sqrt(σ)`, σ the projectile-to-water density ratio (**secondary**, the formula quoted in several later papers).
  A steel sphere: 6.4°; lead: 5.4°.
- Sand: Soliman, Reid and Johnson 1976: `θ_cr² ≈ (1/10)(ρ_s/ρ_p) - 4 R_p g / v²` (**secondary**, approximate, via
  arXiv 2002.01468). At rifle speeds the gravity term vanishes and a lead round in sand skips under about 7°.
- Moxnes 2016 notes a critical ricochet angle for spheres in sand (**checked**, abstract).
- Metal: a 2025 LS-DYNA study of 7.62 APM2 on aluminium plate gives a critical obliquity of 62° from the normal at
  830 m/s (**secondary**, search result), so a grazing angle of about 28°. Hard targets ricochet far more readily.

ADR 0064 used a fixed 22° glance angle for any solid over 30 MPa. The papers say the angle depends on the density
ratio and the strength, which a force-direction model gives without a constant.

## 5. Enemies: layered, destructible, crippled by parts

### Games

- Soldier of Fortune (Raven, 2000), GHOUL engine: 26 damage zones on the body, limbs shot off (**checked**,
  Wikipedia). Soldier of Fortune II, GHOUL 2: 36 zones and 16 dismemberment points (**checked**, MobyGames).
- Dead Space (2008): "strategic dismemberment" as the core mechanic, limbs the target rather than the head (Wanat
  interview, GameRevolution; Giant Bomb) (**checked**). Dead Space remake (Motive, 2023): the "peeling" system, layers
  of flesh strip away, the bone beneath has to be blasted to sever, and a limb with flesh left hangs (**checked**,
  PCGamesN). This is the closest existing game to Robin's skin-then-core brief.
- Teardown: robots with breakable parts (head shots kill, leg damage stops walking) are a fan mod by DimaK007, not
  the base game (**checked**, dsogaming).
- Noita: the GDC 2019 talk *Exploring the Tech and Design of Noita* exists; nothing found on how its creatures are
  built (**unverified**).
- Red Dead Redemption 2 / Euphoria: claims that leg shots cause a stumble and limp come only from mod pages
  (**unverified**).

None of these simulates the damage physically. They map hit zones to scripted reactions. The one thing to take
from them is the reading: the player sees the skin go first, then the part that matters, and each part's loss
changes how the enemy moves.

### Gait that degrades

- Lee, Park, Lee and Lee 2019, SIGGRAPH (TOG 38(4)), *Scalable muscle-actuated human simulation and control*: 346
  muscles, and the controller reproduces muscle weakness, contracture, prostheses and pathological gaits
  (**checked**, abstract, https://mrl.snu.ac.kr/research/ProjectScalable/Page.htm). Weakening the actuators of a
  physics controller and letting it cope gives the pathological gait; it need not be animated.
- Cully, Clune, Tarapore and Mouret 2015, Nature 521:503-507, *Robots that can adapt like animals*: a hexapod with a
  damaged leg finds a working gait in under two minutes from a precomputed map (**checked**, abstract). Not needed
  here; it shows the robot reading is honest.
- Antalgic gait: a shortened stance phase on the painful leg (**estimate**, standard clinical description). It is
  what a balance controller does when one leg's torque cap falls: it spends less time on it.
- Trendelenburg gait (hip abductor weakness, the pelvis drops) is a frontal-plane sign and cannot be seen side on.
- Torque-actuated characters (Jiang, Van Wouwe, De Groote and Liu 2019, *Synthesis of biologically realistic human
  motion using joint torque actuation*) model fatigue and strength limits as torque caps (**estimate**, from memory).

### Component damage

Hit points by part are a game convention, not a physical law. The physical version is energy absorbed: a part
fails when the plastic work done in it exceeds its toughness times its volume. Modulus of toughness (the area under
the stress-strain curve) for mild steel is about 100 MJ/m³ and for 6061-T6 about 35 MJ/m³ (**estimate**, from
yield, ultimate strength and elongation). A 5.56 round carries 1.77 kJ, a 7.62 3.45 kJ, a 0.5 g fragment at
1500 m/s 560 J (my arithmetic). A 3 cm cube of mild steel takes about 2.7 kJ to break by that measure, of
aluminium about 0.95 kJ.

## 6. The calculations

The integrator: march `ds` 0.1 mm, `F = A (R_t + B v + ½ C ρ v²)`, `v² -= 2 F ds / m`, area grows towards its cap
over one round length while the nose stress exceeds `Y_p`. Rounds: 5.56 M855 4.0 g, 5.7 mm, 940 m/s; M193 3.56 g,
990 m/s; 7.62 M80 9.65 g, 7.82 mm, 845 m/s; M61 9.75 g, 838 m/s. Sand: 1600 kg/m³, R_t 1 MPa, B 6.47e5, C 0.65.
Concrete: 2300, R_t 390 MPa, C 1. Steel: 7850, 1.1 GPa, C 1. These live as tests once ADR 0066 is built; until then
they are a 40-line script that can be rewritten from this paragraph.
