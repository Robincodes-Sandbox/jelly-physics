# 0133 Narrow vents and loaded gelatin

Accepted 14 December 2026. Pixel-game-4 #369–#373.

## Water through a gap

The old test was binary. A one-pixel hole removed the whole ring from the pressure calculation. A short passage can discharge water at a limited rate. Excess inflow can still load the wall.

On a terrain or body mask edit, the first flood identifies the entire exterior. Look only there for open spans of at most eight play pixels between opposing walls. Repeat the exterior flood with those spans excluded, leaving pressure regions on the inside. The particle solver sees the original opening throughout. Closed regions keep their existing pressure rule. Queries that require a physical seal still reject a vented region.

The flow rate comes from the moving particles. For a vented region, limit the local compression contribution by five times the positive fractional bulk overfill, then multiply by span / (span + open faces), with span the square root of the area in pixels. This is a game approximation to pressure relief. It prevents a passing jet loading an otherwise empty ring. The cutoff and relief factor are calibrated on the ring cases below. A tick admitting new matter to fixed terrain uses the same available velocity head as a moving mask, including the incoming speed and the gravitational fall across the box.

## Stacks and submerged chambers

A side's raster origin moves in whole pixels. Using that change as a contact velocity made two stationary chambers kick one another. Sample the side's continuous velocity and spin instead. A hard contact between membranes uses the node impulses and four times the edge and shear compliance for the rest of the impact solve. Rigid surfaces retain the bulk rebound. This keeps measurable squash on the offset drop without renewing a bounce at rest.

The six-pixel body displacement search could move a trapped particle through the four-pixel floor into grid padding. In the hot stack, losses occurred at y = 4–6 px with nearly zero incoming velocity. Reject candidates whose centre path crosses fixed terrain. The walk costs at most five intermediate samples and only runs during ejection. This leaves the normal open-boundary rule intact.

The fire pass checks solvent mass after gather, including salt water. Flames and sparks in water end before heat transfer. A one-cell bubble with water above and on both sides also quenches them. The same rule gates ignition from hot fuel. Smoke, steam, phase changes and the colour of hot material are independent. Exposed oil can sustain a flame.

The sealed-liquid shader uses the existing flow coordinates to move fine grain and hot seams. The thinner reflective band preserves different optical depths across fills. Rupture removes the mask, so the released particles have ordinary material shading.

## Checks

Run `node tools/chamber-check.mjs URL` on Metal. Each scene waits for the device every tick and stops at excessive speed, a substep cap, a missing chamber or a non-finite value.

- A side opening of 4 px drains under 2 × 2 px additions every four ticks. With 16 × 16 px additions, both fixed and moving rings fracture. A 22 px outlet drains the same larger inflow without fracture. The closed control fractures.
- The late 150-tick maximum centre movement went from 1.337 to 0.002 px/tick for three dry chambers and from 0.277 to 0.013 for the submerged pair. Limit 0.06 px/tick, rim limit 0.2.
- Drop 2,856 lava particles then 4,032 tar particles on three medium chambers. Four repeat runs kept the entire lava plus basalt count. The final build had 1,804 liquid and 1,052 basalt at the last sample. Tar boils and can burn. The test makes no claim about the buoyancy of a stiff liquid (#94).
- `tools/gelatin-check.mjs` checks deformation, transparency, sealed detail and release. `gpu_fire` reproduced 137 flame pixels after flooding before the change and zero after, with a separate exposed oil control. `tools/overlap-check.mjs` checks the original wall scenes.

## CPU backport

The membrane solve is shared in jp-play. A CPU sandbox would need the pressure-region scan at terrain edits, continuous side motion, fixed-ground checks on displaced particles and a solvent check for combustion. The WebGPU fill shader and fire slots are specific to the live path. The CPU reference solver stays frozen.
