# 0067 The enemy: a rig with a breakable skin and parts that fail

Status: proposed, 2026-10-26 (ticket pixel-game-4#37). Robin, 2026-10-26: *"can you try and build a zombie style or
robot enemy, skeleton based, with particle matter for 'skin', certain toughness so requires some blasting to shoot
away then critical core components that can be damaged by sustained fire"*; *"legs can be damaged and it struggles
to walk, arms can be damaged to take out e.g. dual blasters, brain can be damaged to inhibit movement, destroy it
etc"*; *"even enemies will react similarly"* (to rounds, by force).

Builds on ADR 0065 (the rig, the controller, tone, balance, the silhouette) and ADR 0066 (rounds as bodies, the
force law, the hand-off). Evidence in `docs/research/2026-10-26-impacts-and-enemies.md`; the build order in
`docs/plans/enemy-build.md`.

## Context

Games with destructible enemies (Soldier of Fortune's GHOUL zones, Dead Space's dismemberment, the Dead Space
remake's peeling flesh over bone) map hit zones to scripted reactions. Here a round is already a body with a force
law, the character is already an active ragdoll whose joints have torque caps, and the world already moves by
impulses. An enemy can be the same rig wearing matter: rounds lose momentum in its skin by the same law as in sand,
the momentum goes to the segment hit, and damage changes the physical quantities the rig is driven by.

## Decision

### One system, two tables; the robot first

The enemy is a jp-character rig (ADR 0065) plus three layers of data: a **skin** of bound pixels, **components**
inside it with a toughness and an effect, and a **brain** state machine that drives the same controller the player
drives. A robot and a zombie are two tables in `data/enemies/`. Nothing in the code knows which it is.

The robot is built first:

- Its skin is armour plate, which shows the brief best: pistols and fragments dent it, a rifle round breaks a plate
  pixel and loses most of its energy doing so, and only rounds through the hole reach what is inside. Skin first,
  then core, follows from the force law without a rule.
- Its parts map one to one onto Robin's list: knee drives (legs), shoulder mounts with arm blasters (arms), a
  processor (brain) and a power core.
- Every functional effect is a torque cap, a gain or a rate, which is what the rig exposes.

The zombie follows as a second table. Real flesh does not stop a rifle round (a 5.56 crosses a 25 cm torso and
leaves at about 680 m/s, research section 1), so its skin is a slower, weaker shield and its threat is melee, which
needs contact damage on the player that is not built yet.

### The bodies

| | robot | zombie |
|---|---|---|
| height, mass | 1.90 m, 110 kg | 1.75 m, 70 kg |
| segments | ADR 0065's 15, lengths scaled by height; forearms end in the blaster instead of a hand | the same 15 |
| segment masses | Winter's fractions of the total, 4 kg of blaster on each forearm | Winter's fractions |
| torque caps | ADR 0065's x 1.6 (the mass x length ratio) | ADR 0065's x 0.6 (a weak body) |
| gait | the walk clip, trunk upright | the walk clip at 0.6 speed, trunk +20° flexed |
| at 3 cm a pixel | 63 px tall | 58 px tall |

The torque factors are design choices, Robin to judge in the harness. Segment masses include the skin; the skin
pixels' masses are subtracted from the frame, and returned to the world when they break off (below).

### Skin: matter bound to a segment

At load each segment's round cone (ADR 0065's silhouette) is rasterised at rest into a **segment-local pixel grid**
at the game's pixel size. Each pixel takes a layer by its depth below the surface, `d` from the signed distance:

| layer | where | robot | zombie |
|---|---|---|---|
| skin | `d < skin_depth_m` | aluminium armour plate, 5083 (one pixel, 3 cm) | hide (6 mm equivalent) over flesh |
| fill | inside the skin | servo fill (cables, hydraulics, homogenised) | flesh |
| frame | within `frame_radius_frac` of the bone line | steel | bone |
| component | inside a component's circle | its material | its material |

Where segments' cones overlap, a pixel belongs to the nearer segment; the order is fixed (segment index, then row,
then column), so the grid is deterministic.

The world is a slab one pixel deep (ADR 0064 counts a pixel's volume as s³); the rig is a whole body. A skin pixel
is the slab's share of that body: mass `ρ s³`, 2660 x 2.7e-5 = 72 g for plate at 3 cm. A robot carries 200 to
350 skin pixels, 14 to 25 kg of its 110.

Each tick the grids are rasterised into the figure's mask by inverse mapping: for each segment, every pixel of its
rotated bounding box is mapped back into the segment frame and looked up. The mask (at most 160 x 160, ADR 0065)
keeps, per pixel, the owning segment and the local index. That mask is what the matter sees as a body (ADR 0042),
so water and sand part around the enemy and it stands on the ground.

### A hit, by force

A round's march (ADR 0066) meets a body cell and asks the enemy what is at that point. The answer is a layer and a
material, resolved at the half-pixel step's exact position in the segment's frame, so a component smaller than a
pixel is still hit or missed correctly. The step uses that material's `R_t`, `B`, `C` and `ρ`, the same rows as the
world (`data/materials.toml`), and its `Δp` and `ΔE` go to the enemy:

- `ΔE` is added to the damage of what the step is in: the skin pixel, or the component.
- `Δp` goes to the segment: summed over the tick per segment as an impulse `J` and an angular impulse `L` about the
  segment's centre of mass, applied once with `rig_impulse(link, point, J)` at the point that reproduces `L`:
  `point = com + (L / |J|²) (J_y, -J_x)`, so that `r x J = L`. Translation and spin both come out exact. Under
  1e-6 N s of `J` the tick's `L` goes on as an angular impulse alone.
- A skin pixel that breaks (ADR 0066's stress or work criterion) leaves the segment: the segment's mass drops by
  the pixel's, and the pixel flies as a fragment in `jp-play` with the velocity of the segment at that point plus
  its share of the step's impulse. Once it has left the mask and is slower than `v_solver` it is placed in an open
  pixel as world matter: aluminium scrap (2660 kg/m³) for plate, meat (1060) for flesh, both loose and cohesionless
  (docs/learnings/grains.md). Mass is exact.

Across a hit, `Δp_round = Σ J_segments + Σ debris impulse shares`.

What it gives, by the research doc's integrator (estimates until the tests run):

| shot | result |
|---|---|
| 9 mm (8 g, 360 m/s) on robot plate | stops in 7 mm, 520 J into the pixel; two break it |
| 0.5 g fragment at 1500 m/s on plate | stops in 17 mm, 560 J; two break it |
| 5.56 M855 on plate | leaves the 3 cm plate at about 340 m/s; 1.5 kJ breaks the pixel (756 J at 28 MJ/m³) |
| 5.56 through a hole into the processor | about 1.1 kJ spent in 6 cm of electronics |
| 7.62 M80 through plate, fill, then the processor | about 630 J into it, stopped |
| 5.56 through a zombie torso | 55 J in the hide, about 190 J in the heart, leaves at about 680 m/s |
| 5.56 through a zombie head | about 440 J in the brain, through both sides of the skull |

The impulse on a 110 kg robot from a 5.56 stopped in it is 3.8 N s, 3.4 cm/s on the whole body: rounds do not throw
it. They jolt light segments (the 9 kg head takes 0.4 m/s), and a burst of ten at the thorax is 38 N s, which the
balance layer answers with a step. A grenade's blast does throw it.

### Components

A component is a circle in a segment's frame, with a real volume and a material whose toughness sets its hit points:
`HP_J = toughness_j_m3 x volume_m3`. Damage is the energy rounds spend inside it. The volume is real; the toughness is
the one value chosen for feel, in physical units, inside the range of what such materials take.

Robot:

| component | segment | volume | material, toughness | HP | effect |
|---|---|---|---|---|---|
| processor | head | 1.5 L | electronics, 1.5 MJ/m³ | 2.25 kJ | cognition |
| core | thorax | 4 L | power cell, 1.5 MJ/m³ | 6 kJ | power, lethal at 0 |
| drive, left and right | thigh, distal end | 1 L each | actuator, 3 MJ/m³ | 3 kJ | torque: hip, knee, ankle of that leg |
| mount, left and right | thorax, at the shoulder | 0.8 L each | actuator, 3 MJ/m³ | 2.4 kJ | torque: shoulder, elbow; the weapon on that arm |

Zombie: brain (head, 1.3 L, 0.8 MJ/m³, 1 kJ; cognition, lethal at 0), spine (abdomen to thorax, 0.3 L, 3 MJ/m³,
0.9 kJ; lethal at 0), and one muscle group per limb (thigh, shank, upper arm: 1 to 7 L of flesh at 0.15 MJ/m³;
torque on the joints it crosses).

Through the robot's plate, a rifle needs a hole first (one round) and then about two rounds to destroy the
processor, five for the core, three for a drive. That is the "sustained fire" of the brief.

### Effects

Each effect is a curve over health `h = 1 - damage / HP`, piecewise linear, data. Starting curves:

| effect | h 1.0 | 0.6 | 0.3 | 0 |
|---|---|---|---|---|
| torque (the listed joints' caps) | x 1.0 | x 0.8 | x 0.35 | x 0.05 |
| weapon (the mount's arm blaster) | fires | aim noise 3° | aim noise 8° | disabled |
| cognition: reaction delay | 0.15 s | 0.3 s | 0.6 s | |
| cognition: gains `w` | x 1.0 | x 0.85 | x 0.6 | down, then dead |
| cognition: aim noise, path wander | 1°, none | 4°, none | 12°, erratic | |
| power: every torque cap, blaster rate | x 1.0 | x 0.9 | x 0.5 | dead |

The rig does the rest. A leg whose caps fall to 35 % still carries the robot's weight in single stance (about 1 N m/kg
at the knee, 110 N m of the 140 left of 400; estimate) but not a fast stride, so the balance layer (SIMBICON, ADR
0065) shortens its stance time on that leg: a limp, the antalgic gait. At 5 % the knee buckles in stance and the
robot falls; it can get up only while both legs keep about 40 % of their caps, h above about 0.35 (rising needs about
1.5 N m/kg, 165 N m; estimate). With one leg gone it drags the leg, the drag
gait being the walk with that leg's tone dropped to the fall state's `w` 6, until the capture point leaves a stride.
The controller's box target speed is capped by the weaker leg's factor, so the gameplay body never outwalks the
legs; that limits an input, it sets no velocity.

An arm whose mount reaches 0 goes to tone 0 at shoulder and elbow and hangs under the blaster's 4 kg. Cognition
below 0.3 adds a random walk to the intent (the counter RNG keyed by enemy id, tick and `"erratic"`, engine-design
3.3), below 0.1 the rig goes to the down tone and does not get up, and at 0 it is dead.

### Weapons

The dual arm blasters are rows in `data/guns.toml` (ADR 0065 G1, G5): a coil gun on each forearm firing a 5 g steel
slug at 400 m/s (400 J, 2 N s of recoil, `p = m v` with no propellant gas), 3 rounds a second each, alternating. The
slug is a projectile row and flies by ADR 0066. Each shot draws 1.3 kJ from the core (30 % efficient, estimate), which
is what the power effect slows. The arm aims with two-bone IK to the target; recoil goes into the forearm by
`rig_impulse`, so a weakened shoulder lets the next shot wander. The zombie's attack is a swipe: an arm motor target,
its hit the contact impulse rapier reports on the player (a later step).

### Behaviour

A small state machine in `jp-play` that writes the same intent the player's input writes (move, facing, crouch, aim
per arm, fire per weapon):

| state | enters when | intent |
|---|---|---|
| idle | start; target lost for 3 s | none |
| approach | target seen within `sense_m` (robot 25, zombie 15) | walk toward at `approach_m_s` (1.0, 0.8) |
| attack | in `attack_m` (robot 6 to 15, zombie 1.0) with line of sight | stop, aim, fire on cadence |
| stagger | the rig's balance layer reports stumble | none; arms protective |
| down | the rig reports fall | get-up when legs and cognition allow, else stay down |
| dead | a lethal component at 0 | none; dead tone |

Stagger and fall are read from the rig, never decided by the state machine, so they happen exactly when physics
says. Line of sight is a ray through the world grid with a fixed ceiling of steps. Cognition delays the intent
through a delay line of `reaction_delay / tick_s` ticks.

### Code

In `jp-play` (#14), the game-rules crate, so the march can see the layers without a cycle: `crates/play/src/enemy/`
with `table.rs` (data), `body.rs` (grids, raster, layer lookup), `hit.rs` (the hand-off to segments and debris),
`damage.rs` (HP, curves), `brain.rs` (the state machine). jp-play depends on jp-character for the rig. The
articulation API (character-build step 4) needs two more calls: per-tick torque caps, and a link's mass changed.

## Measures (physical laws are the tests)

| test | band |
|---|---|
| momentum across a hit on an enemy | `Δp_round - Σ J - Σ debris` under 1e-4 of `|p0|` |
| angular impulse applied at the derived point | equals `Σ r x Δp` within 1e-4 |
| mass across a skin break | segment mass + debris mass unchanged, exactly |
| 9 mm on plate | stops; pixel survives one, breaks on the second |
| 5.56 on plate | exits at 250 to 450 m/s; pixel breaks |
| ten 5.56 at the thorax, standing robot | no fall; box moves under 10 cm |
| 88 N s at the thorax (ADR 0065's 60 scaled by mass) | falls |
| drive at h 0.3 | walk speed 0.4 to 0.7 of healthy; stance time on that leg 15 % or more shorter |
| drive at 0 | falls within 3 s of a walk input; no get-up |
| mount at 0 | that blaster fires nothing in 10 s; the arm within 10° of hanging |
| processor at 0.5 | first shot 0.25 to 0.35 s after the target appears |
| core at 0 | dead tone the same tick; pelvis under 0.4 m within 2 s |
| finiteness | 10,000 seeded random hits on a walking robot: no non-finite pose, mask or HP |

## Budget

The rig is ADR 0065's (under 1.0 ms CPU a tick). The skin lookup is a per-segment box: about 2,000 pixels a tick for
a 63 px robot. Hits cost what the march costs. Two enemies on screen to start; the budget line in data/budget.toml
moves with the measured cost.

## Consequences

- Robin's brief is met by physics: plate holds against weak rounds and fails to rifles, the core takes sustained
  fire, damaged legs limp and drag because their torque is lower.
- New materials: aluminium armour plate, servo fill, electronics, power cell, actuator, hide, flesh, bone, scrap and
  meat, each with sourced or labelled values.
- Not yet: severed limbs (a mount and the skin around it gone could release the arm as its own body), crawling,
  zombie melee damage, heat from blasters.

## CPU backport

None beyond ADR 0066's: the enemy is CPU code in jp-play reading the world through `Matter`, which has a CPU
implementation. A row for docs/backport.md: *the enemy (ADR 0067, proposed): skin, components, behaviour | planned |
planned | none: rules above the engine*.
