# Impact smoke, debris, bubble trails, backdrops (#176, #175, #177), 5 Nov 2026

For Codex (gpt-6.1-sol). Jelly is a 2D MLS-MPM pixel sandbox in Rust with WebGPU compute shaders and a JS viewer; the
world is a 2D slice, 1.5 cm a pixel, the sandbox 6.12 x 3.36 m. Three jobs left from Robin's voice note of 4 Nov
(2026-11-04-214233) and his backdrop request, in this order. Push after every step.

## Read first, and only this

- `CLAUDE.md`: the Commands table and the Rules section.
- `.claude/skills/engine-design/SKILL.md`: physical constants in SI with sources, mass exact, energy accounted; a
  game choice is labelled as one in its row.
- `docs/plans/weapons.md`: the "Round six" section (steps 1 to 3 done, 4 and 5 left) and "#178" (the `slow` setting:
  rounds fly at a quarter speed and hit with their real speed).
- For job 3, `docs/plans/backdrops.md` on branch `backdrops`: the whole design is written there.

## 1. Impact smoke and debris (#176), worktree `~/Projects/pixel-game-4-guns`, branch `guns`

Robin: smoke should be physical, caught in air currents, "use actual, like the steam system, but for debris smoke",
starting at the point of impact, drifting slightly, a small cloud; at the moment "it's going through the wall". Debris
fires out far too fast and too far; it should follow the force and the fragment's size.

- Smoke: put impact smoke into the air grid as soot and heat at the impact cell (the way the grenade's trail and the
  rocket's exhaust already do, `trail_soot_kg_m`, `soot_kg_kg`), so the air pass carries it, walls block it and it
  rises with its heat. Remove or retire any drawn-only smoke sprite that ignores walls. Amount from the impact's
  energy and the material (dust from sand and soil, fines from concrete), sourced or labelled a game choice.
- Debris: measure first (launch speed and range per fragment size from recorded data, not screenshots), then make
  the launch speed follow the impulse over the fragment's mass with a real energy split (most of an impact's energy
  goes into deformation and heat, a small share into ejecta; cite the source you use), and drag on small fragments.
  Large parts fall back near the crater, small ones drift, dust hangs.
- Tests: a law test that debris speed falls with fragment mass for one impulse, one that smoke never crosses a wall
  cell, and the existing guns tests green.

## 2. Bubble trails (#175), same branch

Robin: standardise trails through things; a bullet through water leaves bubbles that rise. One shared effect for
anything moving through a liquid (rounds, pellets, grenades, rockets, fragments): air drawn in behind it as bubbles
that rise at their real rise speed for their size and burst at the surface. A round-two bubble trail exists in
`public/viewer/guns.js` as a visual only; replace it with the shared effect. Check it under the `slow` setting.

When 1 and 2 are green: `tools/gate.sh`, `tools/build-web.sh`, commit the web build,
`cd ~/Projects/pixel-game-4 && tools/branch-viewers.sh guns`, `node tools/viewer-check.mjs
https://pixel-game-4.projects.localhost/b/guns/`, `node tools/pad-check.mjs` and `node tools/game-check.mjs
--no-frames` on it (game-check's walk, fire-recoil, blast-ground and pool are listed WRONG already; no new WRONG).
Stills of a shot into sand behind a wall and a shot into water to `~/Movies/jelly-guns/r6-*.png`. Then fast-forward
master: `cd ~/Projects/pixel-game-4 && git merge --ff-only origin/guns && git push origin master` (master's checkout
is clean; if master has moved, merge it into guns first and re-run the gate).

## 3. Backdrops (#177), worktree `~/Projects/pixel-game-4-backdrops`, branch `backdrops`

Robin: "give me a choice of backgrounds create two more - one is a beautiful snowy mountain backdrop, greyish
turbulent skies (render some weird floating monoliths) and light snowfall (realistic, proper noise based snow
flurries), second is a beautiful forest, leaves falling from the trees".

- The branch was cut from an older master: merge `origin/master` into it first.
- Done there: the machinery split (`public/viewer/backdrop.js`, `backdrops/kit.js`, `backdrops/hall.js`), a picker in
  the top bar and Start's settings saved in prefs, `tools/backdrop-stills.mjs` (written, never run). `mountain.js` and
  `forest.js` are placeholders that re-export the hall. The split has not been opened in a browser: first run
  `cd ~/Projects/pixel-game-4 && tools/branch-viewers.sh backdrops` and
  `node tools/backdrop-stills.mjs --only hall --no-time` to see the hall still comes on as before.
- Then build the mountain and the forest as designed in `docs/plans/backdrops.md` (layers, palettes, the churning sky,
  monoliths, the noise-driven snow, trunks, canopy, light shafts, the falling leaves). Same idiom as the hall: a pixel
  a play pixel, 4x4 Bayer dither, muted, behind the matter without competing with it. Static layers cost nothing a
  frame; the animated ones (sky, snow, leaves) stay small and stop under prefers-reduced-motion. House taste:
  `~/Projects/.container/docs/AESTHETIC.md`; no generic demo look.
- Measure frame time per backdrop against the hall and none with `tools/backdrop-stills.mjs` (mean, p99, worst; the
  viewer holds 120 fps). Stills hall.png, mountain.png, forest.png and motion strips to `~/Movies/jelly-backdrops/`.
- `tools/gate.sh`, viewer-check, layout-check (watch the extra dropdown at 390 px), backdrop-check, pad-check on
  https://pixel-game-4.projects.localhost/b/backdrops/ . Then merge into master the same way as job 1.

## Rules

- Environment: `export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"`; local HTTPS
  needs `NODE_EXTRA_CA_CERTS="$HOME/Library/Application Support/Caddy/pki/authorities/local/root.crt"`.
- **One GPU job at a time on this Mac.** Before every GPU run (jp, harness examples, gate, Playwright tools) wait with:
  `gpuwait() { k=0; while [ $k -lt 2 ]; do if pgrep -f "^(\./)?target/release/jp |release/examples/(inspect|jitter|aabench|beamheat)|tools/gate\.sh|node tools/(pad-check|viewer-check|layout-check|game-check|strip|melt-strip|material-draw-check|jitter|guns-mass|guns-probe|guns-pile|guns-stills|guns-speed|backdrop-stills)\.mjs" >/dev/null; then k=0; else k=$((k+1)); fi; sleep 10; done; }`
  and bound every run: `perl -e 'alarm shift; exec @ARGV' 900 <cmd>`. A runaway GPU job freezes all of macOS. After
  case runs, `git checkout tests/history/`. Never write a wait loop that pgreps a pattern found in its own command line.
- `cargo fmt --all` and clippy before each commit; the gate checks both.
- Never loosen loop ceilings, the substep cap or the runaway guard. Don't widen case bands to make things pass.
- Install nothing. Never read or open `~/Projects/pixel-game`, `pixel-game-2` or `pixel-game-3`. Don't touch
  `/opt/homebrew/etc/Caddyfile` or `~/Projects/.jelly-diag`. Delete any big /tmp data you make.
- Commit and push after each step, descriptive messages, no AI attribution or tool names anywhere. Keep the hand-overs
  current at each commit (`docs/plans/weapons.md` "Round six" for 1 and 2, `docs/plans/backdrops.md` for 3), so the
  work can be stopped and picked up at any point.
- Tickets: `TIX_AUTHOR=sol TIX_MODEL=gpt-6.1-sol tix note pixel-game-4#176 "..."` (and #175, #177) with findings as
  you go; `tix done` each when it is on master.

## Finish with

A short reply per job: what changed (commit hashes), the numbers measured before and after, the checks, the stills,
master's head, and anything needing Robin.
