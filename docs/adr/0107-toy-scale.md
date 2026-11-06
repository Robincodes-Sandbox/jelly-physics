# ADR 0107: the toy scale

Status: proposed (pixel-game-4#251, #236), 6 Nov 2026. Branch `toyscale`.

## Context

Robin, 6 Nov: "get rid of 1x scale, 10x scale becomes default, keep tanks etc same size but physics scale down 4x so
e.g. material flows 4x faster etc. [...] I want it to feel snappier like a game rather than the physics being as
realistic as possible. tanks shouldn't be actually smaller that's just how it feels. also do actually make then 20%
shorter lol. and a little more toy like, or stylised". Then: "ensure micromissles are enabled too".

## Decision

- **The game scale is x2.5**, a 3.75 cm play pixel: a quarter of x10's lengths. The box, the camera and the terrain
  are the same pixels as at x10; the laws are unchanged and read the pixel's metres, so gravity-driven motion over the
  same pixels takes sqrt(1/4) = half as long (Froude: time goes as sqrt(L/g)). "4x faster" literally is x0.625
  (a sixteenth); the viewer takes any positive `?scale=` so the two can be tried side by side.
- **The vehicles are drawn at x10** (`TOY_DRAWN_AT`). Below x10 the tank (`TankSpec::at_scale`) and the `unscaled` gun
  rows (the coax, the rpg, the launcher, the micromissile) are taken by the toy factor b = k / 10 with the laws
  guns.rs `at_scale` already uses for every other row: lengths b, masses b^3 (the slice's share, the pixel over the
  track width, is unchanged, both a quarter, so a slice's mass goes as b^3 too, by the bodies' own volume rule), speeds and times sqrt(b), rates and
  frequencies 1/sqrt(b), power b^3.5, charges b^3 (a crater's radius goes as the charge's cube root, so b in metres,
  the same pixels). At and above x10 b = 1: everything as before. At x1, the harness's physics scale, nothing changes.
- The placed turret and the other gun rows were already drawn at x1 and taken by k, so they sit against the tank at
  x2.5 as at x10 with no change.
- **x1 leaves the viewer's menu** (game, x10, x100, x1000); a saved `scale` of 1 falls back to the game scale. The
  harness's 1.5 cm cases stay: they are the physics tests.
- **The tank is 20% lower**: hull and turret above the 0.48 m clearance at 0.75 of the first drawing, 1.96 m to the
  turret roof, the same length; the corners rounded for the toy look.
- **The micromissile** is a model rocket on an Estes C6 (ThrustCurve.org, NAR: 8.82 N s, 4.74 N average, 1.86 s,
  10.8 g propellant), drawn at x10; on the tank's and turret's mounts.

## Consequences

- Mass stays exact in integer units; a fractional factor rounds a row's unit count once, where the row is made.
- `world_scale_of` rounds the scale to a thousandth so x2.5 is 2.5, not 2.4999998.
