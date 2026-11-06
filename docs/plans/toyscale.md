# toyscale (pixel-game-4#251, #236)

Hand-over for the toy-scale branch. Branch `toyscale` from origin/mounts, worktree ~/Projects/pixel-game-4-toyscale.
ADR: 0107 (0104 mounts, 0105 bearing, 0106 shapes taken on 6 Nov).

## The ask (Robin, 6 Nov)

The game view looks like x10 today (camera, tank pixels, terrain pixels); the physics underneath runs at a quarter of
x10's length scale, x2.5 (3.75 cm a pixel). Tanks and everything they carry a quarter size physically, so the same on
screen. Drop 1x from the menu and prefs; default the game scale. Tanks 20% shorter, more toy-like. Micromissile on.

## The scale rule

- World scale k = play pixel / 1.5 cm, now any positive number (`?scale=2.5`, `?scale=0.625`), not rounded.
- Vehicles are drawn at x10: at scale k a host (tank, turret) and the `unscaled` rows are taken by toy factor
  b = k / 10 with the same laws as guns.rs `at_scale`: lengths b, masses b^3, speeds and times sqrt(b), rates
  1/sqrt(b), power b^3.5 (force b^3 times speed sqrt(b)), charges b^3. So pixels, arcs, craters and recoil look the
  same at every k; the rest of the guns already follow k by the same law, so they sit with the tank as at x10.
- k = 1 (the harness's physics cases) is unchanged.

## Steps

1. [x] viewer: any numeric scale, no 1x, default 2.5; un-round k in webgpu lib.rs and tank.rs.
2. [x] TankSpec.k and at_scale; turret by b; unscaled rows by b.
3. [x] tanks 20% shorter (hull and turret heights).
4. [x] merge origin/micromissile; mount weapon; Estes motor data; scaled.
5. [x] toy look (rounded hull, chunkier barrel; the brick turret and basalt rim dropped, a look must not change physics; stills before-x10.png, after-x2.5.png); stills in docs/plans/toyscale/.
6. [x] checks (misses listed below); timing table x10 / x2.5 / x0.625 (below).

## Progress

- 6 Nov: viewer any scale, game x2.5 default, x1 gone (2f..); TankSpec::at_scale and the toy factor (guns.rs
  `toy_factor`, `TOY_DRAWN_AT`); tank 20% lower. Merged origin/micromissile: the row is now a C6 model rocket drawn at
  x10 (`unscaled`), on the tank (pod of 2 bursts, 6 s reload) and turret. mounts.rs momentum test now fires each
  weapon from hosts at rest: the turret's micromissile burst missed the 1e-4 band by 5.6x only because the stand
  carried earlier rows' momentum (f32 floor); band unchanged.
- Target dir: CARGO_TARGET_DIR=~/Projects/pixel-game-4-mounts/target (shared, builds clean). build-web.sh copies from
  ./target, so symlink target -> that dir before building the wasm.
- Timing: `node tools/toyscale-timing.mjs https://pixel-game-4.projects.localhost/b/toyscale/ 3 10 2.5 0.625`.

## Timing (6 Nov, tools/toyscale-timing.mjs, headless Chromium on WebGPU, 3 runs each, medians with the spread)

A 12 by 12 px sand block let go 100 px above concrete. The GPU was shared with other agents' runs, so treat the
wall times as noisy, although the spread came out tight.

| scale | pixel | free fall sqrt(2h/g) | sim to impact | wall to impact (spread) | fps | substeps | peak |
|---|---|---|---|---|---|---|---|
| x10 | 15 cm | 1.749 s | 1.783 s | 1.782 s (1.768-1.801) | 120.4 | 2 | 16.9 m/s |
| x2.5 (game) | 3.75 cm | 0.874 s | 0.917 s | 0.906 s (0.905-0.917) | 120.2 | 2 | 8.5 m/s |
| x0.625 | 0.94 cm | 0.437 s | 0.483 s | 0.472 s (0.470-0.480) | 120.5 | 2 | 4.3 m/s |

The game scale lands the same on-screen pour in half the time of x10 (sqrt 4), at the same frame rate and substeps.

## Check results at /b/toyscale/ (72e7c77)

- viewer-check ok (3.75 cm, 15.30 x 8.40 m, 30 fps, substeps 2); pad-check ok.
- tank-check: one MISS, "space fires the main gun once": j = 87.35 N s against the band j > 1000. The rifle's momentum
  goes as k^3.5, so x2.5 is 1/128 of x10. Band left alone; it was written for x10.
- mount-check: two MISSes, "a click fires the main gun once" j = 89.7 against > 1000, and "the coax held fires at about
  20 a second" 39.7/s against 16-22 (the row rate is 20/sqrt(0.25)). Bands left alone.
- reload_s stays wall seconds, a game clock (Robin: "yea 3s is fine for sim"); in ADR 0107.
- Bands ported to the rows' laws from `jpDebug.scale()`: main gun j > 1000 (k/10)^3.5, coax 16-22 x 1/sqrt(b).

## Micromissile flight (6 Nov, tools/micromissile-flight.mjs at /b/toyscale/?start=tankfield, x2.5)

One burst from Tank 1 (E twice to "micromissiles"), sampled at 10 Hz; series in toyscale/micromissile-flight.jsonl.
Six rounds out; 17 m/s at 0.17 s, 25 at 0.28, 30 at 0.37, 37-39 at 0.48 s (about 65 m/s^2, the C6's 4.74 N average on
the scaled airframe less drag and g); one round gone between 0.17 and 0.28 s (a fuze on something near the muzzle,
not traced); the other five reached 287 px from the muzzle (x 368 of a 408 px field) still under burn and were gone by
0.58 s, which fits leaving the field's right edge. Burn at x2.5 is 1.86 x sqrt(0.25) = 0.93 s. No page errors.

- 6 Nov: x1 back in the menu as "x1 (test)" and accepted from saved prefs (Robin: "we can keep 1x scale though for testing"); default still x2.5.
