# Branches

What each branch is and what to try in its viewer. `tools/branch-viewers.sh` puts a section at the bottom of that
branch's viewer page, at https://pixel-game-4.projects.localhost/b/<branch>/, and its first line on the /b/ index.
Keep each section short and current; update it in the same commit as the work.

## feat/game-engine

#487. High Meadow in game/. Run right across three screens and fire a grenade into a grassy bank.

Seed 487. Jump into a floating shelf from either side and keep moving. On a missed jump the runner can slip clear of the lip and continue underneath (#489).

A and D move, Space jumps, 1 to 5 choose a weapon. Restart with R. The viewer still opens the sandbox.

## controls

#484. Break the Workshop bridge and let the sections land. Compare water against the supported deck and the two stripe fixes in contacts/.

#483. Throw an arc of water over a pool and watch the clear space below it. Trapped water no longer colours a whole row through packed sand.

#464. Pour sand onto a blob against the floor. Compare the same frame with and without foreground contact coverage in w3/enclosed/. The pool exit remains open.

#479. Run through water and look behind the boots. Compare the runner and exit in w3/water-wake/ and the hollow beneath the falling sheet in w3/bank/.

#478. Walk over a fresh pour. The planted boot now checks two loose surface samples on a crest and steps straight onto a backed ramp. Inspect up-down pairs in w3/bob/.

#479. See w3/sources/ for ranked materials, scenarios and matching inspector frames. Try a horizontal liquid pulse past a square vessel and look for lines from the splash to a distant wall.

#480. Erase the sand beneath an intact roof down to rock. Then remove the roof. See both cuts and the open shaft in w3/dig/.

#478. Walk across poured sand onto a rigid floor. Compare six ten-second recordings and boot movement in w3/stride/.

#481. Bury the runner in sand over shallow water. Later depth passes preserve the opaque foreground around trapped water.

#479. Check the left-going sand pulse at tick 35 in w3/wake/. A distant pile alone can no longer project stripes over the floor. Try digging a deep channel between two sand banks.

#477. Use Shift+G to inspect the picture on WebGPU. K pauses. Choose a single pink marker type and use Hide pink to compare. Depth outline includes intended cover. Try ?setup=@workshop&glitches=all or open w3/inspection/ for the striped sand replay.

#467. Compare sand, gravel, flour and salt in the clearance gallery at w3/grains/. Try a horizontal pour, then dig a pit in a resting bank. The fast stream should pass while the bank keeps its slope.

#467. Run water or oil past the player at HIGH. Check the wake while wading and walk up a sand bank. Compare the paired pulses and collision paths in w3/paths/.

#458. Try dragging a crate through water, lowering the pool around a honey chamber and pouring oil over a box inside a ring. The TEST-W3 report in w3/ includes paired frames, transport, evaporation, 20 s energy traces and repeat commands. See docs/receipts/TEST-W3.json and tools/front-plane/README.md.

#463. Drop equal-size oil, honey and lava chambers in a deep lake. Compare late motion against empty and layered controls with the lake recipes in tools/front-plane/.

#458. Layer oil over water beside a hollow ring, bury the player in powder and pour creamed corn over a crate. Clear a smoky scene and switch setups. See ADR 0151 and tools/front-plane/.

#456. Half bury a ring or a crate. Raise one bank and erase it again. Try the player in sand and in water. Cut into a deep pile or pour into a pool and watch the dish and the entry bubbles. Compare LOW and HIGH. See ADR 0150 and docs/receipts/FIX-W2.json.

#455. Load ?setup=@chamber, pour water onto the lava cube, then erase water on one side. Watch the stream cross the skin and the bank drain through a continuous half-depth passage. Compare LOW and HIGH. See ADR 0149 and the FIX-W1 replay.

#450. In ?setup=@chamber aim a 12 px water jet left across the lava cube. Stop and leave the cubes in place. Watch the current return through the submerged passages at HIGH and LOW. See ADR 0148.

Use Guide to load one of ten scenes or try ?setup=@mill and ?setup=@rotors for the motor layouts. Place a Blob to adjust pressure. See docs/receipts/WORKSHOP-LIVE.md. Load ?setup=@workshop. On touch hold right and drag the hose. Release either finger and check that the other action continues. See docs/receipts/H1.json. Choose ? then Follow player for the closer view. Face left and right, run and jump. Choose Show full room in the same menu to restore the overview. Tools always returns to the full editor. See docs/receipts/F4.json, docs/controls/shots/F4-movement.mp4 and docs/controls/shots/C3-camera.mp4. Load Platforms and stamp overlapping rings in water to inspect the C4 shelf fix in docs/receipts/C4.json.

The 25-second Workshop film uses this build. See tools/promo/README.md to replay the capture.

## feat/workshop-robots

Load Workshop for two walkers and a pair of diving drones on desktop. Place more from Place → Enemies. Try 5 Hose with water at 120 kPa. See the patrol and the submerged pivot comparison at viewer/workshop/#patrol.

## feat/workshop-footing

Load Workshop and walk in either direction over a fresh slope of soil or sand. With 5 Hose, choose honey and adjust Pressure from 1 to 24 kPa. Walk up to a wall and back away. Compare the same walk at viewer/workshop/#footing.

## feat/workshop-motion

Hold W to swim up and jump out. S dives. Try 4 Auto or 5 Hose, choose a material and hold the pointer down. Compare the swim, stream and flooded chamber at viewer/workshop/#motion. Watch the boots and waist while pouring sand over the player in shallow water.

## feat/depth-validation

Compare equal pours at viewer/workshop/#inflow. The stream lands at full speed. Water spreads into depth more readily than honey or sand. Check the waterline, boots and helmet at viewer/workshop/#coverage.

## feat/partial-depth

Pour a shallow pool against the player or a filled gelatin cube. Water travels past them. Pack sand around the player to see the crest and the dashed outline. The comparison is at viewer/workshop/#burial.

## feat/flatland-depth

Pour water or lava over the player and a column of sand. Drop a steel plate on soil and compare it with sand.
Open viewer/workshop/#depth for the same sprite and sand seen through each liquid.

## feat/rendering

Load Workshop for two walkers and a pair of diving drones on desktop. Place more from Place → Enemies. Try 5 Hose with water at 120 kPa. See the patrol and the submerged pivot comparison at viewer/workshop/#patrol.

- Hold W to swim and jump out or S to dive. See viewer/workshop/#motion. Pour sand into shallow water up to the helmet and check the boots and waist for gaps.

- Hold the water tap over a tank. Water spreads in depth after landing. Try honey and sand next. See viewer/workshop/#inflow for equal pours and #coverage for close-ups of the waterline and wet sand.

- On a platform, pour water on one side of the player or a gelatin cube, below the top. Watch it collect on the far side. Build a sand pile up to the helmet. See viewer/workshop/#burial.
- Pour water over the player. Water tints the submerged part, while lava leaves a dashed edge. Pour sand into each pool and watch the exposed grains cross the surface. The comparison is at viewer/workshop/#depth.
- Drop a steel platform on soil and another on sand. Watch the initial dent and the resting height. Cut the ground away to release them. Drop sand into a pool to see the wave spread and fade.

- Click Player, then click in open space. If the character is alive, Player resumes control. A and D walk, W jumps or swims, S crouches. Aim and click. Keys 1–3 switch between pistol, shotgun and grenade launcher. Esc returns to building. Click Play to take control again.
- Face either way, crouch and move the pointer. Both gloves follow the selected sprite. Compare the trails over open space and in a pool. A grenade rebounds and its burst shares the C4 effects, debris and chain reactions. The line under the selected slot shows recovery.
- Load Platforms. Use Unpin on a white pin or cut the beam beside it. New platforms fall unless you tick Pin at centre. Pause to put a pivot or motor through a loose beam.
- Drop a Hammer into sand. Watch its speed, load and heat. Drop a Catapult, pour gravel into the left cup and press Launch. A jam can shatter the arm. Select the coloured hub with Place to reopen the controls.
- Compare light on and off beside lava, water and a concrete wall. The workshop filmstrip at viewer/workshop/ shows both on one paused frame.

- Cut a narrow opening in the side of a concrete ring. A trickle drains out. Push in water faster than it escapes and watch the wall crack. Widen the outlet to relieve the pressure.
- Drop a Medium lava cube across two others. Pour water around the stack and watch it settle. Try loose lava and tar over the cubes, then look for dark basalt where the lava cooled.

- Load Platforms. Place two Medium honey cubes on neighbouring shelves, fill the box with water and draw concrete rings through the water and shelves. Watch the displaced water rise and settle around the cubes. Erase still cuts a drain.

- At 2×, fill the box with sand, gravel, water and honey. Break a ring beside a large gelatin cube and aim a sustained stream at the fragments. Watch the speed, substeps and frame rate in the status bar.

- Load Workshop, Levels, Platforms or Landscape alongside your saved setups. Use Erase or Load → Remove walls to open the boundary and watch entities fall through.
- Press J and use the placement options to drop a crate or barrel, or choose a circle, cube, triangle or pentagon blob. Hard impacts split crates into moving boards. ADR 0129, #348–#351.
- In Blob options, choose Gelatin cube, a size and a liquid fill. Hit a Large cube with the hose to see the rounded membrane flex smoothly and distort the backdrop. Compare clear water with honey or textured lava in chambers filled to the membrane. Cover a cube in sand or snow, or enclose it in rock and excavate it. A stronger squeeze still tears the chamber and releases its fill. ADR 0130, #354–#355 and #357–#361.
- Growth placement controls are disabled. Setups with existing growth still load. #352.
- Choose Blob on desktop or phone, or press J, then place one in open space. It lands on rock and sand, rolls, squashes and hops. ADR 0125, #343.
- Spray the blob with the hose to roll it away, place it underwater to watch it swim, or light it with Spark. Hot lava also heats and pushes it. ADR 0126, #344.
- Drop a blob onto another or compare landings on steel and snow. Try different sizes in Blob options and place several in water to see which float and which paddle. ADR 0127, #345.
- Pour soil or honey onto a blob and use Alt-drag to roll it. Grains use the moving wall friction law. Solid cover holds it in place until the terrain is cleared. ADR 0128, #346 and #347.
- Draw a shelf and erase it after the blob lands. Alt-drag to push the blob.
- Open the backdrop dropdown in the top bar on desktop or phone. The new choices are Red dunes, Aurora ridge, Twilight city, Basalt coast, Flooded ruins, Crystal cavern and Observatory.
- Switching backgrounds leaves the simulation running and remembers the selection. The new scenes are static parallax layers.
- `node tools/render-check.mjs` measures the splat and spray dispatches and checks the dropdown. `cargo test --release -p jp-harness --test gpu_picture` checks liquid seams and picture parity.

## feat/growth

Rooted trees, grass and rigid stone pillars on the vessels viewer.

### Try

- Draw a strip of packed soil with Fixed or pour soil into the sandbox and let it settle. Press U or select Growth, choose Tree or Grass, and click the exposed surface.
- Use Spark (F) on a plant to burn it. Choose Pillar and click above the floor to drop stone. Save a setup to keep living growth stages.
- Run `node tools/growth-check.mjs` for the browser checks and `cargo run --release -p jp-harness --example soil_impact` for the tar and soil comparison.

## vessels

Fixed-ground pressure vessels, multi-directional radial cracking, and rigid-body shard shattering, branch `vessels` from `explosives` (404eed72).

### State

- `C` stamps a fixed ring, box or cup in the selected solid. Thin, standard and thick walls scale with display density (3, 5 and 8 play px) so vessels crack and detach consistently across Low, Medium, High and Ultra.
- Terrain edits rebuild only the tight interior bounding box of sealed cavities via inverse rim flood (`vessels/ground.rs`). Only sealed cavities with loose matter request particle readbacks for pressure, and `P` renders wall strain through a precomputed colour table.
- Detached wall pieces become rigid shards (and tiny splinters of debris-free solids such as steel clear cleanly without floating). Follow-up blasts limit the impulse handed to moving bodies (`0.55 * MAX_FACE_SPEED_M_S`), nitro erases drifted liquid droplets cleanly instead of chaining into blast storms, gunpowder sealed inside a vessel detonates as a confined charge, and `Live::reset` clears queued particle edits. A quick Spark tap registers even between frames.
- Named setups (`SETUPS` dropdown + `SAVE` in the top bar): captures the exact live state (fixed terrain, rigid bodies, GPU particles, velocities, temperatures, wetness, backdrop, quality, pause state), saves it under a custom name to `setups/<slug>.json` via `notes/setups.php` (accessible to both browser and local tools/agents, with `?setup=<slug>` direct loading and `localStorage` fallback), reloads on click, and deletes right from the dropdown.
- Live particle transfers and compaction scale with the conservative live count. Particle and heat readbacks map only the copied prefix, and an idle tick sends no eraser payload. Setup saves capture particles, terrain and rigid poses from the same tick, including while matter is held.

### Try

- Place a concrete cup, pour water and nitro into it, then tap Spark at the base. For pressure fracture, fill a thin concrete box with the hose and turn on the pressure view.
- Run `node tools/live-stress-check.mjs` for the Metal checks of moving and fixed vessels, settling, saved setups, and device loss.
- https://pixel-game-4.projects.localhost/b/vessels/

## bodyfriction

Ticket pixel-game-4#313, branch `bodyfriction` from `train` with `footing` merged in. Plan: docs/plans/bodyfriction.md,
ADR 0121.

### State
- `matter.body_friction` (off by default): a body's faces join the grains' friction rows at the body's velocity with
  its mobility, and the rows' impulses go into its force sums as the pressure's do, so momentum is exact. Replaces
  footing's `react`.
- A 2 m/s plate on sand at x2.5 stops after 0.332 m against Coulomb's 0.314 m (1.914 m before). The eccentric plate's
  turn and the parked tank's creep do not change: not the friction's. Off, the friction costs what it did (jp
  budget A/B in the plan).
- Gate: green at 2f0265ef, 394 passed, 0 failed, 6 ignored; no hash moved, nothing re-pinned.

### Try
- https://pixel-game-4.projects.localhost/b/bodyfriction/?scale=10&start=tankfield : the tank on sand (body friction
  is off by default; the slide is in `tanksand_footing SLIDE=2`).

## hosefix

The CPU hose pours its rate at every world scale (pixel-game-4#293), branch `hosefix` from `train`.

### State
- The viewer queues a one-tick Pour each tick it holds the hose. Over x1 the rate is under a row a tick (0.63 at x2.5),
  and each new Pour started owing 0, so it poured nothing. The same tap poured again carries its part of a row into the
  next tick, as the GPU's `pour_rows` carries `tap_owed`; a stopped tap's carry is dropped. Whole particles only, so
  mass stays exact. Tests in crates/sim/src/command.rs.
- CPU hose, water, 2 s held, brush 8: x1 960 of 979, x2.5 600 of 616, x10 304 of 305 particles (train at x2.5: 0).
- Gate 359/0/6. screen-check (matedit's) passes at x2.5 and x10 on a local build of hosefix merged into matedit; its
  control pour gives 144-152 particles at x2.5 and 72 at x10 in half a second, where train gave 0.

### Try
- https://pixel-game-4.projects.localhost/b/hosefix/?gpu=0&scale=2.5 : the hose (Q) pours water.

## scoop

Ticket pixel-game-4#301 (the bucket carries what it digs), branch `scoop` from `traction` (53eaecc3). Plan:
docs/plans/scoop.md. ADR 0120.

### State
- The push's tie-break (bodies.wgsl): a grain inside a one-pixel plate (open as near on both faces) goes out the face
  it came in from, so a rising bucket floor lifts its load instead of passing through it. Other ties as before (all
  ties made tracks plough). No carried-grains container. GPU test `crates/harness/tests/gpu_scoop.rs`.
- The bucket tilts on its own servo (`JointKind::Tilt`, -100 to +70 degrees on the boom, 40 deg/s), on pins that shear
  as the weld did; `machines()` reports `tilt`, `arm_nm`, `tilt_nm` and the bucket's frame. `request_pore` fixed.
- scoop-check (0a9e3e38): dug 293 kg, raised 216 kg of a 254 kg box, 122 kg out of the pit and 118 kg held over 7.8 m
  (4 % lost on the flat), tipped: 92 of 103 kg poured in 2 s, 67 kg landed as a heap; grains constant at 768. MISS:
  the boom's torque rises 723 N m for 103 kg, a 0.7 m lever against 2.2 (#311: push and faces give bodies no
  reaction). Earlier runs: raised 190-212, poured 0-11 kg left.
- machine-check all ok (Tank 1 5.31 against 5.33 m/s); traction-check all ok on this run. Its yard misses, seen on
  origin/traction too under load, are #310. Backing up the pit's ramp with the boom raised the loaded Loader noses
  over (#308), so it travels with the boom low.

### Try
- https://pixel-game-4.projects.localhost/b/scoop/?scale=10&start=tankfield : C to the Loader, Down to lower the
  boom, Right into the pit, Q to crowd the bucket back, Up to raise, Left to back out, E to tip.

## traction

Tickets pixel-game-4#285 (wheels grip loose ground) and #284 (a broken-off part leaves its machine's group), branch
`traction`. Plan: docs/plans/traction.md. ADR 0114.

### State
- One loose-ground grip law (crates/bodies/src/loose.rs) for track stations and wheels; tracks bit for bit as before
  (TANK, TURRET, LOOSE_TANK pins). A wheel's grip goes on it at the axle with its torque against the motor.
  `machines()` reports `grip_n` and `freed`.
- The GPU's push on a wheel's turning pixels (a paddle) and the grip share one Coulomb budget per wheel: on the
  beach the forward force over mu N went from mean 0.95 (29 of 64 ticks past) to 0.47 (7 of 61); train 9 of 58.
- A sheared bucket leaves the Loader's collision group once clear of it, so the Loader strikes and pushes it.
- The tankfield pit's rock floor ramps up its west end under the sand, so a machine that sinks to it (#240) drives out.
- traction-check all ok: into the pit to x 262.9, digging 2.1 kN on the weld (0.7 kN empty), boom up, backed out in
  3.9 s; the yard's bucket pushed 9.3 px. On the beach the Loader goes about as far as on train (10.5 against 10.6 px
  in 3 s): train's wheels paddle the grains, and travel is set by sinking (#240). The bucket holds no sand (#301).

### Try
- https://pixel-game-4.projects.localhost/b/traction/?scale=10&start=tankfield : C to the Loader, Down to lower the
  boom, Right into the pit, Up to raise it, Left to back out.
- https://pixel-game-4.projects.localhost/b/traction/?scale=10&start=machineyard : ram the end wall until the bucket
  shears, back off, drive at it.

## footing

Tickets pixel-game-4#258, #240, branch `footing`. Plan: docs/plans/footing.md, ADR 0119.

### State
- The bearing lock (`matter.bearing_lock`, off by default) and the tank's footprint on its hull. The matter sees the
  hull as the whole tank. The tank's poses are unchanged, so TANK_HASH was re-pinned for the mask alone.
- Under the lock the tracks' reaction no longer kicks the held sand loose. 10 s of driving, before and after: x2.5
  17 cm to under 2.8 cm, x10 26 cm with a 5 m/s dash to 3.8 cm at 7.6 m/s.
- Parked, the tank still pitches nose up and creeps (x2.5 1.5 mm/s). The cause is #313: the grains' friction never
  reaches a body, so footings have no moment resistance.

### Resume
- #313 first, then flip `bearing_lock` on and run tools/footing-check.mjs (start `sandbed`) in the branch viewer.

## shapes

Ticket pixel-game-4#245, branch `shapes`. Plan: docs/plans/shapes.md, ADR 0106. Includes `spawntemp` (#198) and
`platforms` (#224) whole; merged with train at 0d00e29c (7 Nov).

### State
- Shape tools in draw mode (B): circle, rect, polygon and SVG beside the pen; drop or hang; packing 0 to 100 % of the
  row's loose..dense range and a temperature, each split centre/edge if wanted. The spawn temperature bar under the
  brush (#198), and the `platforms` start with held ground (#224).
- Gate 318 passed; viewer, pad (x3), tank, mount (x10, x2.5), artillery and the shapes drive all ok on train's
  weapons. Cases: 6 PASS, gradient-snow WRONG (#250, the density correction).
- At the default x2.5 the rpg and launcher break no ground at all (train's real-size weapons), so no weapon cuts a
  platform there; at x1 they do and the hold drops what they free, mass exact.

### Try
- https://pixel-game-4.projects.localhost/b/shapes/ : B, pick sand, circle, drag; hang a snow rect and erase under
  it; the temperature bar with `[` and `]`.
- https://pixel-game-4.projects.localhost/b/shapes/?scale=1&start=platforms : the rpg (X) down onto a platform.

## platforms

Ticket pixel-game-4#224, branch `platforms`. Plan: docs/plans/platforms.md. ADR 0096.

### State
- The `platforms` start (`?start=platforms`, or the starts menu): a layout in metres from data
  (`data/layouts/platforms.toml`, 60 by 33 m fitted to the sandbox, 1:1 at 15 cm, a 1:10 model at 1.5 cm): two ledges
  and a chasm, platforms of soil on rock, concrete, sand on rock, wood, a rock pool of water, and a brick bridge between
  two piers.
- Held ground (BRIEF 5.8's first half): a platform stays while it reaches an anchor span; what a cut, a blast, a round
  or the eraser leaves with no root falls, solid as a body, packed sand and soil as grains. Mass exact, 16 native tests.
- Laid ground shows its edges: a darker rim and underside, a lighter top row, anchor spans a shade darker. Every edge
  on a whole 2 px cell, so a crater cuts a platform through.
- Films in ~/Movies/jelly-platforms/: a rocket drops the concrete's end (168 px body, 1.3608 kg held while it falls);
  two launcher grenades cut the bridge, both halves stay after the first, the span drops after the second; the eraser
  under the sand platform drops its rock as a body and pours its sand (fell = body + grains to 1e-9 kg). Frames median
  8.3 ms; a detach 0.024 ms natively.

### Try
- https://pixel-game-4.projects.localhost/b/platforms/?start=platforms : the Weapons tool (X), the rocket at the
  concrete platform's right end past its anchor; the launcher at the bridge twice; erase under the sand platform's end.

### Resume
- The cantilever stress check (BRIEF 5.8's second half). The CPU path holds nothing (docs/backport.md).

## machines

Machines, basic version (pixel-game-4#272, ADR 0113, plan `docs/plans/machines.md`). Welds, axles with motors and
limits, and sliders are now general parts, used by the tank, the turret and a machine described in data. The first
machine is the Loader, a wheel loader. Not merged.

### State
- data/machines.toml describes the Loader: 5.5 t, 55 kW, 20 km/h, four-wheel drive, a boom laid by a servo, and a
  bucket welded on with 150 kN pins. The figures are estimates, each one noted in the file.
- The tank and turret are unchanged bit for bit (frozen hashes). tank-check and mount-check pass with the Loader on
  the tankfield.
- tools/machine-check.mjs: 5.55 m/s on the flat (5.56 governed), up the yard's 25% grade at 1.0 m/s, and the boom
  within a degree of 30 deg in 2 s. Driven into the end wall at 5.5 m/s, the bucket shears off. Tank 1's numbers
  match the train branch.
- Rough: a 30% grade is marginal, the wheels get no traction on sand, and a broken-off bucket does not collide with
  its own machine.

### Try
- https://pixel-game-4.projects.localhost/b/machines/?scale=10&start=tankfield. Press C until the selector says
  Loader 1. Left and right drive, shift crawls, up and down raise and lower the boom, and the pointer lays the boom
  towards it. The panel at the bottom left shows speed, boom angle and welds.
- https://pixel-game-4.projects.localhost/b/machines/?scale=10&start=machineyard is a flat, a 25% grade and the end
  wall. Raise the boom before the grade, then drive into the wall to break the bucket off.

## characters

Characters, basic version (pixel-game-4#271, ADR 0112), branch `characters`. Plan: docs/plans/characters.md.

### State
- A figure on the pixel-grid controller, posed each tick: gait with IK feet on the probed ground, arms swinging or
  pointing at the aim, legs tucked in the air. At x2.5 it is the toy scale (ADR 0107): 0.44 m, 1.17 kg, 12 px.
- Drawn and hit as a puppet body: rounds and blasts reach it through the bodies' paths; past the capture point it
  falls as a pendulum about its feet, lies, and gets up over 0.8 s.
- Driven by one intent (move, run, crouch, jump, aim, fire) that the page's keys or the CPU player (#273) fill.
- `node tools/characters-check.mjs`: walk 0.70 m/s on rock and along the sand, jump apex 0.113 m, a pistol round
  knocks it at 5.8 m/s (cap 6) and 25 px, get-up 0.817 s, one fall counted.
- Not yet: the ragdoll, recoil, damage; matter does not push it (the puppet is infinitely heavy to the solver);
  lying ignores walls; save and restore drop the figures.

### Try
- https://pixel-game-4.projects.localhost/b/characters/?start=tankfield&scale=2.5&figure=1 puts Figure 1 on the field
  and drives it: A and D walk (shift slow), W jumps, S crouches, the pointer aims, click or space fires the pistol,
  Q and E switch to the rifle, C cycles hosts, Escape back to the cursor.
- N puts another figure at the pointer and takes it: shoot one from another, or put one by a tank and fire the main
  gun near it.

## figure2

Characters 2, the figure and the world (pixel-game-4#300, ADR 0117), branch `figure2`. Plan: docs/plans/figure2.md.

### State
- 8 Nov (ff30ccde): the standing sink found. The matter's push on a still figure, all borne, was given back to the
  2 px layer under the sole and the next solve carried it into the sole again: the grains under it rose 0.65 m/s,
  were turned out sideways and the feet went 74 to 70 px at x1. `held::footing` now puts the whole borne push, with
  the contact, into the stress bulb (totals unchanged, mass exact). Standing dip x1 4.67 to -1..-0.33 px.
- Body friction and the bearing lock (bodyfriction e212fea2) tried and not merged: neither fixed the sink, both
  global settings with no per-body choice.
- The feet give the grains back what the ground bears and the contact, mass exact (stress bulb); the matter's push
  on the figure is split held, borne and spare, the held part released over 0.2 s (x10, √b below).
- Hits knock it by J/m and cost health past 4.5 m/s (x10), all at 17 m/s; a hit past hurt topples it; its gun
  gives recoil. A fall stops at a wall. Saves keep the cast; K keeps, L brings back.
- The matter's stamp carries the figure's own velocity, not rapier's whole-pixel steps.
- `node tools/figure2-check.mjs <url> 1,2.5,10`: 44 ok, 14 miss (was 43/15). Standing passes at every scale and the
  x1 knock passes. Misses: the sand walk digs at x1 and x2.5, stalls at x10 (so K/L's > 2 px misses); x10 weight
  share 0.967 (band 0.02); the wall knock and save-while-lying flip run to run.
- `node tools/characters-check.mjs <url>`: x10 all ok (jump 0.249 of 0.453 m, on the pixel allowance: exact from
  rock, short from sand because the held share drags the leaving figure down for about 15 ticks); x1 get-up ok,
  sand walk 0.41 of 0.443; x2.5 knock peak 6.28 m/s past knock_max 6 (#314), so no get-up.
- tools/gate.sh green at ff30ccde: 399 passed, 0 failed, 6 ignored.
- Merged with train (cpu-loop): a seated figure's health is its own, so a match against one ends by knockout.
- Not yet: a sidearm sized to the figure (the world pistol throws it over at x2.5); see the plan's rough edges.

### Try
- https://pixel-game-4.projects.localhost/b/figure2/?start=tankfield&scale=2.5&figure=1 puts Figure 1 on the field:
  A and D walk, W jumps, S crouches, the pointer aims, click or space fires, C cycles hosts, N adds a figure at the
  pointer. Walk onto the sand and fire at another figure by a wall; K keeps the cast, L puts it back.

## ejecta

Ejecta at the right speed, scaled with the world (pixel-game-4#263, #264), branch `ejecta` from `arsenal`. Plan:
docs/plans/ejecta.md.

### State
- Sand, soil and water thrown by a hit now leave at Housen and Holsapple 2011's speeds for their crater, as sqrt(g R).
  They land in the same pixels at x1, x2.5 and x10. Before, a rifle into sand threw grains 74 px high at x1 and 7 px
  at x10; now it is 10, 9 and 6 px.
- A blast into loose ground throws no faster than sand's curtain: 3.34 sqrt(g R), against 11.6 before at x1.
- Sparks follow the round's speed, and a strike makes at most 120 (it made 47,000 per rifle shot at x10).
- Smoke is the same pixels at every scale: the muzzle cloud goes as the cube root of the propellant, and the strike's
  puff is 2 px.
- Not scale-free by physics:
  - concrete and steel chips (strength regime, m/s)
  - sub-mm sparks, which are drag-limited
  - charges into water
- Jelly and slime are only on `gels`; scaling them is a decision for Robin.

### Try
- `?scale=1`, then `?scale=10`: rifle into sand and into water. The spray should rise about as high on screen at both.
- A charge in sand at both scales: the throw should land in the same pixels.
- Pistol against rifle on steel: the pistol's sparks are slower and fewer.

## weaponscale

The weapons scale with the world (pixel-game-4#281, the weapons part of #264), branch `weaponscale` from `train`.
ADR 0110, plan docs/plans/weaponscale.md.

### State
- The rpg and the launcher are the x1 round made k times bigger at world scale k (lengths k, masses and charges k^3,
  speeds sqrt(k)), so on screen they do the same at every scale. At x2.5 the rpg now breaks concrete (632 px for three
  rounds against 564 at x1; before, 0); its readout shows the real 5.6 kg charge.
- Same arc in pixels at x1, x2.5, x4, x10 within 1%; sand thrown within 3%; a round digs into solids up to k^(2/3)
  more at a bigger scale (rpg into concrete 1.49 at x10), by physics: its energy goes as k^4 against the pixels' k^3.
- Blast seat fix: an rpg's own gravel chips in its bore no longer make the concrete round it read as hard (it broke 0
  cells whenever the chips read back first).
- Rough: on the GPU a round sinks deeper in sand at bigger scales (#290); the rpg is 62 px long, longer than the tank.

### Try
- https://pixel-game-4.projects.localhost/b/weaponscale/?scale=1 then ?scale=2.5 and ?scale=10: paint a concrete
  block, Weapons tool (X), 6 rocket and 5 launcher at it. The craters and the lob should look the same size at each.
- `node tools/weaponscale-check.mjs https://pixel-game-4.projects.localhost/b/weaponscale/` for the numbers.

## hits

Weapons hit vehicles, pixel-game-4#248, branch `hits`. Plan: docs/plans/hits.md.

### State
- Rounds meet bodies before the matter: the body takes exactly the momentum the round lost (a tank's slice its
  share, as with recoil); a round passes its own tank until clear of it. Steel bores by the ground's Poncelet law at
  `target_resistance_pa` 4.5 GPa, within 35 % of Lanz-Odermatt; the x10 main gun stops inside an MBT slice, goes
  through 6 cm of plate at 1642 m/s and glances under 10 degrees. Blasts push bodies along their rays (a snowplow
  lower bound); the laser stops at a body and books what it absorbs.
- Damage (#259): a bore strikes its swept strip out of the body, every microgram unit kept (the struck pixels and
  anything a cut severs become debris bodies); a tank's part keeps its id, joints and colliders. A round skimming
  the ground into a turret's foot stops at the foot (#261).
- Not yet: colliders shrinking with a hole, bodies taking heat, the rest of a tick's path after a body.

### Try
- Tanks (the tank tiles): fire the main gun at the other tank and watch it rock back and lose the pixels it bored
  (bits fall to the ground); a grenade or charge beside a tank shoves it away from the blast; the laser stops at a
  hull.

## guns

Tickets pixel-game-4#142 to #148, branch `guns`. Plan: docs/plans/weapons.md.

### State
- Round six #176: wall-aware air-grid impact dust and heat, no fake cloud overlay; impulse/mass fragments, rifle/concrete median 2 m/s (was 66). Shared native bubble trails #175 rise by diameter/viscosity and burst at the actual surface.
- Round five (#111, #113, #112, 4 Nov): laser cannon (tile 4: power and width sliders, heat by absorptance, melts
  and chars, its own melt blown out of the kerf), grenade launcher (tile 5: 40 mm, seats in sand and soil, bounces
  off rock and concrete, three flashes then a 32 g charge), rocket (tile 6: RPG-7 class, 115 to 300 m/s by
  Tsiolkovsky, booster and motor exhaust as hot gas and soot, impact fuze) and the charge slider (5 g to 2 kg TNT).
  Every weapon from mouse, digits and the pad (RB wheel, RT); pad-check 85 of 85. Each held: 8.3 ms frames (vsync).
  Hand-over: docs/plans/weapons.md, round five.
- Rounds three and four (#166, 6f8ab36): 3D craters and slab-share pushes; drawn fragments from the matter outside the
  slab, seeded at the cut pixels, lognormal speeds, thrown on the ejecta curtain (no rebound at the shooter: KE within
  15 degrees back along the path 0 % square-on, was 30 %); an overlay of dust, chips and bouncing chunks
  (`public/viewer/debris.js`); a crater's fines and the muzzle smoke into the air grid as SOOT, a labelled reuse.
  Rifle held 2 s: 120 fps, overlay draw 0.75 ms mean. Hand-over: docs/plans/weapons.md, round four.
- Craters, debris and liquid splash come from forces: the round's lost momentum is pushed into the matter and the solve
  does the rest. Rifle in sand throws 16 particles (46 before the radial share was cut), gravel 3; the angle to the
  reflected direction is 26 to 38 degrees. Splash is small: 0.12 m at 45 degrees in water, none in lava.
- Bubble trails are native fixed-tick state shared by every mover; JS draws their versioned snapshot. Muzzle flash strengthened.
- Fracture of drawn solids (#148) is not done. Scorch mark is 1 to 2 px after 10 s, below the 2 to 4 px asked.

### Try
- https://pixel-game-4.projects.localhost/b/guns/ : Weapons tool (X), 1 rifle, 2 pistol, 3 shotgun, 4 laser (hold),
  5 launcher, 6 rocket; the charge slider shows for 5 and 6. Into a gravel pile, a water pool, lava, concrete, wood.

### Resume
- The air shock (#114): `air_j` is booked but pushes nothing. The rocket's motor lights 11 m out, past most scenes, so
  its exhaust is seldom seen; the booster's gas is. Self-destruct for rockets leaving the top is not modelled.
- An air dust quantity (coloured by material, Stokes settling) to replace the SOOT reuse; fracture #148. Debris above
  12 in sand; the 90 percent momentum law fixes about 100 pixels at the 6 m/s cap.

## blastperf

Ticket pixel-game-4#89, branch `blastperf`, merged to master 5 Nov (browser, high, sand barrage: 20.2 to 8.3 ms a frame mean, 98 to 15 ms worst). Plan and hand-over: docs/plans/blast-perf.md.

### State
- A blast is a growing invisible solid: 64 rays share the charge's energy and spend it by a material's resistance
  per cubic metre (`crater_pa` for packed soils, else `impact_pa`), stop at rock, concrete or a drawn solid after
  cracking 2 cm of it, and hand what is left to the rays still going. The crater it gives is taken over 3 to 12 ticks
  (`crates/play/src/heave.rs`), its debris and the loose matter pushed out at no more than the calm speed.
- 32 g in packed soil digs about 0.29 m across (was 0.17); soil over rock stops at the rock; under water the sand and
  water are pushed, nothing broken.
- Grenade barrage (bench): 2.01 substeps and 11.2 ms a tick during blasts against 10.3 at rest (was 8.48 and 39.5,
  24 substeps at worst). Single blasts in soil, against concrete and under water stay at the 2-substep floor.

### Try
- https://pixel-game-4.projects.localhost/ : G for high, Weapons (X), 5 launcher, hold it into a sand
  or soil pile; draw a thin soil layer over rock and fire into it.

### Resume
- Not needed for 1.5x, left: ballistic ejecta off the GPU (step 2, which job 5 may want), a cheaper fixed cost a
  substep (step 3: friction #99, pressure warm start, #100), waking only the regions a blast reaches (step 4).

## astra-contact

Tickets pixel-game-4#102 and #6 (review 2026-11-04 S1, S4): energy at contacts. Worktree
`~/Projects/pixel-game-4-astra-contact`, viewer at https://pixel-game-4.projects.localhost/b/astra-contact/. ADR 0090.

### State
- Energy ledger (`crates/gpu/src/ledger.rs`): `LEDGER=<from s>[:<to s>]` on `inspect` runs those ticks phase by
  phase (scatter, gravity, walls, pressure, overfill, viscosity, friction warm and sweeps, extrapolate, gather, move,
  band) with kinetic, affine and potential energy, the fastest face after each grid phase and the fastest particle,
  to `ledger.csv`. `LEDGER_COLOURS=1` measures every friction colour.
- Friction sweep clamps each row to the disc's interval (ADR 0090): runout 56.6 to 67.7 px (Lube 64), gravel repose
  36.8 to 34.0 deg, sand 30.8 to 30.9; no case changes PASS/WRONG. New `granular/column-collapse-runout` (GPU only).
- #102 measured, not fixed: zeroing the blocked rows of C in the g2p sweep made `x-k1-hose-blast` slightly faster
  (median vmax over the hose 34.58 to 35.41 m/s, p95 41.47 to 44.27, max 54.26 to 56.93), so it is not committed.
  With the affine field off entirely: 34.78, 41.07, 47.51; FLIP off: 34.14, 41.62, 46.74. The jet leaves at
  28.8 m/s. The ledger puts the speed-up in the pressure solve at the impact beside the left wall (fastest face
  29.5 to 36.5 m/s at the impact, then 30.1 to 45.0 one cell off the wall), with the solve dissipating energy
  overall; the scatter of high-C particles there then puts 54 to 58 m/s on faces in the wall, which the walls zero.

### What to try
- 3 sand or 5 gravel poured into a heap: the slopes a few degrees lower on gravel, sand unchanged.

### Resume
- Next for the hose: the pressure solve at a jet impact next to a wall (cell classes, the pour's volume source near
  the impact), not the affine field. The g2p change tried: in `g2p.wgsl` `sweep`, `p.cu = 0` with `p.v.x = 0`,
  `p.cv = 0` with `p.v.y = 0`, both when fully blocked and at the WALK cut.
- GPU gaps: while editing ADRs and notes after each measured step there were gaps of a few minutes with no GPU job
  from this branch.
## astra-vapour

Ticket pixel-game-4#106 (lava heating itself to the 1200 C guard since heat-pairs). Worktree
`~/Projects/pixel-game-4-astra-vapour`, from perf-stability d559c7a; viewer at
https://pixel-game-4.projects.localhost/b/astra-vapour/. ADR 0087. Not merged.

### State
- Cause: water's vapour under lava rose into the lava and heated it; the hand-back's clamp then threw the excess
  away unseen. No energy was created (the box holds to ppm), but 7 MJ in 60 s vanished at the guard in
  `x-k1-lava-sea-60`, as much as left the box. Speeds and substeps stayed flat; thermal expansion is not involved.
- Fix: vapour walks up its column to the first cell no hotter than its source (64 cells at most) and condenses there
  as an exchange at the source's temperature; past hotter matter to an open cell it boils off at that surface;
  otherwise it stays held. The clamp is tallied, signed, in out[9] and out[10] (`heat_clamp_hot_j`,
  `heat_clamp_cold_j`); `inspect` with `HEAT=1` writes `heat.csv`.
- Lava now stays at or under the 1150 C it was poured at, and quenches in water much faster (drawn stroke under
  poured water: mean 144 C at 60 s, was 690 C). ADR 0087 has the numbers; 35 cases compared value by value against
  the mechanism without it, nothing outside its band, `look/lava-water` and `pairs/lava-over-water` WRONG to PASS.

### What to try
- 4 lava into 1 water, T on: the lava reads 1150 C at most (on perf-stability it sits at 1200), and the pool boils
  hard.
- 1 water poured over a 4 lava stroke: steam leaves at the water's surface and the lava cools under it.

## heat-pairs

Tickets pixel-game-4#79, #80, #85: hot and cold between materials. Worktree `~/Projects/pixel-game-4-heatpairs`,
viewer at https://pixel-game-4.projects.localhost/b/heat-pairs/. ADR 0082.

### State
- The contact law (ADR 0058's skin, heat half): a face between two bodies (cells whose effusivities differ) passes
  the larger of the grid's half cells and dT e1 e2 / (e1 + e2) / sqrt(pi t). The contact's age t is per cell, kept in
  spare `dtemp` slots, and resets when matter arrives. Inside one body the grid stands, so `air/pool-fire` holds.
- Rising vapour leaves from the particles holding it, not from the cell's temperature, so lava sharing a cell with
  boiling water no longer loses the vapour's heat (`look/lava-water` reached -72 C).
- Master merged in (heat-look, then 71e386f: blasts and beans). `tools/gate.sh` green. The overlay now takes the heat rows' stride from
  heat.rs; it was hardcoded at 24 and broke the glow once the rows grew to 28. Every check in heat/, phase/,
  air/, heat-fire/, look/ compared by value against master 71e386f: nothing worse; look/steam WRONG to PASS.
  flats/water-block-landing-look flakes on both (master glass 504, WRONG, in one of three runs).
- Cases `pairs/` (data/cases/27-heat-pairs.toml), records with no expects yet: ADR 0082 has the table, master
  against the branch. Lava now boils water and sets crude and oil alight; it melts ice; nitrogen boils off lava.
- Not done: snow never melts (it has no melt pair, and the pair check only allows two-way pairs; a patch is in
  ADR 0082's Next). Wood and steel are terrain tiles with no heat, so those pairs can't run. Water vapour from under lava
  rises into the lava and heats it, as on master.

### What to try
- 4 lava into a pool of shift+1 crude, T on: the crude heats at the contact and the pool lights within seconds
  (on master it barely warms).
- 4 lava into 1 water: the water boils at the contact and steam rises.
- 4 lava onto shift+2 ice: it melts to water under the lava.
- shift+0 liquid nitrogen onto 1 water or onto 4 lava: it boils off fast, and the lava's skin quenches.

## beans

Tickets pixel-game-4#91 (baked beans in oobleck's place on shift+9) and #93 (tar's density). Worktree
`~/Projects/pixel-game-4-beans`, from master 7f0c6a2. Not merged. ADR 0086.

### State
- Baked beans: tomato sauce (1080 kg/m3, 2 Pa s) carrying two-pixel beans (1120 kg/m3) at 35% of the poured
  pixels. A liquid row may `carries` a grain; `Part` gains a bean id and rest offset; `beans.wgsl` holds each bean
  rigid by shape matching after the gather, encoded only once a bean is poured. GPU only; `?gpu=0` pours sauce only.
- Oobleck is off the palette; its row and `liquids-three/` cases stay as the shear-thickening test material.
- Cases (data/cases/27-beans.toml): `beans/sauce-slump` front 65.7 px at 10 s against Huppert's 68 (band 58 .. 78.5)
  PASS; `flats/beans-hold` (tap) 1230 beans and `flats/beans-hose` (hose at 2 kPa) 1473, settled gap 1.01 px, torn
  share at most 0.0025, PASS. Through the tap pour one bean was pulled to 7 px for one sample (3.25 s), back by the
  next. Before 3ed4a78 the hose stalled at 87 beans (the start draw repeated itself); the viewer showed sauce only.
- Stills: docs/shots/beans/pour-0.png (pouring), pour-1.png (6 s later): tan bean pairs through the red sauce.
- #93 tar: 1030 kg/m3 is right for bitumen (SG 1.01 to 1.06). `thick/tar-sinks-in-water` WRONG at both 1030 and 900:
  tar is on the floor by 0.5 s either way, because stiff liquids get no buoyancy (#94, ADR 0047's face weight).
- Budget: dispatches as master; gpu total within noise of master (3.89 against 3.88 ms on water); both OVER on the
  heaviest workload's view and friction, under other agents' load.
- Gate green; viewer, pad (69 GPU, 68 CPU) and layout checks green on GPU and `?gpu=0` at 3ed4a78.

### What to try
- https://pixel-game-4.projects.localhost/b/beans/ Q (drop), shift+9, hold it over the floor: the sauce spreads slowly, the paler
  beans ride in it as pairs that roll and tumble, and stay paired when they land and settle.
- Pour baked beans onto a heap of sand or down a slope: the beans tumble downhill as pieces, not as a spray.
- B (draw) with shift+9 places a block of beans in sauce where drawn; it slumps and the beans stay paired.
- `?gpu=0`: sauce only (the CPU is frozen).

### Resume
- Beans come apart on save/reload and across the flats crossing (both drop the bean id).
- Bigger pieces need only the spawn to write more rest offsets (`live/beans.rs`).

## heat-look

Tickets pixel-game-4#83 (fire and smoke), #84 (lighter background), #85 (boiling look) and #92 (lava glows and
lights what's around it). Worktree `~/Projects/pixel-game-4-heatlook`, from master d92939d. Not merged. ADR 0083.
Before and after stills in docs/shots/heat-look/ (master-*.png, branch-*.png, the same steps on each).

### Try
- #83 fire: pour a strip of lava along the bottom (palette, lava), then H for the heat tools, fire, scroll the brush
  up and hold it mid-air for two seconds. Flames rise in shared tongues that narrow and speed up as they climb, with
  an occasional spark and a few blue bases; let go and the smoke (darker, peak area about 1.2x master) climbs at about
  120 px/s and is gone in 2.5 s (master: 70 px/s, 4 s). Stills: fire-held, fire-after.
- #84 background: just open the page. The distance is a pale haze band; the arches, stairs and pillars stand dark
  against it. Still: backdrop.
- #85 boiling: start "pool", H, warm, a big brush held at the bottom of the water. Bubbles rise from the floor, more
  as it heats, a pixel, a little ring or a bigger one, and reach the surface; the white squares are gone. Still: boil.
- #92 glow: pour a pool of lava and wait. The lava glows yellow-orange, the air and backdrop over it are lit warm,
  and as it cools it darkens to a crust. Drop sand or water beside hot lava to see it lit. Still: lava.

### State
- All four in; `tools/gate.sh` green; look, heat-fire and air cases match master except
  `flats/block-in-air-look`, WRONG on master and now PASS. Nothing worse.
- Cost: view 0.26 to 0.28 ms against master 0.21 (`jp budget --kernels`: glow_sum 0.033, glow_blur 0.012,
  overlay 0.010); two new direct dispatches, no indirect ones. Viewer 120 fps headless, as master.
- Touches the heat module in two places: gas.wgsl (fire and smoke motion, its own file) and heat.rs `LIGHT_MAX`
  256 to 768 (the fire brush fills a larger disc).
- Rough: a held fire brush still speckles its whole disc; fire lights nothing (only matter does); the bubble count
  against the vapour share is set by eye.

## pad-menu

Tickets pixel-game-4#66 (drawing stalls the main thread), #65 (controller layout v2) and #68 (the hose fires from
the circle; no square brush). Worktree `~/Projects/pixel-game-4-padmenu`, from master 533aa7c. Not merged.

### State
- #66: the overlay (`tools.js` `drawOverlay`) repaints only what changed: the stroke's new rectangles, last frame's
  ring and marks put back, the new ones, sent as one dirty rectangle. Before, every frame rebuilt the whole picture and
  filtered the ring through a Set. Mac, headless, rAF uncapped, a 128 px stroke at high: GPU 12.4 to 0.33 ms script a
  frame, 79 to 240 fps; `?gpu=0` 70.6 to 44.4 ms (the rest is the CPU sim itself), long tasks 28 to 1 per 2 s. With
  the CPU throttled 2x the old build matches Robin's PC (30 long tasks per 2 s), so the PC runs this JS about 2x slower
  than the Mac. `tools/stroke-perf.mjs` measures it, `tools/overlay-check.mjs` checks the new overlay against the old
  one pixel for pixel. Raw rows in target/stroke-perf/.
- #65: left stick the cursor, right stick the hose's direction (the pressure stays), d-pad up/down pressure and
  left/right size, RT/LT pour/erase, RB held the material wheel (`wheel.js`: the digit places inside, the shifted
  places outside, a full push reaches the outer ring, the d-pad steps, letting go takes it), A and Back the next tool
  (hose, draw, erase, heat), B erase on and off, X pause, Start the menu (`menu.js`: continue, pause, restart, start
  again, scenario, settings with quality, maps and info). LB, Y and the stick clicks are free. Pad input hides the top
  bar's controls ("start: menu" stands in) until the mouse moves or a key goes down. The top bar has a scenario
  dropdown (STARTS), asked first.
- #68: the hose cursor is the circle the nozzle is; each line of the jet starts on the circle's front rim
  (`pour.rs` `rim`), and `jet_shift` measures the rock from there. `rimtrace` (harness example): all 48 first-tick
  particles of a 24 px hose within -0.3 to 1.2 px of the rim at every aim (before: 46 of 48 inside the circle), the
  same count. The tap rule and the CPU pour start at the circle's bottom. The round/square toggle is gone (#shapes, O).

### Try
- https://pixel-game-4.projects.localhost/b/pad-menu/ with a controller: RB for the wheel, Start for the menu.
- A long wide stroke at high quality: the cursor should stay smooth while drawing.
- The hose at a large size: the stream leaves the circle's edge on the aim side.

### Resume
- Checks: `NODE_EXTRA_CA_CERTS=... node tools/{viewer,pad,layout}-check.mjs <url>` on GPU and `?gpu=0`.
- Rough: on a flat behind the front the nozzle narrows (`world`) but the drawn circle does not.
- Green at 8edb747 (on master e6942b9): viewer, pad (67 ok GPU, 66 CPU) and layout checks on GPU and `?gpu=0`.
  The CPU pour clamps its top row at 0 (a circle over the floor poured nothing); the phone bar hides #smooth and
  caps the scenario name; Start > settings has smooth edges after quality (GPU only).
- Never symlink a worktree's public/ into public/b/: branch-viewers.sh's cleanup `rm -rf`s stale entries and follows
  the link (it emptied this worktree's public/ once; restored from git).

## lighting

Ticket pixel-game-4#56 (the sun), ADR 0076.

### State
- The sun from the top right on the plain view: shadows from anything solid, light a few pixels into bodies, bounce
  from lit matter nearby, an ambient floor of 0.55, a lit rim facing the sun, shimmer bands in liquids. CPU path: a
  simpler shade (shadow, floor, rim). On by default; `?light=0` turns it off.
- Paid for by splitting `view.column` into segments: 0.147 -> 0.054 ms. Lit view 0.21 of 0.27 ms.
- Unlit picture identical to master in `--example layered`; lighting makes no holes (`--example litstrip`).
- Rough: water still shows the column's vertical depth ramp under the light; flats view unlit; fixed 45 degrees.
- Filmstrip: public/light/strip.png (unlit left, lit right).

### Try
- Pour water into a bowl of concrete: shimmer bands drift along the light, the right wall shades the water below it.
- Draw a concrete block in the air over sand: its shadow falls down and to the left.
- Compare with `?light=0`.
- Draw concrete in a circle and flip `smooth` in the header: the stairs round off, the pixels stay square.

- #67 edge smoothing (ADR 0079): an EPX corner rule in the draw, antialiased; `smooth` button beside quality, on by
  default, WebGPU only. Edge error to a true circle 22 to 31 % lower; draw +0.08 to +0.22 ms on the M5.

### Resume
- Next: liquid colour from the light's path instead of the column depth (removes the vertical bands).
- #67: a level-2 rule for shallow slopes if Robin wants more; measure on the PC (the M5 numbers are an upper bound).

## liquids-three

Ticket pixel-game-4#59: mercury, oobleck and liquid nitrogen on shift+8, shift+9, shift+0; steel and concrete tiles
split (steel blue-grey [96,116,142], concrete warm grey [170,160,144]). Worktree `~/Projects/pixel-game-4-liquids`,
viewer at https://pixel-game-4.projects.localhost/b/liquids-three/. ADR 0077.

### State
- One viscosity law: the temperature curve times a shear-rate factor (`rate_factor`, `viscosity_mu.wgsl`, `grid.rs`),
  both paths. Film boiling (`film_w_m2_k`) sets a boiling liquid's half cell; nitrogen boils into the steam slot.
- Cases `liquids-three/` (data/cases/26-liquids-three.toml): mercury floats gravel PASS both paths; oobleck at 1 m/s
  PASS both; oobleck at 6 m/s WRONG both (min 8 CPU, 9 GPU against 60..120): the rate is now this substep's, and Newtonian 1e4 Pa s oobleck digs as far, so the overfill correction, blind to viscosity, digs the crater;
  liquid nitrogen on water PASS GPU (gone in 152 s, 19 px of ice).
- CPU: mercury and oobleck as on the GPU; liquid nitrogen is a thin cold-coloured liquid that never boils (no heat).

### What to try
- shift+8 mercury into a pool, then gravel or sand (5) on it: it floats.
- shift+9 oobleck, then the water hose fast (up arrow) and slow at it: slow jets spread on it, fast ones dig in (the WRONG).
- shift+0 liquid nitrogen onto water with T on: it boils, the fog lies low, the water goes to 0 C and ices over.

### Resume
- The fast oobleck: done on `viscous-overfill` (ADR 0081): the case pour's head start, not the correction.
- Nothing models mercury freezing, oobleck's water freezing, or nitrogen boiling off bare terrain (adiabatic).

## viscous-overfill

Ticket pixel-game-4#72: `liquids-three/oobleck-crater-fast` WRONG at CPU 8, GPU 9. Worktree
`~/Projects/pixel-game-4-overfill`, from master 4f05e18, viewer at
https://pixel-game-4.projects.localhost/b/viscous-overfill/. ADR 0081. Not merged.

### State
- Cause: the case pour (`run_pours`) starts a tick's 6.7 rows below the spout, so from 2 px the jet was born inside
  the pool and the overfill correction pushed the oobleck out to make room. The correction was right.
- Fast case spout 10 px over the pool; CPU projection weights viscous faces 1 / (rho + 4 k mu) as the GPU's
  `stiff` does (`stiffen`, `crates/matter/src/project.rs`). Fast: CPU 63, GPU 65 PASS. Slow CPU 91, control 38 (GPU
  87, 39). Every other thick, settle, liquid/ and cost verdict as master's. GPU code unchanged.

### What to try
- `?gpu=0`: shift+9 oobleck, then water (1) at full pressure (up arrow) onto it, against master's `?gpu=0`.

### Resume
- Follow-up, not done: `run_pours` could walk rows back upstream as the viewer hose does; it moves every pour case.
- CPU fast is 63 against a floor of 60: close.

## overhead-band

Ticket pixel-game-4#60, ADR 0078. Matter thrown over the top of the world is no longer cut off.

### State
- Above the top edge (where the grid's stencil clamps) there is no grid: a particle flies with gravity and a little
  air drag, keeps its heat without exchanging it, and comes back by falling through the edge with its velocity,
  material and heat. Past 2 world heights over the edge (`matter.band_screens`) it is removed as outflow.
- Both paths: GPU (`fly` in `g2p.wgsl`, early returns elsewhere, no new dispatches) and CPU (`jp-matter`'s `band.rs`,
  the band split out of the substep and merged back in order). Shared edge and ceiling in `jp-world`'s `Band`.
- `band/throw-up`: 100 % of the water and sand back on both paths. Viewer, hose straight up at step 0.74: master
  loses all of it, the branch keeps all 11,280 and they land as a pool.
- Cost: none added with the band empty (same dispatches, phases within the noise of a busy machine); about 37 ns a
  frame per particle in the band (48 in the grid), so a few thousand about 0.1 ms, a second of hose (38k) 1.4 ms.
- `flats/hose-underwater` passes again (#69): its pack measures count only matter under the band's top, since the
  jet's front packing in flight in the band is in no grid (ADR 0078, Consequences).
- Rough: a fountain's landing splashes higher than the jet went, and in the sandbox some of it goes over the walls (2 %
  of the jet); above step about 0.85 the hose clears the ceiling and the jet is removed. No marker at the top edge yet.

### Try
- Hose straight up (left arrow 12 times), pressure about three quarters (up arrow to the top, then down 6): the jet
  leaves the view and rains back down; the particle count stays put after the pour.

### Resume
- `jp cases band` and `jp cases band --gpu`; `jp budget` (band empty) and `jp budget fountain` (band loaded).
- To make the band nearly free: keep band particles out of the per-particle dispatches (a compaction to the tail).
- Optional: a small marker at the top edge where matter is overhead, as an overlay outside `view.wgsl`'s lighting.

## viewer-tidy

Tickets pixel-game-4#51 and #52: the sandbox viewer cut to one top bar, icon tools and the play area, from Robin's
voice note of 3 Nov. Worktree `~/Projects/pixel-game-4-tidy`. **Merged to master 8da60e2** (3 Nov, fast-forward,
with heat-fire, grain-slip and win-perf merged in first); the look waits on Robin (#51, #52, #62).

### State
- Top bar: restart (R), pause (space), quality (G), info (I). Quality is a dropdown (`public/viewer/dropdown.js`):
  LOW 1.5 cm, HIGH 0.75 cm, ULTRA 0.5 cm (density 1, 2, 3; saved prefs and replay meta take 3). G steps through
  them. A change asks first in a house dialog, "This will restart the simulation. Are you sure?" (`#ask`; Escape or
  the backdrop cancels, Enter confirms), never `confirm()`; ultra asks "Ultra only runs well on high-end systems.
  This will restart the simulation." with cancel and "restart on ultra". Ultra is GPU only (disabled on the CPU
  path). Its particle binding is 2^19 x 9 x 40 bytes = 180 MiB, over WebGPU's guaranteed 128 MiB
  (`maxStorageBufferBindingSize`; high is 80 MiB): `gpu.open` checks the adapter first, and ultra that will not
  open or fails mid-run goes back to high with the reason in the dialog. Checked by capping the limit to 128 MiB in
  an init script: "the GPU binds 128 MiB at most, ultra needs 180 MiB. Back on high." Timings in
  docs/learnings/speed.md, "Quality tiers". The info inset holds the readings (`#status`, `#label` and `#hose-info` split into
  rows), the start, save, load, rec and the report, cases and compare links. The scene and path pickers are gone:
  WebGPU when the browser has it, the CPU with `?gpu=0`, without WebGPU or after a failure. The draw "drop" checkbox
  is gone; drawing always commits in place (#52).
- Left: hose (Q), pencil (B), eraser (E) as pixel icons (`public/viewer/icons.js`); heat (H: warm, cool, fire) is on since
  #54 merged. T and P are one overlay at a time (`set_overlay`, ADR 0074); T is off on the CPU path, which has no heat. The hose takes the arrows or WASD (up/down velocity, left/right direction), the wheel or the
  slider sets the size, O flips round and square.
- Materials: one run of square tiles, four to a row, each the material's own pixels (`public/viewer/tiles.js`
  renders a block of each in a throwaway CPU sandbox once a page) with a 1 px lighter edge so tar and crude still
  read, the key bottom left (a shifted key has the shift mark in its own light box, `data-shift`), the name in
  capitals bottom right, a long name wrapping onto two lines. Keys by
  `event.code`: 1-0 water sand oil lava gravel soil snow honey tar brine; shift+1-7 crude ice salt turf wood steel
  concrete; shift+8, shift+9 and shift+0 mercury, oobleck and liquid nitrogen (pixel-game-4#59, after heat-fire).
  `PLACES` and `GPU_LIQUIDS` in viewer.js already list the three, and a place whose material the table lacks is left
  out, so their tiles appear with no viewer change once #59 is merged. Their colours in materials.toml, for whoever
  builds them: mercury bright mirror silver with a highlight, oobleck off-white cream, liquid nitrogen pale, nearly
  clear blue-white. Fire and smoke get no tiles: they come from burning. The solids sit where drawn; the GPU hose cannot pour one, so picking one there takes
  the pencil. Ice, salt and turf now pour on the GPU (checked: each adds particles, no errors). Left out: rock,
  brick, plaster, sod and the packed and loose variants. Steel (70,76,84) and concrete (128,126,120) keep their
  table colours; a stronger split would be a materials.toml change, left for the engine branch.
- Size: a pixel slider (`public/viewer/slider.js`) in place of the range input: square steps rising left to right,
  lit to the size, a white square thumb. Arrows, Page Up/Down, Home and End when focused; drag by mouse or touch;
  kept in step with the mouse wheel through `#brush` and `showSize()`.
- Foot: temperature (T) through `temperature_view(on)`; pressure (P) shown when the view has `pressure_view(on)`
  (checked on the raw view before the recording wrap; recorded as `pview`).
- Phone (`phone.js`: coarse pointer, under 700 px wide or under 500 px high): the map toggles move into the top
  bar, no keycaps, the keypad hidden. Portrait: canvas on top at full width, the tools and tiles below, reflowed to
  as many columns as fit. Landscape: tools in a 252 px column on the left, scrolling, canvas on the right. Touch
  pours or draws on the canvas.
- The brush ring is two pixels deep, the tool's colour inside and near black outside; the cursor badge is 32 px on a
  dark tile.
- Checks: `tools/viewer-check.mjs` (keys: 2 sand, shift+1 crude, B, shift+7 concrete, E, Q, 1), `tools/layout-check.mjs`
  (no scroll, canvas in view and at most 960 px tall, column centred, 17 tiles, at 1920x1080, 2560x1080, 1366x768,
  and with touch at 390x844 and 844x390 where the tools must not cover the canvas; shots in target/layout/),
  backdrop-check, frames-check, and a recording replayed print for print.
- `tools/body-probe.mjs` drives the removed `#inplace` and drop bodies; it no longer applies to this viewer.
- A controller (pixel-game-4#64, `public/viewer/gamepad.js`, the standard layout an Xbox pad reports): left stick the
  hose's aim and pressure (kept on letting go), right stick the cursor, RT/LT hold to pour/erase, RB/LB brush size,
  d-pad the materials (up and down a row of four), Y held the wheel (right stick picks, A the next tool's ring, let go
  to choose), A next tool, B erase on and off, X pause, Start the quality list, Back restart after the dialog. Dead
  zones 0.15, triggers at 0.3. The mapping is in the info panel. `tools/pad-check.mjs [url]` stubs the pad and checks
  each control from `jpDebug.pad()`, on both paths.

### Try
- Press 1-0 and shift+1-7; Q B E; WASD under the hose; G asks, then steps the quality (low, high, ultra); I opens the readings.
- Plug in an Xbox controller and press any button: the info panel says it is connected and lists the buttons.
- Resize the window: no scrollbars, the play area keeps the space left, centred on a wide screen.
- On a phone, or devtools at 390x844 and 844x390: canvas on top or beside, touch to pour.

## grain-slip

Tickets pixel-game-4#55 (grains through grains), #58 (GPU heaps not settling), the overturn half of #6, ADR 0075.

### State
- Merged to master (c922f98, 3 Nov), web build f94e5c9; viewer-check and backdrop-check pass.
- Slip needs a liquid in the cell, on the GPU (`mix.wgsl`) and the CPU (`grid.rs`): a packing of grains no longer
  sorts by density, so gravel stays on soil; soil on snow sinks half as far, still WRONG (the creep below). `granular/gravel-*-on-soil` pass on both paths.
- A turf-over-soil heap from the hose: mean speed under 1 cm/s within 3 s of the pour (1.42 -> 0.23 px/s), its soil
  0.88 to 0.94 asleep from 12 s, and in the browser its core stops changing from 13.5 s (master: 6 to 9 % of it every
  half second to 20 s). It stands steeper, soil under a turf cover.
- Rough: gravel heaps still creep, 0.2 to 0.4 px/s, and stand at 24 to 27 degrees (#6, master alike); the heap is
  only fully still about 6 s after the pour.

### Try
- Pour soil a few seconds, then turf over it: the heap stops and the turf stays on top.
- Pour gravel on soil: it heaps on top instead of filtering down. Soil on snow still sinks in slowly.

## pool-fire

Ticket pixel-game-4#61, ADR 0080. Worktree `~/Projects/pixel-game-4-poolfire`, from master 4f05e18. Not merged.

### State
- Cause, from per-tick series against `expansion_per_k = 0`: with expansion the flame-heated oil skin floats and
  spreads over the pool, cold oil comes up under the flame and no spot stays past 250 C, so the air path's boiling
  (its only fuel supply) stops by 4.5 s and the flame is out by 7.5 s. Steam: the warm water floats, keeps the air
  over it at 40-60 C and humid, and the view drew all steam below 100 C as fog.
- Fix (`heat.wgsl`): with no fire pixels, a fuel face under air that burned last tick (its cell or the two above)
  burns at the pool fire's 0.039 kg/m2 s, as under fire pixels; boiled units count towards it (`max`, not a sum).
  Fog (`airview.wgsl`, `air_look.rs`): only steam past the Magnus saturation density is drawn.
- Cases: `air/pool-fire-keeps-burning` (air path, expansion on, still lit at 12 s), `heat-fire/deep-pool-holds-its-burn`
  (fire pixels, expansion on, 5.3e-4 kg/s over 25 s), `heat-fire/steam-clears` (fog gone within 6.5 s of letting
  go, steam still in the air). `air/pool-fire` stays pinned at expansion 0.
- Viewer (3 Nov, /b/pool-fire/, WebGPU): an oil pool 408 px across, lit 0.5 s at its middle, covered by fire in
  about 3 s and burning steadily to 26 s: bright flame pixels 2000-2950 on the canvas against 590 before lighting.
- Against master 4f05e18 (GPU): heat, air, heat-fire and nitrogen cases unchanged or better; look/steam never
  settles on master (fog at 12 s) and settles at 5.65 s here (band 5); look/fire-spread's flame min now passes
  (0 -> 0.04); look/fire-pool is WRONG on both, flame min 0 still, and its flame height mean 4..12 s rises to 0.51 m
  against a 0.12-0.45 band now that it keeps burning. flats/lava-look-columns WRONG is the same on master.
- Rough: the air path's flame does not spread (no flame propagation in the air), so it burns 6-18 cm of the pool;
  look/steam is still WRONG at 5.65 s against Robin's 5 s; LN2 fog is not covered (nitrogen in the steam slot needs
  a temperature rule and its own slot).

### Try
- Pour oil, heat tool, `fire`, drag over the surface: the pool keeps burning (unchanged on the default path).
- Pour water, heat tool, warm one spot for a few seconds, let go: the fog clears within about 6 s.

## heat-fire

Tickets pixel-game-4#53 (overlays) and #54 (heat that matters, fire and smoke), ADR 0074.

### State
- Merged to master (41ad4fd, 3 Nov), web build be07df9 after a WGSL fix: Chrome rejected `i * K ^ s` that naga
  took, so the viewer had fallen back to the CPU; `wgsl_precedence.rs` now gates it. In the browser on WebGPU an oil
  pool lit with the fire tool burns across in seconds and both overlays tint it.
- Overlays: `set_overlay(kind)` (0 none, 1 temperature, 2 pressure) on the GPU and CPU viewers; tints drawn matter
  only, so `clear_air` keeps the backdrop. Pressure is the projection's, navy at the surface to pale yellow at 30 kPa.
- Thermal expansion: warm liquid's density drops by `expansion_per_k` (water 4.5e-4); water warmed at the floor
  turns over, its heat centroid 0.057 -> 0.50 m in 20 s (0.057 without).
- Fire and smoke pixels: `light(x, y, width_px)` lights fire; fire flickers up for under a second, heats what it
  covers (30 kW/m2) and burns fuel it sits over at a pool fire's 0.039 kg/m2 s, 3 in 10 become smoke that rises,
  drifts and fades over 2.5 to 5 s. A lit oil pool spreads its flame across in 1.2 s and keeps burning (about 3700
  fire px, 5.27e-4 kg/s against 5.3e-4 expected). Air-combustion cases pin `heat.fire_px_kg = 0`.
- Rough: lava under water does not steam (film-boiling contact, 3.8 K in 15 s); wood terrain cannot burn; the flame
  reads as sparkling dots, not tongues; smoke stays a low band.

### Try
- Pour oil, then heat tool, `fire`, and drag over its surface: the flame spreads across the pool, smoke rises off it.
- Press `o` to step the overlay: temperature, then pressure (brighter with depth), then off.
- Warm the floor under water: the warm water rises and spreads under the surface.

## layered-black

Ticket pixel-game-4#49, ADR 0073 amendment: fewer background pixels inside matter while things move.

### State
- `cargo run --release -p jp-harness --features gpu --example layered -- run <label>` pours six layers (sand, water,
  gravel, sand into water, oil, a stream onto the heap) and judges every tick; `-- compare master <label>` prints the
  table and writes `target/layered/master-<label>.png` (crops: master, branch, then each with background inside
  matter in magenta and lone liquid on grains in green).
- Background inside matter, mean a frame: motion 404 -> 178 px (r1), rest 282 -> 150. Sand in motion 1.70 -> 0.57 %,
  at rest 0.70 -> 0.29 %. Lone liquid on sand: the real ones are the sim's drops (about 5 a frame while pouring);
  the picture's are 3.8 -> 0.7 in motion, 5.9 -> 1.2 at rest.
- The fill counts the sealed liquid as matter and takes the nearest grain or liquid look; seam 3; moving and resting
  grains fill between when enclosed (FLY); CPU renderer the same, parity tests green. `view` 0.22 to 0.25 ms.
- Rough: falling streams' tears (#47); a few-pixel band of background between floating oil and the water under it;
  the CPU optics path still carries by the threshold.

### Try
- Pour sand, then water on it, then sand into the water: the wet bed has no black dashes.
- Pour a stream onto a heap: no black seam where it lands.

## contiguous-matter

Ticket pixel-game-4#46, ADR 0073: no background between grains in a bed, no pinholes in the liquid's body.

### State
- Grains tag their own pixel; an empty pixel takes the nearest grain's colour when each of left, right, down, up
  meets a grain or terrain within 4 px (two grains at least), or when it sits in a seam with grain above or below,
  never between a moving grain (> 0.5 m/s) and a resting one. A `seal` kernel after `boxsum` makes an enclosed empty
  pixel liquid by the same rule when what it meets includes the liquid. CPU renderer ported the same
  (`crates/render/src/contiguous.rs`); the GPU-CPU picture tests hold.
- Background inside a material's region (`--example contiguity`, r = 1): settled sand bed 27.4 -> 0.7 %, sand under
  water 32.8 -> 0.8 %, two heaps 29.2 -> 1.0 %, falling sand 27.1 -> 5.4 %; falling water 6.1 -> 3.8 %, pool
  0.9 -> 0.7 %. What is left in a stream is the sim's own tears (#47).
- `flats/pour-stream-look` reads WRONG (over_px 17, master 5): the 3D look bridges a one-column crack in the gravel
  heap. Accepted, in ADR 0073.
- `view` 0.21 to 0.24 ms across the budget's workloads (master 0.19 to 0.22), inside its 0.25.

### Try
- Pour sand into the empty sandbox, then into water: the heap reads as one surface of grains, no black specks.
- Pour water on a sand heap: the pool's edge against the sand has no black seam.

## reactions

Current work: materials that change form and react: heat, ice, fire, smoke, steam, salt. Not merged to master yet.

### State
- Everything on master, plus: the heat tool and temperature view, ice and freezing, the hose (A D aim, W S pressure),
  nozzle size and pressure remembered per material, a 64 px nozzle cap, a round eraser, the 0.75 cm pixel option,
  saved settings and hotkeys, `rec` for recording a problem, and a badge beside the pointer showing the tool and
  material.
- The heat tool ramps: 15 % of its rate at the press, all of it after 4 s held. Its badge spins orange clockwise to
  warm, blue anticlockwise to cool, faster as the power rises.
- Fire, smoke and steam (ADR 0052) run on a coarse grid of air over the matter. Hot oil gives off vapour that burns;
  water boils to steam at 100 C. Smoke and fog are drawn through the box's real depth, one pixel, so about a
  quarter as heavy as before.
- The flame now radiates through its soot (ADR 0054), not as a black body: oil burns at a real pool fire's rate,
  about a quarter of before, the flame tops out near 1300 C instead of 2000, and the plume is much smaller.
- Salt (ADR 0053) dissolves into water, and salty water sinks under fresh. Salty water is not tinted yet, so you can
  only see the grains shrink.
- Known wrong: tar stands too stiff (towers rather than slumping), sand doesn't press into tar, and the lava crust case
  is still outside its band.

### Try
- **Fire:** start "oil on water", H for heat, warm, and hold it on the oil surface for 3 to 5 s. Expect it to keep
  burning after you let go, a lower flame than before, grey smoke above as the soot cools, the oil going down
  slowly. Does it read as fire, and is the amount of smoke closer?
- **Steam:** start "pool", warm held on the surface. Expect a clear column while the steam is hot, white fog at its
  cooler edges, and the air back to normal within a few seconds of letting go.
- **Salt:** start "pool", pour salt on top. Grains sink and shrink; a pixel lasts about 45 s in fresh water, longer
  in a heap. A thick bed on the floor dissolves only from its top.
- **Boil it dry:** start "puddle", pour a little salt in, then warm the spot for a while. When the water is gone, a
  salt grain should be left behind.
- **Ice:** start "pool", cool dragged along the surface. A crust forms and floats; warm melts it back.
- **Lava into water:** pour lava into a pool. It should crust over, and steam where hot meets the surface. Tell me
  what it actually does.
- **Cursor:** switch between hose, draw, erase and heat. The badge at the pointer should show each, in the picked
  material's colour. Hold heat on one spot: the spin and the effect should both build over about 4 s.
- **Demos** (ADR 0056), at https://pixel-game-4.projects.localhost/cases/ under `demo/`: lava in a pool and ice in
  a warm tub, each with its theory bands. Both are WRONG for now: no skin on the lava, no boiling under water,
  and no thermal buoyancy.
- **Boiling** (ADR 0057): heat water under the surface with the heat tool, or drop lava in a pool. Liquid water
  should never pass 100 C; heat held as vapour rises through it to the surface and leaves as steam there.
- If anything looks wrong, press `rec`, repeat it, then say what's wrong. I pick recordings up from there.

## foundation

The structure under the game (review of 2026-10-26): the gate, the shells off the harness, the game rules in their
own crate on a lockstep clock. Off master 596b2e5, not merged. Behaviour is meant not to change.

### State
- The gate (#27): `tools/gate.sh [--quick]` runs rustfmt on the engine crates, clippy with warnings denied (native
  and wasm32) and the workspace tests. Green: 112 passed.
- jp-scene (#15, ADR 0068): scenes, starts, twin, flats, the GPU look and body coupling moved out of jp-harness; the
  shells no longer depend on the harness, and `layers.rs` says so.
- jp-play (#14, #19, #20, ADR 0068): rounds, fragments and grenades in one owner behind a `Matter` trait, the shell's
  `strike.rs` only glue, the guns in `data/guns.toml`, every inline number named with its unit, one seeded stream of
  draws for everything judged. Seven native law tests, `cargo test -p jp-play`.
- The lockstep clock (#17): one game step is one engine tick. The page pays real time in whole steps, at most four a
  frame, carries the rest, drops and counts what is past the cap (`demo.dropped()`), and draws the figure between its
  last two steps. Measured: 59.6 ticks/s at 120 fps, 59.4 at 24 fps, four a frame at 5 fps with 0.65 s a second
  dropped.
- game-check: every verdict as master's (WRONG walk fire-recoil cover blast-ground settle pool). Numbers move a
  little where the draws differ; guard peak 4.75 m/s at most.

### Try
- https://pixel-game-4.projects.localhost/b/foundation/demo/ : it should play exactly as master's demo. Hold the
  rifle (10 a second), the shotgun's spread, a grenade into the ground. Walking at a steady pace while the page is
  slow (another heavy tab) should no longer slow the game down until under about 15 fps.
- The sandbox at /b/foundation/ should look exactly as master's.

## character

The figure (pixel-game-4#11, ADR 0065, ADR 0069), plan `docs/plans/character-build.md` steps 1 to 3: a new crate,
`jp-character`, not wired into the demo yet, so this branch's viewer is master's. Not merged.

### State
- Step 1: `data/character.toml` (16 segments, 75.02 kg, joints, tone, controller, sole traction with sources) and
  the skeleton: forward kinematics, limits, mirroring. Standing COM 0.998 m, crown 1.750 m.
- Step 2: two-bone IK (worst miss 4 um over 10 000 targets), DLS spine solve (99 % within 1 cm in 8 steps), quintic
  inertialization (no jump in value or velocity), the silhouette's raster (58 px tall at 3 cm, rim and one eye pixel).
- Step 3: the controller on the pixel grid through jp-play's `Matter`: 3 px step walked, 4 refused; rock held and
  climbed at 45 degrees, slid off at 50; jump apex 0.452 m, 0.314 with a 15 kg pack; coyote 0.1 s and buffer 0.12 s
  to the tick; 3.48 m/s at 0.3 s on turf; 6.24 m slide on ice from 3.5 m/s; 10 000 random ticks never in a solid
  pixel. `cargo test -p jp-character`: 24 tests.
- Next: plan step 4 onward (the ragdoll on rapier2d multibodies, tone, stumble and fall), then the animation layer and
  wiring into the demo (step 11).

### Try
- Nothing to see in the viewer yet. `cargo test -p jp-character -- --nocapture` prints every number.
- Robin's call: drive_n 900 N meets the plan's 0.3 s to 3.5 m/s but is above a sprinter's 525 to 750 N (0.4 s).

## master

The 2D engine (ADR 0062, 2026-10-25): hinterland's code with one flat by default. `?flats=3` opens the hinterland.

### State
- Everything up to 10 October: the GPU materials, bodies, heat, ice, fire, smoke, steam, salt, the hose, sleep on the
  GPU, the frame stepper.
- The 3D code is all there and off at one flat; its cases still run.

- The blast demo on the engine (ADR 0064, 20df13e): rounds marched through the matter, packed ground that breaks
  into grains, plaster over concrete over steel, the kick. Revised: ground breaks by grid cell and about four times
  harder, rounds bury themselves, chips fly in the engine, water splashes and wakes at most 2.5 m/s (no blow-up).
- The game harness (pixel-game-4#9, reworked in #38, `docs/review/2026-10-26-harness.md`): `node tools/game-check.mjs
  [scenario ...] [--seeds n] [--audit]` drives the demo under `?fixed&seed=n` through ten scenarios (walk, jump,
  slope-step, fire-recoil, cover, blast-wall, blast-ground, settle, pool, mass), records every tick with a film of the
  pixels that change on screen, and judges in what a player sees against `data/game-bands.toml`, the median over
  seeds 1-3 where there is spread; the guard (50 m/s, substeps) is apart and takes the worst seed. Ok: jump,
  slope-step, settle. Known WRONG: walk run-up and no stopping slide (#11), no recoil (#12), 7 of 10 rounds through 45 cm
  of sand and no splash (#36), a grenade throws nothing and leaves a notch (#32, #35), the pool's surface dents and
  crawls (#40). Guard ok on every seed since the settle-debris merge.
- Merged settle-debris (78cd091): the pressure anchor on every face to a solid cell (ADR 0060 revision), so crater
  pockets walled in by terrain no longer have a singular solve. Blow-ups gone: mass 105.6 -> 0.87 m/s, blast-wall
  seed 3 232 -> 1.56 m/s (#31, #39). Left of #10: sparse turf and salt creep down the bunker's foot at 3-6 px/s and
  never sleep (bug 1's friction slip, `docs/learnings/grains.md`).

### Try
- https://pixel-game-4.projects.localhost/harness/ : the verdict, each scenario's measures with their bands, the seed
  range, plots, crater mask and a filmstrip; after `--audit`, a table per scenario of screen against film with links
  to the change maps. Run `node tools/game-check.mjs` first (a few minutes); the page reads its last run.
- https://pixel-game-4.projects.localhost/demo/ : 1-4 or the wheel picks rifle, shotgun, grenade, plasma. Shoot the
  bunker's plaster off down to the concrete and the steel (which sparks), the sod into soil and sand, and drop a
  grenade in the pool. Hold the rifle on the water: small splashes and a wake, no explosion; on the ground, small
  holes rather than trenches.
- The plain sandbox: pours on a resting world should wake only where they land (sleep), and the frame stepper (space,
  `.` `,` F D) on a still scene.

## backdrop

The demo's parallax backdrop (pixel-game-4#13): a grey, quiet scene of monoliths in fog behind the world. Off master
f6909e2, not merged.

### State
- The engine can draw air as see-through: `clear_air(true)` on the WebGPU view puts the canvas in premultiplied alpha
  and writes alpha 0 where the frame shows only the background, partial alpha through smoke and steam, opaque
  wherever there is matter. Off by default: the sandbox viewer never turns it on and draws exactly as before.
- `public/demo/backdrop.js` paints a 2D canvas under the WebGPU one: a dark overhead fading to a pale horizon band
  with a glow, three ranks of monoliths (far pale needles, leaning and broken slabs in the middle, hard dark
  silhouettes near the edges with a rim of light), two fog veils drifting slowly between them, and dark earth below
  the ground line, so craters and the bunker's inside show earth rather than sky. Parallax from 0.02 (sky) to 0.45
  (near ranks) of the camera's motion. Dithered with grain, built once, recomposed only when the camera moves or the
  fog drifts (10 Hz). Still under `?fixed`.
- Checks: `node tools/demo-check.mjs` reads the canvas back and needs air clear, ground and liquid opaque (100 % each
  at stand and rest). `node tools/game-check.mjs` verdicts identical to master's. The harness film reads engine data
  and is unchanged; `--audit`'s screenshots see the backdrop slide while the camera pans (walk: about 100 px a frame
  against 8), nothing when it is still.

### Try
- https://pixel-game-4.projects.localhost/b/backdrop/demo/ : walk with A D and watch the ranks slide at their own
  depths; blow a crater with the grenade (3) and see earth behind it; plasma (4) into the pool for steam over the fog.
  Judge the tone: is it Limbo enough, too dark or too busy, and are the monoliths the right size against the figure?
- The sandbox at /b/backdrop/ should look exactly as master's.

## viewer-backdrop

The sandbox viewer's parallax backdrop (pixel-game-4#50): a deep, dark underground hall behind the matter. Off
master f2dc216, not merged. Only `public/viewer/` and a new check tool; no shader, render, harness or Rust change.

### State
- `public/viewer/backdrop.js` builds five layers once at load (seed 50, play-px resolution so it matches the 2x2
  cells, Bayer-dithered values, alpha in eighths): a void with a haze band and a faint warm light from a far door,
  ghost pillars; far pillars and a battered dam with courses, slots and the lit door; stepped terraces, a viaduct on
  round arches and a stair that climbs to nothing; drifting haze wisps; a near ceiling slab, beams and an edge pillar.
  Slate, cold, darker towards the floor so piles read. Chosen over a teal cistern (fought the water) and warm dust
  (muddied the sand).
- The layers are divs with a data-URL background in a box behind the canvas (not canvases, so the tools'
  `.pane canvas:not(.over)` still finds the engine's). The engine draws air see-through with `clear_air(true)`.
- Parallax: the pointer from the view centre, eased exponentially (0.45 s, no overshoot), 0.5 to 9 play px from far
  to near, snapped to device pixels; transforms set only when they change, rAF stops at rest. Back to rest when the
  pointer leaves the window or it blurs. Slow drift on the haze. Still under prefers-reduced-motion and on a coarse
  pointer.
- Not on: `?backdrop=0`, the CPU path (`?gpu=0`, `?metrics=1`), `?flats` above 1. Then the old plain air, exactly.
- Stepper kept frames get the old air under them (the cover would otherwise show live matter through clear air);
  rec stills draw the backdrop under the canvas. Recording and replay unchanged (`clear_air` is not a logged op).
- `node tools/backdrop-check.mjs [base]`: canvas read-back on and off (air clear, matter identical and opaque), rec
  still opaque, CPU path off, reduced motion still, a scripted parallax series to `target/backdrop/parallax.csv`
  (steps, overshoot, rest), frame intervals at 1920x1080 during pours on and off, stills in `target/backdrop/`.
  Last run: air clear 100 %, matter 100 % same; near layer max 1 px a frame, 0 overshoots, rest 0.0003; frames mean
  8.33 ms on and off (p99 9.2 / 9.3).

### Try
- https://pixel-game-4-backdrop.projects.localhost/ (Caddy's wildcard serves this worktree's public/). Move the mouse
  slowly across the view and out of the window; pour sand, water and lava and see whether they read better or worse.
- https://pixel-game-4-backdrop.projects.localhost/?backdrop=0 : the old plain look.

## settle-creep

Blast debris that kept creeping at the bunker's foot after the last grenade (#10). Master plus a change to the
grains' friction (ADR 0070).

### State
- Grains bounded their friction against a wall by the weight above them, as if the wall were a floor, so a thin
  column beside a terrain face held and slipped by turns. Each friction row now takes its limit from the stress at its
  own point, and against a wall from the push on the wall itself.
- Debris sweep (twelve bunker offsets, debris asleep 3 s after the last break): 10 of 12, master 8 of 12. Game
  harness `settle`: settle_s median 3.70 s (master 6.58), still WRONG on one seed. `blast-wall` and `blast-ground` still
  in 0.7 s (master 1.4 to 1.6).
- Still wrong: on a few small heaps a grain at a cell's edge drops a substep and is pushed back, forever. It barely
  moves but reads as moving, so its region stays awake. That is the sleep's test, not friction; ticketed.
- `flats/lava-stream-look` (a parked 3-flat case) reads WRONG here: lava digs a deeper crater in the island's grains.

### Try
- Pour sand and gravel on the floor for a few seconds. Expect a cone at about 32 degrees for sand, 37 for gravel,
  as before.
- Grenade the bunker two or three times, then watch its foot. Loose grains should fly, land and stop within about
  3 s. A grain that keeps jiggling in place is the open sleep case; one that slides is a regression, tell me.

## settle-debris

Blast debris that blew up instead of settling (#10), plus #31 and #39. Master plus one change to the pressure solve.

### State
- A crater in the ground or the bunker's face left one- or two-cell pockets of debris shut in by terrain with no air.
  The pressure solve has no level to hold there, and it ran away: grains beside a pocket jumped from rest to 36 m/s
  in one tick, and about two thirds of the particles were lost. Every face against solid ground now pins the
  pressure slightly (ADR 0060, revised), and the pockets stay put.
- Game harness, guard per seed: `mass` 0.9 to 4.4 m/s (master 105 m/s and aborted), `blast-wall` 1.6 to 4.7 m/s
  (master 232 m/s on seed 3).
- Still wrong: after the grenades a few loose grains slide slowly down the bunker's foot for 2 to 8 s instead of
  stopping, so `settle` reads WRONG. That happens on master too and is not the pressure solve; it's the grains'
  friction against terrain (`docs/learnings/grains.md`).

### Try
- Rifle the bunker's face for a few seconds, then grenade it. Expect chips that fly 1 to 6 m/s and land. No sudden
  spray of fast pixels, and no pixels vanishing.
- Shoot into the ground at your feet until there's a deep hole, then keep shooting down it. The loose soil should
  heap and stop, not burst out.
- Watch the bunker's foot after the last grenade: a few grains sliding for several seconds is the creep that is still
  open. Tell me if anything else keeps moving.

## viscosity-mg

Parked: a multigrid solver for thick liquids (ADR 0048 stage B). Converges, but it shows the approach is wrong for tar.

### State
- Built from its own code, not committed builds. Branched before ice, fire and salt.
- With this solver, tar towers on a rigid stem, and a load laid on it doesn't press in. That is the problem it
  exposed; the fix is a different way of coupling viscosity and pressure, not more of this.

### Try
- Pour tar in a column, then the same on reactions: here it stands taller and stiffer. Pour honey to compare the two
  on something less extreme.
- Pour sand onto a tar slab: it should sink slowly, and here it doesn't.

## hinterland

Layers of stage behind the main one (ADR 0050): a first proof of concept, merged up to reactions.

### State
- Three flats in one GPU grid, drawn one behind another, raised and fogged. Benched: 8.45 ms a tick with the back
  two empty, 9.48 loaded, against 7.45 for one flat.
- The back two are worlds at twice the scale in the same cells, drawn magnified past both edges of the frame. Gravity
  there is halved, so they fall at the right speed for their size (`flatsdrop`: exact). 43k particles in all, 91 fps
  headless.
- Back flats raised a fifth of the frame each, over deeper seas, so they show above a tall front island; a front that
  rises far enough hides them.
- The picture skips what the screen never shows (rows between flats, back pixels off the frame or under the front):
  0.52 to 0.42 ms. The same frame pixel for pixel as drawing everything (`flatsbench 3 island`, 0 differing).
- The 3D look, on by default: the flats drawn as one landscape, mixed in depth between them, lit from behind with cast
  shadows, ripples and glints on the sea, fogged by depth, with a slow camera drift. 82 fps in the viewer against 86
  as cards; the view 1.5 ms against 0.5 (ADR 0050 "Looking 3D"). Pixel parity with the full draw holds in both looks.
- Liquid crosses between neighbouring flats in depth (stage C): a column of each side pairs up, the higher sea drives
  a discharge across the flats' spacing by the shallow-water law, and whole particles trade, mass exact over all
  flats. A 38 cm step in front levels with the flats behind in about 15 s; at rest the seas hold within 3.5 cm and
  nothing stirs. A summit pour still carves its crater, with a little of its lake seeping into the back slopes.
- The fish tank (Robin, 2026-10-09): the eye at half the flat's height. The seas behind rise toward it, seen from
  above as wave tops; under the front's waterline its water is see-through to the seabed of the flats behind,
  tinted deeper the further back. Soil or gravel in front stays opaque and hides what is behind it.
- The landscape between flats (2026-10-09): a pile poured on one flat is a mound on that flat, falling away round it
  at the angle of repose across and in depth, not a ridge drawn through the whole depth. The sea is a level of its own
  and a shore is where the ground rises through it. The seabed under the water is lit by its slope; no bright streaks
  under the water, no gaps in the waterline; cracks in the front's soil read as cracks. View 1.8 ms in depth.
- Each material stands at its own slope (9cbc89d): gravel at 40 degrees, soil 30, lava and tar as undulating mounds,
  water level. Viscous liquids keep to the flat they were poured on. Grains do not cross.
- The front glass (152e66a): the front's waterline drawn as a tank's meniscus, a light top row and a dark band
  fading under it, following the surface column by column.
- Spray in depth (2ec42d1, 7e20e8d): drops over a back flat are a cloud spread across 0.4 flats of depth, in
  perspective, fogged, some glinting; the front's own drops stay crisp. A wave taller than 8 px over its sea is a jet
  and stands only a short way into the depth, so a splash behind is peaks, not a fin through the whole depth.
- Light from the height field (6253de5): heaps lit from the upper left and a little behind, soft cast shadows,
  occlusion at their feet and in valleys; colour stays the material's.
- Viscous liquids cross by a front that travels the flats' spacing at the film's speed (2de126f): honey crosses,
  lava a little while hot, tar never; water as before.
- Look fixes measured by the ADR 0059 harness (flatsprobe `MEASURE=1`): the pale bar in the front's water is gone
  (one colour for the water seen through, foam left out); a sea raised by a pour no longer ends in a wall of water
  past its shore (the level follows a film down the slope); the dark scratches through the soil, gaps where no
  particle fell, are drawn as the soil and no longer flicker (cracks 9 % of the front's matter at rest to 1 %).
  Gaps up to two pixels between the grains of a pile's top no longer show the sky through it, in front or behind
  (gravel on the front: 360 px of sky in the pile to 45, beside grains still falling); the picture in depth 2.0 ms to
  1.6 by skipping pixels already drawn. A wide pour's stream is drawn as falling grains, not as the heap it falls
  on: before, its top stood as the pile's and was carried through the depth as a striped arch over the whole pour
  (75 to 137 rows over the pile, now 7 at most). The same for lava and the other liquids that stand: a lava pour's
  stream no longer stands as a wall 145 rows over the lava at rest, and the picture in depth no longer reads it as a
  waterline (11 to 26 thousand pixels of false water to none). Lava's jet digs a crater in the island to the floor in
  half a second; that is the matter, drawn as it is. Guarded by `jp cases flats/` (`front-gravel-look`, `rest-look`,
  `pour-stream-look`, `lava-stream-look`).
- Grains cross between flats (2026-10-09): where a pile stands over the flat beside it in depth by more than the
  flats' spacing times its repose, the excess rolls across as an avalanche and builds a mound there, stopping at
  repose. The island at rest trades nothing. Gravel heaped against the front's left wall drains slowly into the deep
  sea behind it; a summit pour mostly stays, as the island behind stands as high.
- The hollow measured (2026-10-09): after a dam break in the front, the air left under its surface is the same share
  with crossing on or off while the surge runs (a head takes about 0.6 s to cross the flats' 1.2 m, longer than a
  plunge's hollow lives; a real wave that wide traps air too), and half with crossing on once it has passed.
- Known wrong (2026-10-09): gravel poured on soil sinks through it, on any flat, with or without water
  (`flats/gravel-summit`, `flats/gravel-on-dry-soil`: 22 to 25 px down in 4 s at rest, the soil rising round it). Two
  grains of different density swap places like liquids on the GPU. Lava poured on the middle flat sinks under its sea and soaks under the soil, the in-flat
  viscous solver far too fluid (the look draws it right: lava where it is the bed, soil over it where it soaked); the water it lifts, and water poured on the back flat, stand as tall sheets with hard
  sides (a surge in a 2D flat, extruded through its depth); small meniscus teeth and seen-through water a few rows
  over the front's surface line. The lava pool in the crater under a stream shows vertical bands in its picture.
- Matter at rest sleeps (2026-10-09, ADR 0050 stage B): a region of 8 px still for half a second, on still ground,
  freezes, and its cells drop out of the solver. About three quarters of the island's soil sleeps within a few
  seconds, its water less (15 to 22 %: soil and water churn along the shores, the gravel-sinking fault). A pour, the
  eraser, the brush, a body or a change of form wakes what it reaches, and a moving neighbour wakes the next region,
  so waves still cross a sleeping sea. Pours onto a sleeping island land as they do with sleep off, within a pixel.
- The inspection (2026-10-09): 23 scripted scenarios on the live GPU path at half the canvas (pours of every family,
  erases, placed blocks, rests of 10 and 30 s), filmed each second with per-flat maps and series, and 18 bugs written
  up with their evidence at https://pixel-game-4.projects.localhost/inspect/. The worst: soil carries no load (any
  denser matter sinks through the island, which rides up over it), heaps never rest, lava runs under the island and
  lifts it, lava in water makes no steam, water carves a canyon in the summit.
- Inspection round 2 (2026-10-09): 69 more scenarios on 1, 4 and 5 flats with hoses (sideways, up, down,
  underwater, swept), pushes, big erases and drawn strokes; depth analytics per scenario (levels, beds, energy, speeds,
  mass across the flats, a plan view of the (x, depth) plane) and a per-tick trace of the fastest particles. 27 bugs,
  each marked front 2D or hinterland. New: a jet along a wall runs at up to 77 m/s from a 28.8 m/s hose (bounded,
  substeps 11 of 64, no hang), the hose packs water 35 to a pixel and a fifth spills out when it stops, the eraser
  opens the box's floor (a question), drawn water clumps worse than poured.
- First fixes from round 2 (2026-10-10, 1313b3f): the wall jet (25) is gone, the pour no longer places particles inside the
  ground; and a rarer kick of the whole sea to 90 m/s and more, one hose run in seven (28, found on the way), is gone:
  the pressure solve broke down on awake water sealed in by sleeping cells (ADR 0060). The hose down the wall now
  peaks at 36 to 46 m/s, 6 or 7 substeps. The hose under water (26) no longer packs it: what it pours into full
  cells is a volume source the pressure solve makes room for (ADR 0061), at most 3 or 4 a pixel at p99 against 6 to 8,
  and a gentle hose's water stays when it stops. Still there: a full jet's first impact on the back flat sometimes
  splashes past 60 m/s for a tick (29). The look's under-water measure no longer reads a spray drop falling in the
  sky as the front's waterline (664c5e7).
- Inspection round 3 (2026-10-10): the look frame by frame at 100 ms, cards beside it, for pours, dropped blocks
  (gravel, soil, sand, water), lava and the hose (`docs/inspect/r3-cases.toml`). 9 bugs, 30 to 38. The worst two: any
  matter in the air is drawn as a solid tower down to the surface under it (30, the root of 17), and a pour into a
  flat behind floods the front over its island, 42 px against 16 behind (37). Also: features on one flat extruded
  straight back in depth (31), the waterline climbing wet slopes (32), black and blue boxes in impacts (33), a hollow
  pour stream (36), water trapped inside lava (38).
- First fix from round 3 (2026-10-10, c02668b): matter in the air is drawn as itself (30). A block let go over the sea,
  a pour's first blob and a splash's jets no longer stand on the bed as towers and tents through the depth; the sea
  under them stays as it was until they land. Still there: a few dark lines inside a block the frame it lands, and at
  a lava stream's impact in the sea a dozen thin columns show the sea behind over the front's line for a frame
  (`flats/lava-stream-look` WRONG, 234 px against 100). Before and after strips on the inspect page under bug 30.
- Second batch from round 3 (2026-10-10, two agents, 6a3c4bf, 2efbe07, a9ad49a): a pour into a flat behind floods
  the front less (37, partly): water falling back in the front's basin at about 1 m/s was left out of its level and
  the crossing kept pumping into it; the front now peaks about 0.5 m up, was 0.7, and still ends some 8 cm over the
  sea behind (21, 22). A block of water landing no longer shows lone glass lines down it (a vote over five columns);
  a wide band can still draw as glass for the landing frame. The lava impact's columns were the measure, not the
  look; `flats/lava-stream-look` passes.
- Third batch from round 3 (2026-10-10, two agents, merged at 84c2a68 and after). Crossing: soil shed into a flat
  behind under water now slumps as far as its repose (23); a block of gravel in the air no longer crosses before it
  lands (14); a hose behind the front pours the same metres of water as in front, half the speed it had (20, and its
  impact spikes with it, 29); a hose against a wall delivers 86k of 92k units, was 23k (19, partly: spray over a box's
  top is still lost, your call). Uneven levels (22) and slow depth (21) did not reproduce per basin. Look: jets no
  longer slab (17, confirmed); the light-blue boxes as a block lands mostly gone, the cone's face beside it still near
  black (33); the meniscus at rest about a third as toothy (34). The waterline climbing a wet slope (32, 31) and the
  island's terraces (35) wait on your call (ROBIN-TODO 17, 18, 19).

### Try
- `]` once and hose against the middle flat's left wall: the jet should look like the front's, not twice as fast;
  then drop a gravel block in the air over the sea in front and watch nothing cross until it lands.
- Pour into the middle flat's left sea for three seconds (] once, drop tool) and watch the front's left basin:
  it rises, sloshes and settles near the sea behind, not over its island.
- Draw a block of water in the air over the front's left sea (fill, upper left) and watch it fall in depth view: a
  block in the air with the sky and the far sea under it, not a column to the seabed; the same with gravel, and a
  pour's first blob.
- Hose (water, full pressure) straight down beside the left wall of the front for a few seconds, then into the sea
  at the back: no jet racing down the wall face, no sudden lurch of the whole sea, no "paused: runaway".
- Hose aimed sideways under the left sea for a few seconds, then let go: the sea is pushed and rises, no dense block
  at the nozzle, and no burst over the walls when it stops (unless the box is full to the rim).
- https://pixel-game-4.projects.localhost/inspect/: the bug list, index first, filter by layer (front 2D or
  hinterland), round, severity or area. Each bug has a status and a notes box that save as
  you type; the browser at the bottom steps through any scenario second by second.
- https://pixel-game-4.projects.localhost/b/hinterland/ (three flats by default now, `?flats=1` for the plain sandbox, `?flats=5` for five): an island of soil in a sea, now as one landscape in
  depth. Watch the drift for a few seconds; V switches to the old cards and back. Pour with the drop tool; [ steps the
  tools one flat back, ] one forward (the tab title names the flat). Pour a lot into the front and watch it climb over
  the back seas. `&depth=0` starts as cards.
- Look under the front's waterline: the back flats' seabed runs up toward the eye through the water. Pour onto the
  summit: the crater lake shows the island's soil behind it. V to compare with the cards.
- Pour gravel on the front, then middle, then back (the buttons under the tools, or [ and ]; the depth shows under the
  pointer). Each pile should stand at its own
  depth, a mound at the front, one out on the sea, one behind the island.
- Pour gravel into the front's left sea against the wall for a few seconds: the heap there stands over the deep sea
  behind and feeds a mound into the middle flat (`[` to look at it as the tools' flat, or V for cards).
- Pour into the front's sea for a few seconds and stop: the front stands high, then sloshes into the flats behind and
  levels with them. C switches crossing off and on (the tab title says which); `&cross=0` starts with it off, to
  compare.
- Leave the island alone for ten seconds, then pour onto it, erase a bite out of a slope, or pour into the front's
  sea: what is touched should move as before, with no frozen lumps hanging in the air and no wave stopping dead
  against still water.

## gpu-solver

Old pointer, at the same commit as master. Nothing to try; it can be deleted.

## heat

Old: the first heat on the GPU (ADR 0045), since merged into reactions. Nothing to try; it can be deleted.

## matter-states

Old: save files and the profiler (ADR 0031), long since merged. Nothing to try; it can be deleted.

## blasts

Tickets pixel-game-4#88 (blasting raises the water level, which sinks back over a minute) and #89 (slowdown under
repeated blasts on high). Worktree `~/Projects/pixel-game-4-blasts`, from master 7f0c6a2. Measures only, no
mechanism change, so no ADR.

### State
- #88, the level: not reproduced as a volume gain. Case `blast/level` (data/cases/27-blast.toml, a closed box, five
  water blocks fired down into a pool) keeps the level within about 1% of what the mass says, 3 s after the last
  blast and 20 s later, on both paths. Inspect `x-k1-hose-bursts` at high (`PIXEL_M=0.0075`): water per column
  span drops to 0.59 of rest while blasting (spray and an aerated mound), is back to 1.01 at 12 s and rests at
  1.06 to 1.10 from 14 s to 49 s. So the surface stands high for 3 to 5 s after a burst, then sits about 7% low,
  not high. What Robin saw is most likely the aerated mound and waves plus the fast spray below.
- Losses found on the way: at low quality the hose throws spray up into the band and past the grid's sides, where
  it is removed (count 27183 to 18674 in a second with the hose off): ticketed #95. In `jp budget blasts` at high
  the count falls from 443.7k to about 425k over the rest seconds, untraced. The CPU path loses 0.17% in
  `blast/level` (16 particles between 6 and 7 s), untraced; that expectation reads WRONG on CPU only.
- #89, the slowdown: `jp budget blasts --pixel 0.0075` (the hose at full pressure fired down into the pool at five
  spots, a second each). Dispatches a substep are fixed, about 750; what grows is the substep count, 3.0 at rest,
  5.0 to 7.7 while blasting, so up to 5813 dispatches and 24 to 38 ms GPU a frame (machine busy throughout, so
  not a verdict). The substep rule follows the fastest particle, and `VMAX=1` shows it reaching a median 23.8 and
  max 50.9 m/s a tick from a 14.4 m/s jet. The impact makes energy: the same with pure APIC, into an empty box,
  and with cfl=1 (vmax 3 to 8x the jet). Not traced further; that is the fix for both tickets, and probably the
  "more energy than there should be" Robin felt. No speed cap added: it would hide the fault and let fast
  particles tunnel.

### Try
- Nothing new to look at in the viewer; it plays as master. To see the numbers: `jp case blast/level` (both
  paths), `VMAX=1 jp budget blasts --pixel 0.0075`, and the inspect example with `PIXEL_M=0.0075` on
  `x-k1-hose-bursts`.

## smoothing

Ticket pixel-game-4#157 (everything looks a little jaggy; smoother without losing the pixels), ADR 0091 after ADR
0079. Worktree `~/Projects/pixel-game-4-smooth`, viewer at https://pixel-game-4.projects.localhost/b/smoothing/.
Hand-over: docs/plans/smoothing.md.

### State
- `slopes`: stairs of matter against air followed along their runs (12 px each way) and cut along the line they
  approximate; grain speckle, boundaries between matters, single-pixel lines and straight edges stay crisp.
- `contours` (the default when smooth is on): slopes, and liquid edges against air at the particles' density
  crossing, so a resting pool's top sits where its particles say, not on the pixel row.
- Edge error (`--example aabench`) at low, 5 to 30 degree stairs: EPX 0.13 to 0.20, slopes 0.03 to 0.08; the pool's
  top 0.042 to 0.007; a disc of water 0.244 to 0.127. 45 degrees stays about EPX's. Cost 0.15 to 0.17 ms over EPX on
  the M5 at 1920, 0.24 to 0.28 at 2560.
- Stills (`--example aabench_stills`): ~/Movies/jelly-smooth/, each tier under off, epx, slopes and contours.

### Try
- `?aa=off`, `?aa=epx`, `?aa=slopes`, `?aa=contours` with smooth on: pour sand into a heap and look at its flank,
  then a pool of water with a splash. The flats view is not smoothed.

## new-materials

Tickets pixel-game-4#127 (foam) and #128 (dense liquids). Worktree `~/Projects/pixel-game-4-mats`, viewer at
https://pixel-game-4.projects.localhost/b/new-materials/.

### State

Four materials in `data/materials.toml`, config only, no solver code: foam (granular, 100 kg/m3, phi 45, cohesion
300 Pa), bromine (3103 kg/m3), Clerici solution (4250) and galinstan (6440). A fifth palette row on alt+1 to alt+4
(the digits and shift+digits are used up). Cases `data/cases/28-dense-foam.toml`. Bromine's boiling and fuming are not
modelled (no vapour for it); Clerici's viscosity, specific heat and conductivity are estimates, marked unchecked.

### What to try

Alt+1 foam: hose it onto a pool of water and onto the floor. Alt+2, 3, 4: pour each into water and into mercury and
watch them sort by density.

## flour

Dry corn starch (#163), based on new-materials. Fine warm ivory powder, Alt+5. Measured subpixel grain size and
solid density feed GPU settling; cohesive heap and flour-in-water checks in 29-flour.toml. Current measurement and
limitations: docs/plans/flour.md. Review the pile at rest, its warm matte colour beside snow/salt, and water behaviour.

## melting

Ticket pixel-game-4#135. Worktree `~/Projects/pixel-game-4-melt`, viewer at
https://pixel-game-4.projects.localhost/b/melting/.

### State

The warm tool and temperature view reach 3000 C (`tool_max_c` was 1200). Sand melts at 1700 C into molten glass
(latent 148 kJ/kg, a very viscous glowing liquid), which freezes to glass (pale green-grey cohesive grains, 2500
kg/m3). `phase.rs` lets several solids melt into one liquid. Palette alt+6 molten glass, alt+7 glass (alt+5 is flour since the integrate merge). Case
`phase/sand-melts-to-glass` logs counts, mass and temperature per phase. Fudges: viscosity far below real fused silica,
one 1700 C point both ways, glass drawn opaque. Mass is kept (#149): melting retires particles by a running balance, so a melted heap shrinks; freezing into a less dense form (water to ice) still keeps the count and loses the ratio. Snow now melts to water at 0 C (#150), 1 kg of snow a kg of water at 30 % of the volume; a partly melted snow does not refreeze as ice (not built: needs a was-on-the-plateau test and a second target and ratio on the pair). Sources in
`data/materials.toml` are from memory, unchecked. Salt, steel and concrete left alone (see the ticket).

### What to try

Alt+6 is molten glass; pour sand (heap), pick warm, hold it on the heap and watch it glow, melt and spread; release and
it cools to glass.

## steam-detail

Pool sources scale by depth with explicit off-slice fuel/heat ledgers (76fa3e9). cp(T), symmetric feedback and
consistent face pressure transport follow. Small-pool height0.561m, spread/width/guard failures remain
visible (#167,#168,#156). [Recorded air-fire gallery](viewer/fire-depth/) has the pool and spread strips; these
cases use air combustion, while the sandbox's default still uses pixel flames. Try the four heat-tool intensities
(including max) on the viewer; see docs/plans/fire-depth.md before claiming the depth work finished.

## backdrops

#177: hall, mountain and forest choices in the top bar and Start settings. Mountain implemented: turbulent grey sky,
snowy ridges, five floating monoliths and noise-driven flurries. Forest has layered trees, canopy, warm shafts and falling leaves. URL choice is temporary; reduced motion
stops weather. Try https://pixel-game-4.projects.localhost/b/backdrops/?backdrop=mountain . Plan: docs/plans/backdrops.md.

## darcy

#182 remains WRONG; measurement branch, not a drainage fix. Retains pore-liquid PIC from 906e054 and adds a native
crater-floor phase/stress probe. Vector slip and physical-grain experiments were measured and reverted: neither
stops the pile draining or lava exchanging places with sand. Water-pile-4 still loses 1706/1920 water particles;
lava-pour-4 crosses all 40 bed pixels. Mass exact. Pore storage and separate pore pressure need #160; wetting is
written up only. Details and reproduction: docs/plans/pockets.md, final continuation.

Try https://pixel-game-4.projects.localhost/b/darcy/ : water onto a sand pile over a small hole, lava under a heap.

## wetting

#160 stages 1 and 2 (pore water held in grains, Green-Ampt under a pond, drainage), #194 (grains in water fill at
once, mass exact) and #153 (a water bar for sand and soil). Green-Ampt now stops once the front is slower than a pixel
in two seconds (Robin's rule). Sand poured into a tank of water: mean S 0.984, 96.7% of grains at S >= 0.95, 2 s after
the pour (browser read-out); `sandsink` 0.95 1.72 s after, mass exact. Plan: docs/plans/wetting.md.

Merged with train at 0d00e29c (64bb4e4). The pore pass now hands out each cell's budgets in a fixed order, so one
start gives one world (ADR 0109, 1be7072; train's two-run `gpu_sleep` caught the first-come claims). Snow's pore row
is recomputed at 210 kg/m3. Gate green: 301 passed, 0 failed. Viewer 4ef3360 published. Contains darcy; #182 is still
WRONG, with pore storage the blocker. Open: #279 (loam has no compaction keys), #280 (basalt on slot 30 at
`?scale=100`). Details in the plan's merge section.

Merged with train again at 497acbae (shapes, 91ec539; viewer 4b3ec27): a poured or shaped grain gets both its pore
water (tally word 3) and the spawn temperature (word 7); the temperature and water bars sit side by side. Gate green,
330 passed, 0 failed. viewer, pad, tank, mount, artillery and ?gpu=0 clean. shapes-drive fails only its svg step: water
soaking into the earlier sand circle drops the count 59 in 1.1 s with nothing placed, so `after - before` misses.

Try https://pixel-game-4.projects.localhost/b/wetting/ : hose water into a hollow, then sand into it; with sand or soil
picked, the water bar under the palette (dry, damp, wet, saturated) sets how wet the poured grains start.

## twinpeaks

Ticket pixel-game-4#204: Twin Peaks mode, `?twinpeaks`. Worktree `~/Projects/pixel-game-4-twinpeaks`, from master,
master 24a45bf (the lodge backdrop) merged in. Not merged. ADR 0099; plan and hand-over in docs/plans/twinpeaks.md.

Merged with train at 0d00e29c (fabea87e, viewer 37b053ce, 7 Nov): gate green (295 passed, 0 failed, 6 ignored);
viewer, pad (x3), tank, mount (x10, x2.5), artillery, twinpeaks-check and twinpeaks-sea all exit 0 on /b/twinpeaks/.
Train's default world scale is now x2.5 (ADR 0107), so `?twinpeaks` opens at a 3.75 cm pixel: the paddle's 6 px stroke
is 22.5 cm and peaks at 0.57 m/s (0.23 at `&scale=1`, as designed), the sea 2.6 m deep. Whether the mode pins x1 or
the wave maker is retuned for x2.5 waits on a call; nothing changed for it yet.

### State
- `?twinpeaks` (or `=1`): four places on 1 to 4, garmonbozia (the `creamed corn` row), crude, coffee and douglas fir (the `wood` row); nothing
  else on the palette, the right-button menu or Start's scenarios (empty, fir on fir, a pot of coffee, crude on
  coffee, fir on coffee). Settings under their own key, `jp.prefs.twinpeaks`; the lodge backdrop by default.
- Creamed corn: a cream at 1080 kg/m3, 110 Pa s at rest thinning to 2 (US 4990347's power law, Cross fit), carrying
  two-pixel corn kernels at 0.3 (ADR 0086). Coffee: water at 85 C, 973 kg/m3, inviscid, boils to steam at 100 C.
- Cases (data/cases/32-twinpeaks.toml) PASS: corn slump 42.1 px at 10 s (Huppert 30.6 at rest, 68.3 sheared, 43 at
  the current's 1 /s); coffee 85.00 to 84.994 C in 4 s; crude floats on coffee (level by 11 s); corn and coffee pours keep their
  particles, kernels whole (torn at most 0.001), corn at rest 3 s after the pour where coffee sloshes as water.
- The fir does not burn: solids carry no heat on master (F8). Crude on fir burns as a fuel fire.
- The name card (#212): a pick by key, click or the right-button menu shows the name in a heavy serif at the bottom
  left of the play area, held 1.2 s and faded over 1.5 s; a new pick starts it over; reduced motion shows it and
  drops it at 1.95 s without the fade. Only in ?twinpeaks; `public/viewer/namecard.js`.
- The lodge (#213) is isometric here: a 2:1 parallel view of a rounded back corner of curtains, the chevrons
  along both walls, cone uplighters, club chairs with wood-banded arms, Cooper by the Saturn lamp, MIKE seated in
  tweed with the pinned sleeve, the arm tree, the statue, as in The Return's Part 2 (docs/plans/lodge.md).

### What to try
- https://pixel-game-4.projects.localhost/b/twinpeaks/?twinpeaks 1 and hold over the floor: pale cream with deeper
  yellow kernels, slow to spread; 3 pours coffee, dark where deep, thin and runny; 2 crude, dark and slow, comes
  up through it and floats.
- Start, scenario, fir on coffee: the plank floats. Crude on fir, then the heat tool on fire: the crude burns.
- The plain https://pixel-game-4.projects.localhost/b/twinpeaks/ is the normal game, its palette and settings as
  they were.

### Resume
- Fir that chars and burns waits on solid heat (F8, F05).
## objects

Native checkpoint for ADR 0096/#184, not ready to merge. Exact mask edits/splits and legacy save tests are in
4739e60. Flying munitions now have masks, pose/spin, contact fuzes and calm ownership transfer; the viewer reads
versioned object snapshots. GPU thermal exchange and actual mask rendering await runtime checks. No current
viewer is published for this checkpoint. GPU verification is waiting on other agents' intentional wrappers;
Robin asked to keep waiting (#201 answered). Fuel and fragment matter now have exact integer accounts.
Resume from docs/plans/objects.md. RPG forces, mounts, tank, sprayer and damage remain queued.

## solid

#230, ADR 0103 (a game choice): slow, loaded, supported grains inside their yield are held (the jam), so a poured
ice tower stands instead of creeping and slumping like foam. 32 px ice tower: creep 16.5/0.35/1.97 px/s (top, middle,
flank) to 0.05/0.01/0.01, slump 68% to 0.7%, 85% asleep against 17%. Sand and gravel unchanged, free fall within
0.2% of g. Merged with master at 0543751 (compaction) and dc98c16: snow with both slumps 15% against 29% with compaction alone. Grains with liquid in or beside them, or still compacting, are not held. Three cases WRONG here pass on master, each a knife edge on master's physics too (numbers in the plan). Settings `jam_*` in `[matter]`; 0 rate
switches it off. Try https://pixel-game-4.projects.localhost/b/solid/ . Plan: docs/plans/solid.md.

## cpu-loop

#273 and #274, ADR 0111: a controller seam (`Intent` per controllable per tick; `Player` for keys and pad, `Cpu` that
targets the nearest other team and searches elevation and charge with the engine's own `aim_preview`, with an
adjustable error) and a turn-based mode beside real time (aim with a limit, fire, settle on body and matter calm with a
cap, next), health from the parts' mass so a match ends. Any host can be seated; `duel` is the tankfield without the
turret and the sand pit. cpu-loop-check at 0.4 m error: 29 turns alternating, settles 0.5-2.2 s (none capped), landing
median 1.59 m, 12 of 29 struck, tank 1 wins at 86 s page time. At 0.3 m a hit throws a 1 px piece to 400 m/s and the
runaway guard pauses (#295). Headless `cpu_match` test: CPU v CPU to a winner. Try
https://pixel-game-4.projects.localhost/b/cpu-loop/?start=duel&play=turns&cpu=2 . Plan: docs/plans/cpu-loop.md.

Merged with train at acaa2a83 (machines 0113, characters 0112, weaponscale 0110, shapes, cohesion, wetting), then one
intent seam for every kind at c623d223 (ADR 0111): `control::Intent`, filled by Player and Cpu, turned on the page into
each kind's own actuator (`drive`, a machine's `command`, a figure's `character_intent`); the panel offers the turret,
the Loader and figures to the CPU. Gate 370 passed, 0 failed, 6 ignored; TANK_HASH/TURRET_HASH unmoved; wasm cmp same.
Checks green: viewer (gpu and gpu=0), pad x3, tank, mount x10 and x2.5, artillery, shapes-drive, machine-check,
cpu-loop-check (duel at x2.5, scaled weapons: 29 landings, median 1.59 m, 12 struck, tank 1 wins), cpu_match. A CPU
Loader drives at the nearest enemy and passes; a CPU figure fires its rifle. Open: a figure's health stays 1 (its mass
is redrawn each tick), so a match against one does not end by knockout.

## cohesion

Damp soil holds a cut and an arch, sticks at a wall, and settles without cohesive creep (#183 stage 1).

- Soil, loose soil and turf debris carry 3 kPa sourced apparent cohesion; moisture and bonded clods remain future work.
- The coupled pressure/friction solve retains the complete stress tensor. The 57.6k heap's moved share at +5/+15 s
  falls from 46.65/27.99% to 0.26/0%, with exact particle counts.
- Try a soil heap, a short sideways hose against a wall, or soil above a narrow gap. Stills and strips:
  ~/Movies/jelly-cohesion/. Hand-over: docs/plans/stability-140.md.
- Packed checkerboard lanes retain 55 sweeps and measure friction 1.98/3.00 ms on a busy machine. Existing air,
  heat and view budget overruns remain; no budget, guard or band has been widened.
- Merged with train at 0ffd8ee4 (7 Nov): train's jam (ADR 0103) and compaction (ADR 0102) kept beside the coupled
  pressure. The dry bound now rounds exactly as train's `law`; gravel-repose and sand-repose read train's 35.19 and
  29.98. Gate 297/0/6; viewer, pad x3, tank, mount x10/x2.5, artillery and game-check (the four known WRONG) pass.
  Open: soil/heap repose 61.78 against [30, 60] and asleep 0.973 (58.53 and all asleep before the merge), and
  snow/column top 31.38 against [25.4, 28.4] (train 21.56): compaction does not squish cohesive cells under the
  coupled solve. Plan: docs/plans/stability-140.md, "Merged with train".

## wetstripes

Ticket pixel-game-4#287, branch `wetstripes` from train 50ea97e0. Plan: docs/plans/wetstripes.md, ADR 0109 addendum.

### State
- The pore pass shares each cell's drain and gain evenly over its grains, so a soaked band no longer draws as
  stripes. snowsoak (water): dry grains in the band went from 25.4% to 1.7%, most of what is left at the front, and
  cells with a dry grain beside a wet one went from 216 to 0. Mass exact. pore_7d201c7 parity retired.

### Try
- https://pixel-game-4.projects.localhost/b/wetstripes/ : draw a snow bed, then pour water or orange juice (alt+0) on
  it. The stain should come out even, not speckled. Same with sand under water.

## matedit

The material editor (#229) and the full-window view (#231). Every material's properties are editable in a floating
window beside the materials list, checked against the table's contract and sourced bounds, saved locally, reset per
field, per material or all, and exported or imported as data/materials.toml rows. The view fills the window; the
tools, materials, hints and editor float over it. Try https://pixel-game-4.projects.localhost/b/matedit/ , "edit all"
in the materials window. Plan: docs/plans/matedit.md.

- Merged with train at 7ff1838a (50ea97e0) and 2af2c5e6 (52b8f801, machines and characters), 7 Nov. One constructor,
  `new_sim_with(scene, pixel, play_pixel, table)`, under train's world scale; the editor gained train's keys
  (compaction, pore and wetting tables, target resistance, loosens). The density floor is 0.5 kg/m3 (steam 0.598).
- Gate 363/0/6. viewer, pad x3, tank, mount x10/x2.5, artillery, ?gpu=0 viewer, materials-check and screen-check
  (at ?scale=1) pass. mount-check's turret click moved off the materials window.
- Open: the CPU hose pours nothing over x1 (#293, train's too); the phone top bar overflows at 390 px (#294, train's
  too).

## hdr

Ticket pixel-game-4#195, branch `hdr`. Plan: docs/plans/hdr.md.

### State
- Light past white kept beside the picture (rgb9e5 emission: hot matter, fire, sparks, soot, sun glint on snow and
  ice), a metered auto exposure (0.4 s brightening, 1.2 s darkening) and AgX. Off, the picture is unchanged.
- Lava pour in a dark room: exposure falls as the glow rises and settles 1.1 s after the pour, no oscillation. Cost
  about 0.06 ms a frame.

### Try
- https://pixel-game-4.projects.localhost/b/hdr/ : `Y` or the footer button `hdr`. Pour lava in a dark corner, set
  oil alight, pan from snow into a cave. `?tonemap=aces` for ACES instead of AgX.

- Merged with train at 28726234 (50ea97e0), a7c82d28 (52b8f801, machines and characters) and 7a511266 (9c254e66,
  weaponscale), 7 Nov. Emission sits after train's 7-word segment layout; look::Built carries the hdr ops beside the
  pixels; the backdrop's exposure sits beside zoom. Gate 358/0/6. viewer, pad x3, tank, mount x10/x2.5, artillery,
  ?gpu=0 and ?tonemap=aces viewer pass. hdrstrip unchanged: calibrate AgX 42.1 against 42.3 off (ev +0.013), lava ev
  -0.258 at 9 s, emission max 2.37.

## chipfix

#295, ADR 0118: the duel at cpuerr=0.3 paused at 9.733 s because `meet` took a hit whose normal faced along the
round's path (a chip reached through the turret beside it) as a glance and turned the 62.5 g round back into the
steel; the 1 px chip took 60.7 N s (608 m/s, capped at 400). Such a hit is now square, so the round bores on. A piece
the bore cuts loose under `[hold] body_min_px` and faster than SPENT_M_S flies on as a fragment round with its exact
units, not a 196 m/s body. A free body takes no more than two free masses share (`held`), a lodged round's kept
momentum goes to its pixel, a body is weighed when made. The duel on cpu-loop with this merged runs past 30 s, fastest
body 7.99 m/s. Guard, max_speed, caps and bands untouched. Plan: docs/plans/chipfix.md. Follow-ups #305 (debris
share), #306 (blast on light bodies).

## knockfix

#314, ADR 0118 addendum: since chipfix a pistol round knocked a figure to 10.5-11.5 m/s against knock_max 6. `held`
cut the round as against a free body even on a character's puppet, which is driven; the round (72.12 N s at x2.5)
lost 65.17, flew on at 55.6 m/s and filled the puppet's 7.03 N s room again the next tick. A driven body is no longer
cut (`Matter::body_driven`): the round stops in it, the figure is knocked once. Try:
https://pixel-game-4.projects.localhost/b/knockfix/?start=tankfield&scale=2.5&figure=1 (shoot a figure with the
pistol). Plan: docs/plans/knockfix.md.

## ricochet

#316, ADR 0118 second addendum: at x2.5 a pistol round could ricochet off a figure back into it (off an arm's
underside into the legs) and strike it again the next tick, filling the puppet's room twice: 6.28 m/s against
knock_max 6. A round now carries the driven bodies it has knocked (`Round::knocked`); met again by any path, the world
takes what it loses. Try: https://pixel-game-4.projects.localhost/b/ricochet/?start=tankfield&scale=2.5&figure=1
(shoot a figure with the pistol, aiming low at its chest). Plan: docs/plans/ricochet.md.

## sprayer

#191, ADR 0115: a lava sprayer, from `weaponscale` (merges after it). Hold fire for a narrow lava stream at a set
power and width: [ ] (pad d-pad left/right) set the width 1 to 8 px, - = the power, the readout gives width, kg/s and
N. On the tank it is slot 4; in the weapons tool (X, click to place a turret) it is 0. Flow, speed and width follow
ADR 0110 (flow k^2.5, force k^3, reach the same px). A stream now starts two solver cells clear of the muzzle: from a
pixel out the projection dragged it to 61% of its speed against the body's faces, so it reached about 60% of the
drag-free range (hoses too). tools/sprayer-check.mjs: mass put out within a row of the set flow, reach within 1.5% of
the law, at x1, x2.5 and x10. Try https://pixel-game-4.projects.localhost/b/sprayer/?start=empty&scale=2.5 .
Plan: docs/plans/sprayer.md.

## settle

pixel-game-4#269, #270, branch `settle` from train 497acbae, merged with train at 52b8f801. ADR 0116 (a game choice). Plan: docs/plans/settle.md.

### State
- Settle mode per 8 px sleep region: the full sim for `full_s` (3 s) after the region was last disturbed, then
  velocity damping ramped in over 1 s, then quiet (residual jitter no longer keeps it awake) and asleep through
  ADR 0050's sleep. A new disturbance restarts only the regions it touches. Mass exact; settings in
  `[settle_mode]`, data/settings.toml.
- Steady water: asleep water laps on the draw (0.9 px, 48 px wavelength, 3.2 s); touched, it wakes, runs the full
  sim and comes back to steady.
- The world's settled signal: `Live::settled()` / `settle_since_s()`, the view's `settled()`, `settle_counts()`.
  The game loop is not touched.
- Beach (tools/settle-check.mjs, after the merge): settled 4.5 s after the load and 4.5 s after a grenade, never
  in 16 s with `?settlemode=0`. A second disturbance restarts 17 regions against 86 without the mode. Island test:
  a splash in the sea is settled 4.9 s after and all asleep at 7.9 s; off, 80 to 86 regions awake through 16 s.
  Gate 359/0/7.

### Try
- https://pixel-game-4.projects.localhost/b/settle/?start=beach&settle : the status line ends "full sim / settling /
  settled (n quiet)"; L flips the settle map (red full sim, amber settling or quiet, grey asleep grains, blue
  asleep water). Fire a grenade into the sand, pour water at the pool's far end.
- https://pixel-game-4.projects.localhost/b/settle/?start=beach&settle&settlemode=0 : the reference, as train.

### Resume
- Water over the drowned sand toe stays quiet (awake, damped) for good: seepage arrivals wake its regions. Counted as
  settled, drawn amber. The lap is draw-only, so floating bodies do not bob.

## impulses

#315, ADR 0122: pour.wgsl `leave_count` applied only the first edit rect holding a particle, so two impulses over
the same grains gave them the first one's alone, and an impulse under an earlier kick or stain was lost. Every rect
holding a particle now applies, in the order queued: kicks set, impulses add, the scorch level is the highest, the
sum bounded at IMPULSE_VMAX once. Same bounded loop, same dispatches, no measurable frame cost
(`impulse_bench`). In practice a tank's hull footprint lies over its stations' patches: 1 to 2% of its reaction into
sand was being dropped, up to 9/10 on a tick (`impulse_overlap`, `Live::edit_overlap`); the Loader's never overlap.
Test: crates/harness/tests/gpu_impulses.rs. Try https://pixel-game-4.projects.localhost/b/impulses/?start=sandbed&scale=2.5
(drive the tank along the sand). Plan: docs/plans/impulses.md.
