# Characters, basic version (pixel-game-4#271)

A figure that stands, walks, jumps, takes hits and falls, on the body framework as it is now. The full design is
ADR 0065 (a grid controller leading an active ragdoll) and ADR 0069 (the crate); the build order
`docs/plans/character-build.md`. This plan says what the basic version keeps of that and what waits.

## What it keeps

- **The controller on the pixel grid** (ADR 0069, `crates/character/src/controller.rs`, on train): the box of whole
  pixels moved by forces, friction-capped drive, step-up, coyote and buffered jump. It decides where the figure is.
  Unchanged but for an accessor for the ground under it.
- **The intent** (`jp_character::Intent`): move, run, crouch, jump, plus `aim` (a world point or none) and `fire`. One
  plain struct, filled by the keys on the page or by the CPU player (#273, branch cpu-loop) through
  `GpuView::character_intent`.
- **A kinematic figure on the skeleton** (new `figure.rs`, `gait.rs`): the 16 segments of `data/character.toml` posed
  every tick. Walking is a gait whose phase runs by distance walked, so a planted foot does not slide; each foot's
  target is the ground probed under it, reached by the two-bone IK (`ik.rs`) from the hip, and the hip drops when a
  foot is lower. Arms swing against the legs, or point at the aim. In the air the legs tuck.
- **Falling and getting up, as a pendulum.** A knock goes into the box as an impulse (Δv = J/m, m the figure's
  mass). Whether it falls is the capture point (Hof 2005): the COM moving at v over a COM height l needs a step
  v / √(g/l) long to stop; past the longest step it falls, short of it the box is braked by the soles' friction
  and the figure walks it off. A fall rotates the whole figure about its feet as an inverted pendulum, its moment
  of inertia about the feet taken from the segment table, starting at ω = v/l and pulled by m g l sin θ. Lying
  when it reaches the ground; down until the box is still; then a keyed get-up (lying, kneeling, standing) over a
  fixed time.
- **Hits as a body, through the existing paths.** The figure's silhouette is a body in jp-bodies: a "puppet", a
  kinematic body with no colliders whose mask is replaced every tick by the raster of the pose. Rounds (`hits.rs`
  `meet`) and blasts (`blast.rs`) find it with `body_hit` as any body and hand it `body_impulse`; the puppet keeps
  what it is given for the figure to take next tick. Its mask carries the figure's exact mass in units. It takes no
  damage and lodges nothing (the next tick's raster would lose it): a stopped round keeps its matter.
- **The scale of the vehicles.** The figure is drawn with the tanks (ADR 0107): its real size at x10, below it
  by the toy factor b = k/10 and the laws of `at_scale` (lengths b, masses b³, speeds and times √b, forces b³,
  torques b⁴). At the x2.5 game scale it is 0.44 m and 1.17 kg, 12 px tall at density 1, beside a tank whose roof
  is about 13 px. Robin's call: a bigger figure would mean the tanks are toys beside it.

## What it defers

- The rapier multibody ragdoll and its tone table (ADR 0065 layers 4 and 5; the `character-rig` spike's joints
  opened 17 mm). A hit does not move one limb; the whole figure takes it.
- SIMBICON balance, stepping to recover (the stumble is the controller's braking, the legs walking it off), Blender
  clips, Bekker terrain under the feet, climbing.
- Guns G1 to G7: `fire` is carried in the intent and the state gives the hand and the aim, but the page fires the
  game's gun from the hand and the figure takes no recoil.
- Matter pushing the figure: to the solver the puppet is driven (infinitely heavy), so it parts sand and water and
  is not floated or dragged by them. The box stands on other bodies (a tank's roof), but a tank driving into the
  figure lifts it out on top rather than knocking it.
- Damage, blood, death: the tone table's `dead` row stays unused.
- Lying ignores walls: the fallen pose is turned about the feet and lifted clear of the ground under it, but a wall
  beside the figure does not stop the turn.
- Saving and restoring: the snapshot has no figures, so a puppet restored is a plain driven body that nothing poses.
- Other figures are not ground: two put down in one place would each lift the other.

## How it fits

```
crates/character/src/figure.rs   state machine, knock, fall, get-up; poses out
crates/character/src/gait.rs     the walking legs and arms, IK feet on the probed ground
crates/character/src/scale.rs    Character::at_scale
crates/bodies/src/puppet.rs      the puppet body: add, set each tick, impulses kept, colours
crates/webgpu/src/character.rs   GpuView glue: spawn, intent, state, the tick before the bodies'
public/viewer/characters.js      spawn, select, keys, the state readout
tools/characters-check.mjs       walk speed, jump apex, knock-back, get-up, from sampled series
```

Hooks in shared files, a line or two each: `bodies/lib.rs` (the module, the puppet table, a driven test),
`bodies/hit.rs` (`impulse_at` hands a puppet its impulse), `bodies/damage.rs` (refuses a puppet),
`scene/bodies.rs` (a puppet's own colours), `webgpu/lib.rs` (the module, the field, the call in the tick),
`viewer.js` (load the page module).

## Status

Built, 7 Nov 2026. `tools/characters-check.mjs` all ok: walk 0.70 m/s on rock, 0.69 along the sand (0.65 to 0.68
across it, stepping over pixel-high grains); jump apex 0.113 m; a pistol round from 18 px knocks it at 5.8 m/s and
25 px, past the 1.36 m/s capture point; stand, fall, down, get-up (0.817 s), stand. Stills and traces in
`~/Movies/jelly-characters/`.

What the sand taught: the figure reads the loose matter from the particle copy, which the page sensed only while a
host was driven, so a figure put down from the cursor stood inside the pit. The page now senses while a figure
exists or waits, and a figure is not put down on a copy more than 8 ticks old. The puppet's raster leaves out cells
over solid matter, and the swinging foot clears the step height and a pixel (at the toy scale the data's lift is
0.67 px); together they stopped the trench a walking figure dug. A small dip still forms under standing feet, from
the few frames the copy lags the stamp.

## Next

- The rig (ADR 0065 step 4 on), with the puppet as the drawn and hit body it drives; guns in the hand (G1 on), recoil.
- Matter pushing the figure: the puppet's force sums back from the GPU as a push, so sand slows and water floats it.
- A knock into a grain a pixel high stops dead (the toy steps one pixel); a knocked box could part loose matter.
- Lying against walls; figures in save and restore.
