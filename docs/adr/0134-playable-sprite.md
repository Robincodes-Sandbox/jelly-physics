# 0134 A playable sprite

Accepted 14 December 2026. Pixel-game-4 #374.

## One silhouette per pose

A small salvage worker can be placed directly in the sandbox. A second placement moves the player and resets health. Six side views in `data/runner/source.png` supply the colours and alpha. The prompt and `tools/runner-atlas.mjs` are alongside the work so the art can be replaced. Repack with `node tools/runner-atlas.mjs`. The result is six 26 by 36 RGBA frames, feet first. Facing left mirrors the same samples.

The contact unit is a filled cell. Each frame caches its cells, sole and exterior samples at the active density. The collision sweep and the visible puppet use the same mask. A change of pose must fit, so the player stays crouched in a low gap. The metal tool and the health bar are overlays. They add no mass. This keeps the controller independent of skeletons and limb constraints.

## Contact and health

The player has a single mass across poses. Body velocity at the point of contact includes rotation. A sweep subdivides travel to one pixel per axis, bounded at six subdivisions per tick. Feet can step two play pixels. A rising surface that entered since the last tick can move the player only along the surface motion for that tick, plus rounding. A ceiling stops the lift. Reactions use the same bounded body impulse as other puppets.

The pressure solver sees finite mobility. Ground traction, low air control, drag, a water stroke and the load over the head compete with player input. Packed grains can prevent a jump and cut off air. Air debt starts hurting after two seconds. Heat exchange samples the cells and air around the torso. Exposed lava and ignition can also start a burn. Wetting enough of the outline quenches it. Impact, heat and air damage share one health pool.

The three arcade effects sweep against material and masks. Water slows them. Their local and radial impulses use the existing matter and body edits. They expire or leave the world, with a fixed limit on simultaneous effects. Setup saves include the player and slot. Input and transient effects clear on load.

## Entering play

The sandbox starts without a character so an existing scene stays intact. The Player shortcut puts the next click into placement mode or resumes control of a living player. Place still allows deliberate repositioning. The built-in Workshop starts with a player on a pinned bridge. Its direct link uses the initial sandbox so the viewer can enter play without fetching saved setups.

## Checks

- `cargo test --release -p jp-play --lib runner` checks the alpha gaps, headroom and a rising floor with and without room to move.
- `node tools/workshop-check.mjs URL runner burial heat ride save` measures poses, travel, damage, quenching, release of a loaded platform and a setup round trip.
- `node tools/workshop-view-check.mjs URL` uses the actual placement tool and keyboard.

## CPU backport

The atlas, movement and injury rules live in jp-play. Supply the CPU cell and heat queries, stamp the current mask into the body coupling, apply the returned contact impulses and draw the same colours. The sandbox controller and effect queue are wired to the WebGPU viewer.
