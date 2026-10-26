# Build plan: the character (#11) and the guns (#12)

For an implementer who has not seen the conversation that produced it. The design is ADR 0065
(`docs/adr/0065-character.md`), the evidence `docs/research/2026-10-26-character-and-guns.md`. Read both first, then
`docs/learnings/rapier.md`, then `crates/bodies/src/lib.rs` and `crates/webgpu/src/strike.rs` (how the game layer
reads the world). Do not read `~/Projects/pixel-game`, `pixel-game-2` or `pixel-game-3`.

Rules that apply to every step:

- Commit and push each step when its numbers pass; `git add` your own files only (other agents share the working
  copy). Descriptive messages, no attribution of any kind. `tix note pixel-game-4#11` (or #12) with the numbers.
- Constants in SI with units and a source in a comment or the TOML. Data in `data/`, not code.
- Real physics to scale (Robin, 2026-10-26; engine-design G11): the box, the rig, the gun and every round move by
  summed forces and impulses on real masses, integrated at the engine's `tick_s` in lockstep with the world. No
  velocity is assigned outside a reset, no unitless kick. Feel is tuned through physical quantities (leg force,
  friction, torque caps), never by overriding the result.
- Every loop has a fixed ceiling. Nothing non-finite reaches the GPU: check the mask and every pose before use; a
  non-finite rig resets to the standing pose and logs once.
- A test is a physical law or a measured target from ADR 0065's table. Fixed seeds. Native tests first
  (`cargo test -p jp-character`), the browser only to look.
- Files under 400 lines. New crate `crates/character` (`jp-character`), added to `[workspace.dependencies]`.
- Steps 1 to 3 need no physics and can be built and tested alone. Guns G1 and G5 can go before the rig if a step
  is blocked.

## 1. Skeleton data and the crate

Files: `data/character.toml`, `crates/character/Cargo.toml`, `src/lib.rs`, `src/skeleton.rs`.

```
# data/character.toml
height_m = 1.75     # source: Winter 2009, segment fractions
mass_kg = 75.0
[[segment]]  name="pelvis" parent=""  length_m=0.12 mass_kg=10.65 com=0.5 radius_m=[0.12,0.12]
...          (the ADR's table, all 15; left and right as two entries with side="near"/"far" by default facing)
[[joint]]    child="thigh_l" min_deg=-30 max_deg=120 torque_n_m=250
[tone.stand] w_rad_s=25 zeta=1.0 root_n=[250,220] assist_n_m=60
...
```

```
struct Segment { name, parent: Option<usize>, length_m, mass_kg, com, r0_m, r1_m }
struct Joint   { child: usize, min_rad, max_rad, torque_n_m }
struct Skeleton { segments: Vec<Segment>, joints: Vec<Joint>, tone: Tone }
fn load(toml) -> Result<Skeleton>   // validates: parents precede children, limits min<max, all finite, masses > 0
fn pose_fk(&Skeleton, angles: &[f32], root: Pose2) -> Vec<Pose2>   // forward kinematics in the plane
```

Verify: total mass 75.0 +- 0.05 kg; FK of the zero pose gives hip height 0.928 +- 0.005 m, shoulder 1.432 +- 0.005,
crown 1.75 +- 0.01; COM of the standing pose 0.97 to 1.00 m. A malformed TOML fails with the field named.

## 2. Planar tools: IK, inertialization, raster

Files: `src/ik.rs`, `src/inertial.rs`, `src/raster.rs`.

```
// two-bone, law of cosines; bend sign fixed per joint (knee back, elbow down)
fn two_bone(root, target, l1, l2, bend_sign) -> (a1, a2, reached: bool)
    d = clamp(|target - root|, |l1 - l2| + 1e-4, l1 + l2 - 1e-4)
    a2 = acos((l1^2 + l2^2 - d^2) / (2 l1 l2))   // interior
    a1 = atan2(target - root) - bend_sign * acos((l1^2 + d^2 - l2^2) / (2 l1 d))
// spine: one CCD pass over three links, at most 8 iterations

// inertialization, Bollo 2018: on a switch, offset x0 = old - new, v0 = old_vel - new_vel;
// decay with a quintic over t1 (0.15 s), x(t) added to the new target each tick
struct Inertial { x0, v0, a0, t, t1 }   fn sample(&mut self, dt) -> f32

// raster: round cone SDF per segment, smooth min k = 0.02 m, into at most 160 x 160 px
fn raster(poses, skeleton, gear, pixel_m, light_dir) -> Mask { w, h, x0, y0, px: Vec<u8> }  // 0,1 body,2 far,3 rim,4 eye
```

Verify: IK end effector within 1e-4 m of any reachable target over 10 000 random targets; unreachable targets clamp
with `reached = false`, never NaN (try targets at 0 and at 10 m). Inertialization: value and velocity continuous at
the switch (jump under 1e-6), offset exactly 0 at t1. Raster: a single capsule's pixel count within 3 % of its area
/ pixel^2 at 1.5 and 3 cm; the standing figure at 3 cm is 57 to 59 px tall; the mask never exceeds 160 x 160.

## 3. The controller on the pixel grid

Files: `src/ground.rs`, `src/controller.rs`.

```
trait Ground {                     // implemented by the game over sim.world + Game.loose, and by a test grid
    fn solid(&self, x: i32, y: i32) -> bool
    fn loose(&self, x: i32, y: i32) -> Option<u16>      // material id of loose matter, liquids included
    fn pixel_m(&self) -> f32
}
struct Controller { pos_m, vel_m_s, size: (0.45, 1.70 | 0.95), grounded, coyote_s, buffer_s, crouched }
fn tick(&mut self, intent: Intent, ground: &impl Ground, terrain_force: [f32;2], extra_force: [f32;2], dt)
    m = 75 kg + carried                                     // from data/character.toml
    N = contact normal force (m g on flat ground, m g cos(slope) on a ramp, 0 airborne)
    target_vx = intent.move * (walk 1.4 | run 3.5 | crouch 0.8) m/s
    F_drive = clamp(m (target_vx - vx) / tau_drive, +-mu_material N)   // traction is friction-limited:
                                                            // ice slips, mud and sand hold less, air has none
    F = F_drive + m g + terrain_force + extra_force          // extra: recoil, hits, blasts (N, or N s / dt)
    v += F / m * dt                                          // semi-implicit Euler at tick_s
    jump if (grounded or coyote > 0) and buffer > 0:
        J = F_leg * t_push  (impulse, N s), v.y += J / m     // F_leg, t_push in the TOML; 0.45 m apex
                                                            // falls out: J = m sqrt(2 g 0.45) = 223 N s at 75 kg
    sweep x then y in pixel steps (ceiling: |v| dt / pixel + 1 steps, at most 64):
        x blocked: try lifting 1..=ceil(0.09 m / pixel) px; take the first free; else stop vx
        y blocked: land, grounded = true
```

Verify on a test grid: steps up 3 px at 3 cm, refuses 4; walks a 45 degree ramp, slides off 50; jump apex 0.45 +- 0.02
m; coyote jump works 0.09 s after the edge, not 0.11; a buffered jump 0.1 s before landing fires on landing; run
reaches 3.5 m/s in 0.3 s on turf; a run released on a mu 0.1 surface slides v^2 / (2 mu g) +- 5%; a 15 kg pack
lowers the jump apex by the mass ratio; never inside a solid pixel over 10 000 random inputs.

## 4. The articulation API in jp-bodies

Files: `crates/bodies/src/rig.rs` (new), a few lines in `lib.rs` to own and step rigs. This is engine code; it gets
its own short ADR (the next free number after 0067) when it lands, citing 0065; it adds `rig_caps` (per-tick torque caps), `rig_link_mass` and an angular-impulse call, which the enemy (ADR 0067) needs.

```
pub struct RigSpec { links: Vec<LinkSpec { parent, anchor_parent_m, anchor_child_m, shape: RoundCone, mass_kg,
                     limits_rad, torque_n_m }> }
impl Bodies {
    pub fn add_rig(&mut self, spec, root_pose) -> RigId          // MultibodyJointSet, RevoluteJoint per link,
                                                                 // set_limits, MotorModel::AccelerationBased,
                                                                 // self contacts off, collides with ground and bodies
    pub fn rig_targets(&mut self, id, angles: &[f32], w: &[f32], zeta: &[f32])   // set_motor_position(a, w^2, 2 zeta w)
                                                                                // and set_motor_max_force(torque)
    pub fn rig_root(&mut self, id, force_n: [f32;2], torque_n_m: f32)            // the root spring and assist
    pub fn rig_impulse(&mut self, id, link, point_m, impulse_n_s)                // recoil, blasts
    pub fn rig_pose(&self, id) -> Vec<(pos_m, angle_rad, vel_m_s, spin)>         // per link
    pub fn remove_rig(&mut self, id)
}
```

Spike first (half a day, kept as a test): the same 15-link rig as a multibody and as impulse revolute joints, dropped
limp from 1 m onto flat ground, and held standing by motors. Pick the multibody unless its numbers are worse.

Verify: in free fall the COM accelerates at 9.81 +- 0.05 m/s^2; limp drop: total mechanical energy never rises tick
to tick (beyond 0.1 J of solver noise), joint limits held within 2 degrees, no link separation (multibody: by
construction; impulse joints: under 2 mm); 100 drops with random poses: no non-finite values, no link through the
ground. Forces are reset after each step (the rapier learning).

## 5. Standing: tone, PD tracking, the root spring

Files: `src/tone.rs`, `src/rig.rs` (the character's side: maps skeleton to `RigSpec`, applies the root spring).

```
root spring: F = clamp(k (hip_box - pelvis) + c (v_box - v_pelvis), cap_x 250 N, cap_y 220 N)
    k = 75 * 6^2 = 2700 N/m, c = 2 * 75 * 6 = 900 N s/m   // soft: the cap is reached at about 9 cm, not 5 mm
assist: tau = clamp(kp (upright - pelvis_angle) - kd spin, +-60 N m)
reaction on the controller: extra_force = -F                        // fed to step 3's tick
```

Verify: standing still for 10 s: COM 0.97 to 1.00 m, pelvis drift under 5 mm, root spring vertical force under 30 %
of body weight on average (the legs carry it); switching the spring off, the rig stands for at least 1 s on motors and
balance (after step 8; record the number now as a baseline).

## 6. Clips

Files: `tools/character/bake_clips.py` (Blender, offline), `data/character/clips/{walk,run,crouch_walk,stumble,
fall_protect,getup_prone,getup_supine}.toml`.

```
in Blender (MCP execute_blender_code, or blender -b -P): import a Quaternius UAL glTF (CC0),
for each clip: for each joint in the skeleton map: world rotation -> parent-relative -> project onto the sagittal
plane (rotation about the body's lateral axis) -> resample to 32 keys over the cycle -> write TOML
[clip] name, source_url, licence="CC0", loop=true, stride_m (from the root's travel over the cycle)
[[key]] phase=0.0 hip=... knee=... ankle=... shoulder=... elbow=... lumbar=... thoracic=... neck=...
```

If Blender or the pack is unavailable, key the walk by hand from Winter's normal-gait curves and say so in the file:
hip +30 degrees at heel strike to -10 at toe-off; knee 5 at heel strike, 15 to 20 in loading, near 0 in midstance,
60 to 65 at peak swing; ankle 0 at heel strike, -7 to -10 in loading, +10 late stance, -15 to -20 at toe-off.

Verify: each clip loads; looped clips close (first and last key within 1 degree); walk clip at its own speed gives a
stride of 1.4 to 1.6 m and cadence 100 to 120 steps/min when played kinematically.

## 7. Gait: phase, stride warping, foot planting

Files: `src/gait.rs`, `src/state.rs` (the locomotion state machine of the ADR's layer 2).

```
phase += ground_speed / stride_length(speed) * dt         // by distance, not time
stride_length(v) = clip.stride_m * (v / clip.speed) ^ 0.5 // warping, cadence and stride share the change
pose = sample(clip, phase); on heel strike lock foot_world; during stance IK the ankle to foot_world
swing foot target = probe ground column ahead (at most 64 px) at the predicted landing x
pelvis_y -= max(0, ik_shortfall)
state switch -> Inertial per joint
```

Verify, kinematic (rig as a puppet, no physics): stance foot slide exactly 0 on flat and under 1 cm on a 20 degree
slope; walk speed from input 1.3 to 1.4 m/s with cadence 100 to 120; run 3 to 4 m/s, 150 to 180, flight present;
walk to run at 2.1 +- 0.2 m/s with hysteresis (no flicker in a slow ramp: one switch each way).

## 8. Gait on the ragdoll, with balance

Files: `src/balance.rs`.

```
torso and swing hip tracked in the world frame; tau_stance_hip = -tau_torso - tau_swing_hip
swing hip target = clip + c_d * d + c_v * v      // start c_d 0, c_v 0.2 (SIMBICON walking), tune here
capture point x_cp = x_com + v_com * sqrt(z_com / g); beyond the foot: step; beyond a stride: stumble
```

Verify, now physical: the measures of step 7 hold within the same bands; foot slide under 0.5 cm a step on flat;
COM excursion 4 to 5 cm walking, 6 to 10 running; double support 15 to 25 %; a 40 N s shove at the thorax standing
recovers within two steps, 80 N s falls; 60 s of walking and running with random input: no fall on flat ground.

## 9. Fall, down, get-up

Files: `src/fall.rs`.

```
fall if root spring saturated 0.2 s, or an impulse > 60 N s, or capture point beyond a stride
fall: spring off, tone.fall, arms target toward the ground along travel, chin tuck
down: pelvis speed < 0.4 m/s for 0.3 s; prone if chest normal points down
get-up: tone ramps over 0.2 s; track getup_prone|supine keys by time; spring off until both feet bear 60 % weight
the controller box follows the pelvis while not standing
```

Verify: 20 falls from random shoves and drops, each ends standing in 1.2 to 2.0 s from settling, none over 4 s;
the arms touch first in at least 80 % of forward falls; no non-finite state; the box never ends inside ground.

## 10. Terrain: sand and mud

Files: `src/terrain.rs`; mud in `data/materials.toml` with its own ADR (a thick liquid, ADR 0046/0047).

```
per foot: depth under the sole from Ground::loose down to the first solid (at most 64 px)
support: solve p = (k_c / b + k_phi) z^n for z with p = foot_load / foot_area; foot sinks to z
drag (moving): F = -sign(v) * scale_material * area_in_matter * z * (rho g)      // RFT, linear in depth
mud: + viscous -c v on the shank; suction on lift: up to cohesion * foot_area (5 kPa * 0.026 m^2 = 130 N),
     released over 2 cm of rise
the sum of the foot forces -> the controller's terrain_force; each foot's share -> its link as a force for the tick
```

Bekker values per material go into `data/materials.toml` as optional fields (sand: n 1.1, k_c 0.99, k_phi 1528.43;
snow: n 1.6, k_c 4.37, k_phi 196.72; mud: n 1.0, k_c 2, k_phi 263, fitted; Wong via the research note).

Verify: standing sinkage in dry sand 2.6 +- 0.5 cm, in snow 26 +- 4 cm, in mud 10 +- 2 cm; mud to the shin: walk
input gives 0.4 to 0.7 m/s, knee peak flexion above the flat-ground walk's, no fall over 30 s; walking out of mud
onto ground recovers 1.3 m/s within 1 s.

## 11. On screen: the stamp, GpuView, the demo

Files: `crates/webgpu/src/character.rs` (new, the glue), a few lines in `lib.rs`; `public/demo/demo.js` replaces the
box figure; `tools/demo-check.mjs` gains the character's numbers.

```
GpuView::character_intent(move, run, crouch, jump, aim_rad, fire)
GpuView::character_state() -> [x, y, vx, vy, state, com_y, ...]       // the probe
GpuView::character_mask() -> bytes                                     // palette-indexed, drawn by the page
each tick, before sim.step: character.tick(&ground_view, &mut sim.bodies, dt); raster; stamp the mask (values > 0)
```

The page draws the mask at world pixels: 1 ink, 2 a step lighter, 3 the rim colour, 4 white. Input only otherwise.

Verify: `node tools/demo-check.mjs` passes with the new probe (walk speed, mask height 57 to 59 px at 3 cm, no
non-finite); wading into the pool lifts the water around the legs (the stamp's push is non-zero on wet faces);
`jp budget` stays green with the stamp inside the bodies line; rig CPU under 1 ms a tick in wasm (measure with
`performance.now()` around the call over 60 s).

## 12. Turn, crouch, jump, land

Files: `src/state.rs`.

Verify: turning mirrors the pose with momentum about the pelvis kept (x velocities negated, speed unchanged) and
only under 0.5 m/s; crouch lowers the COM to 0.6 to 0.7 m; a jump lands with knee flexion of 30 to 50 degrees and no
fall; landing from 1.5 m flexes deeper and stumbles; from 3 m falls.

## Guns (#12)

### G1. Gun data and recoil

Files: `data/guns.toml`, `src/gun.rs`.

```
[[gun]] name="carbine" mass_kg=3.4 length_m=0.84 muzzle_m_s=920 projectile_kg=0.004 charge_kg=0.0017
        rate_hz=11 bore=[...] grip=[...] handguard=[...] stock=[...] port=[...] eject_m_s=3 source="..."
J = projectile_kg * muzzle + charge_kg * 1.5 * muzzle         // free recoil, SAAMI
on fire: rig_impulse(gun_link, bore_point, -J * bore_dir)
```

The gun is a link of the rig: welded by stiff motors to the trigger hand, the support hand IK'd to the handguard, the
stock pulled to the shoulder by a soft spring (k for 1 cm under 100 N).

Verify: gun alone in free space: momentum after the shot equals J within 1 % (6.0 N s carbine, 14 N s shotgun);
standing shot: shoulder 1 to 3 cm back, muzzle rise 2 to 5 degrees, box under 2 cm (carbine); shoulder 3 to 8 cm, box
2 to 6 cm, no fall (shotgun); 1 s of carbine fire at 11/s: no fall, rise recovers within 0.3 s of the last shot.

### G2. Rounds along the real bore

The round's origin and direction come from the gun link's pose at the shot, not the input angle. Aim is a capped PD
torque on the gun toward the aim angle (the wrists), 20 N m.

Verify: the spread of a 10-round burst grows with the rate (measured at 5/s and 11/s); the first round lands within
0.5 degree of the aim at rest.

### G3. Muzzle flash and smoke (page)

One frame, star with a forward cone, size from the charge; skipped one shot in eight. Smoke: a few dim particles
drifting at 0.3 m/s, gone in 0.5 s.

Verify from the recorded frame series (data, not screenshots): flash pixels present in exactly one frame a shot.

### G4. Cases

Brass in `data/materials.toml` (8500 kg/m^3, its own ADR); on fire, `live.place_moving` a case of 2 x 1 px (6 g) at
the port, velocity 3 m/s right and forward of the shooter plus the gun's velocity.

Verify: one case a shot, cases come to rest on the ground within 2 s, particle count rises by exactly the cases.

### G5. Drag

In the page's flight: v' = -k v^2 dt, k from `guns.toml` (5.56: 0.00118 /m; buckshot 0.004 /m, estimated).

Verify: a carbine round loses 1.1 % +- 0.2 % of its speed over 10 m.

### G6. Grenade

Robin's choice (ADR 0065, open item 2). Real: 0.23 kg at 75 m/s, impact fuse armed after 14 m. Lob: 22 m/s, 1.6 s,
called a hand grenade in the HUD.

Verify: the flight follows the ballistic arc within 1 px over 2 s.

### G7. Silhouettes

Each gun's outline as a polygon in `guns.toml`, from its real dimensions, rasterized on its link into the figure's
mask.

Verify: the carbine is 27 to 29 px long at 3 cm; both hands touch it (hand link within 1 px of the grip and
handguard points) in idle, walk, run and aim.

## After the steps

Update `STATE.md`, `docs/backport.md` (the ADR's row), ADR 0065 to accepted with the measured numbers, and close #11
and #12 with the commits.
