# ADR 0112: characters as puppet bodies, posed on the grid controller

Status: accepted for the basic version (pixel-game-4#271), 7 Nov 2026. Branch `characters`. Plan
`docs/plans/characters.md`. Builds on ADR 0065 (a grid controller leading an active ragdoll), ADR 0069 (the crate) and
ADR 0107 (the toy scale). Numbered 0112 because 0109 to 0111 were taken on other branches the same day.

## Context

ADR 0065 puts a figure on two layers: a box of whole pixels that decides where it is, and a rapier multibody ragdoll
that follows the box and takes hits limb by limb. The `character-rig` spike showed the ragdoll's joints opening 17 mm
under load, and the tone table and balance controller behind it are weeks of work. #271 asks for a figure Robin can
walk, jump, knock over and watch get up now, in the viewer with the tanks, and an intent the CPU player (#273) fills.

## Decision

- **The box stays the authority** (`crates/character/src/controller.rs`): forces, friction-capped drive, step-up,
  coyote and buffered jump on the pixel grid, unchanged.
- **The figure is posed, not simulated** (`figure.rs`, `gait.rs`): the 16 segments of `data/character.toml` posed each
  tick from the box. A gait whose phase runs by distance walked, two-bone IK feet on the ground probed under each
  foot, the hip dropping to the lower foot; arms swing or point at the aim. The swinging foot clears the box's step
  height and a pixel, so a toy on 3.75 cm grains does not plough them.
- **A knock is the capture point, a fall a pendulum.** An impulse J changes the box's velocity by J/m. Past
  v = step_reach √(g/l) the figure falls: the whole pose rotates about the feet with ω₀ = v/l under m g l sin θ, its
  inertia from the segment table; lying, down until still, then a keyed get-up over `getup_s`.
- **Drawn and hit as a puppet body** (`crates/bodies/src/puppet.rs`): a driven body with no colliders whose mask is
  replaced each tick by the pose's raster, carrying the figure's exact mass in units. Rounds and blasts reach it
  through the existing `body_hit` and `impulse_at`, so no weapon knows about figures. It keeps what it is given up to
  `knock_max_m_s` times its mass and takes a share of a larger impulse that fills that room; the world takes the
  rest, as a fixed body's. Cells over solid matter are left out of the raster, so the stamp never parts sand the
  figure stands on.
- **One intent struct** (`jp_character::Intent`: move, run, crouch, jump, aim, fire), set through
  `GpuView::character_intent` by the page's keys or by the CPU player. The page makes each figure a control host, so
  the selector, keys and pointer aim are the tanks'.
- **The figure stands on the sensed matter.** It reads the loose matter from the particle copy, so the page senses each
  frame while a figure exists or waits, and a figure is not put down on a copy older than a few frames.

## Consequences

- Hits move the whole figure, never one limb; recoil, damage and death wait for the rig.
- To the solver the puppet is infinitely heavy: it parts water and is not floated or dragged. A tank driving into a
  figure lifts it onto its roof rather than knocking it.
- A save or restore turns a puppet into a plain body; figures are not part of the snapshot yet.
- The rig (ADR 0065 step 4 on) can replace the pose without touching the puppet, the intent or the page: it becomes
  what the raster is drawn from.
