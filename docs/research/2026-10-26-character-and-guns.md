# Character and guns: what to build, what to borrow (2026-10-26)

For tickets #11 (the character) and #12 (the guns). Robin: "sweep - find all areas where an oss solution will be
better e.g. gun physics, player physics. player char must be ik and capable of realistically e.g. falling and getting
up, getting slightly stuck in mud and struggling to walk, being knocked back slightly by recoil, realistic walk run
animations, must not look like cheap 2015 flash ragdoll but look into modern char skeleton algos, research, 2D side
view but use 3D modelling if it helps." And: "gun doesn't look realistic."

The decision this feeds is ADR 0065 (`docs/adr/0065-character.md`); the build order is `docs/plans/character-build.md`.

## Where we start

- `public/demo/demo.js`: the figure is a 7 x 22 px box with a circle head and a rectangle gun, axis-separated
  collision against `view.occupancy()`, a 1 to 3 px step-up, run 110 px/s, jump 230 px/s. No animation, no recoil.
- At the sandbox's 1.5 cm pixel the figure is 33 cm tall. A 1.75 m adult is 117 px, half the 220 px world. STATE
  already plans a coarser game pixel of 3 to 5 cm; at 3 cm the adult is 58 px and a carbine 28 px, which is the
  scale the rest of this note assumes. Robin's call (ADR 0065 lists it).
- Rounds are real (ADR 0064): mass and speed through `GpuView::strike`. The guns that fire them are not: no recoil,
  a 0.05 s radial-gradient flash, no cases, a grenade at 22 m/s on a timer.
- Bodies are rapier2d `=0.35.3` on the CPU (ADR 0017, 0041, 0042), stamped into the GPU matter as moving terrain,
  with the matter's push coming back a tick or three late. The CPU keeps a mirror of the ground
  (`sim.world.material_at`); loose matter is on the GPU and reaches the CPU as `Game.loose`, a few frames old.

## The bar: what "not a 2015 flash ragdoll" means

The flash ragdoll is a passive chain: limp joints, no muscle, no balance, collapses like a coat. The look Robin wants
is a body that is always trying: it holds itself up, puts a foot out when pushed, braces against recoil, gets its
hands down when it falls and works its way back up. That is an **active ragdoll**: a physically simulated body whose
joints are driven toward a target pose by motors, with a balance strategy on top. The target pose comes from
animation (keyed or captured) and procedural correction (IK, foot placement). How the shipped games split that:

| game / system | body | target pose | balance | source |
|---|---|---|---|---|
| Euphoria (GTA IV, RDR) | full physics | behaviour controllers | dynamic balancer, protective fall | [wiki](https://en.wikipedia.org/wiki/Euphoria_(software)) |
| Overgrowth | physics on demand | ~13 key poses, procedural blend | procedural | [Rosen, GDC 2014](https://gamedeveloper.com/design/video-an-indie-approach-to-procedural-animation) |
| Rain World | soft procedural limbs | none; IK to terrain | none needed | [Unity blog](https://unity.com/en/blog/exploring-procedural-design-rain-world) |
| Inside | animation, physics bodies for the huddle | keyed clips | animation | [GDC 2017](https://gdcvault.com/play/1024126/Huddle-up-Making-the-SPOILER), [Playdead](https://blog.playdead.com/articles/inside_presentations/inside_publications.html) |
| Half Sword, Exanima | full active ragdoll | motor targets from input | physics | [wiki](https://en.wikipedia.org/wiki/Half_Sword); Exanima forum-grade only |
| Gang Beasts | weak-motored ragdoll | input | weak root spring | no technical source found |
| Helldivers 2 | animation, ragdoll on hit, get-up | clips | ragdoll then clip | [patch 1.002.101](https://mp1st.com/title-updates-and-patches/helldivers-2s-latest-update-1-002-101-enables-emotes-flying-slots-balance-changes/), [millenium](https://www.millenium.org/news/411157.html) |
| Wobbledoll (Tencent, GDC 2023) | full active ragdoll | mocap tracked by an RL policy | learned | [80.lv](https://80.lv/articles/wobbledoll-developing-an-advanced-full-body-ragdoll-system/) |
| Noita | rigid pixel bodies, sprite player | sprite | none | [80.lv](https://80.lv/articles/noita-a-game-based-on-falling-sand-simulation/) |

Inside's boy is the visual reference for Limbo/Inside: animation-led with physics where the world touches him. Half
Sword and Wobbledoll are the reference for "knocked about and still trying". Gang Beasts and Human Fall Flat are the
look to avoid for a soldier: too floppy, which is low motor gain, not physics as such.

## Locomotion control: the options

| method | what it is | 2D proven | data | cost to build | verdict |
|---|---|---|---|---|---|
| SIMBICON (Yin, Loken, van de Panne 2007) | state machine of target poses, PD joints, swing hip placed by linear feedback on COM position and velocity | yes, robust to pushes | 4 states, a dozen gains | small | **take** for balance and foot placement ([paper](https://www.cs.ubc.ca/~van/papers/2007-siggraph-simbicon.pdf), [page](https://cs.ubc.ca/~van/papers/Simbicon.htm)) |
| Stable PD (Tan, Liu, Turk 2011) | PD evaluated at the next step's state, so high gains stay stable | yes | none | free with rapier's implicit motors | **take** (it is what rapier's joint motors already do) ([paper](https://www.cc.gatech.edu/~turk/my_papers/stable_pd.pdf)) |
| Tracking mocap with PD + root assist ("hand of god") | joint targets from a clip, a force-limited spring holds the pelvis to the animated root | yes | clips | small | **take**, the root spring is released past a force limit, which is what makes the stumble and the fall |
| DReCon (Bergamin et al. 2019) | motion matching drives a kinematic target, an RL policy corrects it | 3D | hours of mocap, training | large | not now ([Ubisoft](https://montreal.ubisoft.com/en/drecon-data-driven-responsive-control-of-physics-based-characters/)) |
| SuperTrack (Fussell et al. 2021) | learned world model, supervised policy | 3D | mocap, training | large | not now ([page](https://theorangeduck.com/page/supertrack-motion-tracking-physically-simulated-characters-using-supervised-learning)) |
| AMP (Peng et al. 2021) | adversarial motion prior, RL | 3D | mocap, GPU training | large | not now ([arXiv](https://arxiv.org/abs/2104.02180)) |
| Learned Motion Matching (Holden 2020) | kinematic, compressed matching | n/a | mocap | medium | no: kinematic only, and a 2D side view needs few clips |

The learned methods give the best results in 3D, but each needs a training pipeline and a simulator that matches
rapier step for step; a change to the solver retrains the policy. Our body moves in a plane with about 15 degrees of
freedom; SIMBICON was demonstrated in exactly that setting. If the hand-built controller plateaus, DReCon's split
(a kinematic target plus a correction) is the upgrade path, and the layer boundary in ADR 0065 is drawn so that a
policy could replace the balance layer alone.

## Transitions, IK, get-up

- **Inertialization** (Bollo, GDC 2018, [vault](https://www.gdcvault.com/play/1025165/Inertialization-High-Performance-Animation-Transitions)):
  switch the target pose at once and decay the offset with a quintic over 0.1 to 0.3 s. No cross-fade of two clips,
  which in a side view shows as the sliding, mushy blend of cheap animation. A dozen lines a joint; write our own.
- **Stride and orientation warping** (Unreal's pose warping, [docs](https://dev.epicgames.com/documentation/en-us/unreal-engine/pose-warping-in-unreal-engine)):
  scale the clip's stride to the actual ground speed so the planted foot does not skate; tilt the stance to the
  slope. Our own, a few lines.
- **IK**: in a plane, a two-bone chain (hip-knee-ankle, shoulder-elbow-wrist) has a closed-form solution by the law
  of cosines, with the bend direction fixed by the joint limit. FABRIK ([Aristidou](https://www.andreasaristidou.com/FABRIK))
  and CCD are for long chains; the spine is three links and can take a single CCD pass. No library: the 2D analytic
  solver is 30 lines and the crates on offer are 3D (below).
- **Get-up**: real young adults get up from the floor in roughly 1.5 to 4 s (Alexander et al. 1997,
  [J Am Geriatr Soc](https://deepblue.lib.umich.edu/bitstream/2027.42/111267/1/j.1532-5415.1997.tb03088.x.pdf), no
  single figure); Helldivers 2's players complain about long get-ups, so the game target is 1.2 to 2 s. The method:
  wait until the ragdoll's speed drops, classify prone or supine from the chest's orientation, ramp the motor gains
  up over 0.2 s, and track a short keyed get-up sequence (hands under, knee up, push) with the root spring off until
  the feet carry weight. Frezzato, Tangri, Andrews 2022 do it with RL ([Eurographics](https://diglib.eg.org/handle/10.1111/cgf14636)),
  Wobbledoll blends to a kinematic clip once settled; the keyed-pose tracker is the cheap version of both.

## Terrain: sand and mud underfoot

The demo has nothing between solid and empty. The real answer has two parts.

- **Sinkage, Bekker**: pressure under a plate of width b at depth z is p = (k_c / b + k_phi) z^n. Wong's values
  ([SBMAC](https://proceedings.sbmac.org.br/sbmac/article/download/4643/4704/9082), [arXiv 1901.10667](https://arxiv.org/pdf/1901.10667)):

  | soil | n | k_c kN/m^(n+1) | k_phi kN/m^(n+2) | sinkage, 75 kg on one foot 0.26 x 0.10 m |
  |---|---|---|---|---|
  | dry sand | 1.1 | 0.99 | 1528.43 | 2.6 cm |
  | sandy loam | 0.7 | 5.27 | 1515.04 | 0.3 cm |
  | heavy clay | 0.13 | 12.7 | 1555.95 | about 0 |
  | snow | 1.6 | 4.37 | 196.72 | 26 cm |

  (p = 735 N / 0.026 m^2 = 28.3 kPa; z = (p / (k_c/b + k_phi))^(1/n); my arithmetic.) Snow at 26 cm is the deep-snow
  wade; dry sand at 2.6 cm is a beach. Mud is not in Wong's table and not in `data/materials.toml`.
- **Drag while moving, resistive force theory**: Li, Zhang, Goldman 2013 ([Science, arXiv 1303.7065](https://arxiv.org/abs/1303.7065))
  show that the force on a plate moving through grains is the sum over its surface elements of a stress depending on
  depth, orientation and direction of motion, linear in depth. A foot and shin are two plates; summing two elements a
  limb is cheap. Their coefficient tables are for poppy seeds and glass beads; we fit one scale factor per material.
- **Mud**: a new material, a thick liquid in ADR 0046's sense, with Bekker parameters chosen so a standing adult sinks
  about 10 cm (n 1.0, k_c 2 kN/m^2, k_phi 263 kN/m^3, fitted to the target, not measured), a viscous drag on the
  shank and a suction that resists lifting the foot, capped at cohesion times the foot's area (5 kPa x 0.026 m^2,
  about 130 N). The struggle is then emergent: the foot is held, the root spring pulls the pelvis forward, the trunk
  pitches, balance puts the other foot out, which also sinks.

## The character controller: rapier's or our own

rapier2d 0.35.3 ships `KinematicCharacterController` (checked in the registry source): shape-cast movement with
slide, autostep, slope limits and snap-to-ground, translation only
([guide](https://rapier.rs/docs/user_guides/rust/character_controller)). Autostep is off by default since 0.19 because
it costs several casts. The problem is what it can see: colliders. Our ground is per-chunk rectangle compounds
rebuilt as it breaks, and loose sand, mud and water are GPU particles with no collider at all. A controller on the
pixel grid reads the CPU ground mirror and the `loose` map directly, steps 1 to 3 px without casts, and is what Noita
and the Kaigen notes (`~/Projects/kaigen-game-1/docs/CHARACTER.md`) both do. **Write our own; use rapier for the
ragdoll.**

## Anthropometrics (the skeleton's data)

Winter / Dempster segment fractions (via the [BMClab notebook](https://nbviewer.jupyter.org/github/BMClab/bmc/blob/master/notebooks/BodySegmentParameters.ipynb)):
mass as a fraction of body mass, length as a fraction of height H.

| segment | mass | length | COM from proximal |
|---|---|---|---|
| head and neck | 0.081 | (0.182 to crown) | |
| thorax | 0.216 | | |
| abdomen | 0.139 | | |
| pelvis | 0.142 | | |
| upper arm | 0.028 | 0.186 | 0.436 |
| forearm | 0.016 | 0.146 | 0.430 |
| hand | 0.006 | 0.108 | 0.506 |
| thigh | 0.100 | 0.245 | 0.433 |
| shank | 0.0465 | 0.246 | 0.433 |
| foot | 0.0145 | 0.152 | 0.50 |

Hip height 0.530 H, shoulder 0.818 H. Joint ranges (typical clinical values): hip flexion 120, extension 30; knee 0 to
135; ankle dorsiflexion 20, plantarflexion 50; shoulder flexion 180, extension 60; elbow 0 to 150; neck about 45 each
way.

Gait: walk to run at Froude number 0.5 ([wiki](https://en.wikipedia.org/wiki/Transition_from_walking_to_running)),
v = sqrt(0.5 g L), 2.1 m/s for a 0.93 m leg. Walking 1.3 to 1.4 m/s at 100 to 120 steps/min, double support about 20 %
of the cycle, centre of mass rising and falling 4 to 5 cm. Running 3 to 4 m/s at 150 to 180 steps/min, a flight phase,
6 to 10 cm of vertical travel.

## Guns

What the rounds already get right (ADR 0064) is mass and speed. What reads as fake is everything around the shot.

| thing | real | demo | fix |
|---|---|---|---|
| free recoil | m_gun v_r = m_b v_m + m_c v_gas, v_gas 1.2 to 1.75 v_m (SAAMI; [Outdoor Life](https://www.outdoorlife.com/articles/guns/rifles/2007/09/calculate-recoil-energy/)) | none | impulse into the gun body, through the arms |
| 5.56 (M855) | 4.0 g at ~920 m/s, ~1.7 g charge: ~5.8 N s, a 3.4 kg carbine at 1.7 m/s, ~5 J | 4 g at 900 m/s | add the charge mass, recoil |
| carbine rate | M4 cyclic roughly 700 to 950 rpm (unverified range) | 660 rpm | fine; keep 11/s or raise to 13 |
| 12 ga 00 buck | 9 x 3.5 g at ~404 m/s, ~14 N s, a 3.5 kg gun at ~4 m/s, 25 to 30 J | 9 x 3.5 g at 400 m/s | recoil; the shooter rocks back a few cm |
| 40 mm M406 | 74.7 m/s from the M203, arms at 14 to 27 m, point-detonating, 5 m casualty radius ([wiki](https://en.wikipedia.org/wiki/United_States_40_mm_grenades), [GlobalSecurity](https://www.globalsecurity.org/military/systems/munitions/m406.htm)) | 0.23 kg at 22 m/s, 1.6 s timer | real launcher at 75 m/s impact fuse, or call the 22 m/s lob a hand grenade, which is what it is |
| muzzle flash | primary, intermediate and secondary flash all within ~4 ms ([Telops](https://www.telops.com/wp-content/uploads/2022/08/characterization-of-small-arms-muzzle-flash-using-high-speed-thermal-infrared-imaging.pdf), [wiki](https://en.wikipedia.org/wiki/Muzzle_flash)) | 0.05 s radial gradient, 3 frames | one frame, a star-shaped flash and a forward cone, never round; occasionally skipped |
| gas and smoke | a puff from the muzzle, drifting | none | a short puff; in the engine's air grid later |
| cases | ejected right and forward of the shooter, 3 to 4:30 o'clock on an AR (forum-grade), a few m/s | none | engine particles: cases that bounce and lie on the ground |
| drag | 5.56 loses ~100 m/s over 100 m, k ~ 0.00118 /m | none | v' = -k v^2 per step, 1 % over a 10 m screen: two lines |
| the gun | M4 0.84 m extended, 3.4 kg; held at the shoulder pocket and the handguard | a rectangle at the waist | gun as a body in the rig, two-hand IK, silhouette from its real outline |

Ballistics libraries: the `ballistics-engine` Rust crate (MIT/Apache) was created 2025-08-14 and has 108 versions,
the newest of 2026-10-20: neither established nor past the 14-day rule. py-ballisticcalc is LGPL and Python. G1 and
G7 drag tables are US BRL public domain if a long-range weapon ever needs them. At a 10 m screen the drag is a
rounding error; **write the two lines, borrow nothing.**

## OSS sweep: animation, rigs, IK, rendering, data

| candidate | what | licence | version, date | verdict |
|---|---|---|---|---|
| rapier2d | physics, multibody joints with motors and limits, `PdController`, KCC | Apache-2.0 | `=0.35.3` pinned (0.36.0 exists) | **use** for the ragdoll; already a dependency (ADR 0017) |
| Spine runtimes | 2D skeletal animation | needs a Spine Editor licence, not FOSS ([licence](https://eu.esotericsoftware.com/spine-runtimes-license)) | 4.3.13 | no |
| DragonBones | 2D skeletal animation | MIT | 5.6.200, 2022, abandoned | no |
| ozz-animation | sampling, blending, skinning, C++17, wasm tested | MIT | | no: we sample a handful of joint curves; the Rust port is MPL-2.0 |
| three.js | live 3D render in the page | MIT | 0.186.1, 2026-09-24, ~20 MB | no for now: the silhouette is flat (ADR 0062); revisit with the game renderer (ADR 0063) |
| closed-chain-ik (JS) | IK solver | Apache-2.0 | 0.0.3, 2023 | no: 3D, early, page-side |
| `k` crate | kinematics, IK | Apache-2.0 | 0.32.0 | no: 3D on nalgebra, more than a planar two-bone needs |
| `fabrik` crate | FABRIK | | 0.1.0, 2021 | no: tiny and stale |
| `bevy_mod_inverse_kinematics` | IK | MIT/Apache | 0.12.0 | no: Bevy-only |
| `gltf` crate | glTF reading | MIT/Apache | 1.4.1, 11 M downloads | **not at runtime**: clips are baked offline to TOML; keep in mind for the Bevy/Kaigen renderer |
| Blender | rigging, retargeting, baking clips | GPL (the tool, not its output) | installed, MCP available | **use offline** to retarget, bake joint-angle curves and fit the silhouette |
| Quaternius Universal Animation Library 1 and 2 | rigged humanoid, walk, run, fall, get-up and more | CC0 | v2.0 renamed bones January 2026 ([page](https://quaternius.com/packs/universalanimationlibrary.html)) | **use** as the clip source; the .blend rig is in the paid tier, the FBX/glTF is free |
| CMU motion capture | thousands of clips | free incl. commercial products, not for resale ([dataset](https://paperswithcode.com/dataset/cmu-motion-capture)) | | **use** for gait reference curves and stumbles |
| Mixamo | rigs and clips | royalty-free in products, no raw redistribution, no ML training; maintenance mode | | fallback only; no raw files in the repo |
| LaFAN1 | Ubisoft mocap | believed CC BY-NC-ND (unverified) | | no: non-commercial |
| orangeduck/Motion-Matching | reference code | unverified | | read, do not vendor |

Nothing in the sweep is better than our own code for the controller, the gait, the IK, the inertialization or the
recoil; each is tens of lines in 2D and has to read the pixel world. The borrowed things are rapier (the solver), the
clip data (CC0 and CMU) and Blender (offline). That matches the house rule from 2026-10-20: libraries where small and
well kept, our own where the thing is the project's core.

## Rendering the figure

Two ways to get a 3D-built character onto a flat pixel screen:

1. **Bake sprites from 3D** (Dead Cells' approach): render every frame of every clip at every angle offline. Fixed
   frames cannot follow a ragdoll, so no.
2. **Shapes on the live skeleton**: each bone carries a tapered capsule (round cone) fitted offline to a 3D model's
   limb, and the silhouette is their smooth union, rasterized at world pixels every frame from the simulated pose.
   Gear (helmet, pack, rifle) are polygons fixed to bones. This follows the ragdoll exactly and is a few hundred
   pixels a frame. **Take.**

The look is Limbo/Inside: solid black, a one-pixel rim where a light source hits, a white eye glint, the far limbs
one step lighter so the legs read as two. The same mask goes to the matter as the moving body, so what you see is
what displaces the water.

## Recommendation

1. Gameplay body: our own swept-box controller on the pixel grid in Rust, reading the CPU ground and the loose map,
   with Bekker sinkage and RFT drag per foot. Not rapier's KCC.
2. Visible body: an active ragdoll of 15 segments in rapier2d's multibody joints, Winter's masses, clinical joint
   limits, implicit PD motors (stable PD for free), no limb-on-limb contacts, tied to the controller by a force-limited
   root spring.
3. Target pose: CC0 Quaternius and CMU clips baked offline in Blender to sagittal joint curves by phase, stride warped,
   two-bone IK for feet and both hands on the gun, inertialized transitions, SIMBICON foot placement for balance.
4. Fall and get-up as states of the same body: release the root spring past a force, soften, protect with arms,
   classify, track a keyed get-up in 1.2 to 2 s.
5. Recoil from the SAAMI impulse into a gun body held by the hands. Muzzle flash one frame. Cases as engine
   particles. A 40 mm launcher at real speed, or the lob renamed.
6. Render: smooth-union round cones per bone at world pixels, Limbo black with a rim, stamped into the matter.
7. A 3 cm game pixel so a person is about 58 px. Robin to decide.
8. Learned controllers (DReCon, AMP) later, if this plateaus; the layering allows replacing balance alone.
