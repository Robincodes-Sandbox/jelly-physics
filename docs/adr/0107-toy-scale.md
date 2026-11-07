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
- **x1 stays as a test scale** (Robin, 6 Nov: "we can keep 1x scale though for testing"): the menu is x1 (test),
  game, x10, x100, x1000 and a saved `scale` of 1 is kept; the default for a new visitor stays the game scale. The
  harness's 1.5 cm cases are the physics tests. (A first pass dropped x1 from the menu and prefs.)
- **The tank is 20% lower**: hull and turret above the 0.48 m clearance at 0.75 of the first drawing, 1.96 m to the
  turret roof, the same length; the corners rounded for the toy look.
- **A look must not change the physics.** The bodies carry one material per pixel and no per-body tint, so the toy look
  is in the shapes only: rounded corners and a chunkier drawn barrel with a muzzle block (the collider tube as before).
  A first pass drew the turret in brick and a basalt rim round hull and turret for colour; it was dropped, since 123
  pixels of the slice then heated, broke and fell as brick and basalt. The slice's mass and centre of mass did not
  move either way (101.777809 kg, (10.031406, 3.306636) m at x2.5 after a step, before and after): the rigid parts
  take explicit masses and the drawing's moments count pixels, not their material. A two-tone tank waits on a
  render-side look id beside the material.
- **Reloads are a game clock.** A mount's `reload_s` (3 s main gun, Robin, 6 Nov: "yea 3s is fine for sim"; 6 s for the
  micromissile pod) is wall seconds at every scale, on purpose, while the rows' own rates follow the laws (the coax
  fires at 20/sqrt(b), about 40 a second at x2.5).
- **The browser checks' bands follow the rows' laws** from the page's scale (`jpDebug.scale()`): the main gun's
  momentum band, written as j > 1000 N s at x10, is 1000 (k/10)^3.5 (the rifle is drawn at x1, so its momentum goes as
  k^3.5); the coax's 16-22 a second is times 1/sqrt(b). At x10 both are as written.
- **The micromissile** is a model rocket on an Estes C6 (ThrustCurve.org, NAR: 8.82 N s, 4.74 N average, 1.86 s,
  10.8 g propellant), drawn at x10; on the tank's and turret's mounts.

## Consequences

- Mass stays exact in integer units; a fractional factor rounds a row's unit count once, where the row is made.
- `world_scale_of` rounds the scale to a thousandth so x2.5 is 2.5, not 2.4999998.

## Timing (6 Nov, tools/toyscale-timing.mjs, headless Chromium on WebGPU, 3 runs each, medians with the spread)

A 12 by 12 px sand block let go 100 px above concrete. The GPU was shared with other agents' runs, so treat the
wall times as noisy, although the spread came out tight.

| scale | pixel | free fall sqrt(2h/g) | sim to impact | wall to impact (spread) | fps | substeps | peak |
|---|---|---|---|---|---|---|---|
| x10 | 15 cm | 1.749 s | 1.783 s | 1.782 s (1.768-1.801) | 120.4 | 2 | 16.9 m/s |
| x2.5 (game) | 3.75 cm | 0.874 s | 0.917 s | 0.906 s (0.905-0.917) | 120.2 | 2 | 8.5 m/s |
| x0.625 | 0.94 cm | 0.437 s | 0.483 s | 0.472 s (0.470-0.480) | 120.5 | 2 | 4.3 m/s |

The game scale lands the same on-screen pour in half the time of x10 (sqrt 4), at the same frame rate and substeps.
