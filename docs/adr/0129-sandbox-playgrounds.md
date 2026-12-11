# 0129. Sandbox playgrounds, boundary walls and entities

Accepted 11 December 2026. Tickets #348, #349, #350 and #351.

## Built-in layouts

Levels, Platforms and Landscape go in the existing Load menu. Their reserved identifiers and normalized
recipes live in the viewer. They build on a fresh sandbox at the selected display density and aspect ratio.
Custom snapshots keep their existing storage, names and deletion action. Loading a built-in layout never
writes a server or browser save.

## Boundary and outflow

The GPU sandbox marks its surrounding terrain with a protected solid row using rock's appearance and contact
values. Impact and crater resistance use the existing unbreakable-solid rule. Laser and thermal damage reject
the same protected material. The Erase tool and the Load menu's Remove walls action are explicit edits. The
bulk action removes only the enclosing wall material. New setups preserve erased gaps in the ordinary ground
runs. Earlier setups migrate existing rock in the canonical boundary strips.

Blob contacts read actual terrain at the view's edges. A blob through a gap remains visible as long as its
deformed outline intersects the view. Its owner retires the collider and the actor after the whole outline
leaves the bottom or either side.

## Props and outlines

Crates and barrels are individually placed rigid bodies, with masks presented to matter as moving boundaries.
A crate's board assembly fails when the largest solved contact impulse over the tick, or the measured matter
load, exceeds its nominal compressive limit. A blob's reaction impulse can contribute to that load. The board
masks partition the original crate, preserving its mass and inherited rigid point velocities. Fragments are
separate ordinary bodies. An intact prop's material identifies it on a saved setup.

Circle, Cube, Triangle and Pentagon share a placement control with size and colour. The outline decides mass,
inertia and collisions and feeds the raster used by the matter solver. Circles keep the disc contact path.
Polygons use separating axes with a contact arm for impulses and torque. Contact-aligned squash deforms the
drawn skin. Older placement and recording events still select circles.

The browser probe exercises each built-in, immutable entries, an isolated custom save, open edges,
a low and high crate drop, solid fragment mass and both toolbars. The native entity tests compare the
cube's support height to a circle and test a mixed pair contact.
