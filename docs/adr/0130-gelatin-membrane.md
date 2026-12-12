# 0130 Liquid-filled gelatin cubes

2026-12-12, feat/gelatin-cube, #354.

The Gelatin cube is a passive 48-play-pixel square with a two-play-pixel membrane. Place it in open space and choose any liquid accepted by the active solver. The fill supplies the chamber's mass and a stiff area constraint. The core moves with the perimeter while sealed. It has no separate internal sloshing or heat exchange.

Eight perimeter nodes in jp-play give the walls their stretch, shear and bending range. XPBD length and area constraints oppose compression, so a squeezed square widens until strain or area loss exceeds the membrane's capacity. A fixed sweep samples the vertices and the edges between them against solids. Contact friction and restitution affect the actual velocity. A square falling onto a corner can tip and tumble. The contact solve and the released fluid both use bounded speeds.

Each of the four sides publishes a finite-mass mask to the existing WebGPU matter solver. Independent loads let opposing fluid forces squeeze the chamber even when their total force is zero. Terrain and props take contact reactions. The masks and their colours follow the solved perimeter. The shaded edge brightens under strain. Up to four chambers share the mask and spill budget.

The tear threshold is 35% local extension with damage accumulating above it, or 67% extension in one step. Excess area loss also contributes to failure. At failure, both the fill and the membrane convert into ordinary GPU particles. The fill keeps the selected material. The wall becomes pourable Jelly. The integer cell inventory owns the complete mass until placed or carried out of bounds. Release is bounded per tick and retains parcels when particle slots or open space are unavailable. The Jelly palette material is a viscous, shear-thinning liquid with 85 Pa s at rest and a 4 Pa s high-shear limit.

The optional GEL1 setup section retains the membrane pose, velocities, fill and any pending spill. It precedes the existing optional GRW1 section. Old setups still load. Replays store placements as a typed event.

Run `cargo test --release -p jp-play --test gelatin` for rebound, tipping, and controlled compression, and `node tools/gelatin-check.mjs` for rendered WebGPU motion, rupture, particle counts and desktop and touch placement.

## CPU backport

The membrane step is shared. A CPU port needs a driven matter mask per side, pressure and contact reaction collection, and placement of the same liquid parcels into the CPU particle store. The material table already includes the pourable liquid.
