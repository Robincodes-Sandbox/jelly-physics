# Spray, RPG, cohesion, sand drainage, bubble shading (#179, #186, #183, #182, #188), 5 Nov 2026

For Codex (gpt-6.1-sol). Jelly is a 2D MLS-MPM pixel sandbox in Rust with WebGPU compute shaders and a JS viewer; the
world is a 2D slice, 1.5 cm a pixel, the sandbox 6.12 x 3.36 m. Five jobs, in this order, each in its own worktree cut
from master. Push after every step.

**Status, 5 Nov 14:00:** the previous brief (`2026-11-05-sol-guns-backdrops.md`) is closed: jobs 1 to 3 are on
master, job 4 (blast performance, #89) was done by a Claude agent on `blastperf` and is being merged now, and its job 5
(spray) is job 2 here. **Start once master has blastperf in it** (`git log origin/master --oneline | grep -i blast`).
If it is not there yet, start job 3, which does not depend on it.

## Read first, and only this

- `CLAUDE.md`: the Commands table and the Rules section.
- `.claude/skills/engine-design/SKILL.md`: physical constants in SI with sources, mass exact, energy accounted; a
  game choice is labelled as one in its row. Rule 9.4 is new: a cheat that gets away with it is welcome (the blast is
  now a growing invisible solid), labelled as a game choice, with mass exact and runs deterministic.
- `docs/plans/blast-perf.md` ("Step 0 as built"): how the blast now digs and heaves, and why nothing it places may move
  faster than the solver's calm speed (7.2 m/s at high). Anything you launch fast raises the substeps for every
  particle; jobs 2 and 3 must respect that or pay for it on the frame.

## 1. Bubble shading under water (#188), worktree `~/Projects/pixel-game-4-shade`, branch `shade`

Small. Since blastperf an underwater blast opens a real gas bubble (about 0.46 m for 32 g). `crates/gpu/src/shaders/
view.wgsl:259` restarts a column's liquid depth at any gap, so every column below the bubble shades as surface water
down to the sand: a pale rectangle under a black void for the first 300 ms. Single drifting grains draw thin pale
streaks below them the same way. See `~/Movies/jelly-blastperf/after/barrage-b4-100ms.png`.

Carry the depth across a gap that has liquid above it (or restart only below open air reaching the sky); a bubble
should read as a dark-edged cavity in deep water, with deep water below it. Check that a real surface, a floating
sheet and a pool under an overhang still shade as before. Stills before and after to `~/Movies/jelly-shade/`, the gate,
the web build, the branch viewer, viewer-check, then fast-forward master (the merge recipe is under Rules).

## 2. Granular streams and impacts (#179), worktree `~/Projects/pixel-game-4-spray`, branch `spray`

Robin, 5 Nov: gravel fired from the hose comes out as a single stream that looks like liquid; landing at force there
would be pebbles and rocks scattering as well as dust and debris clouds; dirt wouldn't impact cleanly and flow like a
perfect liquid. Cause: MPM treats grains as a dense continuum everywhere, while airborne and colliding grains are the
dilute, collisional regime. Read `docs/plans/material-state.md` (grain size, bonds) and how the hose pours
(`grep -rn "nozzle\|pour" crates/play public/viewer | head`).

Measure first, from recorded data: the stream's width against distance from the nozzle, and on landing the speed and
count of particles leaving the impact zone, for gravel, sand and soil at the hose's normal and pressure settings.
Then, in this order:

1. **Spread at the nozzle (granular temperature).** Each poured grain gets a velocity fluctuation about the stream's
   mean, scaled by grain size against the nozzle (coarse gravel more than sand; source the spread angle, granular jets
   fan by several degrees). The stream should fan and thin with distance, not stay a ribbon.
2. **Bounce and splash on landing.** An incoming grain fast enough against the bed rebounds with the row's
   coefficient of restitution and ejects grains by a measured splash function (Anderson & Haff 1988; Beladjine et al.
   2007: ejected count grows with impact speed over sqrt(g d), ejecta at roughly 0.1 to 0.3 of the impact speed,
   broad angles). Use each granular row's `restitution`, sourced. Ejected grains fly ballistically until they land.
   Ejecta stay under the calm speed or fly off the GPU (blast-perf.md's step 2 sketches ballistic dilute ejecta;
   build that here if you need fast ones).
3. **Dust from fines.** A `fines_fraction` per granular row (washed gravel near 0, sand small, soil large; sourced).
   An impact above an energy threshold puts that share of the struck mass's fines into the air grid as dust, the way
   impact smoke already goes there (#176): carried by the air, blocked by walls, settling at its Stokes speed. Mass
   stays exact: dust taken from a particle is taken from its mass.
4. Write up, without building it: the dense/dilute switch (grains with few neighbours leaving the continuum stress,
   e.g. hybrid MPM-DEM, Yue et al. 2018), clods for soil from bonds and damage (#169, after job 4), and per-particle
   grain size from material-state.md. Put it in `docs/plans/spray.md` as the next stage.

Tests: law tests for the spread angle, the rebound and ejecta speeds against the splash function, and that dust mass
plus grain mass is conserved. Frame time with the hose on gravel at a wall, before and after (`tools/guns-stills.mjs`
prints the frame interval; `HIGH=1` for high). Then the gate, the web build, the branch viewer, viewer-check, pad-check,
layout-check, and a before/after still and short strip of gravel and soil fired at a wall and the floor to
`~/Movies/jelly-spray/`. Merge. Hand-over: `docs/plans/spray.md`.

## 3. The RPG (#186, with #174), worktree `~/Projects/pixel-game-4-rpg`, branch `rpg`

Robin, 5 Nov: "rockets also need to work as force-propelled objects. Fired, they are essentially ejected from the
launcher, ignite, then are propelled towards their target. Use a real propellant system here, inject true, real forces
onto a cylindrical object being propelled by propellant. Add whatever instabilities would be expected in a 2D sim.
Light guidance to keep it on track. Needs to feel like a real object being propelled at speed, based on actual how
RPGs work. Call it an rpg too."

Now: `crates/play/src/rocket.rs` and the `rocket` row in `data/guns.toml`; since round six the rocket is slowed to
about 5 m/s as a game choice, with a `holds_weight` motor that keeps it level (docs/plans/weapons.md, "Round six").
That goes: the RPG flies on real forces.

The real round (PG-7V on an RPG-7; check and cite): a booster charge in the tube throws it out at about 115 m/s, the
launcher recoilless with a backblast behind; fins and a nose stabiliser unfold; the sustainer lights about 11 m out and
burns to about 300 m/s; fin-stabilised, it weathercocks into a crosswind (turns toward it, the opposite of what people
expect); unguided in reality, so any guidance is a labelled game choice; it self-destructs at about 4.5 s.

1. **Write the trade-off first** in `docs/plans/weapons.md`, a new "RPG" section: the sandbox is 6.12 m wide, so the
   real round crosses it in about 50 ms before its motor lights. Keep forces and energies real and fit it with time,
   not fake forces: the existing `slow` setting (#178: the round flies slowed and hits with its real speed), and if
   the lighting point still falls outside the box, shorten the ignition delay as a labelled game choice (#174 asked
   for exactly this call; make it, give the numbers, and Robin can overrule).
2. **The body.** A cylinder with its real mass (2.2 kg for PG-7V; cite), length and diameter, moment of inertia, centre
   of mass and centre of pressure (fins put the CP behind the CG; the static margin is what makes it stable). Integrate
   position, velocity, angle and angular velocity in 2D.
3. **The forces.** Booster impulse in the tube (and the recoil the tube does not take: backblast out the back, as
   soot and heat into the air grid). After the delay, sustainer thrust along the body axis from a burn time and total
   impulse (cite), mass falling as propellant burns, axial drag (Cd from a source, about 0.3 to 0.5 for a finned body),
   a normal force from the angle of attack acting at the CP, and air from the air grid as the relative wind, so it
   weathercocks into real wind and into the blast wind of another explosion.
4. **Instabilities.** Thrust misalignment of a fraction of a degree (seeded, deterministic) and the coning it causes,
   damped by the fins; launch tip-off as it leaves the tube. In 2D that is pitch only; say so.
5. **Light guidance**, a labelled game choice: a small proportional turn toward the aim line, capped at a few degrees a
   second, so it holds a line without homing.
6. **Exhaust and trail:** soot and heat into the air grid per kg of propellant burned (the launcher's 5 mg/m trail
   is Robin's "small light trail" for grenades; the RPG's sustainer is a real motor and should smoke more).
   Self-destruct at 4.5 s of flight, and on leaving the top of the box it detonates or is retired, never left in flight.
7. **Rename** rocket to rpg everywhere a player sees it (palette, keys, row name, docs); keep a read alias for the old
   row name if a saved state or case uses it.

Tests: law tests that thrust x burn time gives the cited total impulse, that the speed at burn-out matches the rocket
equation within a few percent with drag off, that a crosswind turns the nose into the wind, that guidance off still
flies straight within the misalignment's spread, and that the self-destruct fires at 4.5 s. Recorded flight data (x, y,
angle, speed, thrust per tick) for three seeds into `~/Movies/jelly-rpg/` with a strip of the launch, light and hit.
Then the gate, the web build, the branch viewer, viewer-check, pad-check (it waits for the rocket's blast; update it for
the new name and timing), game-check `--no-frames`. Merge. Hand-over: the RPG section of weapons.md.

Not this round: grenades and the RPG as rigid bodies in the body framework (#184). That waits for machines M0 (#123);
keep the RPG's state in one struct with mass, inertia and pose so it can move onto a body later.

## 4. Cohesion that settles (#183 stage 1), worktree `~/Projects/pixel-game-4-cohesion`, branch `cohesion`

Robin, 5 Nov (voice note 2026-11-05-082620): soil over a small hole flows straight out; fired at a wall it piles and
peels off, folding over itself like dry grains; it should be damp as a rule, clump, stick and layer. Fact: soil's
`cohesion_pa` is 0 on master since the stability merge (it was 5000 Pa; GPU friction cohesion kept heaps creeping,
#140), so soil is dry sand in brown. Your own #163 note: cornflour's sourced 689 Pa settles without lowering it or
touching the sleep thresholds. Read `docs/plans/stability-140.md` and `docs/plans/flour.md`.

1. Measure why 5 kPa creeps and 689 Pa does not: the jitter tools (`tools/jitter.mjs`, `jitter-analyse.py`) on a
   soil heap at 0, 689, 2000 and 5000 Pa: share of pixels moving per second at +5, +15 and +30 s, repose angle, mean
   speed in the interior and on the slope.
2. Fix the cause in the friction step (the GPU friction pass spends 220 dispatches a substep, #99; if the fix makes it
   cheaper, say so). Then set soil's cohesion back to a sourced value for damp soil (apparent cohesion a few kPa;
   cite) and sod and packed soil to match.
3. Cases: a soil heap at the sourced cohesion settles as quietly as dry sand does now (no new WRONG in the jitter
   case); damp soil holds a vertical cut 20 cm high; it bridges a 10 cm hole (#181's damp arch); fired at a wall from
   the hose it sticks and slumps in slabs rather than pouring.

Moisture per particle (#139, #160 stage 1) and clods (#169) are the stages after; write what this unblocks in
`docs/plans/stability-140.md` and don't build them. Then the gate, the web build, the branch viewer, viewer-check,
pad-check, stills of the cut, the hole and the wall to `~/Movies/jelly-cohesion/`. Merge. Tickets: note #183, #140, #181.

## 5. Liquids through sand at Darcy's speed (#182), worktree `~/Projects/pixel-game-4-darcy`, branch `darcy`

Robin, 5 Nov (voice note 2026-11-05-082451): lava poured under a big sand pile spreads out through it; water poured
into the middle of a pile over a small hole runs straight through and out; "water and sand kept completely separate",
"assuming the sand is 100% dry". Expected: water through fine to medium sand at Darcy's speed, K about 1e-4 to 1e-3
m/s (a 1 m pile in minutes to hours); basaltic lava (1e2 to 1e3 Pa s) through sand pores at about k rho g / mu,
around 1e-9 m/s, effectively none: it stays a blob and shoves the grains aside. Read `docs/plans/pockets.md` (the
Darcy slip that is in). Known: `g2p.wgsl` `slip()` caps only the vertical slip at k g rho / mu; horizontal flow through
the pores, through the shared grid velocity and the pressure projection, looks unlimited.

1. Measure first: liquid flux through a sand bed against Darcy for water and lava, downward and sideways, as a harness
   example writing a CSV per tick.
2. Limit the relative flow in every direction, not only vertical, from the row's permeability and the liquid's
   viscosity; mass exact. If the pressure projection is what carries the liquid sideways, say how you separate the
   phases there.
3. Write up the wetting step (sand holding 5 to 15 % water by volume at field capacity and turning damp and cohesive,
   #160 stage 1), which needs job 4's cohesion; don't build it.

Tests: law tests for flux against K for water at two heads, lava's flux under a bound, and mass conserved. Stills of
water poured on a pile over a hole and lava under a pile, before and after, to `~/Movies/jelly-darcy/`. Then the gate,
the web build, the branch viewer, viewer-check, pad-check. Merge. Hand-over: `docs/plans/pockets.md`, a new section.

## Rules

- Environment: `export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"`; local HTTPS
  needs `NODE_EXTRA_CA_CERTS="$HOME/Library/Application Support/Caddy/pki/authorities/local/root.crt"`.
- Worktrees: `cd ~/Projects/pixel-game-4 && git fetch && git worktree add ../pixel-game-4-<name> -b <branch>
  origin/master`, then `git push -u origin <branch>`.
- **One GPU job at a time on this Mac.** Before every GPU run (jp, harness examples, gate, Playwright tools) wait with:
  `gpuwait() { k=0; while [ $k -lt 2 ]; do if pgrep -f "^(\./)?target/release/jp |release/examples/(inspect|jitter|aabench|beamheat)|tools/gate\.sh|node tools/(pad-check|viewer-check|layout-check|game-check|strip|melt-strip|snow-strip|material-draw-check|jitter|jitter-viewer|guns-mass|guns-probe|guns-pile|guns-stills|guns-speed|backdrop-stills|trail-stills)\.mjs" >/dev/null; then k=0; else k=$((k+1)); fi; sleep 10; done; }`
  and bound every run: `perl -e 'alarm shift; exec @ARGV' 900 <cmd>`. A runaway GPU job freezes all of macOS. After
  case runs, `git checkout tests/history/`. Never write a wait loop that pgreps a pattern found in its own command line.
- `cargo fmt --all` and clippy before each commit; the gate checks both.
- Never loosen loop ceilings, the substep cap or the runaway guard. Don't widen case bands to make things pass.
- Install nothing. Never read or open `~/Projects/pixel-game`, `pixel-game-2` or `pixel-game-3`. Don't touch
  `/opt/homebrew/etc/Caddyfile` or `~/Projects/.jelly-diag`. Delete any big /tmp data you make.
- Commit and push after each step, descriptive messages, no AI attribution or tool names anywhere. Keep each job's
  hand-over current at each commit, so the work can be stopped and picked up at any point.
- **Merging a job:** when its checks are green, `tools/gate.sh`, `tools/build-web.sh`, commit the web build,
  `cd ~/Projects/pixel-game-4 && tools/branch-viewers.sh <branch>`, `node tools/viewer-check.mjs
  https://pixel-game-4.projects.localhost/b/<branch>/`, `node tools/pad-check.mjs`, and `node tools/game-check.mjs
  --no-frames` (walk, fire-recoil, blast-ground and pool are listed WRONG already; no new WRONG). Then fast-forward
  master: `cd ~/Projects/pixel-game-4 && git merge --ff-only origin/<branch> && git push origin master` (master's
  checkout is clean; if master has moved, merge it into the branch first, rebuild the web and re-run the gate; the
  wasm files conflict on every merge, so take either side and rebuild). Remove the worktree after.
- Tickets: `TIX_AUTHOR=sol TIX_MODEL=gpt-6.1-sol tix note pixel-game-4#<n> "..."` with findings and numbers as you go;
  `tix review` when a job is on master (Robin closes after he has looked).

## Finish with

A short reply per job: what changed (commit hashes), the numbers measured before and after, the checks, the stills,
master's head, and anything needing Robin.
