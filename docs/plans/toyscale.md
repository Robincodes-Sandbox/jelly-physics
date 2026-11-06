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
5. [~] toy look (drawing done: rounded hull, dark rim, brick turret, chunkier barrel; stills pending); stills in docs/plans/toyscale/.
6. [ ] checks; timing table x10 / x2.5 / x0.625.

## Progress

- 6 Nov: viewer any scale, game x2.5 default, x1 gone (2f..); TankSpec::at_scale and the toy factor (guns.rs
  `toy_factor`, `TOY_DRAWN_AT`); tank 20% lower. Merged origin/micromissile: the row is now a C6 model rocket drawn at
  x10 (`unscaled`), on the tank (pod of 2 bursts, 6 s reload) and turret. mounts.rs momentum test now fires each
  weapon from hosts at rest: the turret's micromissile burst missed the 1e-4 band by 5.6x only because the stand
  carried earlier rows' momentum (f32 floor); band unchanged.
- Target dir: CARGO_TARGET_DIR=~/Projects/pixel-game-4-mounts/target (shared, builds clean). build-web.sh copies from
  ./target, so symlink target -> that dir before building the wasm.
- Timing: `node tools/toyscale-timing.mjs https://pixel-game-4.projects.localhost/b/toyscale/ 3 10 2.5 0.625`.
