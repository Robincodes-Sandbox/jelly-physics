# 0069 jp-character: the figure's crate, its data, and how it reads the world

2026-10-26. Accepted. Ticket pixel-game-4#11, plan `docs/plans/character-build.md` steps 1 to 3. Builds ADR 0065; amends
ADR 0002's rank table.

## Context

ADR 0065 decides the character's layers and names a crate, `crates/character`, with no GPU code and native tests. It
leaves open where the crate sits among the layers, how the skeleton is written down, and how the controller reads the
world it walks on. Building its first three steps also turned up three places where the ADR's numbers do not meet its
own measures.

## Decision

### The crate

`jp-character`, rank 7, beside jp-harness and with no edge to it. It takes jp-base (the deterministic maths, which
gains `atan`, `atan2` and `acos` for it), jp-materials (the material table, for traction) and jp-play (rank 6) for
the world: the controller reads pixels through jp-play's `Matter` trait and its `cell()`, the same view the rounds
and grenades have, so the game has one occupancy source and the shells adapt their world once. The shells (rank 8)
take it when it is wired into the demo (plan step 11). If the harness needs it for judging, the harness moves to 8 and
the shells to 9 in that commit.

### The data

`data/character.toml`, SI with units in every key, loaded with serde's `deny_unknown_fields` and checked: every error
names the segment or joint and the field. Segments form a tree from the pelvis, each row giving its parent, where on
the parent it attaches (0 proximal, 1 distal), its rest angle from the parent, length, mass, COM fraction, the round
cone's two radii and its side (centre, near, far). Joints are a separate table keyed by the child, with limits, the
sign of flexion facing +x and the torque cap. A terminal segment (head, hands, feet) draws its distal circle inset by
its radius, so the crown, fingertips and toes are the bones' ends. Tone states, the silhouette's blend and light, the
eye and the controller's constants are tables in the same file.

### Changes from ADR 0065's numbers

- **16 segments**, not 15: the ADR's own table has 16 rows (pelvis, abdomen, thorax, head and neck, and three
  segments for each limb), 75.02 kg.
- **The trunk's COM fractions are Winter's**, measured from the end our segments start at: pelvis 0.895, abdomen
  0.56, thorax 0.18 (the ADR's table had 0.5 for all three). With 0.5 the standing COM is 1.006 m, outside the
  ADR's own 0.97 to 1.00 m measure; with Winter's it is 0.998 m.

### How the controller reads the world

- **One occupancy predicate**, `ground::fits(m, box)`: no pixel of the box is ground or grains (`Kind::solid`);
  liquid and empty are clear, past the edge is ground (`jp_play::cell`). Support is "the box one row lower would not
  fit"; every move, the step-up and the snap down are made of `fits` calls, so the box is never in a solid pixel.
- **Traction** is a `[[sole]]` table in `data/character.toml` (boot sole against each material, with sources), not
  in `materials.toml`, whose `friction_angle_deg` is grain on grain. It moves there with the contact model. A
  standing material with no row takes tan(friction_angle_deg) and is listed by `Traction::defaulted` (none today);
  liquids give 0; a row naming no material is an error.
- **The slope** is the least-squares line through the surface heights of the columns within `slope_window_m` (9 px
  at 3 cm) of the box's middle, each found by a scan from two windows above the floor to two below; a column solid at
  the top of the scan is a wall and left out.
- **Forces, then whole pixels.** The box keeps integer pixels and a sub-pixel remainder. Impulses act first (the
  push's, the jump's J = leg_n push_s); on the ground the velocity into it is removed, N = max(0, -F.n), and the legs
  are the servo m (v_target - v_t) / tau - F_t clamped to min(mu N, drive_n). The position moves by the trapezoid
  of the old and new velocities: exact under constant force, where semi-implicit Euler loses about 2.5 cm of a
  0.45 m apex at 60 Hz. On the ground the move is across only, stepping up or snapping down at most `step_m`; in the
  air it is across, then up or down, a blocked pixel stopping that axis and its velocity. At most 64 px per axis a
  tick, the rest counted.
- **Timing windows in seconds, compared in whole ticks**: coyote allows a jump on the n-th tick in the air while
  n dt <= coyote_s (6 ticks at 60 Hz), the buffer fires on landing while the ticks since the press times dt <=
  buffer_s (7 ticks). A jump needs a fresh press and is not repeated until grounded again.

### Changes from the plan

- **Damped least squares for the spine**, not CCD: in eight passes CCD brought 744 of 2000 in-limit targets within
  1 cm, DLS 1978 (median 37 um).
- **The capsule's area test** holds the mean over 64 placements and angles within 3 % (395.5 against 395.1 px at
  1.5 cm, 99.0 against 98.8 at 3 cm) and each single placement within a quarter pixel of its outline. The plan's 3 %
  for every placement is below the grid's own aliasing at 3 cm: a capsule lying along a row swings 5 %.
- **The pack's effect is by the mass ratio on the take-off speed**, so by its square on the apex: 15 kg gives
  0.314 m against 0.452, ratio 0.6945 = (75.02 / 90.02)^2.
- **drive_n 900 N** reaches the plan's 3.5 m/s in 0.3 s (3.48 measured) but is above a sprinter's horizontal F0 of
  7 to 10 N/kg (Morin and Samozino), 525 to 750 N here, which takes about 0.4 s. A feel choice for Robin.

## Consequences

- The skeleton is data; a refit from the 3D model changes the file and the tests' numbers, not code.
- jp-character's tests run natively on a plain grid over the builtin materials, without a browser or a GPU.
- The controller only reads the world. Grains that fall into the box (a burial) are not resolved yet; the box stays
  where it is until the ragdoll steps (ADR 0065 layer 2) decide what a figure under sand does.

## CPU backport

None: the character is CPU code shared by both paths.
