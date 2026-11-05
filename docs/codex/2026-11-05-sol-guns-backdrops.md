# Impact smoke, debris, bubble trails, backdrops, granular spray (#176, #175, #177, #179), 5 Nov 2026

For Codex (gpt-6.1-sol). Jelly is a 2D MLS-MPM pixel sandbox in Rust with WebGPU compute shaders and a JS viewer; the
world is a 2D slice, 1.5 cm a pixel, the sandbox 6.12 x 3.36 m. Five jobs left from Robin's voice note of 4 Nov
(2026-11-04-214233), his backdrop request, blast performance and his note on granular streams, in this order. Push after every step.

**Closed, 5 Nov 14:00: the next brief is `2026-11-05-sol-round-two.md`.** **Status, 5 Nov 10:00:** jobs 1 to 3 are done and on master (921836c); the guns and backdrops worktrees are
removed. Job 4 was taken by a Claude agent on branch `blastperf` (5 Nov 10:10): check that branch and docs/plans/blast-perf.md before starting it.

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

## 4. Blast performance (#89), new worktree `~/Projects/pixel-game-4-blastperf`, branch `blastperf`

Robin, 5 Nov: frame rate drops a lot when explosions happen (grenades especially); optimise heavily. Create the worktree
from master after job 3 has merged. Read the notes on `tix show pixel-game-4#89`, `#97`, `#99` first.

What is known (3 Nov, measured on a busy machine, so re-measure): dispatches a substep are fixed (about 750, MGPCG at 8
iterations, friction alone 220: #99). What scales with blasting is the substep count: 3.0 at rest with 427k particles,
5 to 7.7 during blasts (up to 5813 dispatches a tick, 24 to 38 ms GPU), because the substep rule takes the global max
particle speed (25 to 50 m/s after an impact, 2 to 3 times anything the hose puts in). Codex review #97: keep the max as
a safety bound; a percentile only with a conservative separate integration for fast particles.

Measure first, on a quiet machine (check `uptime` load under 3 before trusting any ms): a scripted series of grenade and
rocket blasts on high (`jp budget`, `--kernels`, gpuDoneMs), per tick: substeps, dispatches, GPU ms per pass, the speed
distribution (p50, p99, max) and how many particles are above the speed that sets the substeps, and how many regions
blasts wake. Write the table in `docs/plans/blast-perf.md`. Then, in the order the numbers say, aiming for blasts costing
no more than 1.5x a quiet frame:

0. **Try the cheap route first: a blast as a growing invisible solid.** Robin, 5 Nov: dropping a big circle of sand
   into a pile shoves the rest outwards fast and costs nothing extra, so fake the blast the same way. For a few ticks
   the charge is an invisible solid disc (a kinematic body, or solid cells the grid already handles) that grows to the
   crater's radius (scaled distance, crater radius by the cube root of the charge; source it) and is then removed. It
   pushes matter at its growth speed, which bounds the speeds the blast gives and so the substeps, and it gives the
   crater width game-check's blast-ground wants (0.2 to 0.5 m, now 0.105). Keep the air grid's shock and heat as they
   are; add a few fast ejecta on top as ballistic particles (step 2) for the throw. A game choice (engine-design 9.4):
   named constants with reasons, mass exact, deterministic. Grow it over several ticks, not one (an overlap removed in
   one tick is how the old drop tool exploded, #52). Measure it against the real-blast route; if it reads right and
   holds the 1.5x target, it wins.
   **It must respect layers** (Robin, 5 Nov: on soil over solid rock the blast takes the soil away but not the rock).
   So not a rigid disc that shoves everything equally: grow it per direction. Cast rays from the charge (say 64); each
   ray carries a share of the energy budget and spends it per metre on what it passes through by that material's
   resistance (a property column, e.g. a cratering resistance in J/m3 from strength or cohesion, never by name, rule
   7.5), so the shape grows far into sand and soil and stops at rock, concrete or a drawn solid, which only crack
   within a small radius if the energy beats their strength (#3, #122). A ray stopped early hands its leftover to the
   rays that are still going, the way rock under soil reflects the blast up: more soil thrown upward, not less. Test
   cases: soil over rock (crater stops at the rock face, soil thrown higher), a charge against a concrete wall (wall
   pitted, the open side takes the blast), sand over water.
1. **Where the fast particles come from.** Separate real ejecta (a blast genuinely throws grains at tens of m/s) from
   spurious speed (impact and wall handling, the unconverged pressure solve). Fix the spurious source; never cap speeds
   to hide it.
2. **Fast, dilute particles leave the substep rule.** Airborne ejecta with few neighbours fly ballistically (gravity,
   drag against the air grid, swept collision against solid cells so nothing tunnels) and rejoin the continuum when they
   land or slow. The substeps then follow the dense matter only. This is the dense/dilute split job 5 writes up, so
   build it once, in a form job 5 can reuse.
3. **Cheaper fixed cost a substep.** Friction's 220 full-grid dispatches (#99: block Schwarz in workgroup memory, keep
   its dissipation and convergence), the pressure solve (warm start from the last substep), and work done over the whole
   box that only the woken regions need (#100).
4. Wake regions: a blast should wake only what it reaches.

No new indirect dispatches (Windows D3D12 costs about 50 us each). Tests: the existing laws and cases green with no band
widened, a law that a ballistic particle and the continuum agree on a free-fall arc, mass and momentum conserved across
leaving and rejoining. Before/after table in the plan, the gate, web build, branch viewer, viewer-check, pad-check,
game-check (no new WRONG), and frame times in the browser with a grenade barrage on high. Merge into master as in job 1.
Tickets: notes on #89 (and #99, #100 if you land them), `tix done` when on master.

## 5. Granular streams and impacts (#179), new worktree `~/Projects/pixel-game-4-spray`, branch `spray`

Robin, 5 Nov: gravel fired from the hose comes out as a single stream that looks like liquid; landing at force there
would be pebbles and rocks scattering as well as dust and debris clouds; dirt wouldn't impact cleanly and flow like a
perfect liquid. Cause: MPM treats grains as a dense continuum everywhere, while airborne and colliding grains are the
dilute, collisional regime. Create the worktree from master after job 4 has merged
(`cd ~/Projects/pixel-game-4 && git worktree add ../pixel-game-4-spray -b spray origin/master`, push with upstream).
Read `docs/plans/material-state.md` (grain size, bonds) and how the hose pours (`grep -rn "nozzle\|pour" crates/play
public/viewer | head`).

Measure first, from recorded data: the stream's width against distance from the nozzle, and on landing the speed and
count of particles leaving the impact zone, for gravel, sand and soil at the hose's normal and pressure settings.
Then, in this order:

1. **Spread at the nozzle (granular temperature).** Each poured grain gets a velocity fluctuation about the stream's
   mean, scaled by grain size against the nozzle (coarse gravel more than sand; source the spread angle, granular jets
   fan by several degrees). The stream should fan and thin with distance, not stay a ribbon.
2. **Bounce and splash on landing.** An incoming grain fast enough against the bed rebounds with the row's
   coefficient of restitution and ejects grains by a measured splash function (Anderson & Haff 1988; Beladjine et al.
   2007: ejected count grows with impact speed over sqrt(g d), ejecta at roughly 0.1 to 0.3 of the impact speed,
   broad angles). Add `restitution` to each granular row, sourced. Ejected grains fly ballistically until they land.
3. **Dust from fines.** A `fines_fraction` per granular row (washed gravel near 0, sand small, soil large; sourced).
   An impact above an energy threshold puts that share of the struck mass's fines into the air grid as dust, the way
   job 1 puts impact smoke there: carried by the air, blocked by walls, settling at its Stokes speed. Mass stays
   exact: dust taken from a particle is taken from its mass.
4. Write up, without building it: the dense/dilute switch (grains with few neighbours leaving the continuum stress,
   e.g. hybrid MPM-DEM, Yue et al. 2018), clods for soil from bonds and damage (#169, blocked by cohesion creep #140),
   and per-particle grain size from material-state.md. Put it in `docs/plans/spray.md` as the next stage.

Tests: law tests for the spread angle, the rebound and ejecta speeds against the splash function, and that dust mass
plus grain mass is conserved. Then the gate, the web build, the branch viewer
(`tools/branch-viewers.sh spray`), viewer-check, pad-check, layout-check, and a before/after still and short strip of
gravel and soil fired at a wall and the floor to `~/Movies/jelly-spray/`. Merge into master as in job 1.
Hand-over: `docs/plans/spray.md`.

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
