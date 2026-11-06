# Objects in the world (#184, #186, #189–192)

Design step 1a, 5 November 2026. Decision: ADR 0096. Branch `objects`, worktree
`~/Projects/pixel-game-4-objects`, cut from `eb5b8e1`. This is the restart point.

## Now and order

Resumed 6 November from 87575a6. Merged origin/master 919eed1 before editing; blastperf is present.
The current brief authorizes merging each green playable slice to master, then continuing through 1g.
Do not touch cohesion, spray or wetting. This file is the objects resume point.
Refreshed master aa9413a while waiting on the GPU: palette/lodge and the #208 physical-system audit are included.
The audit's discrete liquid drag/splash/capture gaps (#207) extend 1b. Coulomb friction and air heat exchange
were already added after the audit's bdd91fc snapshot. Do not implement the other owners' body viscosity (#209),
general body heat/ignition (#210) or native debris (#206) here. Keep the shared contact surface open to them.

Foundation verification: five edit tests now cover exact largest-remainder allocation, repeated removal/splitting,
cell/seed mapping, deterministic largest-first/tied order, capacity refusal, stable handles, rigid point motion,
and linear/angular momentum including detached matter. Three save tests cover genuine format-1 legacy layout,
upgrade to format 2, split represented masks beside legacy masks, byte round trip and continued handles.
Foundation committed/pushed as 4739e60 after merge 942a71d. Native mask-flight/contact work follows below.

### 1b native checkpoint, 6 November (not ready to merge)

- `jp-play::object`: represented steel cylinder/ogive masks, forward-biased cell mass, pose/spin, bounded mask
  sweep, Poncelet contact with the silhouette's projected area (no bullet mushrooming multiplier), impulse work
  bounded including rotation, and sole-owner transfer into the shell's existing calm rigid/pressure solver.
- The 230 g mask owns exactly 230,000,000 units. Refused masks and invalid/terminal flight retain an integer
  retirement/burst account. The old `embed_share`, fixed seat and `NADE_ROLL` mechanics are removed.
- Registered `superquick`, `delay`, `timed_contact`, `timed_launch`; delay splits at physical expiry, including
  a calm ownership transition. Contact countdown keeps the game's 1.5 s/three flashes. Finite world exits
  initiate at the boundary (game choice); invalid flight retires. The mask's physical clock also governs grenade
  gravity, replacing the legacy full-visible-gravity arc. Calm contact ends slowdown, explicitly.
- Casing/filler thermal network credits only acknowledged exchange. A new GPU batch uses eight boundary samples
  per object, at most 64 objects, in stable serial order. Actual gathered matter heat is debited through the existing
  integer hand-back inbox; up to 4 KiB comes back asynchronously. Air velocity is sampled for 1c. Pending replies
  own their heat until consumed; replies for a departed object go to a retired-heat account. No spawn-temperature
  stand-in. Adjacent gas exchanges by the existing table's convection coefficient and nonlinear air temperature;
  object radiation is not implemented. Exchange runs after conduction, before hand-back, and reads its actual
  post-conduction temperature so the two mechanisms cannot spend the same heat.
- Viewer reads version-1 `objects()` records and draws the actual flying mask; calm masks are drawn by the GPU.
  Per-tick samples include real velocity, pitch, spin, units, owner, age, contact/fuze clock, filler K and limits.
- Follow-up: `Mask::drained` removes partial-cell matter atomically in deterministic cell order. Motors declare
  integer propellant units; rear cells lose exactly those units and the remaining mask recomputes COM/inertia,
  preserving its frame and rigid point motion. Legacy motor: 4,000,000 units to exhaust, 2,596,000,000 left in the
  round at burnout; the sum is exactly 2,600,000,000 every tick. Real RPG forces/distribution remain 1c.
- Projectile accounting now follows source units through active masks, in-plane fragments, exhausted propellant,
  spent rounds, retirement and the burst's outside-plane outflow. `burst_units` is a cumulative statistic, not
  a second owner. Three seeds conserve every unit through burst, fragment flight, retirement and clear. Unfollowed
  burst casing is still the explicit 3D/outflow account; a coupled casing-debris adapter belongs to 1g.
- Simultaneous contacts in one material share their torque arm, preventing a symmetric face hit from applying the
  full impulse to an arbitrary corner. Charge position is registered in the mask frame; superquick initiates at
  the actual surface contact. The RPG delay uses its nose as the effective charge point (game choice), instead of
  exploding from a COM still outside the face. Burial of the grenade charge centre is tested at 241 m/s, whose
  analytic depth in this soil is sufficient; 76 m/s need not bury a 75 mm projectile's centre.
- Fragment relative KE is now debited from the blast's unresolved air share; the old launcher emitted 5,880 J
  of fragments on top of its full 133,888 J blast budget. Tiny charges cap fragment speed by available energy.
  The fragment-only demo row declares its registered fragment KE as its source. Opposite pairs inherit the round's
  translation and cancel relative momentum. `Blast::fragment_j` closes the account; it is appended to the existing
  length-delimited burst record. An unarmed first touch no longer prevents a later armed touch from starting the fuze.
- Verification: 10 bodies tests (including a resolved circle's rolling/no-energy-gain law), 56 play tests, 3 save
  tests and tick-order pass; 24 character tests pass. New shader parses/validates through naga without a GPU;
  fixed-loop and WGSL precedence checks pass. Native all-target and wasm clippy pass. The old point-seat tests
  are replaced by mask/contact laws. The determinism fixture now witnesses a material strike, rather than requiring
  that its particular boundary burst break a whole pixel; specific fracture tests remain. No case bands changed.
- Native readings (`target/objects-laws.log`): rolling `omega R / v = 0.960120`; coarse grenade rest x = 133.83359
  versus 263.38504 px (2 m/s, 0 rad versus 4 m/s, 0.4 rad). Intact Poncelet depth at 76/241 m/s: packed sand
  0.019304/0.117371 m, packed soil 0.016529/0.111992 m, matching the analytic law within the declared discretisation.
  The unarmed thermal fixture cooks off at 8.833 game s, filler 473.314 K, environment debit 54,127.252 J;
  casing/filler gain plus environmental loss stays within 0.5 J throughout. These are native laws, not GPU timings.
- GPU runtime NOT verified. A sandboxed attempt could not list processes or acquire Metal; it did no simulation.
  The unsandboxed idle check is blocked by other agents' waiting wrappers (spray 43608/50790, spawntemp 50878), whose
  command lines match gpuwait. Robin answered that these waits are intentional: keep waiting, leave them
  untouched (#201 answered/closed). A 900 s idle wait expired without launching a GPU job; another bounded wait
  is running. Follow-up 9f2fbd6 and its single/threaded/WebGPU browser rebuild are complete; GPU runtime verification
  still waits on gpuwait before publication.

### #207/#208 discrete liquid follow-up (native, not runtime verified)

`impact::liquid_exchange` now supplies one drag/loss/crown calculation to both `strike_wet` and mask contacts.
The mask supplies its projected area and actual calibre; it has no sub-grid bullet tumble multiplier. Liquid
contacts use density and viscosity through `liquid_cd`, book loss as `wet_j`, keep the full 2D momentum share,
and give the solver the same viscosity-dependent entry crown as rounds. No grain extrusion or zero-crown stand-in.
The mask remembers its entered-liquid distance until it returns to clear space. Native law: at 76/241 m/s,
after 1 mm in water 75.937744/240.802567 m/s (1.087783/10.939375 J loss); in honey
75.878609/240.707520 m/s (2.120200/16.202423 J). Entry pushes include upward liquid and carry at most the lost energy.
57 play tests passed at 78bb572. The coating follow-up adds five laws (62 play tests total): actual resolved film
depth and a counted 32-pixel depth refusal; wet Stokes `m v / (6 pi mu a²)`; no rebound below St 10; coating removal
releases the captured flight owner into Bodies; exact integer ownership through that release. For the 230 g/40 mm
contact at 76 m/s, honey St = 313.2915; a model restitution of 0.6 gives dry/honey/tar normal rebound
45.6/44.144485/0 m/s. The [Joseph et al. primary abstract](https://www.cambridge.org/core/journals/journal-of-fluid-mechanics/article/abs/particlewall-collisions-in-a-viscous-fluid/AA9C176CEDAC4CB1D40847D2E68C3F65)
confirms the approximately 10 threshold, not a universal interpolation or adhesive bond. Our wet restitution
interpolation and resolved-film shear `k = mu A / h`, pitch damping `k r²`, are labelled model choices. The coating
is re-read each step, never a permanent attachment. The quasi-steady film passes shear reaction to the fixed wall;
its linear/angular impulse and heat loss are recorded as wall/thermal accounts, not another finite-mass body.
The zero-gravity law closes translational/angular KE loss within 1e-6 J and wall momentum within 1e-6 N s.
Very-low-Re exchange now uses the analytic Stokes limit so the old Reynolds floor
does not erase tar's viscosity dependence. No solver cap or case band changed.

Until #209 lands, captured or low-St immersed munitions remain in the discrete evaluator: the current body solve
cannot hold them by viscosity. Water's calm handover still uses ADR 0042. Capture/shear/depth-limit telemetry is
exported and the recorder stops on a depth limit. This follow-up's browser rebuild and all GPU evidence remain
pending. Rounds' legacy hard ricochet policy still needs convergence onto the shared surface evaluator under #208;
the surface API is available to debris without a weapon branch. GPU evidence follows below.

### GPU evidence and the frozen-flight fix (6 Nov, objects agent)

Web build f7128ed: the rebuilt jp_webgpu_bg.wasm was byte-identical to the uncommitted one (3,715,801 to 3,714,176 B).
`aabench_objects_env` passes: lava 617,811.739920 to 616,669.296273 J, object +1,126.769775 J, outside 15.668742 J,
error -0.005130 J (limit 0.1). The 10 degree slope recording (three seeds, low) is clean: 360 rows each, mass units
equal every tick, max 2 substeps, rest in the right-wall corner, burst tick 107.

The 30 degree recording found a bug: seed 2 sat at (141.9, 73.3) from tick 4 to 95 at 20 m/s and -540 rad/s,
never coupled. Natively, 205 of 663 shots (5 to 60 degrees, three seeds) froze the same way. Two causes:
- `contact::first` reports arms at the segment's end pose (angle + turn); step.rs paired them with the start spin.
  Zeroing `v + w x r_end` leaves the contact point's real chord motion turn^2 r / 2 into the face (0.0047 px at
  540 rad/s, measured 0.0034), so every advance was refused while v and w never changed. The arm is now rotated
  back to the segment start: a stopped contact point then lifts off by turn^2 r / 2 toward the centre, as a face
  that cannot pull requires.
- The hard-surface exchange reads `impact::normal`'s smoothed normal. Beside a staircase step it called an 11 degree
  approach onto a cell's top glancing and near-separating, while the sweep's cell test still found the mask
  crossing that face. `contact::crossing` now finds the mask cells a step carries into anchored ground, at their
  current arms, with the cell faces crossed; a refused advance is resolved there with the same `surface_exchange`
  (material restitution, Coulomb friction, coating) and its loss booked as `spent_j` in a Round strike, like the
  hard branch. Not after a Poncelet bore (`Strike::surface` false), which keeps working the face on later
  segments; the 241 m/s delay burial law caught that.
After: 0 of 663 froze. Law `a_spinning_grenade_on_an_anchored_staircase_slope_never_freezes_in_flight` (63 shots
around 30 degrees) fails on the old code and passes. No ceiling, guard, cap or band changed.

### Recordings at 334d99c and the pool-floor loss (6 Nov, objects agent)

Recorder: `node tools/guns-probe.mjs <branch-url> <material|none> launcher <deg> 1 objects <out-dir>`; `HIGH=1` for
high quality, `START='oil on water'` for a starts.js setup, `SEEDS=2` for chosen seeds, `TRACE=1` for each tick's
`GpuView::body_trace` (bodies and ADR 0042 pushes). Stills and strips are in `~/Movies/jelly-objects/<run>/`.
All runs below: 360 rows a seed, source units equal owned units every tick, no sweep/film/capacity limit.

| run | result |
|---|---|
| 1b-slope-low (10 deg, f7128ed) | rest in the right-wall corner, burst t107; peak matter 1.51/1.65/1.90 m/s |
| 1b-slope30-low-fix | no freeze. Seed 1 ricochets (19.7 m/s, -500 rad/s), boundary burst t67; seeds 2/3 hand over t48/t57, burst t95/t70 |
| 1b-slope10-high-fix | contact t16, handover t18-19, burst t107 all seeds; max 2 substeps |
| 1b-slope30-high-fix | contact t4; ricochets 23.8/28.1/30.6 m/s out of the top, boundary bursts t49/72/86 (existing game choice) |
| 1b-oil-water-low (35 deg) | #207 passes, below |
| 1b-oil-water-high (35 deg) | seeds 1/3 pass; seed 2 lost through the floor, below |

Cost (range over the three seeds, shared GPU so noisy): quiet `fly` 0.017-0.030 ms, active `fly` 0.043-0.077 ms
(max 1.9-3.5 ms); low frame mean 8.3-8.4 ms (p95 8.8-9.0), high 9.2-30 ms depending on contention.

#207, oil on water, low (seed-N-006.png shows the oil crater, crown and trail into the water): 74.8 m/s at entry,
60.0 in the oil at t2, about 32.9 at t5 near the interface, 18.4 at t10, 11.3 at t15. Matter speed 3.85 m/s at t5,
peak 8.26/7.14/6.24 m/s (the splash). Calm handover to Bodies at t15 in all seeds; rest on the pool floor at
y 5.5-6.8 (wall 4 px); the floor touch starts the 1.5 s fuze at t25/29/28 and it bursts on the floor at t116/120/119.
High: the same slowing (74.8, 59.6, 31.7, 17.6, 10.9 m/s at t1/2/5/10/15), handover t28-35, seeds 1/3 rest at
y 11.0/13.8 (wall 8 px) and burst on the floor at t127/t122.

**Blocker, not 1b's code: seed 2 high loses the grenade through the pool floor.** Reproduced with `TRACE=1`
(`~/Movies/jelly-objects/1b-oil-water-high-seed2-trace`, row 53): the body rests on the floor at y 11.19, then two late ADR 0042 pushes arrive
(frames 140 and 141, dv_y -0.4 and -0.3 m/s, about six frames late) and `Bodies::kick` moves it by dv x late_s with
`set_translation`, which no ground collider sees: y 11.19 to 3.77 in one tick, inside the 8 px wall. Rapier pushes
it out of the near (bottom) face, its centre goes below y 0 and `Bodies::step` removes it as outflow. The object
then fails `sync`, retires its 230,000,000 units (counted, not lost) and never bursts. `kick` and `Coupling::tick`
(crates/bodies/src/lib.rs, crates/scene/src/bodies.rs) are master's, unchanged by 1b; any small dense body resting
under a deep column can meet it. The fix belongs to the coupling: the late displacement must not carry a body into
anchored ground (sweep it with a shape cast against the fixed colliders, or drop the late translation for a body
in ground contact). Not merged to master until that is decided, since 1b is what puts grenades on pool floors.

### Merges A and B (6 Nov, objects agent)

A: master took bodyvisc (4071859) as 5d0e69c, `--no-ff`, artifacts rebuilt by `tools/build-web.sh`; gate green
196/0/5, viewer-check clean on https://pixel-game-4.projects.localhost/. Pushed; noted on #209 and #219.

B: objects took master as 249edef. Kept both sides: `mod edit` beside bodyvisc's `mod late`
(crates/bodies/src/lib.rs), `mod surface` beside master's `spark_count` import (crates/play/src/impact.rs);
artifacts rebuilt. The pool-floor loss above is gone with #219: `~/Movies/jelly-objects/1b-merged-oil-water-high`
(HIGH, `START='oil on water'`, seeds 1-3, TRACE=1) hands over at t36/35/29 and bursts on the floor at
t128/128/123, y 10.99/10.98/13.69 (wall 8 px); source equals owned units every tick, retired 0, burst
230,000,000 units each. Active `fly` mean 0.12-0.13 ms (p95 0.33-0.36), frame mean 8.3-9.1 ms.
Gate green 225/0/5; build-web reproducible (no artifact diff); branch viewer 249edef; viewer-check clean;
layout-check ok at all five sizes.

**pad-check MISS "launcher: RT fires a grenade" ({"flying":0}); master passes the same check.** First reading: the
cursor on the box floor (y 0) puts the grenade inside the floor wall. Overseer: lift the muzzle clear, leave #174
and pad-check alone. Done in 8095e59 and 95a640d: `contact::clear` and `step.rs` `clear_spawn` move any launched
mask (grenade, launcher, RPG) along its aim, else straight up, to the first half-pixel step whose centre is in the
box and whose whole mask is out of solid ground (cells past the box read as free, so a muzzle aimed down must not
walk out through the bottom). Laws in `crates/play/tests/objects.rs`: fired level from y 0/2/5 over an 8 px rock
floor it starts at y 9.39, never goes below 9.02, skids, tumbles off the rock (spin about -1400 rad/s) and bursts in
the air at tick 94 when the 1.5 s contact fuze runs out, never at an edge; aimed 60 degrees down over 4 px and 8 px
floors it is still flying after 12 ticks; the RPG fired level from y 0 starts at y 8.99. Gate 227/0/5.

**The MISS remains, for a different reason (6 Nov, data from the browser).** Sampled `jpGuns` per frame and
`GpuView::material_at` on /b/objects/ and on master: the launcher fires from world (331, 0) at aim -2.62 rad (down
and left; the -1.047 pad-check reports is the hose's). pad-check's rifle burst just before it ("RT held fires more
than once", same muzzle, same aim) has shot a hole clean through the 4 px low-quality rock floor at x 326-343, and the
hose's water lies in it. The grenade starts in that hole in open air, so nothing is in solid ground and the spawn
rightly leaves it; aimed down it leaves the box through the hole in its first tick and #174 bursts it at (314, 0.8).
Master has the same hole: there the legacy grenade reflects off the box edge, (333, 0) to (327.4, 3.1) to (336.2, 9),
so it is still flying at 200 ms. The difference is the boundary rule, not the spawn. Choices for whoever decides: box
walls that rounds cannot break, a box edge that reflects (rather than initiates) where it is a floor, or the check
firing the launcher before the rifle or aimed up. With `slow` gone (#217) the round leaves 4x sooner, so the choice
stands either way. game-check: only the known WRONGs (walk, fire-recoil, blast-ground, pool); layout-check ok;
viewer-check clean; branch viewer 95a640d. Master not fast-forwarded; #184/#207 not moved to review.

**Resolved (overseer, 6 Nov): objects is right, the check was checking the wrong thing.** The #174 rule and breakable
walls stay; master passed only because its legacy grenade bounced off the box edge. "RT fires a grenade" is an input
check, so it now asserts the launch: `jpGuns.launched` counts the shots `GpuView::fire` put in flight (non-zero
momentum), one within 200 ms of RT (b9c6dbb; steps and aim unchanged). pad-check 85/85, viewer-check clean, layout ok
on /b/objects/. Master had two feedback commits (#215, #230) in robin-feedback.md; merged into objects keeping both
(0048667). game-check run from the objects tree (its bands, its commit label; it drives `--url`, and
/b/objects/demo/ imports /b/objects/viewer/, so the cases ran on the objects build; results in that tree's
gitignored public/harness/data, not on the served /harness/ page): only the known WRONGs. Master fast-forwarded to
0048667 and pushed; viewer-check clean on https://pixel-game-4.projects.localhost/; #184 and #207 in review.

### 1c: real speed (#217) and grenades in grains (6 Nov, objects agent)

**`slow` is gone (6a4da88).** Every round and mask flies its real speed on the world tick; laws rescaled by tick
count only (motor-mass 350 to 88 ticks, staircase 240 to 60 and its freeze window 10 to 2), no tolerance widened,
`SWEEP_STEPS_MAX` still 1024. `slowing_a_gun_leaves_its_hit_as_the_real_rounds` retired with the clock it tested.
The RPG's `holds_weight` hover went with #186 (below).

The 1b set again at real speed, against /b/objects/ at 6a4da88 (`/tmp/objects-tools/rec1c.sh`, summary
`/tmp/objects-tools/summ.py`; stills and seed JSON in `~/Movies/jelly-objects/1c-real-*`). All 18 seeds: 360 rows,
source units equal owned units every tick, retired 0, `sweep_exhausted` 0, no film or capacity limit, no errors.

| run | 1b at 334d99c (4x slowed) | 1c at 6a4da88 (real speed) |
|---|---|---|
| slope 10, low | burst t107 in the right-wall corner | crosses the 6 m box in 4 ticks: contact t4 on the right wall, handover t4-5, burst t95 (1.5 s fuze) |
| slope 10, high | contact t16, handover t18-19, burst t107 | contact t4 on the wall; seeds 2/3 hand over t5 and burst t95 there; seed 1 rebounds at 4 m/s, lands on the slope, hands over t58, bursts t95 |
| slope 30, low | seed 1 boundary burst t67; seeds 2/3 burst t95/t70 | contact t1, ricochet at 22 m/s (-440 rad/s) to the right wall, handover t12, burst t92, all seeds |
| slope 30, high | contact t4, out of the top, boundary bursts t49/72/86 | contact t1, ricochet 24-29 m/s up the right wall, boundary bursts t19/20/15 (#174) |
| oil on water, low | handover t15, floor bursts t116-120 | in the oil within tick 1 (39 m/s at t1), handover t4, floor bursts t99, y 5.5 (wall 4) |
| oil on water, high | handover t29-36, floor bursts t123-128 | handover t7-10, floor bursts t101-102, y 11.0 (wall 8) |

Cost of `fly` per tick, mean over 360 ticks (range over three seeds; shared GPU, noisy): slopes low 0.037-0.048 ms
(was 0.043-0.077), high 0.051-0.074 ms; oil on water low 0.080-0.089 ms, high 0.126-0.141 ms (was 0.12-0.13 at
merge B). Max 3.4-4.8 ms on slopes (was 1.9-3.5), 11-23 ms on oil on water (was 15.7-16.3). Four times the segments
a tick did not move the means: the extra segments come in the few ticks of flight, which are now four times fewer.
At 75 m/s a grenade crosses the 400 px low box in under four ticks, so every slope run is now a wall hit: the box is
6 m at 1.5 cm and the launcher's real range is hundreds of metres. That is the true picture; #223's 15 cm world is
where a launcher arc fits.

**Grenades in grains, native laws** (`crates/play/tests/objects.rs`, the test grid leaves grains in place and
records the pushes):
- `a_grenade_bores_into_a_grain_pile_as_far_as_poncelet_says_and_hands_the_pile_the_momentum_it_loses`: level into
  a sand or soil face at 76 and 241 m/s. It stops (end speed 0) with its nose 6.97/26.21 cm into sand against
  Poncelet's closed form 7.47/26.63 cm, soil 6.34/27.51 against 6.82/27.93: within one half-pixel sweep segment,
  which is where the sweep finds the face. Joules booked as `spent_j` equal the kinetic energy lost to 1e-3; the
  momentum lost is m(v0 - v) to 1e-3; the slice's share (#166, 8 % of it) is handed to the grains forward
  in full (given + clipped + unhanded = slice to 1e-4, nothing clipped); the pushes' energy (0.39-2.8 J) is part
  of the 662/6656 J lost. It hands over to Bodies inside the pile, on the line of fire (y within 0.5 px).
- Fix found by that law: a loose-matter segment charged Poncelet for `speed * ds` of travel but moved the mask
  `v_after * ds`, so the bore fell short by about the first segment (0.78-0.83 px against 0.5). In grains and
  liquid the mask now covers the segment on its start-of-segment velocity (`step.rs`, `loose`); anchored ground and
  hard faces are unchanged.
- `an_off_centre_hit_on_a_pile_edge_spins_the_grenade_the_way_the_drag_turns_it`: level at 76 m/s, one mask row
  meets the pile. On a pile's top edge the lower row is held and the nose pitches down: -507.6 rad/s; on an
  overhang's underside, +501.4 rad/s; centred on the face, under 2 % of that (3.9 rad/s). Motion after the hit plus
  the energy spent never exceeds what came in (69.9 + 592.1 of 662.0 J).
- Handover inside a pile is shown on the GPU, where ADR 0042 holds the body in the grains; the native grid's bodies
  see only solids, so after handover the test body falls through the sand, which the laws do not read.

**Grenades into sand and water on the GPU** (beach start: sand x 0-160 by 70 px, water 160-400 by 50; three seeds
each, low and high; `/tmp/objects-tools/rec-grains.sh`, `rec-sand.sh`; `~/Movies/jelly-objects/1c-{sand-beach60,
beach30,water-beach10}-{low,high}`). Every seed: source units equal owned units every tick, retired 0,
`sweep_exhausted` 0, no failure.
- Sand, 60 degrees down (`1c-sand-beach60`): the muzzle sits at the pile's surface, so the round enters sand in
  tick 1 and the bore spends it there: 1.7-3.8 m/s after the first tick at low quality, 3.1-8.5 at high (from 76).
  Low hands over at t1-5 and stays buried; high ploughs on at 2-8 m/s just under the surface for 15-29 ticks, with
  the sand it pushed, before handover. The beach's sand face is itself slumping into the water, and the buried body
  goes with it: 0.3-1.1 m (low) and to the floor at the pile's foot (high) by the t92 burst. This start cannot
  separate a body sinking through still sand from the slope carrying it; a dry, level sand bed start is what would.
- 30 degrees down (`1c-beach30`): it clips the pile's corner (65 to 26 m/s in a tick), crosses the water, hands
  over on the floor at t5-6 (low) and bursts there at t96-97; high hands over at t6-35 and bursts on the floor.
- Water, 10 degrees down (`1c-water-beach10`): enters at 70 m/s, 14 m/s two ticks later, hands over t5-6 against the
  right wall and sinks to the floor at about 2 m/s; bursts there at t96-97.
- `fly` per tick, mean over 360 ticks: 0.065-0.215 ms; max 6-21 ms in the entry ticks.

**The RPG at its real numbers (#186).** The row is `rpg` now (`rocket` still finds it: `guns::LEGACY`, guns.js
`canon`). 2.2 kg, 0.925 m, 85 mm, 120 m/s out of the tube [S1, S8]; the sustainer lights at 0.14 s, about 17 m out, and
burns 0.5 s [S9]; 0.232 kg of propellant at 1960 m/s takes it to 300 m/s at burn-out [S8] against its drag. No hover:
`holds_weight` is gone. `crates/play/src/aero.rs` gives the air's forces each sweep segment: drag along the
air-relative velocity, Jorgensen's normal force at a centre of pressure 0.15 m behind the launch CG, pitch damping;
thrust along the axis turned by the round's own thrust error, at the nozzle; tip-off and thrust error drawn per round
from the one stream. Air density is the settings' 1.204 kg/m3 (`Matter::air_kg_m3`), the wind the air grid's, sampled
with the heat exchange. Measured natively in an open sky up to 600 m long (`crates/play/tests/rpg.rs`, release):
- lit 17.8 m out at 121.0 m/s, burn-out 125.3 m out at 298.5 m/s, an active section of 107.5 m [S9: 100–120 m]; drag
  takes 41 of the 218 m/s Tsiolkovsky gives; an exhaust puff along every burn tick; `sweep_exhausted` 0 at 1.5 cm
  (about 670 segments a tick at 300 m/s).
- Cd 0.9 fitted to the manual's mean trajectory heights [S8 app. 3]: RMS 0.18 m over 24 heights, sights 2–5 (Cd 0.5
  gives 0.52, 0.7 gives 0.29, 1.1 gives 0.45, from the prototype `/tmp/objects-tools/fit.py`).
- 4 m/s side wind: it turns into the wind and drifts upwind 1.42, 3.85, 6.05, 7.97, 9.55 m at 100–500 m (15 cm: 1.30
  to 8.94) against the manual's 1.4, 2.7, 4.1, 5.5, 6.9 [S8 §126–127]. 100 m matches; beyond it about 1.4x, a gap
  held in the test, not tuned away. Neither the lever nor the normal-force slope moves it much. Likely the real round's
  roll (several tens of revolutions a second [S9]) and the manual's rounded rule.
- 20 rounds, vertical SD 0.12, 0.37, 0.62, 0.86, 1.11 m against the manual's 0.30, 0.44, 0.59, 0.74, 1.04 (probable
  error / 0.6745) [S8 app. 2], from an effective thrust error of up to 0.021 degrees and tip-off up to 2 deg/s: the
  real round spins and averages its motor's misalignment; a pitch-only round has to carry the averaged error. 0.15
  degrees, the 5 Nov plan's, scatters about seven times the real spread.
The motor-mass law (`crates/play/tests/objects.rs`, `motor_mass_moves_from_rear_cells_to_exhaust_in_exact_units`) now
checks the `rpg` row's units every tick: 2 200 000 000 units for 2.2 kg, 232 000 000 of propellant; exhaust equals
round(232e6 x (age - 0.14 s) / 0.5 s) each tick, so none before tick 9 (0.15 s) and the last units on tick 39 (0.65 s);
mass_kg equals units x 1e-9 to 1e-12; only rear-third cells give units, and they give exactly 232 000 000.
In the 6 m box it crosses in three ticks and goes off at the boundary (#174) before it lights: the true picture at
1.5 cm, left unfudged. Fired level lying flush on the floor, the first drop under gravity grazes the face and its
delay fuze takes it there, on the face.

### Merge C: master into objects (6 Nov, objects-merge agent)

Robin approved the order scale, bscale, objects, tank. f1024be merges master 013cd7b (scale #218, bscale #235,
compaction ADR 0102) into c189159; 1e33d55 is the web build. Conflicts:
- `data/guns.toml`: objects' side kept for the rows (no `slow`, the `rpg` row at its real numbers, its motor and
  `[gun.aero]`, the launcher's object row); master's `[[gun.at]]` labels kept beside them, the launcher's three
  (x10, x100, x1000) and the RPG's two (x10, x100). The old rocket's game-choice comment went with the row. The RPG's
  x10 source reads 2.2 t now (was the old row's 2.6 t).
- Generated viewer files (`public/viewer/gpu/jp_webgpu.js`, `jp_webgpu_bg.wasm`): rebuilt with `tools/build-web.sh`,
  not merged. Everything else auto-merged; `guns.js` keeps master's `setPixel` beside objects' `canon` and blurbs.

World scale for what objects adds (`guns::at_scale`): the `aero` row's `cp_behind_cg_m` is a length (x k) and
`tip_off_rad_s` a rate on Froude's clock (/ sqrt k); `cd`, `cn_alpha`, `crossflow_cd` and `thrust_error_rad` are
the shape's and stay. With the air's density unchanged, drag and normal force go as rho v^2 d^2 = k^3, like the
weight, and thrust as k^3, so the flight is similar under Froude scaling. The motor (propellant units k^3 in
integers, burn and delay sqrt k) and the object row were already scaled by master. `Matter::air_kg_m3` is a material
property. `a_world_scale_takes_the_rows_by_the_laws` now finds the RPG by `index(.., "rpg")` and asserts at x10 and
x1000: propellant and mass units exactly x1000 / x1e9, motor delay and burn x sqrt k, the lever x k, tip-off / sqrt k,
coefficients equal, the scaled motor still valid. No ADR on objects since the merge base, so no renumbering.

Gate green at 1e33d55: 237 passed, 0 failed, 5 ignored. The local `objects` ref stays at c189159 (Robin's worktree
holds uncommitted micromissile work on it), so `tools/branch-viewers.sh objects` would publish c189159;
public/b/objects/ was filled from origin/objects by the same steps the script runs, and the wasm matches the commit.
On https://pixel-game-4.projects.localhost/b/objects/ at x1 and with ?scale=10: viewer-check clean at both (webgpu,
120 fps, frame 8.3 ms, substeps 2; vmax 3.63 m/s at x1, 20.18 m/s at x10 on 15 cm pixels); pad-check no MISS and no
page errors at both; the RPG is seen in flight and does not light before the box edge (highest 212/213 px), as above.

### 1c resume point, for a Claude agent

Robin, 6 Nov: 1c is built now by a Claude agent, not Codex. Read this section, ADR 0096, "Fast flight, impact, then
calm contact" and "RPG forces" below, then `crates/play/src/object/step.rs`, `object/contact.rs`,
`impact/object.rs`. Start from the `objects` branch (or master once 1b is merged there).

**First commit: remove the per-gun `slow` clock (pixel-game-4#217).** Robin: "no arbitrary slowness, everything
should work on actual force numbers - real speeds". Everything flies at its real speed on the world tick:
- `data/guns.toml`: the five `slow = 4.0` rows and the `slow` key's comment; the RPG's comments about being slowed.
- `crates/play/src/guns.rs`: the `slow` field and its `slow >= 1` validation.
- `crates/play/src/flight.rs`: `Round::slow`, rounds' `v[1] -= slow * g * dt` and `strike_wet(.., dt / slow, ..)`,
  fragments' `slow: 1`, the doc comments on real velocity "over slow".
- `crates/play/src/object/step.rs:40`: `dt_game / gun.slow` for a mask in Flight. The rocket motor's clock
  (`rocket::burn(.., n.age_s - dt, .., dt)`, `fuel::consume`) runs on that same `dt`, so it changes with it.
- `public/viewer/viewer.js`, `crates/play/tests/rocket.rs`, `tests/laws.rs`, and any test that counts ticks.
What in 1b leans on `slow`, and what changes with it:
- The calm handover (`speed + rim + g dt_game <= calm_m_s`) already reads real speed and the game tick, so its
  boundary is unchanged; what goes is the visible 4x speed jump at handover ("calm contact ends slowdown").
- The sweep: segments stay at most half a pixel, so the frozen-flight fix (start-of-segment arm, `contact::crossing`)
  holds per segment, but a tick now has 4x the segments (75 m/s: about 83 px a tick low, 167 high, so 166/334
  segments, under `SWEEP_STEPS_MAX` 1024). Expect active `fly` to rise from 0.04-0.08 ms; measure it, never raise
  the ceiling. The staircase law's 10-tick freeze window and tick budgets are counts of ticks: rescale them, not
  its 1 m/s / 1e-3 px tolerances.
- Fuzes: `timed_contact`/`timed_launch` count `dt_game`, `delay` counts the physical `dt`; they now coincide.
  `age_s` and `self_destruct_s` move to real time.
- (Done, #186.) The RPG motor was still the old 5-to-8 m/s `holds_weight` game choice; at real speed it is 4x faster.
  #186's real forces replace it later in 1c; until then, say so in the commit.
- Every recording above changes its tick numbers (contact t16, handover, burst t107 ...): redo the 1b set
  (slope 10/30 low and high, oil on water low and high) on the first commit and compare against this section.

**Then grenade contact with grains.** Much of the path exists: `object_strike` sends a Grains cell through the
Poncelet branch (`CD_SOLID`, the material's `impact_pa` and density) and `share` displaces grains with
`RADIAL_SHARE_GRAINS` and extrusion; `apply_impulse` gives spin from r x J bounded by work. Not yet proven:
- penetration limited by energy (no teleport to the analytic depth): a law against `poncelet_depth_m` in sand
  and soil piles at two speeds, like the 76/241 m/s packed-soil law;
- grains actually displaced and their momentum accounted (`dp`, `de` into `share`), mass exact;
- spin from an off-centre hit into a pile, signed, from r x J;
- handover inside grains: `touching` blocks handover only for Ground, so a mask at rest in sand joins Bodies with
  ADR 0042 around it. Check it does not sink or lift through the pile;
- a recording: `node tools/guns-probe.mjs <branch-url> sand launcher 30 1 objects <out>` (the recorder paints a
  slope of the named solid; for a loose pile add a starts.js setup such as 'sand under water'),
  low and high, three seeds, with the same table as above.
**Then RPG forces (#186)**, per "RPG forces" below and weapons.md.

Left by 1b that 1c depends on:
- The pool-floor loss above (late `kick` translation into ground). If it is not fixed before 1c, every pool
  recording can lose a resting body; check `retired_units` against `burst_units` in each run.
- #209 (other owner): captured or low-St immersed munitions stay in the discrete evaluator until body viscosity
  lands; do not hand them over.
- #208: rounds still use the legacy hard ricochet, not `surface_exchange`.
- Rounds leaving through the top burst at the boundary (existing game choice, #174); at real speed more will.

1. 1a: this plan, ADR, and the RPG trade-off in weapons.md; format, clippy, commit, push.
2. 1b, then 1c: mask editing/splitting foundation, object records, grenade contact and fuzes, then RPG forces.
   Gate, build, recordings, branch viewer and browser checks; merge each green playable slice by the current brief.
3. 1d–1f: mounts, cursor/drive controls, one-hull tank, lava sprayer; same checks and merge.
4. 1g: route all hits, blast and heat through mask damage; component failure and debris; same checks and merge.

No moving-body joints before M3. The CPU matter oracle stays frozen. Native object/game rules are shared by shells.

## One object contract

An object is a material mask, one pose, named components, named mounts, and an optional controller. The mask owns
matter; components refer to mask cells and carry function, never extra invisible mass. A fuze, warhead, engine,
track, turret and barrel use that same record. Later enemies add a controller/skin, not another physics system.

Keep the physical record below web bindings in Rust. `jp-bodies` owns mask geometry, mass properties, rigid contact,
edits and splitting; `jp-play` owns templates, component function, weapons, fuzes and control. The GPU shell adapts
the existing matter query and batched changes. Rendering reads pose, component state and track phase only.

Object IDs are monotonic handles, never vector positions. A component has stable local cell membership, initial
and remaining matter units, a failure threshold and a function kind. A mount has an optional body ID, local point,
local rest angle, aim limits, slew rate and required component IDs. The cursor is a mount without a body.

### Mass and scale

Material density, occupied volume and cell location determine mass, centre of mass and inertia. Do not set a
rapier mass independent of the mask, or change steel density to fit a round's quoted mass. Munitions need a finite
extrusion depth/fill representation: a 2D silhouette alone cannot specify a 3D mass. Extend the mask with explicit
represented matter units if its existing volume convention cannot represent the quoted mass. Defaults preserve
old masks. Allocate integer units once, using deterministic largest remainders in cell order; splitting, burn and
debris transfer those same units. Conversion to kg for forces is derived, never the conservation test.

The 40 mm silhouette is only 2.67 world pixels wide at 1.5 cm (5.33 at high). Raster contact is an acknowledged
resolution limit. Use the physical dimensions to rasterise an ogive and cylinder, with forward casing/filler
distribution; do not infer the flying projectile length from the complete cartridge's length. A 75 mm flying
length is an initial **game geometry choice**, pending a measured projectile drawing. RPG geometry starts at
0.925 m long and 85 mm warhead diameter [S1], replacing the previous one-third drawing; shell and motor cavities
are represented in the matter units. CG and inertia are computed from that distribution. Fins affect CP, not mass
invented at the tail. The tank is a **toy**, about 1 m long, not a scaled real battle tank.

## Fast flight, impact, then calm contact

Choose an off-GPU 3-DOF integrator (COM x/y, pitch, real velocity, spin). Existing rapier remains the calm contact
solver; do not introduce a second rapier world or feed a 120 m/s rocket into ADR 0042's pressure projection.
The flight record holds the same mask and mass properties as the eventual coupled body. There is exactly one
motion owner: `Flight` while ballistic, `Bodies` once coupled. Change ownership once; no overlapping colliders.

Use bounded swept mask support points, at most half a world pixel of translation or equivalent rim motion per
impact segment. A broad phase uses swept mask bounds; the narrow phase tests occupied cells, not the COM point.
Stop at first contact time, spend the remaining tick on impact/contact, and count exhaustion of the march budget.
Use existing march ceilings; never raise them. Maximum initial population, split pieces, edits, contacts and events
have named capacities, with refusals counted. Invalid or out-of-world flight is retired with its matter accounted.

`Matter::calm_m_s()` is the sole speed boundary (7.2 m/s at high in blastperf). Require
`|v_com| + |omega| * furthest_mask_radius <= calm`, including motor acceleration through the next tick, before
joining the solve. A burning motor stays ballistic. Handover preserves mask, pose, real momentum and angular
momentum; it cannot spawn an extra round or add energy. The flight clock's slowdown stops at calm contact, an
explicit game time choice; record that boundary and check the visible speed change. Re-entry is needed only if a
future force exceeds calm; until implemented, bound applied matter/body impulses and account the unresolved part.

For a presented area A, Poncelet resistance is `F = A * (Y + rho * Cd * v² / 2)` [S2]. Existing impact.rs already
integrates this: `depth = m / (rho * Cd * A) * ln(1 + rho * Cd * v² / (2Y))`. Use its analytic speed-over-distance
update, and the silhouette projected normal to motion for A. Explicit extrusion supplies the third dimension.
Do not apply the bullet's fitted mushrooming multiplier to an intact rigid grenade without labelling it.

Each segment loses `delta p = m(v0-v1)` and `delta E = (m v0²-m v1²)/2`; call the shared impact path to displace
grains, fracture ground and return debris. Reuse its material resistance, surface normal and shallow hard-surface
ricochet. Reaction at the actual contact point changes spin (`r cross J / I`). Tangential impulse is capped by
`mu * normal_impulse`; no `NADE_ROLL` multiplier or fixed `embed_share` stop. Transfer only bounded calm motion to
the matter; residual impulse/energy is counted as existing impact clipping and deformation/heat. Penetration is
limited by available energy and flight time, not a teleport to the analytic stopping depth.

At low speed the actual mask contacts roll and rest through rapier, including on anchored slopes; loose/liquid
matter uses ADR 0042. A flat-sided cylinder may settle on a facet. Its rest pose must vary with launch angle/speed;
it must not be pinned to its first contact coordinate. Test rolling on a sufficiently resolved rounded mask as
well as the actual coarse grenade, whose facets need not obey an ideal cylinder's smooth rolling law.

## Fuzes and heat

Fuze types are data: `superquick`, `delay`, `timed_contact`, and the existing hand grenade's `timed_launch`.
Arming is separate from first touch. A real arming distance can be tested; the sandbox default arms at launch,
a **game choice** because real 40 mm arming distances (14–27 m [S3]) exceed the world. A dud still collides.

Keep the launcher's 1.5 s first-contact countdown and three flashes as `timed_contact`, explicitly a **game choice**.
Offer `superquick` for realistic surface initiation. RPG default is `delay`, 0.010 s of **physical impact time**,
a **game choice**: continue penetration/deceleration until that time elapses, then burst at the actual nose/warhead
position. Its real piezoelectric nose/base fuze initiates on impact [S1, S4], rather than burying the whole HEAT
round; no shaped-charge jet is claimed. Real artillery fuzes such as the M739 offer a 0.05 s delay [S7]; this
justifies the delay mechanism, not calling it real PG-7V behaviour. Do not multiply the fuze's delay by a game tick or turn it into a fixed
depth. Split a segment at fuze expiry. A stopped round waits the remainder. Self-destruct uses the declared clock.

Blastperf's resistance rays already distinguish surface, buried and confined charges. Keep that contract; measure
buried depth, cavity width and venting rather than imposing a second crater shape.

Body cells exchange heat with sampled neighbouring material through conductance, with casing/filler heat capacity
and interface area explicit. The filler, not the lava temperature or surface sample, triggers cook-off. Initial
`cookoff_k = 473.15 K` is a **game threshold**, approximately 200 C, not a universal Comp B ignition temperature:
thermal explosion depends on heating rate, geometry and confinement [S5], whose table 2 reports 159–169 C onset
in its confined slow-heating experiments. A lumped casing/filler network is a
labelled approximation; the heat lost by the environment equals heat gained by the body. Cook-off bypasses fuze
arming; a reduced burn/deflagration yield must be a named game choice with the rest in the heat account.

## RPG forces

Built (#186): see "The RPG at its real numbers" above and weapons.md's table. Thrust is axial; drag uses velocity
relative to the local air grid; normal force acts at CP behind CG, so it restores angle of attack; pitch damping;
moments through the mask's inertia. Propellant leaves motor cells in integer units; CG and inertia update as it burns;
the exhaust owns the removed mass. Instability comes from seeded launch pitch rate and a fixed small thrust-axis
error, not position noise. Pitch only: no 3D roll. Guidance dropped (the real round is unguided). Not yet built: the
booster's backblast momentum balance for a mounted launcher (1d), recorded as round, mount and exhaust momentum.

## Mounts, intent and the toy tank

Resolve muzzle world pose from body pose and mount angle each tick; inherit the mount point's linear/rotational
velocity. Place the muzzle outside the intact hull. Fire the same weapon contract for cursor and vehicle. Apply
the opposite shot/gas impulse to the owning body at the mount, with torque; the cursor's external support books
that impulse. A 4 g rifle round at 900 m/s is 3.6 N s before muzzle gas: on a measured 100 kg toy it is only
0.036 m/s. Report the actual hull mass and recoil, not that assumed mass.

Top-bar cursor/drive switch; V and a free pad button after checking the existing scheme. Clicking a vehicle or
selecting its ID chooses the controller. Drive mode filters the palette to weapons. A/D or arrows and pad drive
the hull; mouse/right stick aims, trigger fires. Zoomed camera follows the selected hull; reset/lost selection
returns to cursor. Inputs become native intent once per simulation tick. JS implements device and camera mapping,
not driving rules. The turret slews to the target within data limits and stops firing if its required barrel fails.

One hull mask contains steel armour, track runs, sprocket regions, engine and turret. Tracks are traction regions
on that hull, with an animated belt phase derived from commanded track travel. There are no hidden wheels or
jointed masses. A component's material and function are independent; existing materials are reused by properties.

Use a small drive envelope based on Honda GX25's published 0.72 kW at 7000 rpm and 1 N m at 5000 rpm [S6]. This
is a **toy drive choice**, not a diesel model. Initial gearing 40:1, efficiency 0.8 and sprocket radius 0.08 m are
**game choices**: rated track speed 1.47 m/s, torque-limited track force about 400 N in total. Interpolate the
declared torque/power envelope, with no infinite `P/v` at rest. Power supplied is counted; brake/slip losses are
heat. Cap each contacting run's force by its normal load times the ground material's friction, not a tuned speed.
Apply the equal and opposite traction to loose ground at contact pixels, bounded by calm; on anchored ground it
is an external support reaction. Never push against empty space. Steep slopes slip/tip by contact and gravity;
water acts by ADR 0042, so the steel hull sinks according to its occupied volume and total density.

A 2D side view cannot yaw like a plan-view tank. A failed front/rear run loses its contact force; the other may
crawl or pitch the hull, rather than inventing an out-of-plane pivot. Independent left/right yaw, track links,
suspension, jointed turret/barrel and moving-body machines wait for M3. Pressure/sinkage laws (Bekker-style
terramechanics) are stretch work; ordinary matter contact may sink the hull, but is not presented as that model.

## Lava sprayer

Register a continuous weapon, reusing the existing hose/run_pours path. Initial width 0.030 m, exit speed 4 m/s,
and source supply are **game choices**. Width is two base pixels, four high pixels; speed is below high's calm
7.2 m/s. Derive flow from the volume actually accepted by the pour (including slab depth), not a requested flow
that the engine may refuse. Reaction is `accepted_mass * exit_velocity` each tick at the nozzle. External cursor
supply is booked; a vehicle's ideal supply adds exactly that mass to the world and the ledger. Temperature uses
the material table. Do not claim the supply has finite tank capacity. No MPM injection exceeds calm.

## Damage and splitting

Finding from bodies/src/lib.rs: it exposes add/restore/remove_in and whole-mask contact, but no mask editing or
connected-component split API. Build that API first in slice 1b, use it for motor mass changes, then expose damage
in 1g. Batch cell removals in ascending local cell order. Rebuild colliders and mass properties once per changed
body/tick; invalidate its GPU stamp and wake only the affected neighbourhood.

Use bounded four-neighbour connected components. The largest surviving piece keeps the original body ID; ties
use lowest original cell index. Other pieces get deterministic IDs and shifted local masks. Every piece and
detached pixel inherits `v_com + omega cross r` and spin; recompute COM velocity before replacing the old mask.
Preserve original cell IDs in component membership. An anchor locates component/mount ownership while present;
if removed, choose the piece holding most of that component's remaining units, then lowest original cell index.
Function follows only the stepped integrity share in 1g, not anchor pixels or load paths. Split or damage cannot
retain phantom full-hull mass.

Rounds/fragments use the same resistance/energy strike on body pixels as ground; blasts spend their ray energy
on whichever surface is first; heat uses the same material phase/combustion properties. Steel is not invulnerable
just because existing anchored steel has an unbreakable tool setting. Distinguish physical strength from that
setting through a material property, not a material-name exception. No new armour/crew model.

Each cell has accumulated fracture work and thermal state. Lost cells transfer their exact matter units to debris
or the appropriate melt/burn product; pending transfers remain owned and counted if the destination is full.
Component function uses stepped remaining integrity100/75/50/25/0% (Robin,5Nov), registered per component.
Drive and reload authority follow that level;0 disables the component. This belongs to1g, not this slice.
No random failure chances or axle/path simulation. A fractured fuze/warhead has explicit failure/cook-off behaviour, not an immortal marker.

## Verification and evidence to fill in at each slice

Native laws: mask mass/COM/inertia; split/debris integer mass and linear/angular momentum; ideal rolling and actual
grenade rest variation; Poncelet depth in two materials at two speeds; energy-bounded ricochet; surface versus
delayed fuze; filler heating/cook-off; RPG integrated impulse and drag-off rocket equation; restoring/damped pitch,
crosswind weathercocking, deterministic three seeds, zero mount recoil, 4.5 s physical self-destruct and top exit;
mount round/gas recoil balance; traction power/top speed and ice cap; no airborne drive; track/engine/barrel failure;
accepted lava mass and nozzle impulse. No widened case bands.

Every slice: fmt, native and wasm clippy, relevant native laws, gate, web build, committed build, branch viewer,
viewer-check, pad-check, layout-check for changed page, game-check --no-frames (only the brief's four known WRONG).
One bounded GPU job at a time using the brief's gpuwait. Restore generated tests/history after case runs.

Record three seeds into `~/Movies/jelly-objects/`: per-tick pose, real/visible speed, spin, thrust, contact/track
force, matter units, fuze state and frame cost. Save slope grenade, RPG launch/light/buried burst, sand/slope drive
and each mounted weapon, lava stream and track failure strips. Attach evidence to the relevant tickets.
Before/after high frame times must compare the same scene quiet and driving/firing, with substeps and calm
boundary events counted. Until those runs exist, these are acceptance criteria, not measured results.

## Sources

- S1: [Czech Army RPG-7V technical data](https://acr.mo.gov.cz/technika-a-vyzbroj/pechotni/-pancerovka-rpg-7-rpg-7v-89696/):
  2.2 kg complete round, 0.925 m length, 85 mm warhead, 120 m/s launch, recoilless gas discharge, piezoelectric fuze.
- S2: [USACE ERDC/CRREL TR-17-12, section 2.1](https://usace.contentdm.oclc.org/digital/api/collection/p266001coll1/id/4396/download):
  Poncelet velocity-squared plus constant resistance; empirical soil-model limitations apply.
- S3: [US Army FM 3-22.31, chapter 3](https://wiki.w9cr.net/images/8/8f/FM_3-22.31_40mm_Grenade_Launcher_M203_February_2003.pdf):
  M406/M433 construction and arming range. Complete-cartridge dimensions are not projectile dimensions.
- S4: [GICHD ordnance guide, VP-7M entry](https://www.gichd.org/fileadmin/user_upload/Explosive_Ordnance_Guide_for_Ukraine__GICHD_-_Third_edition__v06_WEB.pdf):
  piezo nose and base element, impact initiation, self-destruct. [Manufacturer VMZ's VP-7M row](https://vmz.bg/en/production/fuzes-igniters-and-pyro-delay-mechanisms/vzrivatel-vp-7m)
  specifies instantaneous impact action, 2.5–15 m arming and 3.5–8 s self-destruct. Do not claim a verified microsecond latency here.
- S5: [LLNL scaled thermal explosion experiments](https://www.osti.gov/servlets/purl/15006365):
  Comp B confinement/heating-rate dependence; the initial 200 C threshold remains a game simplification.
- S6: [Honda GX25 owner's specifications](https://www.honda-engines-eu.com/files/files/owners-manual-gx25-35-50-en-fr-es-37z3v6010.pdf):
  0.72 kW at 7000 rpm, peak 1 N m at 5000 rpm. Gearing and toy performance are our choices.
- S7: [US Army TM 43-0001-28, M739/M739A1 entry](https://wiki.w9cr.net/images/6/68/TM_43-0001-28_Army_Ammunition_Data_Sheets.pdf):
  the M739 selects superquick or 0.05 s delay. This is an example of a real delay fuze, not the RPG's fuze.
- S8: [Наставление по стрелковому делу: 85-мм ручной противотанковый гранатомёт РПГ-7 и РПГ-7Д](https://www.forgottenweapons.com/wp-content/uploads/manuals/rpg7manual.pdf),
  the Soviet RPG-7 manual: appendix 1 (2.2 kg, 925 mm, 85 mm, 120 m/s initial and 300 m/s maximum, 4–6 aimed shots a
  minute), appendix 2 (probable errors), appendix 3 (trajectory heights above the line of sight), §126–127 (crosswind
  deflection into the wind, 1.4 m at 100 m for 4 m/s).
- S9: Lovi A. A., [Отечественные противотанковые гранатомётные комплексы](https://tech.wikireading.ru/8335): the PG-7V's
  motor lights 15–20 m out, burns 0.4–0.6 s over an active section of 100–120 m, 120 to 300 m/s; the round rolls at
  several tens of revolutions a second.
