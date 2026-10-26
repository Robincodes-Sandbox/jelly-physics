# Build plan: the enemy (#37), on impacts by force (#36)

For an implementer who has not seen the conversation that produced it. The design is ADR 0067
(`docs/adr/0067-enemy.md`) on ADR 0066 (`docs/adr/0066-impacts-by-force.md`); the evidence is
`docs/research/2026-10-26-impacts-and-enemies.md`. Read those, then ADR 0065 and `docs/plans/character-build.md`
(the rig this stands on), then `crates/webgpu/src/strike.rs` (today's impacts). Do not read `~/Projects/pixel-game`,
`pixel-game-2` or `pixel-game-3`.

Rules that apply to every step:

- Commit and push each step when its numbers pass; `git add` your own files only (other agents share the working
  copy). Descriptive messages, no attribution of any kind. `tix note pixel-game-4#36` or `#37` with the numbers.
- SI everywhere, every constant in a table with a unit and a source or the words "fitted to" and what (rule 7.1).
  Every clamp is an invariant, a derived bound or a dated workaround with a ticket (rule 7.2).
- Real physics to scale (G11): rounds, debris and segments move by forces and impulses on real masses at `tick_s`.
  No velocity is assigned except a fragment taking the velocity of the matter it came from.
- Every loop has a fixed ceiling, counted when reached. Nothing non-finite reaches the GPU or rapier; check and log.
- Tests are physical laws or the measured targets in the ADRs, native first (`cargo test -p jp-play`), fixed seeds,
  the browser only to look.
- Files under 400 lines. Game rules live in `crates/play` (`jp-play`, #14); create it in step I1 if #14 has not.

**What can go first.** I1 to I5 (impacts) need nothing from the character build and are the base of everything.
E1 to E4 need only I1 to I3. E5 onward needs the rig: character-build steps 1, 2, 4 and 5 for E5; 7 to 9 for E6
to E9; 11 for E10. Do I1 to I5, E1 to E4 while the character is built.

## I1. Material columns, projectile rows, the crate

Files: `data/materials.toml`, `crates/materials/src/lib.rs`, `data/guns.toml` (create if ADR 0065 G1 has not),
`crates/play/Cargo.toml`, `src/lib.rs`.

```
# materials.toml, per row (values and sources: ADR 0066's table)
resist_pa = 1.0e6              # R_t; source: bearing strength, estimate
resist_linear_pa_s_m = 6.47e5  # B; fitted to 7.62 M61 AP in dry sand, 198 mm (Materials 2020 13:5243)
resist_drag = 0.65             # C; Moxnes et al. 2016
compressive_strength_pa = 1.0e6
toughness_j_m3 = 0.0           # 0: no work criterion
jam_speed_m_s = 0.5            # packed only; to be measured (step I4)
# impact_pa stays until I4, then goes

# guns.toml
[[projectile]] name="5.56 M855" mass_kg=0.004 diameter_m=0.0057 length_m=0.023 speed_m_s=940
               strength_pa=2e8 area_cap=1.7 cd_air=0.30   # area_cap fitted to 7.62 ball in sand, 126 mm
[[projectile]] name="7.62 M80" ...  name="fragment" mass_kg=0.0005 ... strength_pa=1e9 area_cap=1.0
```

New rows: gel (test), aluminium plate 5083, servo fill, electronics, power cell, actuator, hide, flesh, bone, scrap,
meat. Each with `source`.

Verify: every row loads; every new column finite and non-negative; a test lists rows whose `resist_pa` is 0 and
which are not liquids or gases (should be none); `cargo test -p jp-materials`.

## I2. The force law and the march, on a plain grid

Files: `crates/play/src/resist.rs`, `src/projectile.rs`, `tests/penetration.rs`, and a CPU `Matter` over a `Vec`
grid in `tests/common/grid.rs`.

```
fn stress(m: &Material, v) -> Pa = m.resist_pa + m.resist_linear * v + 0.5 * m.resist_drag * m.density * v*v
fn step(p: &mut Projectile, m: &Material, ds, dir) -> Step {
    let s = stress(m, |p.v|)
    if s > p.strength { p.area += (p.a0 * p.area_cap - p.area) * min(1, ds / p.length) }
    let f = p.area * s * immersion(p)                 # immersion: 0..1 over one diameter (contact)
    let dE = f * ds
    let v2 = |p.v|² - 2 dE / p.mass
    if v2 <= 0 { dp = p.mass * p.v; p.v = 0; return Step { dp, dE: ½ m |v|², stopped } }
    dp = p.mass * (p.v - new_v)                       # new_v along dir_force (contact) or p.v̂
    ...
}
fn march(p, matter: &mut impl Matter, dt, ledger) {
    let n_max = ceil(V_MAX * dt / (s/2))              # derived from the fastest row; counted if hit
    for _ in 0..n_max { cell = matter.at(px); ...; step; handoff(step, matter, ledger); if stopped break }
}
```

Verify (bands from ADR 0066): 7.62 ball into a deep sand bed 126 mm ± 30 %; AP 198 ± 20 %; 5.56 M855 8 to 18 cm;
5.56 in 3 m of water reaches 1/e speed in 0.8 to 1.4 m; fragment at 1500 m/s into sand 3 to 8 cm; into steel the
5.56 stops within one pixel. Each at 3 cm and at 1.5 cm pixels: depths agree within 5 % (the law is in metres, the
grid only samples it).

## I3. Contact, ricochet, the hand-off and the ledger

Files: `src/resist.rs` (contact), `src/handoff.rs`, `src/ledger.rs`, `tests/conservation.rs`, `tests/ricochet.rs`.

```
contact: f = immersed fraction; dir = normalize((1-f) n̂ + f (-v̂)); Jt limited by tan(friction_angle) * Jn
         ricochet if v·n̂ turns positive before f = 1
handoff(dp, at, matter, ledger):
    kernel = 3x3 (1/2, 1/12 edges, 1/24 corners)
    for (cell, w) in kernel:
        match matter.at(cell) {
            Loose | Liquid  => placed = matter.impulse(cell, w * dp)       # returns what it could not place
            Static | Packed => ledger.to_ground += w * dp
        }
    splash (loose, liquid): first ring outward at H&H speed v(x) = C1 U (x/a)^(-1/mu);
        the same momentum added forward to the cells ahead; scale down if Σ p²/2m > dE
    over v_solver: grow kernel to 5x5, 7x7; then lift to a flying fragment (≤ lift_per_tick); then ledger.unplaced
```

`v_solver = substeps_affordable * cfl * cell_m * tick_hz`, read from data/budget.toml and settings.toml.

Verify: for 10,000 seeded hits (random round, angle 0 to 89°, material, pixel size): `|Δp_round - Σ applied -
ledger| < 1e-4 |p0|`; kinetic energy handed out ≤ energy lost at every step; no grid pixel over `v_solver`; ricochet
off water for a lead round under 4° to 8° grazing and entry above; off sand under 5° to 10°; a 0.23 kg sphere at
10 m/s on concrete rebounds at the material's restitution ± 0.05. All finite.

## I4. Matter for the GPU: the impulse word; strike.rs to glue

Files: `crates/webgpu/src/live.rs` (or wherever `Live::kick` is), `pour.wgsl`, `crates/webgpu/src/strike.rs`,
`crates/webgpu/src/matter.rs` (new, the adapter), `data/materials.toml` (drop `impact_pa`).

```
eraser word kinds: Erase | SetVelocity (kept for resets only) | AddImpulse { px, py }
pour.wgsl, end of tick: for particles in rect: v += (p / m_rect) where m_rect = Σ particle mass in the rect,
                        computed in a first pass; if m_rect == 0 count the impulse as returned
impl Matter for LiveAdapter { at: authoritative ground + loose map; impulse: AddImpulse rect; break_cell: ADR 0064's
                              cell break and place_moving }
```

Measure `jam_speed_m_s` here: place packed sand, apply rising impulses to one pixel, record the speed at which it
leaves its neighbours over 20 seeds; write the median and the method into the row.

Verify: the GPU and the CPU grid agree on depth for the I2 cases within one pixel; impulses returned (empty rects)
appear in the ledger; `ERASE_RECTS` overflow counted, never silent; the harness's blast scenarios still pass mass
(`mass_error_share` under 1 %); the viewer guard reads `v_solver`.

## I5. Grenades and fragments through the same march; bands

Files: `crates/play/src/projectile.rs` (fuse, burst), `public/demo/*` (the page loses its bounce, draws what jp-play
returns), `data/game-bands.toml` (with the harness agent: say what changes and why).

```
grenade: Projectile { mass 0.23, diameter 0.055, area_cap 1, restitution from the material it meets, fuse }
burst: N fragments (data), Gurney speed (estimate, see research), directions from the counter RNG keyed
       (grenade id, "frag", i); each a Projectile in the same list
```

Verify: a grenade lands on sand and stays within 5 mm of the surface; bounces off concrete by restitution; enters
water and slows by its decay length; 200 fragments' momentum sums to zero within 1e-4 of one fragment's; the bands
named in ADR 0066 (vmax_peak, ejecta_p90, flight_peak_m_s, water_peak_m_s, rifle_cells_per_shot, splash_px) rewritten
with their new reasons; a new `momentum_ledger_share` band under 1 %.

## E1. Enemy tables

Files: `data/enemies/robot.toml`, `data/enemies/zombie.toml`, `crates/play/src/enemy/table.rs`.

```
[body]   height_m=1.90 mass_kg=110 skeleton="character"   torque_scale=1.6   # mass x length ratio
         gait="walk" trunk_flex_deg=0
[layers] skin_depth_m=0.03 skin="aluminium_5083" fill="servo_fill" frame="steel" frame_radius_frac=0.3
[[component]] name="processor" segment="head" at=[0.6,0.0] radius_m=0.06 volume_m3=1.5e-3
              material="electronics"   # toughness 1.5e6 J/m3 -> 2.25 kJ
              effects=[{kind="cognition"}, {kind="lethal"}]
[[component]] name="drive_l" segment="thigh_l" at=[0.85,0] radius_m=0.05 volume_m3=1e-3 material="actuator"
              effects=[{kind="torque", joints=["hip_l","knee_l","ankle_l"]}]
[curves] torque=[[1,1],[0.6,0.8],[0.3,0.35],[0,0.05]] ...      # ADR 0067's table
[brain]  sense_m=25 attack_m=[6,15] approach_m_s=1.0 lost_s=3
[[weapon]] gun="arm_blaster" mount="mount_l" segment="forearm_l"
```

Verify: both tables load; HP derived equals ADR 0067's (processor 2.25 kJ, core 6, drives 3, mounts 2.4); every
`segment` and `joint` name exists in the skeleton; every curve monotone in h; a missing material fails at load with
its name.

## E2. Damage and effects, pure

Files: `crates/play/src/enemy/damage.rs`, tests inline.

```
struct Health { damage_j: Vec<f32> }           # per component, indexed like the table
fn h(c) = clamp01(1 - damage / hp)
fn effects(table, health) -> Effects {
    torque_scale[joint] = Π over components touching joint of curve(h)   × power curve
    weapon_ok[w], aim_noise_deg[w]; reaction_delay_s; gain_scale; erratic: bool; down: bool; dead: bool
}
```

Verify: a fresh enemy has all factors 1 and nothing disabled; drive_l at h 0.3 gives knee_l 0.35 and knee_r 1.0;
power at 0.3 scales every joint by 0.5; a lethal component at 0 sets `dead` regardless of the rest; effects are a
pure function (same input, same output, 1,000 random healths).

## E3. The skin grid and the raster

Files: `crates/play/src/enemy/body.rs`, `tests/skin.rs`. Uses character-build step 2's round-cone SDF and raster if
it exists; otherwise write the SDF here (20 lines) and let step 2 reuse it.

```
build(table, skeleton, s) -> Body {
    for seg in skeleton (fixed order):
        for each pixel centre in seg's rest box: d = sdf_union(p); if d >= 0 continue
            owner = nearest segment (ties by index); if owner != seg continue
            layer = component circle hit ? Component(i) : |p - bone line| < frame_r ? Frame
                    : -d < skin_depth ? Skin : Fill
            seg.grid.push(Pixel { local: p, layer, material, damage: 0, alive: true })
}
raster(body, pose) -> Mask {                    # ≤ 160 x 160, ADR 0065
    for seg: box = rotated bounding box of seg.grid in world pixels
        for each world pixel in box: q = inverse(seg pose) * centre; idx = seg.lookup(q); if alive: write
}
layer_at(body, pose, point_m) -> Option<(seg, Layer, material)>   # exact, in the segment frame
```

Verify: robot at 3 cm has 200 to 350 skin pixels, total skin mass 14 to 25 kg; the raster at rest matches the build
pixel for pixel; under 1,000 random poses every live pixel of a segment shows at most once and the mask stays inside
160 x 160; a killed pixel never draws; `layer_at` at a component's centre returns it at any pose. Cost: under 0.1 ms
native for both enemies.

## E4. Hits on an enemy, with a stub rig

Files: `crates/play/src/enemy/hit.rs`, `tests/enemy_hit.rs`. A stub `Rig` records `rig_impulse` calls and gives
segment poses and velocities.

```
on_step(enemy, step, point):                    # called by the march for a body cell
    (seg, layer, mat) = layer_at(...)
    damage(layer) += step.dE                    # skin pixel or component
    acc[seg].J += step.dp;  acc[seg].L += cross(point - com[seg], step.dp)
    if layer is Skin and breaks(mat, pixel):    # ADR 0066's stress or work criterion
        share = step.dp * w_pixel;  acc[seg].J -= share;  acc[seg].L -= cross(..., share)
        fragments.push(Fragment { mass: rho * s³, v: v_point(seg, point) + share / (rho * s³), material: debris })
        seg.mass -= rho * s³;  pixel.alive = false
end of tick: for seg with |J| > 1e-6: rig.impulse(seg, com + (L/|J|²)(J.y, -J.x), J)
             else if L != 0: rig.impulse as a couple (two opposite impulses 1 cm either side of com)
```

Verify against ADR 0067's table on the stub at rest: 9 mm stops in the plate and the pixel survives one, breaks on
two; 5.56 exits the plate at 250 to 450 m/s and breaks it; 5.56 through a pre-made hole spends 0.9 to 1.4 kJ in the
processor; 7.62 through plate and fill stops in the processor. Momentum: `Δp_round = Σ J + Σ fragment shares` within
1e-4; angular impulse reproduced within 1e-4; mass of segment plus fragments unchanged exactly; 10,000 seeded hits
finite.

## E5. The rig: robot standing and taking hits

Needs character-build steps 1, 2, 4, 5. Files: `crates/play/src/enemy/mod.rs`, the articulation API's two new
calls in `crates/bodies/src/rig.rs` (with the articulation ADR, numbered after 0067).

```
rig_caps(id, torque_n_m: &[f32])               # per tick: table caps × torque_scale × effects
rig_link_mass(id, link, mass_kg)               # after a skin break, at most once a tick per link
spawn(table, at) -> Enemy { rig from the skeleton scaled by height and mass, body = build(...) }
tick: effects -> rig_caps; hits -> rig_impulse; raster -> mask -> stamp
```

Verify: the robot stands for 60 s without drift over 1 cm; ten 5.56 hits at the thorax in 1 s: no fall, box moves
under 10 cm; 88 N s at the thorax: falls; a hit on the head swings it and it recovers within 0.5 s; free fall of
the limp robot at 9.81 ± 0.05 m/s²; mass after 50 skin breaks equals the table mass minus the fragments.

## E6. Legs that fail

Needs character-build steps 7 to 9 (gait, balance, fall and get-up).

```
controller target speed = approach_m_s × min(torque factor of the two legs' knees)
drag gait: a leg whose knee factor < 0.1 takes the fall tone (w 6) in swing and stance; the other leg's gait runs
get-up allowed only if both knee factors ≥ 0.4 and cognition not down
```

Verify (walk input on flat turf, 10 s, after damage set directly in Health): drive_l at h 0.6: speed within 10 % of
healthy; at 0.3: 0.4 to 0.7 of healthy, stance time on the left 15 % or more shorter than the right; at 0: falls
within 3 s, then no get-up within 10 s; both drives at 0.5: gets up from prone within 2.5 s. No non-finite pose.

## E7. Arms, mounts and the blasters

Needs E5 and character-build step 2's two-bone IK; guns G1 for the row format. Files: `data/guns.toml`
(`arm_blaster` row), `crates/play/src/enemy/weapon.rs`.

```
[[gun]] name="arm_blaster" projectile="coil slug" rate_hz=3 alternate=true energy_per_shot_j=1333   # 400 J at 30 %
[[projectile]] name="coil slug" mass_kg=0.005 diameter_m=0.009 speed_m_s=400 strength_pa=1e9 area_cap=1
fire(w): if !weapon_ok[w] or core energy short: no shot
         slug from the forearm's bore along its axis + aim noise (counter RNG keyed enemy, tick, "aim", w)
         rig_impulse(forearm, muzzle, -m v)          # recoil = slug momentum exactly
```

Verify: the forearm takes exactly the slug's momentum (1e-4); mount_l at 0: no left shots in 10 s and the left arm
within 10° of hanging; mount at 0.3: the shot spread's standard deviation 6° to 10°; 3 shots a second per arm
alternating, slowed by the power curve at core h 0.3 to half.

## E8. Behaviour and cognition

Needs E5, E6 and character-build step 3's controller. Files: `crates/play/src/enemy/brain.rs`.

```
enum State { Idle, Approach, Attack, Stagger, Down, Dead }
tick(state, sense, rig_flags, effects) -> (State, Intent):
    rig_flags (stumble, fallen) win over everything but Dead
    line of sight: ray in the world grid, ceiling 1,000 half-pixel steps
    intent goes through a delay line of round(reaction_delay / tick_s) ticks
    erratic: intent.move += random walk (counter RNG keyed enemy, tick, "erratic"), aim += noise
```

Verify, scripted on a flat test world: a target at 20 m: approach, then attack from 6 to 15 m; a shove: stagger,
then back to attack; processor at h 0.5: first shot 0.25 to 0.35 s after the target appears; at 0.2: path heading
error standard deviation over 15°; at 0: dead the same tick; core at 0: dead, pelvis under 0.4 m within 2 s. Same
seed, same run, tick for tick.

## E9. On screen

Needs character-build step 11 (the stamp and GpuView). Files: `crates/webgpu/src/strike.rs` (glue only),
`crates/webgpu/src/lib.rs` (`enemy_spawn`, `enemy_state`, `enemy_mask`), `public/demo/*`.

Draw: the mask as the figure (Limbo black, rim lit); plate pixels one step lighter than the body so the player sees
what is still armoured; components never drawn. Fragments drawn by the page from jp-play's list.

Verify: in the harness, a robot under carbine fire from 10 m: plate pixels on the struck side fall as scrap within
the first second; the core goes in 3 to 8 s of sustained fire at the thorax; every scrap particle is in the world
after it lands (mass band); the GPU guard never trips; the frame stays in budget with two robots.

## E10. The zombie table

Files: `data/enemies/zombie.toml`, a melee module when contact damage on the player exists.

Verify the same E4 to E8 tests with the zombie's numbers: a 5.56 crosses the torso and leaves at 600 to 750 m/s;
the brain at 1 kJ goes in two or three head hits; shamble at 0.5 to 0.9 m/s; the swipe's contact impulse on a
standing 75 kg test body is reported and conserved.

## After the steps

- Severed limbs: when a mount and its surrounding skin are gone, release the arm as its own rapier body with its
  remaining skin grid. The rig API needs `detach_link`.
- Crawl as a gait for a robot with both drives gone.
- Yaw in gel and water (a neck length per round) and ball rounds shattering on hard plate.
- Heat from blasters and the core (ADR 0045).
- The jam (docs/learnings/grains.md) so debris can be cohesive again: meat that sticks.
