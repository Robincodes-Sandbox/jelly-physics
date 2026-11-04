# Cornflour (#163), 4 Nov 2026

Status (4 Nov, overseer): Sol ran out of usage after this; see the hand-over and the ticket for where it stopped.

For Codex (gpt-6.1-sol). You are in the worktree `~/Projects/pixel-game-4-flour`, on branch `flour`, cut from
`new-materials` (5ea1404: GPU material ids widened to 6 bits, palette tiles resized). It carries two commits of the
jitter tools from branch `stability` (199c12b, a387cb6) for measuring whether a heap settles. Work only here. Push after
every step.

Jelly is a 2D MLS-MPM pixel sandbox in Rust with WebGPU compute shaders, 1.5 cm per pixel. Robin wants flour, "the dry
version" of cornflour and water. Dry cornflour is a powder, so it's a granular row. Cornflour with water (oobleck,
shear-thickening) waits for the pore-water model (#160); don't build it, but shape the row so it can join that later.

## How fine grains work here

No material is one grain per pixel: a 1.5 cm pixel of 0.3 mm sand is about 50 grains across; only gravel is pixel-sized.
Each particle is a parcel of many grains and the grain size enters through the laws. For cornflour (grains 10-15 um):

- cohesion dominates weight (the granular Bond number, van der Waals over grain weight, far above 1), so it clumps,
  stands steep and holds a cut face; put the Bond number and its source in the row's comments;
- it sinks slowly in water by the settling law of ADR 0038 at its tiny diameter;
- the drawn texture reads finer than a pixel: much less per-pixel colour variation than sand, any shading at clump
  scale, matte, off-white, distinct from snow and salt.

## Read first, and only this

- `CLAUDE.md`: the Commands table and the Rules section.
- `data/materials.toml` (its source convention), `docs/MATERIALS.md` on the granular family,
  `docs/adr/0038-gpu-grains-in-water.md`, `docs/plans/variants.md`.
- `git log origin/master..origin/new-materials` and its diffs: how a row is added end to end (toml, GPU tags and
  masks, palette, keys, web build).
- `.claude/skills/engine-design/SKILL.md`: physical constants in SI with sources.

## The job

1. The row, each value sourced in the toml: grain diameter, particle density (~1500), loose bulk density
   (~550 kg/m3), angle of repose and internal friction, cohesion (shear-cell measurements on starch, roughly
   0.1-1 kPa), specific heat, conductivity, and what heat does (it scorches and chars; say what the burn machinery can
   express honestly and what's left).
2. **The known trap.** On branch `stability` (pixel-game-4#140, `docs/plans/stability-140.md` there) cohesion on the
   GPU friction step kept a poured soil heap creeping for 15 s and more, and soil's cohesion went to 0 for it. Flour's
   character is its cohesion. Pour a heap and measure whether it settles (`tools/jitter.mjs`,
   `crates/harness/examples/jitter.rs`). If real cohesion creeps, don't zero it silently and don't loosen any sleep
   threshold: ship the cohesion that settles, write both numbers down, and note it on #163 and #140 as a problem for
   the friction step.
3. Cases in `data/cases`: a flour heap (angle, settles, no creep) and flour into water (sinks slowly), with `basis`
   lines citing sources.
4. The palette must still fit at 1366x768. `tools/gate.sh`; build the branch viewer
   (`cd ~/Projects/pixel-game-4 && tools/branch-viewers.sh --build flour`); `node tools/viewer-check.mjs
   https://pixel-game-4.projects.localhost/b/flour/` and `tools/layout-check.mjs`. Stills of a heap and of flour in water
   to `~/Movies/jelly-flour/`.
5. In `docs/plans/flour.md`, list the follow-ons for #160's per-particle pore state: aeration (sifted flour flows almost
   like a liquid, then de-aerates from about 450 to 700 kg/m3), dust hanging in air (Stokes, about 3 mm/s at 10 um), and
   oobleck.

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
  `/opt/homebrew/etc/Caddyfile` or `~/Projects/.jelly-diag`. Disk is at 91%: delete any big /tmp data you make.
- Commit and push to `flour` after each step, descriptive messages, no AI attribution or tool names anywhere. Keep
  `docs/plans/flour.md` current as the hand-over at each commit.
- Tickets: `TIX_AUTHOR=sol TIX_MODEL=gpt-6.1-sol tix note pixel-game-4#163 "..."`.

## Finish with

A short reply: the row's values and sources, the case numbers, whether cohesion settled, the checks, the stills, the
branch viewer URL, and what's left.
