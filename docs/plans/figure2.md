# Characters 2: the figure and the world (pixel-game-4#300)

The basic figure (#271, ADR 0112, `docs/plans/characters.md`) stood on the matter but the matter did not feel it. This
plan couples them both ways, as the tanks are: the feet push the grains back, the water and sand push the figure,
hits hurt in proportion to the physics, a fall respects walls, saves keep the figures. ADR 0117 holds the decisions.
It is the same physical thing at x1, x2.5 and x10 (ADR 0110: b = k/10, lengths b, masses b³, speeds and times √b).

## What it does

- **Ground both ways.** The controller sums the ground's contact each tick (support, drive, stops). The loose share of
  it goes back into the grains under the feet as a `Reaction` over the tanks' two-pixel layer, mass exact. The
  matter's push on the puppet, measured by the pressure solve, is split: what the ground bears already (the vertical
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

## Status

See `docs/branches.md` (figure2) for the check's numbers.

## Rough edges

- The figure fires the world's pistol, scaled by world scale: at x2.5 about 72 N s against a 1.17 kg figure. Every
  shot throws the shooter over and costs it most of its health. A sidearm sized to the figure is the fix; it would
  change characters-check's pistol knockdown.
- Mixed footing (grains and rock under one foot) bears the sideways push in the loose share and gives back the
  support in that share; the rest goes to the rock, which does not move. Wading over sand loses the water's drag on
  the legs to the ground.
- On sand the walk kicks a small heap ahead of it and steps up over it: feet stay on the surface, but the speed
  wobbles about the 0.70 m/s it wants.
- A lying figure whose box keeps sliding into a wall eases its lean back toward upright; it does not slide down it.
- `jpCharacters.spawn` fails on a start with no figure, since the page senses matter only while one exists
  (pixel-game-4#307). The check uses `&figure=1`.
