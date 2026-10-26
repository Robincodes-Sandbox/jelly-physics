# 0065 The character: a grid controller leading an active ragdoll, drawn as a silhouette

Status: proposed, 2026-10-26 (tickets #11, #12). Robin: "player char must be ik and capable of realistically e.g.
falling and getting up, getting slightly stuck in mud and struggling to walk, being knocked back slightly by recoil,
realistic walk run animations, must not look like cheap 2015 flash ragdoll but look into modern char skeleton algos
... 2D side view but use 3D modelling if it helps"; "gun doesn't look realistic".

The survey behind this is `docs/research/2026-10-26-character-and-guns.md`; the build order is
`docs/plans/character-build.md`.

## Context

The demo's figure is a 7 x 22 px box with a circle head, moved by the page against `view.occupancy()`. At the
sandbox's 1.5 cm pixel it is 33 cm tall. It has no skeleton, no animation and no recoil; the gun is a rectangle at the
waist, the flash a 0.05 s radial gradient, and the grenade flies at 22 m/s on a timer.

What the engine offers a character: the CPU's mirror of the ground (`sim.world.material_at`), loose matter as a
particle map a few frames old (`Game.loose`), rapier2d bodies stepped 8 times a tick (480 Hz) with ground as
per-chunk compounds (ADR 0017, 0041), a body's mask stamped into the matter with the matter's push coming back
(ADR 0042, `BodyStamp`), and rounds with real mass and speed (ADR 0064).

## Decision

### Scale

The character is defined in SI: 1.75 m, 75 kg. At 1.5 cm a pixel that is 117 px, half the world's height; the game
demo moves to **a 3 cm pixel** (`pixel_size_m = 0.03` for the game's settings, the sandbox keeps 1.5 cm), where the
adult is 58 px and a carbine 28 px. Robin to confirm; nothing below depends on the number except the raster.

Everything is to scale and force-driven (Robin, 2026-10-26: *"do real physics to scale, calculate force, motion
etc"*): the box and every rig segment carry real masses, and their motion is the integral of the forces on them at
the engine's tick, in lockstep with the world (the clock decision on #17). Traction is friction-limited by the
material underfoot, a jump is an impulse from leg force, recoil and hits are impulses in N s. Nothing assigns a
velocity outside a reset, so the same numbers that move the world move the figure.

### Layers

One body, seven layers, each with one job, run once a tick except where said.

1. **Controller** (gameplay truth). A box 0.45 x 1.70 m (0.95 crouched) on the pixel grid: swept per axis against
   the CPU ground, step-up up to 0.09 m (3 px at 3 cm), slopes to 45 degrees walked, coyote time 0.1 s, a jump buffer
   of 0.12 s. Input sets a target speed; the box accelerates toward it at 12 m/s^2 on firm ground, less where the feet
   sink. Not rapier's `KinematicCharacterController`: that sees colliders only, and loose sand, mud and water are
   particles with none. The box is what shots, pickups and the camera use; the ragdoll is never consulted for
   gameplay except through the root spring's reaction (layer 4) and the fall (layer 6).
2. **Locomotion state machine**: idle, walk, run, crouch, jump, land, stumble, fall, down, get-up, plus an aim layer
   over the upper body. Walk to run at Froude 0.5, v = sqrt(0.5 g L) = 2.1 m/s for the 0.93 m leg, with hysteresis
   of 0.2 m/s. Transitions switch the target pose at once and inertialize the joint offset over 0.15 s (0.25 s into
   and out of crouch); no cross-fades.
3. **Gait** (procedural target pose). The walk and run are sagittal joint-angle curves over a phase, baked offline
   from CC0 clips (layer data below). Phase advances by distance, not time: phase rate = ground speed / stride
   length, stride length from the clip scaled by speed (stride warping), so the planted foot does not skate. Foot
   planting: at heel strike the foot's world position is locked; two-bone analytic IK holds it there until toe-off,
   and lands the swing foot on the pixel ground found by a column probe ahead. Pelvis height drops by the IK's
   shortfall on uneven ground. Arms: two-bone IK to the gun's grip and handguard points; the gun's pose is the aim.
4. **Active ragdoll** (the visible body). 15 segments in a rapier multibody (reduced coordinates, no joint drift,
   stable with the 0.45 kg hand holding the 3.4 kg gun), joint limits from the table below. Each joint's motor tracks
   the target angle: `set_motor_position(target, stiffness = w^2, damping = 2 z w)`, acceleration-based, with the
   motor's force capped at the joint's torque. rapier solves motors implicitly, which is stable PD (Tan, Liu, Turk
   2011) without our own integrator. Limbs do not collide with each other (`self_contacts_enabled = false`); in a
   side view the legs pass. Every segment collides with the ground chunks and with other bodies. The pelvis is tied
   to the controller's box by the **root spring**: a soft PD force toward the box's hip point (6 rad/s), capped at 250 N
   horizontally and 220 N vertically (0.3 m g, so the legs carry the weight), plus an assist torque on the pelvis
   toward upright capped at 60 N m. The spring's reaction goes back on the box divided by its mass (75 kg): this is
   how recoil, a blast or a stuck foot moves the gameplay body.
5. **Balance** (SIMBICON, Yin, Loken, van de Panne 2007). The torso and swing hip are tracked in the world frame; the
   stance hip takes the torque that balances them, tau_stance = -tau_torso - tau_swing. The swing hip's target
   angle is theta = theta_clip + c_d d + c_v v, d and v the COM's horizontal distance and velocity from the stance
   ankle, starting at the paper's walking values (c_d 0, c_v 0.2) and tuned in the harness. Standing, a push moves
   the capture point (Pratt et al. 2006, x_cp = x + v sqrt(z/g)); beyond the foot it triggers a step, beyond a
   stride it triggers the stumble state.
6. **Fall and get-up**. Fall when the root spring has been saturated for 0.2 s, when an impulse over 60 N s arrives,
   or when the capture point leaves a stride. Falling: the root spring lets go, gains drop to w = 6 rad/s, the arms
   take a protective target (hands toward the ground in the direction of travel), the chin tucks. Down: when the
   pelvis is below 0.4 m/s for 0.3 s, read prone or supine from the chest's angle. Get-up: gains ramp to the
   standing values over 0.2 s while the body tracks a keyed sequence (prone: hands under, knee up, push, stand;
   supine: sit, roll to a knee, push, stand), the root spring off until both feet carry 60 % of the weight; target
   1.2 to 2 s. The box follows the pelvis while down.
7. **Terrain under the feet**. For each foot, the material and depth under it come from the CPU ground and the
   loose map. Support is Bekker, p = (k_c / b + k_phi) z^n, with b the foot's width (0.10 m): the foot sinks to the
   depth where the pressure balances its share of the weight. While moving, the shank and foot take a resistive
   force linear in depth (resistive force theory, Li, Zhang, Goldman 2013), one scale per material. Mud adds a
   viscous drag and a suction against lifting the foot, capped at cohesion x foot area. The same forces, summed,
   slow the controller's box; the ragdoll's feet feel them where they are, which with the root spring is the
   struggle. Water stays the engine's: the figure's stamp gets buoyancy and drag through ADR 0042's coupling.

### Muscle tone

| state | w rad/s | z | root spring | assist torque |
|---|---|---|---|---|
| stand, walk, run | 25 | 1.0 | on | 60 N m |
| aim and fire (arms, trunk) | 35 | 1.0 | on | 60 N m |
| stumble | 15 | 0.8 | 100 N | 20 N m |
| fall | 6 | 0.6 | off | 0 |
| down (alive) | 4 | 0.5 | off | 0 |
| get-up | 6 to 25 in 0.2 s | 1.0 | off until the feet bear 60 % | 0 to 60 N m |
| dead | 0 to 2 | 0.3 | off | 0 |

Starting values, tuned in the harness against the measures below.

### Skeleton (data, `data/character.toml`)

1.75 m, 75 kg. Masses from Winter's fractions, lengths from his fractions of height, COM from the proximal end. Radii
are the side-view half-thickness, initial values to be refitted from the 3D model.

| segment | parent | length m | mass kg | COM | radius m (prox, dist) |
|---|---|---|---|---|---|
| pelvis (root) | | 0.12 | 10.65 | 0.5 | 0.12, 0.12 |
| abdomen | pelvis | 0.16 | 10.43 | 0.5 | 0.11, 0.11 |
| thorax | abdomen | 0.224 | 16.20 | 0.5 | 0.12, 0.13 |
| head and neck | thorax | 0.318 | 6.08 | 0.6 | 0.06, 0.10 |
| upper arm (x2) | thorax | 0.326 | 2.10 | 0.436 | 0.05, 0.04 |
| forearm (x2) | upper arm | 0.256 | 1.20 | 0.430 | 0.04, 0.03 |
| hand (x2) | forearm | 0.189 | 0.45 | 0.506 | 0.03, 0.025 |
| thigh (x2) | pelvis | 0.429 | 7.50 | 0.433 | 0.08, 0.055 |
| shank (x2) | thigh | 0.431 | 3.49 | 0.433 | 0.055, 0.035 |
| foot (x2) | shank | 0.266 | 1.09 | 0.50 | 0.04, 0.03 |

Total 75.0 kg; hip height 0.928 m (thigh, shank and 0.068 m of ankle), shoulder 1.432 m. Carried: rifle 3.4 kg as its
own body held by both hands, pack up to 15 kg fixed to the thorax (the mass moves the COM back and up, which balance
must handle).

Joint limits, degrees, positive is flexion (the distal segment rotating forward of the facing direction; for the
knee, backward). Torques are order-of-magnitude adult peaks, to be checked against a strength source before the ADR
is accepted.

| joint | min | max | torque N m |
|---|---|---|---|
| lumbosacral (pelvis-abdomen) | -15 | 40 | 200 |
| thoracolumbar (abdomen-thorax) | -10 | 30 | 150 |
| neck | -45 | 45 | 40 |
| shoulder | -60 | 180 | 80 |
| elbow | 0 | 150 | 70 |
| wrist | -70 | 80 | 20 |
| hip | -30 | 120 | 250 |
| knee | 0 | 135 | 250 |
| ankle | -50 | 20 | 180 |

Facing is a mirror: turning negates the joint angles and the x velocities about the pelvis, allowed only while
standing or below 0.5 m/s; faster, the run skids to a stop first. Which leg is near the camera follows the facing.

### Clip data

Offline, in Blender (the MCP is installed): retarget CC0 Quaternius Universal Animation Library clips (walk, run,
crouch walk, fall, get-up prone and supine, stumble) and CMU motion capture for gait reference, project each joint's
rotation onto the sagittal plane, resample to 32 keys over a cycle, and write them to `data/character/clips/*.toml`
with the source and licence in each file. The game loads TOML only; no glTF at runtime. Mixamo is not used (no raw
redistribution).

### Guns (#12)

- **Recoil** is free recoil: impulse J = m_b v_m + m_c v_gas on the gun body along the bore, backward, at the shot,
  with v_gas = 1.5 v_m. Carbine (5.56, 4.0 g at 920 m/s, 1.7 g charge): 6.0 N s. Shotgun (00 buck, 9 x 3.5 g at
  404 m/s, about 2.5 g charge): 14 N s. The gun body, held by the hands' joints and pressed to the shoulder, passes
  it into the arms and the thorax; muzzle rise comes from the bore sitting above the shoulder. Rounds leave along the
  gun body's real bore, so recoil spoils the next shot until the arms recover.
- **Gun data** in `data/guns.toml`: mass, length, the bore, grip, handguard and stock points on the outline, muzzle
  speed, projectile and charge mass, rate, ejection port and direction, and sources.
- **Muzzle flash**: one frame (two at most at 30 fps capture), a star with a forward cone, never a disc, from the
  three-phase flash all over in about 4 ms. A puff of smoke that drifts and fades over 0.5 s.
- **Cases** eject right and forward at 3 m/s with a spin as brass particles in the engine: they bounce, roll and lie.
  A brass material (8500 kg/m^3) joins `materials.toml`, with its own row.
- **Drag** on rounds: v' = -k v^2 with k = 0.00118 /m for 5.56, 0.004 /m for buckshot (estimated). One line in the
  page's flight.
- **Grenade**: the 40 mm launcher fires the M406's 0.23 kg at 75 m/s with an impact fuse that arms after 14 m; at a
  10 m screen that is an arming distance off the edge, so the demo keeps a lob at 22 m/s on a 1.6 s timer and calls
  it a hand grenade. Robin to choose.
- **Silhouette** from the real outline (M4: 0.84 m extended), drawn on its body, and both hands on it.

### Rust and page

| Rust (`crates/character`, `jp-character`, new) | page JS |
|---|---|
| skeleton and clip loading from TOML, the controller, state machine, gait, IK, balance, tone, terrain model, get-up, recoil, the raster | input to intents (move, crouch, jump, aim angle, fire) |
| the rig's bodies in the same rapier world as other bodies, via a new articulation API in `jp-bodies` | drawing the palette-indexed mask the Rust raster returns, the HUD |
| the figure's mask to the GPU stamp | the round's flight as today (ADR 0064), plus drag |
| harness measures, native tests | the `globalThis.demo` probe gains the character's numbers |

`GpuView` gains `character_intent(...)`, `character_state() -> Vec<f32>` and `character_mask() -> Vec<u8>`. The crate
has no GPU code and builds native, so its tests run without a browser.

### Dependencies

None new. rapier2d `=0.35.3` (Apache-2.0, ADR 0017) supplies multibody joints with motors and limits. IK, gait,
inertialization, Bekker, RFT and drag are each tens of lines in 2D and are written here. Rejected: Spine (proprietary
runtime licence), DragonBones (abandoned), ozz-animation (C++, more than we sample), the `k`, `fabrik` and
`bevy_mod_inverse_kinematics` crates (3D, stale or Bevy-only), three.js for now (the silhouette is flat, ADR 0062),
`ballistics-engine` (two months old, published within 14 days). Data: Quaternius UAL (CC0), CMU mocap (free in
products, not for resale). Tools: Blender, offline.

### The silhouette

Each segment is a round cone (two radii) and the figure is their smooth union, distance d = smin over segments with
k = 0.02 m, filled where d < 0, at world pixels, once a tick, into a box of at most 160 x 160 px (a 2.4 m figure at
1.5 cm). The mask's values: 0 empty, 1 body, 2 far limb (one step lighter), 3 rim (a pixel inside the edge facing
the scene's light), 4 eye. Gear
(helmet, pack, rifle) are polygons fixed to segments, rasterized into the same mask. Fitting: in Blender, the radii of
each segment are measured from a 3D model at its proximal and distal ends in side view and written back to the
skeleton TOML. Limbo/Inside black; the rim is the only light on the figure. The same mask, values over 0, is the
moving body stamped into the matter, so the water parts around what is drawn.

## Measures (physical laws are the tests)

In `crates/character/tests/` (native) and `crates/harness` (`jp character`, against the GPU stamp), each scenario a
fixed seed, sampled every tick.

| measure | how | target | source |
|---|---|---|---|
| walk speed, cadence | flat ground, walk input, 10 s | 1.3 to 1.4 m/s, 100 to 120 steps/min | gait literature |
| run speed, cadence | run input | 3 to 4 m/s, 150 to 180 steps/min, flight phase present | gait literature |
| walk to run | ramp input | switch at 2.1 +- 0.2 m/s | Froude 0.5 |
| double support | walk | 15 to 25 % of the cycle; 0 in the run | gait literature |
| foot slide | stance foot's horizontal travel from heel strike to toe-off | under 0.5 cm a step on flat, under 1 cm on a slope | below a pixel |
| COM height | stand; walk; run | 0.97 to 1.00 m standing; 4 to 5 cm excursion walking; 6 to 10 cm running | Winter; gait literature |
| balance | 40 N s shove at the thorax while standing | recovers in a step or two, no fall; 80 N s falls | capture point |
| get-up time | from settled prone and supine, 20 random falls | 1.2 to 2.0 s, never stuck over 4 s | gameplay; Alexander 1997 for the real 1.5 to 4 s |
| recoil, carbine | one shot standing; sustained 11/s for 1 s | shoulder 1 to 3 cm back, muzzle rise 2 to 5 degrees, box under 2 cm | estimate, to be checked against video |
| recoil, shotgun | one shot standing | shoulder 3 to 8 cm, box 2 to 6 cm, no fall | estimate |
| momentum | gun body free in space, fire | gun momentum = J within 1 % | conservation |
| sinkage | standing in dry sand; in mud | 2.6 +- 0.5 cm; 10 +- 2 cm | Bekker, Wong's sand; the fitted mud |
| mud speed | walk input in mud to the shin | 0.4 to 0.7 m/s, visible high knees, no fall | gameplay |
| finiteness | every scenario | no non-finite pose, velocity or mask value ever; a non-finite rig resets to standing and logs | the freeze rule |
| cost | 60 s of play | under 1.0 ms CPU a tick in wasm for the rig; the stamp inside the bodies line | `data/budget.toml` |

## Budget

The rig is CPU work like all bodies (ADR 0041): 15 links in one multibody, 8 substeps a tick. The GPU sees one more
stamped body; it stays inside the `bodies` line (0.3 ms) or takes from the reserve, and moves the number in the same
commit. Every loop in the raster and the controller has a fixed ceiling (the mask's 160 x 160, 8 IK iterations of the
spine, 64 px of probe); the mask is checked finite before it is stamped.

## Consequences

- The demo's box figure goes; the probe's numbers change.
- `jp-bodies` gains an articulation API (a multibody built from a spec, motor targets in, link poses out), the
  first joints in the engine.
- Ground breaking under a foot must wake the rig and refresh its contacts (rapier learnings: removing a collider
  wakes neighbours).
- Mud and brass are new materials with their own ADRs when built.
- A learned controller (DReCon's split) could later replace the balance layer alone.

## Open for Robin

1. The game pixel: 3 cm (adult 58 px) or keep 1.5 cm (117 px in a 220 px world).
2. The grenade: a real 40 mm at 75 m/s, or the 22 m/s lob as a hand grenade.
3. The rate of fire: 11/s as now or 13/s (780 rpm).

## CPU backport

Small. The rig, the controller and the raster are CPU code already and read the CPU world; on the CPU sandbox the
loose map is the CPU particles themselves, not a readback, and the figure's mask is a CPU body's mask in ADR 0041's
coupling. The cases and mud follow their materials. Row in `docs/backport.md`.
