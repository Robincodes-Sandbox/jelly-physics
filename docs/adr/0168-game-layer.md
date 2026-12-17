# 0168 · A separate game client for Jelly Physics

17 December 2026 · #487 · accepted before implementation

Robin wants the game to use Jelly Physics as its engine. Keep the
existing sandbox as the default application. Its startup, saved
settings, HUD, tools, player and controls have no game-mode checks.

## Boundary

The game has its own entry under public/game/. Its modules own the seed,
route, terrain placement, streaming policy, camera, material budget,
input bindings and presentation. Only its engine adapter imports the
public GPU bindings. The existing Workshop runner owns movement,
sprite collision, weapons and damage. Reuse the existing carried-art
functions. Do not import the sandbox application or make another
runner. A catalogue link outside the application opens the game.

Use the existing packed soil and sod solids (0064). They already
supply collision, texture, impact resistance and loose debris.
Submit static terrain through the ground API and let the engine
handle impacts. Keep no second mutable collision map. Read materials
back from the world to verify cuts. Any missing primitive belongs in
a general public engine interface with no sandbox opt-in by default.

## First slice and limits

Three 256 by 144 design screens at 37.5 mm per pixel fit a single
fixed solver allocation. The first probe found the 800 px interior
limit in sandbox_sized. At 384 px per screen the right wall crossed
the route at x=804. Use 768 px total and keep the Workshop scale. Stream visible scenery in chunks. Keep the
collision field resident for this small demo so a projectile or a
returning player cannot encounter an artificial edge. Do not rebuild
the world on scroll. The camera translates all gameplay layers together
and maps the pointer back through the same transform.

Budget loose matter separately from static cells. Reserve headroom for
breakage. Record particle count, ground identities before and after a
real impact, the camera path and frame intervals. Measure larger worlds
before moving to a sliding solver window. See docs/plans/game-engine.html
for later stages, including erosion, persistent chunks and saved edits.

## CPU backport

This client targets the WebGPU public interface. No solver change.
