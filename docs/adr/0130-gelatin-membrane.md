# 0130 Liquid-filled gelatin cubes

2026-12-12, feat/gelatin-cube, #354.

The Gelatin cube is a passive square with a two-play-pixel membrane. Small, Medium and Large are 48, 72 and 96 play pixels per side. Small preserves the original size and is the default (#355). Place it in open space and choose any liquid accepted by the active solver. The fill supplies the chamber's mass and a stiff area constraint. The core moves with the perimeter while sealed. It has no separate internal sloshing or heat exchange.

Eight perimeter controls in jp-play give the walls their stretch, shear and bending range. Quadratic arcs round the corners. Tangent Hermite spans pass through each loaded midpoint to retain its deflection while spreading the bend along the edge (#357). A swept contact acts on the controls that shape the arc it strikes. XPBD length and area constraints oppose compression, so a squeezed square widens until strain or area loss exceeds the membrane's capacity. Contact friction and restitution affect the actual velocity. A square falling onto a corner can tip and tumble. The contact solve and the released fluid both use bounded speeds. The wall compliance rises with the cube of its span at equal thickness. Shape motion damps more slowly than drift, and the middle of a loaded side takes most of the impulse. Large has the greatest flex and slowest recovery. The area constraint keeps its original stiffness.

Each of the four sides publishes a finite-mass mask to the existing WebGPU matter solver. Independent loads let opposing fluid forces squeeze the chamber even when their total force is zero. Terrain and props take contact reactions. The masks, colour and backdrop lens follow the same sampled rim. The rim normals guide a broad bevel and an upper glint, with softer reflected light on the lower edge. The core takes on the tint of its liquid and transmits more of the scene. The draw pass composites the core and the rim with different coverage. The viewer samples the scene's parallax backdrop through a lens fitted to the deformed outline. Its magnification follows the span and its direction follows the tilt and stretch. The stamp remains solid to the matter solver and foreground terrain stays opaque. Without a backdrop, the tint blends with the engine's air colour. Up to four chambers share the mask and spill budget.

The tear threshold is 35% local extension with damage accumulating above it, or 67% extension in one step. Excess area loss also contributes to failure. At failure, both the fill and the membrane convert into ordinary GPU particles. The fill keeps the selected material. The wall becomes pourable Jelly. The integer cell inventory owns the complete mass until placed or carried out of bounds. Release is bounded per tick and retains parcels when particle slots or open space are unavailable. The Jelly palette material is a viscous, shear-thinning liquid with 85 Pa s at rest and a 4 Pa s high-shear limit.

The optional GEL1 setup section retains the membrane pose, velocities, fill and any pending spill. It precedes the existing optional GRW1 section. The existing setup record infers size from the saved side and wall dimensions. Replays store the size with placement. Earlier records select Small.

Run `cargo test --release -p jp-play --test gelatin` for rebound, tipping, controlled compression and post-impact oscillation, and `node tools/gelatin-check.mjs` for WebGPU motion, rupture, particle counts, size selection and backdrop optics on desktop and touch.

## CPU backport

The membrane step is shared. A CPU port needs a driven matter mask per side, pressure and contact reaction collection, and placement of the same liquid parcels into the CPU particle store. The material table already includes the pourable liquid.
