# TEST-W3: the front plane with every material, tested exhaustively

Robin, 16 December 2026, after FIX-W2: "needs to work with all materials though. run exhaustive tests and scenarios
to catch any and all issues with e.g. materials not flowing past on front plane etc - come up with an extremely
exhaustive checklist."

FIX-W2 measured 14 materials in fixed setups. `data/materials.toml` has about 55. The goal is to find every place
the close plane / front plane fails, log each, fix them, and leave the suite behind so it stays caught.

## 1. Write the checklist first

`docs/testing/front-plane-checklist.md`: one row per check, each with what is measured, the pass threshold, the
scenario that exercises it, and (after the run) PASS/FAIL with the evidence path. Generate the material axis from
`data/materials.toml` so a material added later is covered without editing the suite. Group materials by behaviour
(liquids by viscosity and density, powders, granular, gels, gases, solids, reactive, hot), and say which checks each
group gets; a material is excluded from a check only with a stated reason. Commit the checklist before running it.

## 2. Axes to cover

**Materials:** every material in the toml, alone, and the pairs that meet in real play: liquid over powder (water
into sand, soil, flour), immiscible layers (oil on water, mercury under water), reactions and phase changes inside
the close plane (lava meeting water, lava cooling to basalt, ice melting, snow, liquid nitrogen boiling, foam,
steam, the explosives and thermite going off in front of an object), oobleck and the non-Newtonian ones, sleeping
matter waking.

**Objects with a silhouette:** cube/box, the chamber, rings (saved with provenance and the older terrain ones),
vessel walls, placed terrain, crate boards and barrel staves, jelly and the gelatin membrane, the player, blob
creatures. Sizes from 1 to 2 px up to wider than the screen; fully submerged, half, just touching the surface;
resting on the floor, against a wall, at the world edge, touching the ceiling; two objects with a narrow gap between
them; an object inside a ring; stacked objects.

**Motion:** material flowing past at speed from either side (Robin's named case), a pour onto the object, a pour
beside it, draining away, a level rising past the top of the object and falling below its base; the object moving
through the pool (dragged, falling in, pushed out); the player walking, running, jumping in, landing, standing still,
crouching, climbing out; a creature swimming or crawling through.

**Edits and state:** dig, erase, place and remove an object mid-flow, the tools, undo, pause and step, time scale,
save and reload mid-flow, a setup loaded with material already in front.

**Render:** LOW and HIGH, every viewer variant, camera zoom and pan, the CPU fallback (state plainly what it does).

## 3. What each run measures (invariants, every frame)

- Mass exact, per material, every tick.
- Flow past: flux across the object's footprint compared with the same setup without the object; nothing stalls,
  sticks or piles up invisibly in the front plane; residence time in the front plane bounded.
- Drain: when the level drops below the object, the front layer is gone within a bounded time; no ghost layer.
- No front layer where the material's level does not reach the object.
- No background visible below a body's contour; no tunnels, holes or trenches.
- Front contour continuous with the surface either side (seam), no specks, no row switching on.
- The front layer draws in its own material's colour and order (oil above water in front too, not water's colour).
- Reactions and phase changes behave the same in front of an object as in the open.
- Frame time at LOW and HIGH; flag any case more than 20% over its open control.

## 4. Method

Use `data-first-verification`: recorded series, not screenshots; shots only to judge the look. Scenario matrix is
generated: full cross product where cheap, pairwise across the rest, plus seeded random fuzz (random material, object,
edit sequence) with each seed logged. Add metamorphic checks: mirroring a scene mirrors the result; adding an object
then removing it restores the open picture; LOW and HIGH agree within tolerance. Every failure is saved as a setup in
`setups/` that reproduces it, gets a ticket on pixel-game-4 with the numbers, and is fixed or reported with why not.
Do not loosen a threshold without a measured reason in the checklist.

## Deliver

The checklist with every row filled, a findings table (failure, cause, fix commit or why open), the suite runnable as
one command, a before/after gallery for each failure fixed, `docs/receipts/TEST-W3.json`, preview URL. Existing
suites green; #454 and #457 separate. Commit and push each step. No deploy.
