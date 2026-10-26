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

## Consequences

- The skeleton is data; a refit from the 3D model changes the file and the tests' numbers, not code.
- jp-character's tests run natively on a plain grid over the builtin materials, without a browser or a GPU.

## CPU backport

None: the character is CPU code shared by both paths.
