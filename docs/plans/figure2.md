# Characters 2: the figure and the world (pixel-game-4#300)

The basic figure (#271, ADR 0112, `docs/plans/characters.md`) stood on the matter but the matter did not feel it. This
plan couples them both ways, as the tanks are: the feet push the grains back, the water and sand push the figure,
hits hurt in proportion to the physics, a fall respects walls, saves keep the figures. ADR 0117 holds the decisions.
It is the same physical thing at x1, x2.5 and x10 (ADR 0110: b = k/10, lengths b, masses b³, speeds and times √b).

## What it does

- **Ground both ways.** The controller sums the ground's contact each tick (support, drive, stops). The loose share goes
  back into the grains as `Reaction`s, mass exact: what the ground bears into the two-pixel layer under the feet, the
  contact into the bed's stress bulb two box widths deep. The matter's push on the puppet, measured by the pressure
  solve, is split (the held part released over `push_tau_s`): what the ground bears already (the vertical
  share standing, and the loose share sideways, the grains' friction on a kicking foot), what is held on the box (water
  dragging, sand falling on it, the lift that floats it, up to its weight), and what is spare (back to the matter round
  it). Held, borne and spare add up to the push.
- **Hits.** Rounds, blasts and bodies knock it through the bodies' paths, J up to the knock bound; a change of speed
  past `hurt_m_s` (4.5 m/s at x10, √b below) costs health in proportion, all at `lethal_m_s` (17 m/s). A hit past hurt
  topples it. Its gun gives recoil: the round's momentum back along the aim.
- **Walls.** A fall stops at the last lean whose bones stay out of the wall, found within the tick; the arms fling out
  as it falls; a figure thrown flush on a wall falls back off it.
- **Saves.** `characters_save` / `characters_load` (FIGURE_FORMAT 1), exact; K keeps the cast, L brings it back.

## How it fits

```
crates/character/src/controller.rs   contact_ns: the ground's impulse each tick, stops included
crates/character/src/harm.rs         harm from a change of speed; topple
crates/character/src/held.rs         the matter's push split: held, borne, spare
crates/character/src/lying.rs        walls for a fall and a lying figure
crates/character/src/persist.rs      save and restore a figure
crates/webgpu/src/figure_world.rs    the push into force, feet and round reactions, the record, cast save and load
crates/webgpu/src/character.rs       the tick: push, step, reactions
public/viewer/figure2.js             jpFigure2: the world readout, K and L
tools/figure2-check.mjs              the check, from sampled series
```

Hooks in shared files: `scene/bodies.rs` (the puppet's measured push kept, `react` shared with the tanks),
`bodies/vehicle.rs` (`LAYER_PX` public), `viewer.js` (one import), `characters.js` (`adopt` for loaded figures,
health in the readout). Recoil needs no hook: the host's gun already hands its body the round's momentum back.

## Matches

A seated figure's `HostView` carries its own health (`health: Some(..)`; vehicles leave it None and keep the mass
rule), so the turn loop reads it and a match against a figure ends by knockout (`game_tests.rs`
`a_figure_knocked_out_by_its_health_ends_the_match`). In the page, CPU tank v figure on the duel start, the figure's
seat health followed its own (0.92, 0.74, 0.58 over 22 turns); the CPU's 0.05 m spread rarely hits a 12 px figure.

## Status

See `docs/branches.md` (figure2) for the check's numbers.

## Body friction and the bearing lock (8 Nov, bodyfriction e212fea2)

figure2 at 0742b2bf merged with origin/bodyfriction in a temp worktree (the one conflict, scene/bodies.rs: the stamp
keeps `puppet_velocity` in the non-tank arm, `loose_ground` skips its reactions under the lock, `react` stays shared),
each setting compiled in, figure2-check at x1, x2.5 and x10, one run each. Standing sink is the most the feet sat below
the sand either side over 1 s standing, px (band 1); the weight share is the ground's mean support over m g dt (band 0.02).

| | x1 sink, share | x2.5 sink, share | x10 sink, share | ok / miss |
|---|---|---|---|---|
| both off | 4.67, 1.032 | 0.50, 0.928 | 0.83, 0.921 | 43 / 15 |
| body_friction | 4.83, 1.133 | 0.67, 0.999 | -0.17, 1.002 | 43 / 15 |
| body_friction + bearing_lock | 2.67 (min -6.33), 1.052 | 4.00, 1.031 | 0.67, 1.085 | 37 / 21 |

Neither setting fixes the sink: x1 sinks 4.7 to 4.8 px with or without friction, and x2.5 passes or misses run to run
on either build. Body friction brings the weight share to 1.00 at x2.5 and x10 (0.92 to 0.93 without). The lock makes it
worse: it marks footings by `body_load`, and the figure is a driven body, which the matter sees with no mass, so the
figure's footing is never marked, while its feet's reactions still kick the sand (`react` is not skipped under the
lock). Both settings are global (`matter.*`); ADR 0121 has no per-body choice. figure2 is not merged with bodyfriction.

The figure's normal stress against what the sand bears, per pixel of thickness: W / B with B the box's width, against
Terzaghi's surface strip q_ult = gamma B N_gamma / 2 (phi 33 degrees, Vesic N_gamma about 35). Both go as b, so the
ratio is the same at every scale, 0.17 to 0.3 for a 3 to 4 px box: well within capacity. The x1 sink is not a bearing
failure.

The feet's reactions are not the cause either (probe builds, figure2-check, both settings off): without the weight's
load into the stress bulb, x1 sank 4.33 to 5.33 px (x2.5 0.67, passing); without the bulb load and the borne push
back into the layer, so nothing given to the sand at all, x1 still read -1.17 to 2.17 px against the sand either side
and stood 3 px under the beach's start top. puppet_mask already leaves out cells over grains, so the stamp does not
bore. Left to trace: whether the sand at x1 settles under a still wall (the puppet is a driven body, a wall to the
matter) faster than its surround, from a per-tick record of the columns under the box and a box width out; the
figure's landing on spawn; and the surround's own drift over the 1 s window. The x1 get-up, the x10 jump and K/L
were not reached.

## Rough edges

- The figure fires the world's pistol, scaled by world scale: at x2.5 about 72 N s against a 1.17 kg figure. Every
  shot throws the shooter over and costs it most of its health. A sidearm sized to the figure is the fix; it would
  change characters-check's pistol knockdown.
- Mixed footing (grains and rock under one foot) bears the sideways push in the loose share and gives back the
  support in that share; the rest goes to the rock, which does not move. Wading over sand loses the water's drag on
  the legs to the ground.
- Walking on sand still digs at every scale: the feet sink a few pixels and the walk can stall in its own trench.
  Measured on the x2.5 tankfield sand, every tick: the matter view the stamp and step-down read is 0 to 2 ticks old
  (median 1), not six. The solver's push on the puppet spiked to 7 times its mean about 2 ticks after each whole-pixel
  step of the frame: `puppet_mask` snaps the origin to whole pixels, so rapier's velocity, which the matter's stamp
  carried, was 0 most ticks and about 2.2 m/s on a step. The stamp now carries the figure's own velocity
  (`Bodies::puppet_velocity`; poses for everything else stay rapier's): push sd 0.79 to 0.22 N s, peak 7 to 1.1, air
  ticks 40 to 15 in a 3 s walk, figure2-check's x2.5 beach walk 0.4 to 1 to 3 px. Still short of the walk.
- Standing on sand sinks 1 to 5 px at x1 and x2.5 and varies run to run (x2.5: -0.3 to 0.7 in one run, 2.8 to 3.3 in
  the next); x10 holds 0.5 to 1. Sunk, the box stands in a pit, and a sideways knock meets the pit's wall in the same
  tick: at x2.5 the ground's contact gave back (6.70, 3.63) N s of the round's (-6.60, -2.44), so the knock check
  misses (dv along J -0.38 m/s) at x1 and x2.5. The mechanism of the sink is not found; the sand's faces against a
  body have no friction (friction.wgsl, pixel-game-4#313, branch bodyfriction), which would let the grains under the
  feet run out sideways. Retest after #313 lands.
- At x10 the weight share reads 0.956 to 0.966 (band 0.97).
- figure2-check's wall knock is by the left wall, and the materials list (pixel-game-4#205) now lies over the box's
  lower left: the click hit the list, so no round was fired at any scale. The check folds the list first.
- characters-check after the merge with train: the struck figure did not get up. From the trace (health and the
  hardest change of speed per tick): the round at the 6 m/s bound takes health 1 to 0.4, the lying figure slides off
  the near flat at about 5 m/s and its head meets the ditch's far wall (4.87 m/s stop, hurt is 2.25 at x2.5), which
  takes the rest; dead, it stays down. Not a code regression: #300's harm counting a hard stop, on a flat too short to
  slide out on (about 45 px at x2.5, the same in px at every scale). The knock moved to the rock past the sand pit,
  with the second tank taken off it like the Loader; there it stops on the flat and gets up in 0.82 s of 0.8.
- The save-while-lying case sometimes finds no lying figure to save (the knock did not land); K and L are flaky when
  the walk stalls.
- characters-check's knock depends on where the round meets the figure's outline. Straight in, it bores and takes
  the room once (6.97, -0.93 N s) and the figure gets up. Met at a shallow angle on the wood, it glances and bores in
  the next tick: two takes of up to 7.03 N s, health 0, it stays down. Which one happens moves with the shot's timing
  on the same build: before the stamp change it was single at 110 and 230 ms and double at 370; after it, double, double, single.
- A lying figure whose box keeps sliding into a wall eases its lean back toward upright; it does not slide down it.
- `jpCharacters.spawn` fails on a start with no figure, since the page senses matter only while one exists
  (pixel-game-4#307). The check uses `&figure=1`.
