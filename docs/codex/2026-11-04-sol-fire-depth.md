# Fire depth, steps left (#154), 4 Nov 2026

Status (4 Nov, overseer): Sol ran out of usage after this; see the hand-over and the ticket for where it stopped.

For Codex (gpt-6.1-sol). You are in the worktree `~/Projects/pixel-game-4-steam`, on branch `steam-detail`. Work only
here. Three Claude workers have taken this branch so far; you pick up from their hand-over. Push after every step.

Jelly is a 2D MLS-MPM pixel sandbox in Rust with WebGPU compute shaders. The world is a 2D slice 1.5 cm per pixel. Robin's
model for fire (pixel-game-4#154): oxygen and all gases behave as in 3D, the slice bounded front and back by a depth
about the height of the scene; pressure and containment stay 2D; a fire burns its fuel like a 3D body (a round pool, a
sphere) while the sim keeps the 2D circle. The point is that big fires stop looking low and starved.

## Read first, and only this

- `CLAUDE.md`: the Commands table and the Rules section.
- `docs/plans/fire-depth.md`: the whole hand-over. "Igniter, look/fire-pool, width-sweep bands" is where the last
  worker stopped; "Left" is the list. Its "Why that flame is not seen" paragraph is the next fix.
- `.claude/skills/engine-design/SKILL.md`: the design rules. Physical constants in SI with sources, mass exact, energy
  accounted. A fix that breaks one needs an ADR saying why.
- Code: `crates/gpu/src/shaders/air.wgsl` (gases, combustion, entrainment), `heat.wgsl` (`pool_width` ~ the Babrauskas
  cap, `qf` flame flux ~360, `burn_rate` ~422), `data/settings.toml` (`air.*`, `heat.*`), cases in
  `data/cases/17-look-air.toml`, `25-heat-fire.toml`, `30-fire-width.toml`.

## The job, in order

1. **Pool sources scaled by depth.** A slice's pool is one pixel deep, so its vapour, heat and soot into the air are
   one pixel's worth; a round pool of width D has D / pixel times that. Scale a pool's sources into the air by
   min(D, depth) / pixel, D from `pool_width`, with the scaled-in fuel tallied as the column's so the mass and heat
   balances still close. Expected: look/fire-pool's 0.12 m pool shows a flame (soot opacity about 0.38 against 0.06
   now).
2. Re-run the fire cases (air/pool-fire, the heat-fire cases, fire-width/*, look/fire-pool, look/fire-spread,
   look/steam, pool-fire-keeps-burning) and get them green on physics, not on widened bands. Bands that came from
   Robin's taste say so in their `basis`; keep those. If a band and the physics disagree, write down both numbers and
   the source, and say which you'd move.
3. "Left" items 4 to 7 in the hand-over, in that order, as far as you get.
4. `tools/gate.sh`, then build the branch viewer (`cd ~/Projects/pixel-game-4 && tools/branch-viewers.sh --build
   steam-detail`) and run `node tools/viewer-check.mjs https://pixel-game-4.projects.localhost/b/steam-detail/` and
   `tools/layout-check.mjs` on it. Stills of a pool fire and a spreading fire to `~/Movies/jelly-steam/`.

Verify from recorded data (case measures, series), not screenshots; stills are for the look only.

## Rules

- Environment: `export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"`; local HTTPS
  needs `NODE_EXTRA_CA_CERTS="$HOME/Library/Application Support/Caddy/pki/authorities/local/root.crt"`.
- **One GPU job at a time on this Mac**; Claude workers share it. Before every GPU run (jp, harness examples, gate,
  Playwright tools) wait with:
  `gpuwait() { k=0; while [ $k -lt 2 ]; do if pgrep -f "^(\./)?target/release/jp |release/examples/(inspect|jitter|aabench)|tools/gate\.sh|node tools/(pad-check|viewer-check|layout-check|strip|melt-strip|material-draw-check|jitter|guns-mass|guns-probe)\.mjs" >/dev/null; then k=0; else k=$((k+1)); fi; sleep 10; done; }`
  and bound every run: `perl -e 'alarm shift; exec @ARGV' 600 <cmd>`. A runaway GPU job freezes all of macOS. After
  case runs, `git checkout tests/history/`.
- Never loosen loop ceilings, the substep cap or the runaway guard.
- Install nothing. Never read or open `~/Projects/pixel-game`, `pixel-game-2` or `pixel-game-3`. Don't touch
  `/opt/homebrew/etc/Caddyfile` or `~/Projects/.jelly-diag`.
- Commit and push to `steam-detail` after each step, descriptive messages, no AI attribution or tool names anywhere.
  Keep `docs/plans/fire-depth.md` current at each commit (a "Sol" section: what's done, numbers, what's next), so the
  work can be stopped and picked up at any point.
- Tickets: `TIX_AUTHOR=sol TIX_MODEL=gpt-6.1-sol tix note pixel-game-4#154 "..."` with findings as you go.

## Finish with

A short reply: what you changed (commit hashes), each fire case before and after, what's left, anything needing Robin.
