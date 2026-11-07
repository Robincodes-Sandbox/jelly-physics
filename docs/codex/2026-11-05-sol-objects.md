# Objects in the world: munitions as bodies, the RPG, mounts, a tank, a lava sprayer, damage (#184, #186, #189 to #192), 5 Nov 2026

For Codex (gpt-6.1-sol). Jelly is a 2D MLS-MPM pixel sandbox in Rust with WebGPU compute shaders and a JS viewer; the
world is a 2D slice, 1.5 cm a pixel, the sandbox 6.12 x 3.36 m. One job, in slices, in its own worktree cut from master.
Push after every step. Claude agents are working on other things in parallel (bubble shading, granular spray, soil
cohesion, sand drainage, on their own branches); expect master to move under you, and merge it in before each slice.

**Status, 6 Nov:** cohesion (#183) and spray (#179) are done on their branches and wait on Robin's look; don't
merge them and don't touch them. 1b was stopped mid-slice at your usage limit and committed as is on `objects`
(87575a6: represented mass per mask cell, `crates/bodies/src/edit.rs` mask edits and split pieces, save format 2;
builds, bodies and sim tests pass, no tests for edit.rs yet). Merge master into `objects`, write the edit.rs tests,
finish 1b, then 1c, merging each slice to master when green. Then 1d to 1f (mounts, tank, lava sprayer) back to
back, then 1g. A Claude agent is working on `wetting` (pore water); stay off it.

**Objects branch resume update, 6 Nov:** master 919eed1 merged as 942a71d; exact edit/split and format 1/2 save
tests committed and pushed as 4739e60. Native mask-flight/contact, calm handover, fuzes, thermal exchange and mask
rendering are now a checkpoint in progress; full details and remaining work are in `docs/plans/objects.md`.
10 bodies, 56 play, 4 sim and 24 character tests plus static shader validation pass. Partial fuel-cell drains,
CG/inertia updates, exact fragment/retirement/outflow accounting and an explicit charge point are included.
Follow-up 9f2fbd6 and its browser rebuild are complete. GPU runtime/strips/gate/browser checks are still pending. gpuwait is
occupied by other agents' intentional waits: Robin answered to keep waiting (#201), and they remain untouched.
The three-seed recorder is prepared in `guns-probe`'s `objects` mode; syntax checked, not run yet.
Master aa9413a is merged next; its #208 audit extends 1b with #207's shared liquid drag/splash and viscous capture.
Native liquid follow-up shares `liquid_exchange` with rounds and adds a real entry crown; 57 play tests pass.
Coating follow-up has 62 play tests: wet restitution, resolved film shear/release and low-Re Stokes drag. Browser
rebuild/runtime pool evidence and rounds' hard-contact policy convergence remain. Captured flight stays discrete
until #209 provides body viscosity. Full details and primary source are in the objects plan.
No slice has merged and 1c–1g are not started. The rocket still has its old motor until 1c.

**Where this is going** (Robin, 5 Nov): "There was a game, like 40 years ago, called Tanks on MS-DOS, something like
that. That's basically what I'm trying to replicate here, but with a lot more dynamic ground." The DOS artillery games
(tanks on a hillside lobbing shells over terrain that craters; Robin confirmed Scorched Earth, 1991, is the one he means) are
the genre: our own design and look, in real time, on ground that is real matter. Build the framework so several tanks,
each driven or later AI-driven, with weapons on mounts, is the natural next step.

## Read first (then read any code in this repo the work needs: bindings, viewer JS, UI, shaders)

- `CLAUDE.md`: the Commands table and the Rules section.
- `.claude/skills/engine-design/SKILL.md`: physical constants in SI with sources, mass exact, energy accounted; a
  game choice is labelled as one in its row. Rule 9.4 is new: a cheat that gets away with it is welcome (the blast is
  now a growing invisible solid), labelled as a game choice, with mass exact and runs deterministic.
- `docs/plans/blast-perf.md` ("Step 0 as built"): how the blast digs and heaves now, and why nothing placed in the
  matter may move faster than the solver's calm speed (7.2 m/s at high). Anything fast in the MPM raises the substeps
  for every particle. Fast things fly off the GPU (as rounds already do) or pay for it on the frame.
- For job 1: `docs/plans/machines.md` (stages M0 to M5 and why joints between moving bodies wait), ADR 0017 (bodies
  are pixel masks), ADR 0042 (bodies in the pressure solve), `docs/plans/weapons.md` ("Round six" and "#178", the
  `slow` setting), and the code: `crates/bodies/src/lib.rs`, `crates/play/src/flight.rs` (Nade), `rocket.rs`,
  `impact.rs`, `data/guns.toml`.

## 1. Objects in the world (#184, #186, #189, #190, #191, #192), worktree `~/Projects/pixel-game-4-objects`, branch `objects`

Robin, 5 Nov, in his words (lightly trimmed):

> What I'd like Codex to focus on is objects in the world. We've got our little grenade and rocket launcher, rocket
> propelled grenade launcher. I want them to be proper objects. When you fire a grenade, it hits material with a force.
> It actually dislodges material as it hits and should, depending on its speed, impact a certain amount. But that's
> all calculated based on the fact it's a proper little object. At the moment the point it stops at is always in the
> same position, it doesn't really roll realistically. It's a specific shape, and I want that shape to impact how it
> moves. The rocket as well: it actually flies out of the launcher and then accelerates as the propellant fires. It's
> flying through the air, so it has to have a stabilising system. It flies in a slightly wavy line but guides itself
> to the target ultimately. And when it hits, it has to embed itself slightly. Think of the design of it. Is it going
> to impact immediately or penetrate for 0.01 seconds and then explode? You want it to go slightly under the ground
> before it explodes, essentially.
>
> Also, vehicles. Imagine a little tank. Build a tank that also fires weapons. Think of the weapon system not just
> firing from the cursor but from weapons attached to objects. Little caterpillar wheels so it can drive. You can
> switch modes: the mouse cursor for the normal view, or select a vehicle to drive around. For now just a little tank,
> with shooting controls. It uses the weapons you choose on the left-hand side; while you're in tank mode you can only
> choose weapons. One of the weapons is a lava sprayer: like our cursor, but it sprays lava at a very specific force
> and width, a very narrow stream, for as long as you hold the button.
>
> Really think about how to implement all these objects as physics objects that interact on the same physics basis.
> They are pixels. Shot with a bullet, the material of the weapon or the tank can be damaged. Within the tank you'd
> have an engine, the wheels. If the wheels get shot and are damaged enough, they break, realistically. Keep it simple
> for now, but that's the underlying idea.

Where things stand: a body is already a pixel mask and a pose (ADR 0017), contact through rapier2d with CCD and a
speed cap (`settings.bodies`), coupled to the matter in the pressure solve (ADR 0042). Munitions are not bodies: a
launcher grenade is a point (`Nade` in flight.rs: x, y, v, embed_m), seated by a Poncelet depth against `embed_share`
of its diameter, else bounced by restitution, which is why it always stops the same way. The rocket is a point with a
motor model (`rocket.rs`: delay, burn, exhaust, a `holds_weight` hover from round six, slowed to about 5 m/s as a game
choice). Machines (#123) stop at M0/M1 for now, because ADR 0042 moves bodies on the GPU as free bodies within a tick
and a rapier joint between two moving bodies would fight the solve.

### 1a. Design first: `docs/plans/objects.md` and an ADR

One framework for munitions, vehicles and later machines and enemies (#37, the same idea with a skin), written before
code. It has to answer:

- **What an object is.** A body (pixel mask of real materials, so mass, inertia and shape come from the pixels) plus
  named **components** (regions of the mask: a track, an engine, a turret, a barrel, a fuze, a warhead) and **mounts**
  (a point and an angle in the body's frame that a weapon fires from). Components carry function; their pixels carry
  the matter.
- **Fast objects and the solver.** A grenade at launch speed or an RPG at 115 to 300 m/s cannot be an MPM-coupled
  body without raising the substeps for everything. Proposed: in flight an object is integrated off the GPU on its
  own (pose, velocity, spin, from its real mass and inertia, rapier with CCD or your own integrator), and only below a
  speed (the calm speed) does it join the pressure solve as a coupled body. Its impact into matter goes through
  `impact.rs` with its real momentum and shape. Say what you choose and measure it.
- **Impact by force.** The object hits with its momentum and presented shape: penetration depth from a sourced
  equation (Poncelet as now, or Young's penetration equations for soil, Sandia), material displaced and ejected by
  the energy it loses, the object decelerated, deflected or ricocheting by angle and material (a shallow hit on hard
  ground skips). Spin and shape decide how it then rolls and rests: a 40 mm grenade is a short cylinder with a rounded
  nose, it rolls on its side and spins on a slope; it does not stop on a fixed point.
- **Damage.** A round, fragment or heat that reaches an object removes or breaks pixels in its mask through the same
  impact code that breaks the ground (bodies of steel take little, wood and rubber more). A component works while
  enough of it is intact (a share of its pixels, or a path between its key pixels); past that it fails: a track
  stops driving its side, the engine stops, a barrel can't fire. Broken pixels leave as debris; a mask split in two
  becomes two bodies if the bodies crate can split masks (find out; if it can't, it's the first thing to build).
  Heat counts too: a grenade in lava cooks off when its filler reaches about 200 C (Comp B; cite).
- **Mounts and control.** A weapon fires from a mount's world pose, and its recoil goes into the mount's body. The
  cursor becomes one more mount, on no body. A vehicle is driven by a controller (keys and pad) that sets its engine
  and turret.
- **What waits for M3** (joints between moving bodies) and what you do instead now (below: tracks as traction on one
  hull body, the turret as a mount angle, not a jointed body).

### 1b. Munitions as bodies (#184)

The launcher grenade and the RPG as objects under 1a: their real shape drawn as a mask (the grenade a 40 mm cylinder
with an ogive nose, its real mass and the centre of mass forward of the middle), flown with pose and spin, hitting by
force, embedding or ricocheting by the equation and angle, rolling and resting by contact, cooking off in heat.

**Fuzes, how the real ones work, so the choice is honest** (from memory; check and cite):
- RPG-7 PG-7V (HEAT): a piezoelectric fuze in the nose fires the base detonator within microseconds of impact; it is
  meant to go off *at* the surface, because a shaped charge needs stand-off, and the jet does the penetrating. It arms
  a few metres out (about 2.5 to 18 m) and self-destructs at about 4.5 s. The OG-7V fragmentation round is also
  impact-fuzed.
- 40 mm grenades (M406, VOG-25 class): point-detonating, near-instant; they arm 10 to 30 m out and an unarmed one hits
  as a dud and bounces. (Our launcher's fuse that starts on contact and flashes three times is a game choice already in
  its row; keep it or replace it, and say which.)
- **Delay fuzes are real** on other munitions: artillery fuzes such as the M739 have a superquick and a delay setting
  (about 0.05 s) so the shell buries itself before it goes off; bunker-busting and penetrating rounds work the same way.

So: give munitions a **fuze type** in their row: `superquick` (goes off on contact at the surface: the real RPG and
40 mm) and `delay` with a delay in seconds (the round penetrates by its momentum through the impact code for that time,
then goes off under the surface: what Robin describes). Robin asked for the RPG to go slightly under the ground before
it explodes; offer that as the RPG's default with the delay setting labelled as a game choice, and say in the row that
the real PG-7V is superquick. A buried charge then makes a deeper, narrower crater or a camouflet through the blast's
existing rays (blast-perf.md step 0: optimum depth of burial, deeper means a camouflet), which is the payoff of the delay.

### 1c. The RPG on real forces (#186, #174)

The real round (PG-7V on an RPG-7; check and cite): a booster charge in the tube throws it out at about 115 m/s,
the launcher recoilless with a backblast behind; fins and a nose stabiliser unfold; the sustainer lights about 11 m out
and burns to about 300 m/s; fin-stabilised, it weathercocks into a crosswind (turns toward it); unguided in reality, so
guidance is a labelled game choice; self-destruct at about 4.5 s.

1. **Write the trade-off first** in `docs/plans/weapons.md`, a new "RPG" section: the sandbox is 6.12 m wide, so the
   real round crosses it in about 50 ms before its motor lights. Keep forces and energies real and fit it with time,
   not fake forces: the existing `slow` setting (#178: the round flies slowed and hits with its real speed), and if
   the lighting point still falls outside the box, shorten the ignition delay as a labelled game choice (#174 asked for
   this call; make it, give the numbers; Robin can overrule). The `holds_weight` hover goes.
2. **The body**: a cylinder with its real mass (about 2.2 kg; cite), length and diameter, inertia, centre of mass and
   centre of pressure (fins put the CP behind the CG; the static margin is what makes it stable).
3. **The forces**: booster impulse in the tube, backblast out the back as soot and heat into the air grid; after the
   delay, sustainer thrust along the axis from a burn time and total impulse (cite), mass falling as propellant burns;
   axial drag (Cd about 0.3 to 0.5 for a finned body; cite); a normal force from the angle of attack acting at the CP;
   the air grid's velocity as the relative wind, so it turns into real wind and into another blast's wind.
4. **Instabilities**: a seeded, deterministic thrust misalignment of a fraction of a degree and launch tip-off, damped
   by the fins: the slightly wavy line Robin wants comes from these, not from noise added to the path. 2D, so pitch
   only; say so.
5. **Light guidance**, a labelled game choice: a small proportional turn toward the aim point, capped at a few degrees
   a second, so it wavers and still arrives.
6. **Exhaust**: soot and heat into the air grid per kg of propellant burned (the launcher grenade's 5 mg/m trail is
   Robin's "small light trail"; the RPG's sustainer is a real motor and smokes more). Self-destruct at 4.5 s; leaving
   the top of the box it detonates or is retired, never left in flight.
7. **Rename** rocket to rpg everywhere a player sees it; keep a read alias for the old row name if a case uses it.

### 1d. Mounts and the drive mode (#190)

- Weapons fire from a mount. The cursor is a mount on no body, so the guns work as now with the cursor.
- A mode switch in the top bar (and a key and a pad button): **cursor** (the normal view, every tool) or **drive**
  (pick a vehicle by clicking it or from a list; for now only the tank). In drive mode the left palette shows only
  weapons; the chosen one fires from the vehicle's mount; the mouse aims the turret within its limits, the button
  fires, the keys drive. The camera follows the vehicle if the view is zoomed.
- Recoil goes into the vehicle's body through the mount (a rifle barely moves a tank; check it from the numbers).
- Pad mapping for drive mode in the existing pad scheme; pad-check updated.

### 1e. The tank (#189)

Simple first, on what the solver can do today:
- **One hull body**, a pixel mask of steel (armour plate) with components drawn into it: two track runs along the
  bottom (front and rear sprockets in the side view), an engine block, the turret and barrel (the barrel a mount).
  Small: about 1 m long in a 6 m box (state the scale, it's a toy tank, and say so).
- **Tracks as traction, not links**: the engine (a power and torque curve, cite a small diesel or electric drive for
  the scale) drives the track; the track pushes on the ground where it touches it, the force limited by friction with
  the material under it (sand slips, packed soil grips, ice barely) and the reaction goes into the ground matter (it
  digs ruts in loose sand). Draw the track moving at the drive speed. Sinkage in soft ground from the contact pressure
  is a stretch goal; write it up if you leave it.
- **The turret** is the mount's angle, limited and slewed at a rate; not a jointed body until M3.
- It drives over the terrain, climbs a slope until it slips, tips if the slope is too steep, floats or sinks in water
  by its density (a steel hull sinks), and takes blasts and hits as a body.

### 1f. The lava sprayer (#191)

A weapon row: lava from a narrow nozzle (a few pixels; cite a real flow rate and pressure, or label the choice), at a
set exit speed, for as long as the button is held, from the cursor or a mount. Reuse the hose's pour path (`hose.js`,
`run_pours`) with lava and a fixed width and pressure. Its reaction (mass flow x exit speed) pushes back on the vehicle
firing it. Note the calm speed: lava out of the nozzle faster than 7.2 m/s raises the substeps; measure the frame cost
at the speed you choose and say it.

### 1g. Damage (#192)

Under 1a: rounds, fragments and blasts break pixels out of a body's mask through the impact code, by the material's
strength; the body's mass and inertia update, and broken pixels leave as debris. Heat melts and burns body pixels the
way it does the ground's (lava on the tank). Keep it simple: no armour penetration model beyond the impact code's, no
crew.

Component effects are approximate, in steps (Robin, 5 Nov: *"damage can be approximated, like based on the amount of
damage, say, it slows a tank to 0 25 50 75%... so don't need to e.g. measure every little pixel and figure out broken
axles"*). Each component (track per side, engine, barrel) counts the share of its pixels lost, and that share picks a
level: drive at 100, 75, 50 or 25% and then 0 (the barrel: reload slower, then no fire). No axles, no load paths, no
working out which pixel held what. The mask damage stays exact, since it is what you see and what the ground gets; only
what it does to the tank is coarse.

### Tests and checks for job 1

Law tests: a grenade rolling down a slope (its spin against its speed for rolling without slipping, within its
restitution and friction), its rest point varying with angle and speed; penetration depth against the cited equation
for two materials and two speeds; a superquick fuze going off at the surface and a delay fuze at its depth; the RPG's
thrust x burn time against the cited total impulse, its burn-out speed against the rocket equation with drag off, a
crosswind turning the nose into it, self-destruct at 4.5 s; the tank's top speed on packed soil from its power and
its track force capped by friction on ice; recoil momentum conserved between round and mount; a track's lost share stepping its side
down 75, 50, 25, 0%; mass exact through damage and debris.

Recorded flight and drive data (pose, speed, spin, thrust, track force per tick) for three seeds to
`~/Movies/jelly-objects/`, with strips of: a grenade fired at a slope (it bounces, rolls, rests, goes off), the RPG's
launch, light, wavy flight and buried burst, the tank driving over sand and up a slope and firing each weapon, the
lava sprayer from the tank, and the tank shot until a track fails. Frame time with the tank driving and firing on
high against a quiet frame. Then the merge recipe below. Hand-overs: `docs/plans/objects.md` and the RPG section of
weapons.md, current at each commit, so the work can stop and resume at any step.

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
  hand-over current at each commit, so the work can be stopped and picked up at any point. The job is big: merge it in
  slices when a slice is green and playable (1b and 1c, then 1d to 1f, then 1g), not as one branch at the end.
- **Merging:** when the checks are green, `tools/gate.sh`, `tools/build-web.sh`, commit the web build,
  `cd ~/Projects/pixel-game-4 && tools/branch-viewers.sh <branch>`, `node tools/viewer-check.mjs
  https://pixel-game-4.projects.localhost/b/<branch>/`, `node tools/pad-check.mjs`, `node tools/layout-check.mjs` if
  the page changed, and `node tools/game-check.mjs --no-frames` (walk, fire-recoil, blast-ground and pool are listed
  WRONG already; no new WRONG). Then fast-forward master: `cd ~/Projects/pixel-game-4 && git merge --ff-only
  origin/<branch> && git push origin master` (master's checkout is clean; if master has moved, merge it into the branch
  first, rebuild the web and re-run the gate; the wasm files conflict on every merge, so take either side and rebuild).
  Remove the worktree when its job is done.
- Tickets: `TIX_AUTHOR=sol TIX_MODEL=gpt-6.1-sol tix note pixel-game-4#<n> "..."` with findings and numbers as you go;
  `tix review` when a slice is on master (Robin closes after he has looked).

## Finish with

A short reply per merged slice: what changed (commit hashes), the numbers measured before and
after, the checks, the stills and strips, master's head, and anything needing Robin.
