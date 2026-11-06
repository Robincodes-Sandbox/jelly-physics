# Weapons in the sandbox: bullets, laser, rockets, grenades, explosions, wind

Robin, 4 Nov 2026, to start once the Astra fixes land (perf-stability, #97 to #108). Epic pixel-game-4#109, parts #110 to #115.

> real bullets from a gun (another menu option that becomes ability to turn cursor into a directional weapon) ...
> focused laser weapon (vary in diameter and intensity) ... rockets, grenades - both should embed based on force and
> material it hits ... rocket explodes immediately, leaves realistic smoke trail, grenade fired from launcher embeds,
> flashes three times. explosions should be very realistic, force based, realistically deform landscape or e.g.
> affect water. do all necessary pressure etc calcs ... option to adjust explosive amount within projectiles.
> velocity affects laser strength

## What already exists

- **`crates/play`:**
  - `guns.rs` reads `data/guns.toml`: rifle, shotgun and grenade, each with mass, speed, spread, pellets, a fuse,
    and fragments.
  - `flight.rs` owns everything in flight.
  - `impact.rs` holds the round against matter.
- **ADR 0066, impacts by force (proposed, #36).** A round is a body slowed by what it is in. It uses the packed
  ground and cell-at-a-time breaking from ADR 0064. `crates/webgpu/src/strike.rs` still holds 0064's feel
  constants; 0066 replaces them.
- **The blast demo,** `public/demo/`, rifle and lava plasma (#2). The sandbox viewer has no weapon tool.
- **The air grid and smoke (ADR 0052), heat (ADR 0045 and 0082) and the overhead band for ballistic spray (ADR
  0078).**

## Prerequisites: why it waits for the fixes

An explosion hands out large speeds. Today one fast particle multiplies every substep of the whole world (Astra
P1), impacts create energy (S1 and S4, #89), and a runaway GPU job freezes macOS. Weapons go in once:
- the energy ledger shows contacts and friction are dissipative (astra-contact)
- fast spray no longer drives the global substep count, either through P1 or by handing it to the ballistic band

Until then, every blast case runs with a speed guard.

## The tool

There is a new palette group, **Weapons**. Choosing one turns the cursor into the weapon:
- The cursor is the muzzle. The aim is the hose's direction (arrow keys or WASD, 0 straight down, positive to the
  right), drawn as the hose's arrow at the cursor; the gun's `aim_rad` is the hose's less a quarter turn.
- A click fires a single shot. Hold fires at the gun's rate. The hose's velocity setting is ignored.
- A slider sets the explosive charge in grams of TNT equivalent, for rockets and grenades.
- A second slider sets the laser's diameter and power.

This is a default; Robin redirects if he wants the muzzle fixed at an edge or on the character.

## 1. Bullets (#110)

- The rounds come from `data/guns.toml` (rifle, pistol, shotgun), each with a measured mass, muzzle speed and
  source. The differences between guns stay small, as Robin expects.
- Flight uses `play::flight` with drag (G7 form factor) relative to the local air (wind, section 6) and gravity, one engine tick
  per step.
- Hits follow ADR 0066 and are taken to accepted:
  - Deceleration by the drag and strength of the material the round is in.
  - Penetration depth is checked against measured values: a 7.62 ball round goes about 12.6 cm into sand.
  - Momentum lost by the round goes to the matter as force, never as an assigned velocity.
  - Ricochet comes from angle and strength.
- Water gets a cavity and splash from that momentum.

### Units of a shot (#137)

One engine pixel is **s = 0.015 m**: `public/viewer/viewer.js:28` `SIZE = 0.015`, passed in at
`crates/scene/src/start.rs:10`. `data/settings.toml` `pixel_size_m = 0.1` is a stale default the viewer does not use,
and the cases and tests run at 0.015 too. The world is one pixel thick, so a "cell" is a cube of side s.

| Quantity | Value | Unit |
|---|---|---|
| pixel side s | 0.015 | m |
| pixel face s² | 2.25e-4 | m² |
| cell volume s³ | 3.375e-6 | m³ |
| sand cell mass (1600 kg/m³) | 5.4 | g |
| 5.56 round: mass, calibre, speed | 4 g, 5.7 mm, 900 m/s | kg, m, m/s |
| 5.56 momentum, energy | 3.6 N s, 1620 J | N s, J |
| 9 mm round: mass, calibre, speed | 8 g, 9.0 mm, 360 m/s | |
| 9 mm momentum, energy | 2.9 N s, 518 J | |
| 00 buckshot pellet: 3.5 g, 8.4 mm, 400 m/s | 1.4 N s, 280 J each | |
| frontal area A = pi (d/2)² (5.56) | 2.55e-5 | m² |
| one pixel face against that area | 8.8x larger | |
| `impact_pa` (sand 5 MPa, packed sand 10, concrete 70) | Pa, used as J/m³ | Pa |
| propellant gas momentum (rifle 3 g, pistol 0.4 g, shotgun 2 g) | 1.5 x mass x muzzle speed: 4.1, 0.22, 1.2 | N s |

Mix-ups found in the old rule, all removed:
- The old cost charged `impact_pa x s³` (the energy of a whole cell, s³ = 3.375e-6 m³) for each cell crossed, as if
  the round's cross-section were a whole pixel face (2.25e-4 m²). A 5.56 round's own area is 2.55e-5 m², 8.8 times
  smaller, and the old cost had no speed term at all. It cut a line through a sand heap to the floor.
- `impact_pa` is an energy per volume (J/m³, dimensionally the same as pressure). It was treated as the energy a cell
  takes to break, which is right for a crater's excavation and wrong for a bore: a bore's resistance is R in
  `A (R + 0.5 Cd rho v²)`, a force per area.
- A round's momentum is conserved as force on matter, never assigned as a velocity: a 3.6 N s round handed to a 5.4 g
  cell would be 670 m/s. Ejecta speeds come from a share of the deposited energy, capped (`EJECT_MAX_M_S` 6 m/s).

Penetration, the Poncelet form (`crates/play/src/impact.rs`): `dE = A_eff (R + 0.5 Cd rho v²) dl` with A from the
calibre, rho the material's `density_kg_m3`, R its `impact_pa` as Pa, and the exact step
`v² -> (v² + b/a) exp(-a dl) - b/a`, `a = Cd rho A_eff / m`, `b = 2 A_eff R / m`. The stopping depth is
`D = m / (Cd rho A_eff) ln(1 + Cd rho v0² / (2 R))`, checked against the march in `crates/play/tests/laws.rs`.
Constants: Cd 1.0 in solids and grains, 0.3 in water; `A_eff` = A x `GRANULAR_AREA` 4.5 in loose grains, x
`GROUND_AREA` 3.0 in ground, x 1 in liquids.

Calibration, and what it stands on:
- **7.62x51 M80 ball (9.65 g, 7.82 mm, 845 m/s) in dry sand: 126 mm** by X-ray, Materials 2020, 13(22):5243,
  https://pmc.ncbi.nlm.nih.gov/articles/PMC7699796/. The model gives 12.6 cm; `GRANULAR_AREA` was fitted to this (the
  brief's guess was about 2.5; 4.5 is what the measurement wants at R = 5 MPa). The test holds it within 30 %.
- 5.56 in sand: ADR 0066's 10.8 cm; the model gives 10.6 cm.
- **9 mm in sand: no measured figure found.** The model's own 5.4 cm is held to +-30 % as a regression band, not as
  evidence.
- Rifle rounds in water: the DTIC report AD0713445 gives effective travel of about 11 ft (5.56) and 15 ft (7.62);
  the model gives 3.5 m and 4.5 m with Cd 0.3. Only a secondary citation was reachable, and no controlled
  stopping-depth test was found.
- DA Pam 385-63's 17 in for .223 in dry sand is a conservative range-backstop design depth and disagrees with the
  measurement; it is not used.

The crater is `r = (eta E / Y)^(1/3)`, E the energy lost in the first 4 px (6 cm), Y = `impact_pa`, eta 3.5 (fudged to
7 px for a rifle in sand, 5 px for a pistol, 4 px for a pellet). Ejecta leave 45 degrees off the surface normal toward
the shooter at 5 % of E shared among the cells, capped at 6 m/s and then by the existing speed guard. Hard solids
(`impact_pa` above 30 MPa) are not dug; they chip and glance.

### Craters, liquids and the force model (#144, #145, #147)

The round no longer carves. Per half-pixel step it loses momentum m(v_before - v_after) to the Poncelet drag; that
momentum goes, as per-pixel velocity changes, to the loose pixels around its nose (weights 1 - 0.5 (d/R)^2, R 10 px in
grains, 6 in liquid) plus a radial part holding at most a set share of the energy lost (0.004 grains, 0.4 liquid). The grain share was 0.05 and
threw 46 unique particles off a rifle shot in sand; at 0.004 it throws 16 (gravel 3), at 0.002 13 (gravel 0), at 0 none.
The momentum law is carried by the weighted forward part, not the radial part, and still passes. The
solve moves the matter, so crater, compaction and debris are what it does with those velocities. Caps: 6 m/s per pixel
in grains, 2.5 m/s in liquid, 8 m/s in the shader, 800 pixels a march; the radial part gives way first. The tests print
momentum taken against given (grains 100%, water 81 to 96% by gun, the rest clipped at the cap and counted) and the
kinetic energy of the push against the energy lost. The impulse lands once at the end of the tick, not over solver
substeps: the round is in the matter for microseconds, less than a substep, so this is the physical case, but it is a
deviation from spreading it, and the velocity caps are where speed clips.

Liquid drag takes the liquid's density and viscosity from data/materials.toml and the sphere correlation of Schiller and
Naumann (1933), Cd = 24/Re (1 + 0.15 Re^0.687) for Re < 1000, 0.44 above (Clift, Grace and Weber, Bubbles, Drops and
Particles, 1978), re-evaluated every step as the round slows; a pointed bullet's lower Cd comes in as a nose factor
from 1 at Re 10 to CD_LIQUID/0.44 at Re 3000. A round that entered at 600 m/s or more tumbles after 60 calibres of
liquid (area x1.5, Cd 1.0): fitted, to put a 5.56 round at about a metre in water, short of the 3.4 m the DTIC
AD0713445 figure gives for effective range. Nothing is tuned per liquid. Test `every_liquid_stops_every_gun` prints
the stopping distance of every liquid against three guns. A round melting in lava (milliseconds) is ignored.

Crown (#147): in a liquid, within 6 px of the nose, part of the momentum goes back up the path instead of forward: a
momentum-conserving dipole, an extra push forward equal to what the pixels behind the nose are thrown back with. Its share is
0.5 Re / (Re + 1e4) of the loss, Re from the liquid's density and viscosity, so water (Re about 1e5 to 1e6) has nearly all
of it, oil less and lava (viscous) next to none. It is a push through `Matter::push`; the solve makes the jet. A WAKE
event (kind 4: entry, last wet point, liquid) tells the viewer where the round went through.
Measured (tools/guns-probe.mjs, GPU, rifle, rise over the pre-shot surface, mass from particle count times density):
water at 45 degrees 0.12 m and 81 g aloft with the crown, 0.06 m and 13.5 g without; at 60 degrees the runs scatter
(0.05 m 3 g, 0.00 m, against 0.07 m 71 g without): the crown is a small effect at grazing angles, inside the pour's noise.
Oil 0.06 m, 25 g. Lava 0.00 m, 0 g. The brief's 0.1 to 0.3 m for water is met at 45 degrees only. The 2.5 m/s liquid cap
limits it.

Bubble trail: VISUAL ONLY. guns.js draws bubbles along the WAKE path (one per 2.5 px, up to 220, rising 20 to 40 px/s for
0.6 to 1.1 s, then a 0.04 s pop). They are not particles, move nothing and know nothing about the water; the surface they
rise to is a guessed shared `waterTop`.

Scorch (#146): the 4-bit level in the material word was cleared whenever a region slept or woke (sleep.wgsl) and when a
liquid's density changed (heat.wgsl); those masks now keep bits 24 to 27.

### RPG: real forces in a six-metre world (#186, #174; design 1a)

Decision before code, 5 Nov: replace the hover motor with axial thrust, aero stability and pitch, on an explicitly
slowed physical clock. The [Czech Army's RPG-7V data](https://acr.mo.gov.cz/technika-a-vyzbroj/pechotni/-pancerovka-rpg-7-rpg-7v-89696/)
gives 2.2 kg, a 0.925 m complete round, an 85 mm warhead and 120 m/s launch (the often quoted 115 m/s is an
approximation). It crosses our 6.12 m box in 0.051 s before an approximately 11 m motor-lighting point. Slowdown
alone does not shorten that distance. The current row's 5 m/s, 4 g fuel and `holds_weight` are being replaced.

| quantity | initial value / unit | provenance or explicit choice |
|---|---|---|
| launch mass / speed | 2.2 kg / 120 m/s | Czech Army data above; mask includes represented occupied volume |
| length / largest diameter | 0.925 m / 0.085 m | same; rasterise true silhouette, replace the one-third drawing |
| slowdown | 24, dimensionless | GAME CHOICE: 5 m/s visible at launch, about 1.2 s across if unpowered |
| physical time step | game dt / slow, s | GAME CHOICE: gravity, motor and aero share this clock; no hover force |
| motor ignition | 0.004 s physical | GAME CHOICE: about 0.48 m or 0.096 s of play after launch; shortened from ~11 m |
| target drag-off burnout speed | 300 m/s | model target from the brief, not a newly verified motor measurement |
| effective exhaust speed | 1960 m/s | MODEL CHOICE, Isp about 200 s; no verified PG-7V motor curve found |
| propellant mass | 0.193041 kg, derived | `2.2 * (1-exp(-(300-120)/1960))`; quantise once to matter units |
| burn duration | 0.4 s physical | MODEL CHOICE pending primary motor data; 9.6 s of play at slow 24 |
| thrust / impulse | about 946 N / 378 N s | derived from chosen mass flow and exhaust speed, not measured PG-7V values |
| axial Cd | 0.5 | MODEL CHOICE: [NASA rocketry guide](https://www.nasa.gov/wp-content/uploads/2023/11/sl-video-instruction-book.pdf?emrc=c0e719) uses this estimate; not measured PG-7V Cd |
| CP behind mask CG | 0.15 m | MODEL CHOICE; [NASA stability](https://www1.grc.nasa.gov/beginners-guide-to-aeronautics/rocket-stability/) gives the restoring relation, not this dimension |
| normal-force slope | 2 / rad | MODEL CHOICE, tune only against recorded decay/weathercocking, not a fake path wave |
| tip-off / thrust error | at most 2 deg/s / 0.15 deg | GAME CHOICES, deterministic seed stream; pitch only, no 3D roll |
| guidance | at most 3 deg/s and 10% fin authority | GAME CHOICE: the real round is unguided; torque, not a position correction |
| self-destruct | 4.5 s physical | GAME CHOICE within [VMZ VP-7M](https://vmz.bg/en/production/fuzes-igniters-and-pyro-delay-mechanisms/vzrivatel-vp-7m)'s 3.5–8 s range; retire world exits with mass counted |
| impact fuze default | delay, 0.010 s physical | GAME CHOICE for a buried burst; real piezo nose/base initiates at impact |
| soot / chemical energy | 0.01 kg/kg / 5 MJ/kg | MODEL CHOICES pending primary propellant data; account all burnt mass, heat and jet energy |

This clock preserves physical gravitational drop: an unpowered level crossing drops about 1.28 cm in 0.051 physical
seconds, displayed over about 1.22 s. Keeping full game-time gravity would drop it about 7.3 m instead, requiring
the old invented lift. Launcher/bullet slowdown semantics remain as documented under #178 until separately changed.
Burnout occurs outside a normal level shot's box, so the rocket-equation test uses an unbounded test world; the
in-box film must show ignition and acceleration, not falsely claim full burnout. Self-destruct also tests a large
world; an exiting in-box round is explicitly retired. A shorter burn would need a new labelled row choice.

Thrust follows the object's axis, not its velocity. Relative wind comes from the air grid at the object; drag is
`rho Cd A |v_air-relative|² / 2`, normal force acts at CP, damping opposes pitch rate. Fins restore a disturbance and
weathercock the nose into a crosswind. The seeded fixed thrust error and launch tip-off cause the wavering. Guidance
adds a small capped torque toward the captured aim point. Fuel removal changes mask mass/CG/inertia; exhaust owns
the removed mass and opposite momentum. Booster/backblast balances the shot, giving zero net mount recoil.

The real [piezo nose/base fuze](https://www.gichd.org/fileadmin/user_upload/Explosive_Ordnance_Guide_for_Ukraine__GICHD_-_Third_edition__v06_WEB.pdf)
is for surface initiation/HEAT stand-off; no checked microsecond latency is claimed here. VMZ's VP-7M specifies
instantaneous impact action and 2.5–15 m arming. Sandbox arming at launch is a game choice. `superquick` remains
selectable data. The delayed default penetrates
through the shared impact law for its actual delay; no fixed seat depth or fixed two-tick stop. See objects.md
and ADR 0096 for the ownership transition, thermal model and mass ledger.

Rename the public row/palette to `rpg`; accept legacy `rocket` when reading old cases. Internal module filenames
may remain. Real RPG forces in this table are still queued for 1c. The 1b native foundation now has represented
masks, fuel/CG/inertia transfers, physical delay, contact/thermal fuzes, liquid drag/crowns and coated-wall capture
(62 play laws; docs/plans/objects.md). The actual rocket row still uses its legacy motor and hover; no real RPG
impulse or GPU frame-cost claim yet. The latest native follow-up needs its browser rebuild and GPU runtime checks.
Before/after flight, impulse, pitch, fuzes and frame-cost results are filled in here with the 1b+1c merge.

### #178: projectiles slowed 4x, rocket a third the size -- hand-over

Robin, 4 Nov (#178): "guns look great! projectiles - moving too fast, remember to check scale? maybe slow down 4x make
rocket 3x smaller (explosion size the same)". Commit and push each step; this section is the restart point.

Scale check (`node tools/guns-speed.mjs <url>`: one level shot each into open air from the left, every `GpuView::fly`
step recorded with its tick and wall time; 408 x 224 world px, 1.5 cm each, 2.57 screen px a world px, 60.1 ticks a
real second), master 6b7fd5c before any change:
- launcher: 85.2 px a tick, 76.7 m/s seen against 76 stated (the 4 % jitter). rocket: 5.74 px a tick, 5.2 m/s seen
  against 5 stated, 54 ticks (0.9 s) to cross the sandbox.
- rifle, pistol, shotgun: out of the world in the first tick (387 px of it, the edge), so the browser bounds them only;
  the engine's tick path is speed x tick / pixel, 1009 px for the rifle, held by `a_slowed_round_flies_its_speed_over_slow_a_tick`.
- No unit slip: the sim runs at real time and every projectile moves at its row's speed. They are too fast because
  the speeds are real: a 900 m/s round crosses 6.1 m in 6.8 ms, under a frame.

Done (code, data, law tests):
- `slow` on a gun row (a game choice, default 1), 4 on rifle, pistol, shotgun, launcher and rocket. The round or
  grenade keeps its real velocity; it flies at that over `slow` (the path marched over `dt / slow`, the motor on that
  clock too) and the flight speed falls at full g. So the hit is carried by the REAL SPEED: penetration, momentum,
  embed depth, bounce and debris are the real round's; the drop is the slow round's (the grenade arcs ~30 px over the
  sandbox); the trail and exhaust are laid by the metre, unchanged. The fuse runs on game time. Fragments and the
  blast demo's hand grenade are not slowed. Recoil (the shot's momentum) stays the real one.
- Rocket: drawn a third (public/viewer/rocket.js, 21 px long, warhead 1.9 px), its diameter 28.3 mm (its only
  collision size: it strikes at its nose point and the impact fuze takes no depth); charge 360 g and the blast
  unchanged. Slowed 4x on top of the earlier game speed: 1.25 m/s out of the tube, 2 at burn-out, burn 4.8 s of play.
- Tests: laws.rs `slowing_a_gun_leaves_its_hit_as_the_real_rounds` (energy into sand, momentum given, depth equal
  within 2 % at slow 1 and 4: rifle 1577 J, 7 px; pistol 505 J, 3.5 px; shotgun 2474 J) and
  `a_slowed_round_flies_its_speed_over_slow_a_tick`; launcher.rs `slowing_the_launcher_leaves_its_strike_as_the_real_grenades`
  (seat depth and bounce, 76 and 241 m/s); rocket.rs's burn and fuze tests on the slowed clock. pad-check waits up
  to 6 s / 8 s for the launcher's and rocket's blasts.

Measured on the built viewer (`node tools/guns-speed.mjs https://pixel-game-4.projects.localhost/b/guns/`), world px a
tick against the expected speed over slow: rifle 252 (226.8 m/s seen, 908 real reported), pistol 100.5 (90.5, real
363), shotgun 112 (100.8, real 404), launcher 21.3 (19.2 m/s), rocket 1.41 out of the tube (1.27 m/s), 1.67 by tick
90. The rifle still crosses the sandbox in two ticks. Stills `~/Movies/jelly-guns/178-{rifle,pistol,shotgun,launcher,rocket}.png`.
Checks at df8edb2: `cargo test --release -p jp-play`, `tools/gate.sh` green (178 passed), web build committed,
branch viewer updated, viewer-check and pad-check exit 0 (launcher and rocket both go off). Not run: game-check,
whose pistol `seen_share` band ("lands within 3 ticks") may move with the slower rounds; left unwidened.

### Round six: laser heat, visible grenades, slow rocket, impact smoke and debris, trails (#111, #113, #112, #176, #175) -- hand-over

Robin's voice note, 4 Nov 21:42, after round five, in his order: 1 the laser barely heats (#111); 2 grenades invisible
(#113); 3 the rocket slow, about a second across the screen, motor visible from launch, a rising smoke trail (#112,
#174); 4 impact smoke from the point of impact through the air grid, debris too fast and too far (#176); 5 one bubble
trail for anything through a liquid (#175). Commit and push after each step; this section is the restart point.

Done (1, laser heat, #111):
- Cause, measured (`cargo run --release -p jp-harness --features gpu --example beamheat 1e7 150 3`, a 60 cm sand bed,
  the game's ten rays): the heat pass's `beam` kernel put each ray's heat into the first cell holding matter only.
  That cell reached the pass's ceiling (t_hi, 1200 C, the tool's range) in under 0.5 s, and the hand-back's guard
  clipped the rest. Before: at 3 s, 2.70 MJ taken, the sand held 127 kJ, the guard clipped 2.57 MJ (95 %); 24
  particles past 100 C, one layer 1.5 cm deep, under the beam's own glow on screen.
- Fix (heat.wgsl `beam`): a cell takes what brings it to the ceiling, less what other rays gave it first this tick
  (atomic give and take back), and the rest carries on along the ray through the matter beyond, as the ground's melt
  front carries it in jp-play `laser.rs`. Bounded: BEAM_REACH 12 half-cells to the first cell, BEAM_CARRY 192 beyond;
  what is left at ground, the box's edge or the end goes into the last cell and the guard's tally counts it.
- After, 1 s held (sand holds / guard / column depth / mean rise of the lit sand against P t eps / (rho c V)):
  10 MW 150 mm: 899 of 900 kJ, 0 J, 25.5 cm, 1091 K against 1091 K; 1 MW 25 mm: 540 of 540 kJ, 0, 37.5 cm, 1158
  against 1158; 1 MW 150 mm: 90 kJ, 0, 1.5 cm (one layer at 1023 C), 836 against 837; 100 kW 25 mm: 54 kJ, 0, 4.5 cm,
  752 against 753. Depth follows the energy a square metre. At 3 s the 10 MW column reaches the bed's floor (60 cm)
  and the guard takes what is left there (466 kJ).
- GPU test `crates/harness/tests/gpu_beam.rs` `a_beam_on_sand_heats_a_column_that_deepens_with_the_energy_and_clips_none`;
  the water test unchanged (960 kJ of 1 MJ, 279 g steam).
- Not changed: ground (packed sand, concrete, wood) holds no particles, so the laser's heat in it lives in jp-play's
  per-cell map and the temperature view cannot show it; only the melt it makes (lava particles) shows hot.

Done (2, #113, 69cef13): the grenade drawn to size in flight (103 x 40 mm capsule, olive with a pale rim, was a 2.7 px
dark square on a dark backdrop) and hidden once seated (fly header kind 3), only its flashes showing; a marker smoke
trail laid into the air grid along its path (`trail_soot_kg_m` 5 mg/m (was 20 mg/m, drawn opaque, #185), 2 kJ/m so it rises, 3 cm puffs; a game choice,
labelled in the row); seated, it goes on by its Poncelet depth at its whole speed, stopping short of the far side:
1.5 cm in packed sand at 76 m/s, 11.3 cm at 241 m/s (launcher.rs law test). Speed kept at 76 m/s, right for the
40x46 mm (M203/M320/M433); the high-velocity 40x53 mm (Mk 19) is about 241 m/s, noted in the row if "quite fast" means
that. Still `~/Movies/jelly-guns/round6-launcher-sand.png` (the trail reads as a pale streak).

Done (3, #112 #174, code and law tests only): the rocket slowed as a stated game choice in its row (5 m/s out of the
tube, 8 m/s at burn-out by Tsiolkovsky on 4 g of propellant, so about 1 s across the 6.1 m sandbox); motor alight from
launch (delay 0, burn 1.2 s, 74 exhaust puffs into the air grid); the motor holds its weight while it burns
(`holds_weight`, a new Motor field; level within 0.5 px over the burn in rocket.rs's test); smoke `soot_kg_kg` 0.5
(about 0.3 g and 3 kJ a metre, so it rises). jp-play tests all green. Stopped here at the 92 % hard cap. Not yet done
for 3: the web build (`tools/build-web.sh`), a browser still, the #112/#174 ticket notes, and a look at
tools/pad-check.mjs, which mentions the rocket and may assume the old speed.

Done (4, #176, 5 Nov): impact fines now start in a 3 cm air-grid puff, including dry sand/soil;
fracture heat contributes 0.1% of impact work to the cloud (game choice). The overlay's fake dust clouds and duplicate
muzzle smoke are removed. Air puff injection uses bounded cell-by-cell visibility: a radius overlapping a wall
cannot seed the chamber behind it; blocked-face advection/mixing then preserves that separation.

Fragments receive a sampled impulse divided by their spherical mass. Normalisation can only reduce energy;
unspent work remains deformation/heat. The ejecta allocation is explicitly a game choice: 0.1% dense and 0.2%
light powder, replacing 15% and 40%. Housen & Holsapple 2011 (doi:10.1016/j.icarus.2010.09.017) supplies the
material-dependent partition/scaling motivation, not a universal bullet-impact percentage. Size-dependent quadratic
air drag remains. These fragments represent the unmodelled 3D crater outside the slab; no slice mass is removed twice.
The air's SOOT is still an optical-equivalent reuse for fines, not a conserved dust species (the spray stage adds that).

Recorded native probe (`cargo test --release -p jp-play fragment_size_table -- --nocapture`), 100 J impact into
50 g of concrete, fixed seed, 1 ms flight with the viewer's drag until returning to the launch plane:

| diameter mm | before median/max speed m/s | after median/max speed m/s | before median/max range m | after median/max range m |
|---|---|---|---|---|
| 1–2 | 17.327 / 61.527 | 0.760 / 4.833 | 4.445 / 9.316 | 0.051 / 1.438 |
| 4–6 | 16.827 / 59.752 | 0.917 / 4.871 | 11.262 / 27.750 | 0.070 / 2.049 |
| 10–15 | 15.092 / 57.134 | 0.937 / 4.691 | 14.226 / 49.552 | 0.075 / 1.721 |

Each probe restricts its size interval but keeps total struck mass/work fixed; the law test separately holds impulse
fixed and verifies the inverse mass dependence. The real rifle/concrete event median falls 66 → 2 m/s, sand 20 → 1.
Laws: inverse mass launch, kinetic-energy partition bound, GPU initial-disc and transport wall isolation for 120 ticks.
Warm smoke rises 10.2 cm in 2 s, 0.450 mg injected/retained; cold fines retain 1.219 of 1.220 mg.

Done (5, #175): `jp-play::bubbles` owns a shared, bounded liquid-path sampler and fixed-tick bubble state.
Rounds/pellets/explosive fragments use the existing wet segments; launcher grenades and rockets submit their swept
paths; resolved overlay fragments submit theirs on game ticks. The previous visual-only wake and guessed surface
height are deleted. Bubbles rise against buoyancy/Schiller–Naumann drag using the liquid's density and viscosity,
stop at solid roofs and burst at the actual empty cell above the liquid. Air comes from the external atmosphere;
liquid mass stays unchanged. A version-1 named snapshot is read by drawing. Marker spacing and bubble diameters
(0.2–1 mm, a tenth of mover diameter) are explicit game choices; physical rise is independent of the gun's `slow`.
The subpixel bubble uses a 1 px display marker, not a claim to a 15 mm physical bubble.
Sources: Schiller–Naumann via https://link.springer.com/article/10.1007/s00348-021-03274-9 (Schiller–Naumann correction), Stokes limit; contaminated/spherical
bubble assumption (clean bubbles may rise faster). Queue refusals are visible in `stats.bubblesRefused`. World-anchored spacing prevents a tiny fragment step from
restarting the wake each tick; a law test compares one path with 200 subpaths. Liquid droplets merge on re-entry;
they do not repeatedly create air cavities while already submerged.

Laws: buoyancy/drag balance, Stokes microbubble limit, viscosity dependence, actual free surface burst, solid roof
blocking, bounded queue/refusal accounting; same sampler exercised at bullet, pellet, grenade, rocket and fragment
sizes. Measured water rise at 0.2/0.5/1 mm: 0.016279/0.055197/0.112359 m/s. No new GPU dispatch in steps 4–5. Full gate: 186 passed, zero failed, three existing ignores; full web build committed.
`tools/guns-r6.mjs` records every class at the row's slow=4, into a contained water pool. Final peak live bubbles /
refusals: rifle 23/0, pistol 170/0, shotgun 205/0, launcher 367/0, rocket 592/0. Frames about 8.3 ms / 120 fps.
Stills: `~/Movies/jelly-guns/r6-sand-wall.png`, `r6-water.png`; per-sample native snapshots in `r6-bubbles.json`.
The controller check has 85 passes. Gameplay carries only the existing WRONG walk, fire-recoil, blast-ground and pool;
all other scenarios pass, speed/substep guards green. Final repeat at 5c79bcf: viewer-check and pad-check (85/85) pass; game-check exits 0 with exactly those four
known WRONG. Source steps: 7fbb3a4 (impact smoke/debris), abc4890 (shared bubbles), 635e578 (spacing law),
5c79bcf (droplet re-entry). Ready for the authorised master fast-forward; next job is backdrops #177.

### Round five: laser, then grenades and rockets (#111, #113, #112) -- hand-over

Robin, 4 Nov: "do other projectiles and laser cannon too". Order: laser, grenade launcher, rockets, the charge slider.

Done (laser, #111):
- Rules in jp-play `crates/play/src/laser.rs` (engine-free, through `Matter`), the row in `data/guns.toml [laser]`
  (1 MW, 25 mm, 10 kW to 10 MW, 5 to 150 mm). The slab takes P min(1, s/d); n = round(d/s) rays (at most 16) across the
  width march in half pixels. Ground: absorbs eps of each ray (the rest is booked reflected), each cell keeps its heat
  with tau = s^2 rho c / k (the decay booked conducted), and breaks when it holds kg (c (T_melt - 20) + L): rock to lava
  particles ejected back along the beam at 3 m/s, anything under 1000 kg/m^3 chars (kg x 2 MJ/kg) to soot and flame.
  Leftover heat carries into the next cell along the ray. Loose matter: a spot into the heat pass's new `beam` kernel
  (heat.wgsl, BEAM_REACH 12 steps, BEAM_MAX 16 spots), which adds eps q to the first occupied cell's word 10, so the
  existing hand-back spreads it exactly. Ledger: emitted = slab + out; slab = reflected + ground + loose.
- Viewer: tile 4 on the gun palette (digit 4, the RB wheel picks it), `public/viewer/laser.js`; power and width
  sliders (`#laser-set`, three steps a decade); held, it fires every tick; core, three-layer glow, blooms, struck
  cells glowing. Stats for checks at `jpGuns.laser.stats` (ticks, sweep, e_area, ledger).
Numbers:
- Law test `crates/play/tests/laser.rs`: rock melted plus heat under way within 5% of eps P min(1, s/d) / (v per_kg)
  for (1 MW, 30 mm, 0.05/0.2/0.8 m/s) and (300 kW, 60 mm, 0.05 m/s); slow/fast melt ratio 4 +- 0.2 for 4x the speed;
  every joule balanced to 1e-9 on rock, wood, steel, packed sand.
- GPU `crates/harness/tests/gpu_beam.rs`: 1 MW for 1 s on a water pool, 960 kJ of 1 MJ taken (eps 0.96), 279 g steam,
  no clamp.
- Browser, `tools/guns-stills.mjs <url> <material> <png> laser 0 3` (1 MW, 25 mm, held 3 s, level), /b/guns/ ddf0e8c:
  wood chars 0.58 kg (1.25 MJ spent, 2.2 MJ/kg against the row's 2), 144 kJ reflected, 380 kJ into loose matter;
  concrete melts 0.097 kg (135 kJ) and then stalls: 1.67 MJ goes into the lava at the face, which sits at the heat
  pass's 1200 C ceiling, so the clamp eats it. Frame 8.3 ms mean (vsync 120 Hz), the overlay's tick 0.03 ms mean.
  Stills `~/Movies/jelly-guns/round5-laser-{wood,concrete}.png`.
- Fixed (5cf3690): the beam's own melt (the row's `melt`, lava) in its path is kicked back along the beam at the
  row's eject speed (vapour recoil) and the ray goes on. Concrete, same run: 1.17 kg melted in 3 s (was 0.097),
  1.63 MJ spent (1.39 MJ/kg), nothing into loose matter, 1766 pixel-blows; the kerf runs in with lava dripping out.
  Law test `the_beams_own_melt_is_blown_out_and_the_beam_goes_on_to_the_face`. `e_area` is 0 when the beam is still.
Next:
- pad-check's gun step picks the laser on the RB wheel and holds RT: 37 beam ticks in 0.6 s, off on release; 77 of 77 ok.
Done (launcher, #113, and the first of the charge, #114):
- `[[gun]] launcher` (last row, so the demo's indices hold): 230 g, 40 mm, 76 m/s, 32 g charge, fuse 1.5 s from the
  first touch (`fuse_on_contact`). jp-play `flight.rs` `nade_step`: marched in half pixels (at most 1024 steps a tick);
  on what it strikes it seats if its Poncelet depth (ADR 0066's, grenade area, no mushrooming) passes `embed_share`
  0.25 of its diameter, else the normal speed reverses by the struck material's restitution and it rolls (0.8).
  Depths at 76 m/s: packed sand ~19 mm, packed soil ~16 mm (seat), concrete ~7 mm, rock ~4 mm (bounce).
- `crates/play/src/blast.rs`, `[charge]` row: W x 4.184 MJ, shared in three dimensions: crater 0.3 (hemisphere of
  radius (3 eta E / (2 pi sigma))^(1/3) in each cell's own ground, nearest first, shadowed by ground that holds),
  throw 0.05 (speed (2 eta E / M_3d)^(1/2) for broken debris and loose grains in reach), fireball 0.3 (a puff of
  heat and soot, the slab's slice 3s/(4 r_f)), the rest booked to the air. Search bounded by CRATER_MAX_PX 64.
- Page: tile 5, grenade bodies drawn, three red flashes over the fuse, blast flash sized by the crater; charge slider
  (5 g to 2 kg, `GpuView::set_charge`, kept across starts) shows for a gun with a charge.
- Law tests `crates/play/tests/launcher.rs`: seats in packed sand and soil, bounces off rock and concrete, fuse waits
  in the air; energy closes to 1e-12; crater radius x2 for 8x the charge; smaller in rock; none in steel; a steel
  plate shadows; loose sand thrown, not broken.
- Browser, 32 g, launcher 10 deg down, held 2 s (`guns-stills.mjs ... launcher 10 2`): soil (grains) 61 pixels
  thrown at 39 m/s, reach 14.7 cm; concrete 4 cells broken + 9 loose, reach 5.4 cm, debris at 131 m/s (the 3D
  crater is small, so its mass is). Stills `~/Movies/jelly-guns/round5-launcher-{soil,concrete}*.png`.
- pad-check picks the launcher on the RB wheel, RT fires, it goes off.
Done (rockets, #112):
- `[[gun]] rocket` + `[gun.motor]`: 2.6 kg, 85 mm, 115 m/s from the tube, 360 g charge; motor 234 g of double-base
  (c = 1960 m/s, 5 MJ/kg, 1 % soot), lights 0.1 s (11 m) out, burns 0.4 s; booster 100 g, gas out of both ends of the
  0.95 m tube. jp-play `crates/play/src/rocket.rs`: each tick's push is c ln(m_before/m_after) along the path; heat
  into the air = propellant energy less the rocket's kinetic energy gained, laid along the tick's path in puffs (at most
  16 a tick, 12 px apart), the slab's slice 3s/(4 r) of a 0.1 m plume. `impact_fuze`: it seats on whatever it strikes
  and goes off `fuse_s` (0.033 s, two ticks) later. The fly header per grenade is now x, y, fuse, heading, kind
  (0 grenade, 1 rocket, 2 rocket burning).
- Law tests `crates/play/tests/rocket.rs`: lit at 114.8 m/s, burn-out 299.8, gained 184.9 against Tsiolkovsky's
  184.8; motor energy (kinetic gained + heat) closes to 1e-3, soot too; booster heat and placement; seats at the
  face of rock, steel and packed sand and goes off two ticks later.
- Page: tile 6, digit 6, the body drawn along its heading with the motor's flame (`public/viewer/rocket.js`).
- Browser, held 0.5 s level into concrete: 1.51 MJ, 9 cells broken + 103 loose, reach 14.6 cm, debris 109 m/s;
  wood: 15 cells + 201 loose, reach 20.5 cm. Stills `~/Movies/jelly-guns/round5-rocket-{concrete,wood}*.png`.
- The motor lights 11 m out; the default scene is about 7 m tall, so fired from inside it the rocket strikes before
  it lights (pad-check reports it, highest 224 px, rather than checking it).
End checks (247c146): gate green (170 passed); viewer-check, layout-check (5 sizes) clean; pad-check 85 of 85.
Frame with each held (guns-stills, concrete): rifle 8.33 ms mean (max 11.5), pistol 8.34 (13.7), shotgun 8.33
(14.6), laser 8.3, launcher 8.3, rocket 8.36 (14.7); 120 Hz vsync throughout, overlay tick under 0.05 ms.
Stills `~/Movies/jelly-guns/round5-{rifle,pistol,shotgun,laser,launcher,rocket}-*.png`.
Next:
- The air shock (#114): `air_j` is booked but pushes nothing yet; scaled-distance impulse on loose matter and water.
- Rockets: whether to keep the 11 m light-up (real) given the scene size; self-destruct off the top.
- Fixed (d87ba3b): a press's shot now counts against the rate; a 0.5 Hz rocket held 0.3 s fired twice (at the press and
  at HOLD_S 0.25 s). One blast now; pad-check 85 of 85.

### Round four: rebound, organic debris, dust (#166) -- hand-over

Robin, 4 Nov, on round three: "Shots off the concrete walls rebound way too much ... The debris looks good but a little
too calculated ... a mix of e.g. dust, small parts that might drift, larger parts that fall down again". Steps: 1
concrete rebound, 2 debris seeded from what the strike really throws, with scatter and three size classes, 3 dust and
muzzle smoke into the air grid, 4 verify. Commit and push after each.

- **Step 1, rebound (done)**. The round itself did not rebound at square incidence; what flew back was the fragment
  spray, whose axis was the normal plus half the round's reflection: straight back at the shooter for a square hit,
  at a 100 m/s median. Now fragments leave on the ejecta curtain, 45 degrees either side of the normal (Melosh 1989)
  with 0.3 rad scatter, the downrange side drawn more as the hit gets oblique (Gault and Wedekind 1978). The glance
  angle for breakable hard solids went from 22 to 10 degrees off the surface (critical angles of 5 to 9 degrees,
  AAFS 2018 B99 after Haag). `the_concrete_rebound_table` in `crates/play/tests/laws.rs`, rifle on concrete, share
  of fragment kinetic energy thrown back within 30 degrees of the round's path / fastest such, m/s:

  | incidence | before | after |
  |---|---|---|
  | 0 (square) | 57 % / 147 | 8 % / 112 |
  | 30 | 34 % / 147 | 16 % / 143 |
  | 45 | 16 % / 146 | 5 % / 89 |
  | 60 | 2 % / 123 | 1 % / 75 |
  | 70, 75 | glanced, kept 0.52, 0.55 of its speed | bores in, crater spray |
  | 80, 85 | glanced | glanced, kept 0.58, 0.62, left 10 degrees off the face |

- **Step 2, organic debris (done)**. Fragments are seeded at what the strike really throws: the pixel centres the 3D
  cavity cut (ground) or the grains the round pushed, each placed between two random seeds with 0.7 px jitter. Speeds
  are lognormal about the budget's mean (sigma 0.7, clipped at 2.5 times, renormalised to the kinetic energy budget;
  stands in for Housen and Holsapple 2011's speed spread); 15 % go wild, 0.35 to 1.3 rad off the curtain. The overlay
  (`public/viewer/debris.js`) flies three classes by drag only: dust (20 to 80 microns, Stokes, settles at g tau and
  sways, 1.5 to 3.5 s, three motes a fragment as the stand-in for the undrawn fines), chips (quadratic drag, fall,
  stop where they land) and chunks from 4 mm (ballistic, spinning, bounce 0.3 off the matter, lie once slower than
  40 px/s). Landing reads `GpuView::occupancy()` at most every 0.15 s. Rebound table after step 2, KE share within 30
  degrees back / fastest / share within 15 degrees: 0: 21 % / 213 / 0 %; 30: 18 % / 123 / 7 %; 45: 18 % / 123 /
  11 %; 60: 12 % / 123 / 11 %; 70, 75: 11 % / 123 / 2 %; 80, 85 unchanged. The 30-degree share rose because the
  scatter now reaches past the curtain; within 15 degrees (straight back at the shooter) it stays at 0 to 11 %, from
  30 % in round three. Median fragment speed, rifle: concrete 66 m/s (was 103), sand 20, snow 40; pistol 61, 17, 32.
- **Step 2 frame cost**, `node tools/guns-stills.mjs <url> <material> <png> rifle <below> 2` (rifle held 2 s, mean /
  max ms per frame): concrete draw 0.82 / 2.08 (round three 0.30 to 0.42), debris step 0.10 / 1.19, debris draw
  0.68 / 1.31, occupancy 0.75 / 1.02 over 14 reads, 120 fps held, 870 fragments and 1383 motes alive (caps 900 and
  1400). Snow and lava within 0.1 ms of that. Stills: `~/Movies/jelly-guns/round4-{concrete,snow,lava}.png`.
- **Step 3, fines and smoke into the air (done, a labelled reuse)**. `crates/play/src/impact/puff.rs`: event kind 6,
  PUFF (x, y, cloud radius px, soot kg, heat J), which `strike.rs` `fly` hands to the engine's air through
  `Live::puff` -> heat.rs `puff` (up to 8 a tick in the heat tool's block from word 12) -> air.wgsl `absorb`, spread
  by (1 - d²)² over the cloud, tallied in a tenth tally word (`AirReading::puffed_kg`), the heat with the tool's.
  A crater's fines: `debris().fines` of the 3D cavity (0.01 for broken ground, falling with wetness, none from loose
  matter; TASTE VALUE), the slab's share of a 15 cm cloud (3 s / 4 r = 0.075), entered as the soot mass that hides as
  much light (fines of 2.5 micron radius, 3 Q / 4 rho r with Q 2, against soot's 8600 m²/kg). Muzzle smoke: 0.2 % of
  the propellant as soot and 10 % of its 4 MJ/kg as heat, slab share likewise (TASTE VALUES). Rifle: fines 1.22 mg
  soot-equivalent a hit on concrete (none in sand or snow), smoke 0.45 mg and 90 J a shot; pistol 0.39 mg, 0.06 mg,
  12 J. GPU test `crates/harness/tests/gpu_puff.rs` (`--features gpu`): asked 1.220 mg, put and held 1.222 mg after
  2 s; the warm smoke's centroid rose 0.17 m in 2 s, the cold fines stayed. The REUSE: drawn in the smoke's grey, so
  the fines read faintly on the dark backdrop (`round4-concrete-after.png`); nothing settles (right for fines under
  10 microns over seconds, wrong over minutes). The overlay's dust motes stay as the coarse, settling fraction.
- **Step 4, verify**: gate green at 978c5aa plus the loop-ceiling fix (159 passed, 0 failed, 2 ignored); branch viewer
  rebuilt at 6f8ab36; viewer-check clean, layout-check ok at five sizes. Rifle held 2 s then 4 s after (mean / max ms
  a frame over the whole run): concrete overlay draw 0.41 / 1.74, frame 8.33 / 10.9, 120 fps, 50 puffs; snow 0.46 /
  2.13, 8.33 / 13.1; lava 0.45 / 2.22, 8.33 / 10.2. Mid-burst on concrete draw 0.75 / 2.05, 863 fragments and 1374
  motes alive. The air pass running after the first shot did not move the frame time. Stills
  `~/Movies/jelly-guns/round4-{concrete,snow,lava}{,-after}.png`.
- **Next**: an air dust quantity of its own (NQ 6 -> 7: air.wgsl, airview.wgsl, heat.wgsl `AIR_NQ`, air.rs), coloured
  by the material and settling at its Stokes speed, to replace the SOOT reuse; then the overlay motes could thin.

### Round three: impacts in 3D, fragments, dust (#166) -- hand-over

Robin, 4 Nov: rounds went too far through concrete, and one pistol round into snow dented it and wobbled the pile.
The world is one pixel slab of an extruded 3D world, and the impacts now treat it so.

- **Grains** (`impact/push.rs`): the round's lost momentum is shared over the sphere of pixels about its nose;
  the slab keeps its column's share, 0.079 at the 10 px reach (3s/4R), and the rest belongs to the slices either
  side. `Strike::p_slice` is that share; the momentum law test compares the pushes against it. Liquid keeps the 2D
  share (its crown and splash are as Robin approved them).
- **Ground** (`impact/crater.rs`): no breaking along the march. A run of ground gets a cone crater about the normal,
  volume = energy spent / `impact_pa` (ADR 0064), base radius 2.5 times its depth (taste value, checked against
  Forrestal et al. 1994's crater depth of about 2 calibres), plus a calibre tunnel; sampled 64 points a pixel into
  the slab; a cell breaks once the cavities in it fill half of it, else the damage carries. `Strike::carved` holds
  the 3D cavity, the slice broken out, and the cavity's matter outside the slab (`spray_kg`, the fragment budget).
- Measured (`cargo test -p jp-play -- --nocapture the_crater_table`; `node tools/guns-pile.mjs <url> snow pistol`):

| | before | after |
|---|---|---|
| rifle into concrete, cells broken by rounds 1, 2, 3 | 1 a round (round 1 measured) | 0, 1, 2 |
| rifle into concrete, 3D crater | -- | 56 g, 1.5 cm deep, 7.5 cm across, 33 g outside the slab |
| pistol into concrete | 0, 1, 1 | 0, 1, 1 (crater 18 g, 1.0 cm deep, 4.9 cm across) |
| push speed in snow from 1 m, rifle / pistol | 6.0 (cap) / 6.0 (cap) m/s | 2.5 / 1.9 m/s |
| big snow pile, pistol: share moving > 0.05 m/s at 0.25 s / 1 s | 3.8% / 1.8% (1.7% creep before) | 0.4% / 0.2% (0 before) |
| sand pile, pistol, same | 2.2% / 0% | 0.1% / 0% |

- **Fragments** (`impact/spray.rs`, event kind 5, drawn by `guns.js`, never simulated): up to 64 a strike, sizes by
  number from Turcotte 1986's power law (D 2.5), speeds at the budget's mean sqrt(2 ke / M), ke the ADR 0064 ejecta
  share (0.15) of the break energy outside the slab; snow and powders (granular, under 800 kg/m3) get 0.4 from just
  under the surface (taste band); liquids throw droplets with 0.02 of the entry zone's energy, at most 5 m/s (taste,
  visual only), molten ones glowing and cooling. Steel: 18 sparks a stop, 8 a ricochet, falling. The overlay flies
  them under gravity and quadratic drag (Cd 1). The drawn fragments are a sample by number, so most of the budget's
  mass is undrawn (rifle into concrete: 64 drawn, 3.4 g of 33 g, median 102 m/s; sand 0.1 g of 481 g, 33 m/s; snow
  67 m/s); the undrawn rest is meant to be the fines, step 3's dust. Fragments do not collide with the matter; their
  short life hides it.
- **Debris from properties, wetness seam** (Robin, 4 Nov): how broken matter flies is `spray::debris(kind, density,
  wetness)` in `crates/play/src/impact/spray.rs`, from the family and bulk density, never a material name. Every caller
  passes wetness 0.0 today (identical to before). When a particle carries a wetness (#165, #153), pass the struck
  particle's at the three calls: `sprays` in `impact.rs` (grains, liquid) and `crater::carve` (ground). Dry snow puffs
  from under the surface; wet snow's clods grow (CLUMP_GROWTH 4, taste) and its blast falls to the eject share; past
  SLUSH_WETNESS 0.7 (taste) it splashes as droplets. Still keyed by name: the overlay's molten glow (`MOLTEN` regex in
  `public/viewer/guns.js`); it should come from the matter's temperature.
- **Step 4 so far**: gate green at 8930556 (157 tests), viewer-check and layout-check pass on `/b/guns/`. Stills
  (rifle, 2 s held): `~/Movies/jelly-guns/round3-{concrete,snow,lava}.png`, from `tools/guns-stills.mjs`, which also
  times the overlay. Overlay per frame with the trigger held, mean/worst ms: concrete tick 0.05/1.2, events 0.01/0.18,
  draw 0.30/0.94; snow 0.22/2.1, 0.02/0.24, 0.37/0.71; lava 0.07/1.1, 0.02/0.24, 0.42/1.2. Frame 8.3 ms mean at
  120 fps throughout, 700 to 900 fragments alive.
- **Next**: step 3 is not started: dust and muzzle smoke into the air grid. No spare tracer in air.wgsl, so reuse
  SOOT and say so. Design: a `Heat::soot(x, y, r, kg)` pending injection in `crates/gpu/src/heat.rs` on the pattern
  of `warm()`/`light()` (sets `pending`, turns the pass on, consumed in `encode()` through the `tool` buffer), a
  `Live` wrapper beside `Live::warm` (`crates/webgpu/src/lib.rs`), called after a strike with `Carved::undrawn_kg`
  times a fines share from `debris()` (a field to add there, falling with wetness), and at the muzzle for the
  propellant. Stokes settling is not in the air grid; note it or add a fall term for SOOT. Then rebuild the viewer
  (`tools/build-web.sh`, `branch-viewers.sh --build guns`) and time the injection with the trigger held.

### Tracer and muzzle flash (#143)

Checked 4 Nov with tools/flash-still.mjs, which reads the gun overlay every animation frame after one shot (a screenshot
misses a 50 ms flash): the tracer reads as a thin faint streak that fades over about 60 ms with a few sparks; the first
flash version (core 3 px, petals 7 to 13, pulse 0.22) read as modest, so it was made bigger and brighter.

Tracer: a 1 px core with a 3 px bright head, additive, gone in 0.06 s (about 3 frames); a faint 3 px line along the
whole path for the air the round displaced; 3 to 5 one-pixel sparks left along it. Flash: two frames (0.05 s), a white
core (radius 4.5 px), 3 to 5 petals of 13 to 22 px fanned along the aim, a wide faint additive light pulse, 4 to 6 sparks, then a smaller smoke puff.
There is no engine glow hook for these, so the pulse is drawn on the overlay and lights nothing. Sources, none of them
authoritative (searched 4 Nov 2026): a one-frame or two-frame flash with a random rotation, in a 2D sprite tutorial
https://irc.pcper.com/pixel-muzzle-flashes-sprite-effects.html; Linear Dodge (additive) for the flash and only on the
frames it shows, https://www.premiumbeat.com/blog/ace-the-art-of-muzzle-flashes-in-final-cut-pro-x ; a tracer as a
short collapsing streak lasting about 100 ms, hot white-yellow fading to smoke, https://forum.babylonjs.com/t/ideas-for-a-bullet-trail-tracer-and-impact-effects/292 ;
tracers as glowing soft additive trails, https://realtimevfx.com/t/help-how-to-make-semi-realistic-bullet-trails/21954 .

## 2. Laser (#111)

- It is a beam of power P (W) and diameter d.
- Energy goes into matter as heat through the heat system (ADR 0045):
  - absorbed along the ray by each material's absorptance
  - melting and vaporising through the phase changes that already exist (ADR 0057)
  - stone needs a melt point, which lava already implies
- **"Velocity affects laser strength"** is read as the sweep speed: energy per area is P / (d v), so a slow sweep
  burns deeper. The speed of light is not a variable here. This is the reading to confirm with Robin.
- The look is a bright core with glow (ADR 0083), and the vapour comes off as smoke or steam.

## 3. Rockets (#112)

- A rocket is a body with mass, thrust and burn time: an RPG-7 class, 2.6 kg at about 115 m/s, motor to about
  300 m/s.
- The smoke trail is exhaust put into the air grid as hot gas and soot (ADR 0052), so it rises, drifts and fades by
  the air's own physics.
- The fuze is impact: on contact it detonates at once.
- Embedding comes before detonation: the nose goes in by ADR 0066's deceleration for the frames before the fuze.

## 4. Grenades from a launcher (#113)

- 40 mm, 0.23 kg, 76 m/s, about 32 g of explosive by default.
- In flight it is a body: it bounces and rolls through ADR 0017's contact and friction, not the page's fixed
  coefficients (review finding 6, #19).
- It embeds when the impact force beats the material's strength: soft ground or sand takes it, rock bounces it.
- It flashes three times, then detonates.

## 5. Explosions (#114): the core of it

A charge of W kg TNT equivalent releases W x 4.184 MJ.

The plan is **scaled-distance blast loading with occlusion, plus cratering and water, in an energy account**.
Rejected: a fully compressible air solve, which costs too much for this budget.

- **Blast:**
  - Peak overpressure and positive-phase impulse come from Kingery-Bulmash fits as functions of the scaled
    distance Z = R / W^(1/3) (Hopkinson-Cranz).
  - The impulse is delivered over the positive phase as force on matter cells, along rays from the centre.
  - It is attenuated by what each ray crosses, so a wall shadows what is behind it.
- **Cratering:** a packed cell breaks when the impulse or pressure exceeds its strength (ADR 0064 and 0066). Broken
  cells become loose debris with the momentum they were given. Crater size is checked against empirical scaling,
  apparent crater radius about 0.8 W^(1/3) m in dry soil for a surface burst.
- **Water:** the impulse goes into the pressure solve as a source at the burst, a short volume injection for the
  gas bubble. The water then lifts, a plume and a spray dome come from the momentum, and the bubble rises.
- **Air:** the fireball and smoke go into the air grid as hot gas, and a flash goes into the look. The pressure
  wave is not drawn: this is a 2D sandbox, and the debris shows it.
- **Fragments:** the existing frag rounds in `guns.toml`, flown as rounds.
- **Accounting:** kinetic energy handed to matter plus heat plus broken-bond work must not exceed the charge's
  energy. Each mechanism has a band. A test fails on any total that rises.

## 6. Wind (#115)

Robin, 4 Nov: *"need to also incorporate wind here to affect projectiles"*.

- **The source is the air grid (ADR 0052).** Its stable-fluids velocity is already there. Wind is a far-field
  velocity: a setting, a slider in the weapons group (m/s, signed, with optional gusts from a seeded noise in
  time), applied where air enters the box at its sides and top in `air.wgsl` `vat`. The air then flows round
  terrain and blocks by its own solve, so there is shelter behind a hill and speed-up over a crest.
- **Projectiles feel the air they are in.** Drag uses the velocity relative to the local air, sampled from the
  grid at the round's position: F = 1/2 rho C_d A |v - u| (v - u). Nothing else changes, so:
  - a rifle round barely drifts over the sandbox's tens of metres, as it should
  - a grenade at 76 m/s drifts visibly
  - a rocket weathervanes into the wind while the motor burns (the fin force acts behind the centre of mass)
  - fragments, which are light and slow, drift most
- **Free, through the same grid:** the rocket's smoke trail, the fireball and blast smoke drift and shear with it.
- **The laser is not moved by wind.** Its vapour plume is, which carries the glow and the smoke off the burn.
- **Not in this step:** wind pushing loose matter (sand, spray, water surface). It is the same coupling, a drag
  term on particles from the air velocity, but it touches the whole world and its budget; ticket it separately.
- **Measure:** crosswind drift of a 7.62 round at 100 m against published drift tables, and grenade drift against the drag model computed by hand.

## Measures (cases)

- Penetration depth by round and material, against published values.
- Laser burn depth against P / (d v).
- Rocket trajectory and trail rise.
- Grenade embed or bounce by material.
- Crater radius and depth against W^(1/3) scaling.
- Water plume height.
- Crosswind drift by round, and smoke-trail drift with the air.
- The blast energy ledger.
- A speed guard in every blast case, and the frame budget for a 1 kg burst.

## Order

The explosion model (5) first, because rockets and grenades both need it. Then bullets (1), whose penetration model
is shared with embedding. Then rockets (3) and grenades (4). The laser (2) is independent and can run alongside. Wind (6) goes in with the first flown round, since it is a term in the same drag.
