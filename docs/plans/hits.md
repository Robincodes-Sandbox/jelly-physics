# Weapons hit vehicles (pixel-game-4#248)

Branch `hits`, from master d6ce89c (mounts merged). Robin, 6 Nov: *"let weapons shoot other vehicles too please"*.

## What happens today (from the code, GPU measurement pending)

- A round is marched by `impact::strike_wet` through `Matter::at`. The GPU shell's `World::at`
  (crates/webgpu/src/strike.rs) answers from the ground record and the loose-matter copy only; rigid bodies
  (tank hull, turret, wheels, the placed turret) are not in either. So a round's path through a hull meets
  `Kind::Empty` and the round flies straight through: no momentum to the body, no damage. The same holds for the
  blast rays (`blast::rays`, also `Matter::at`) and the laser march (laser.rs).
- The only round-to-body momentum today is the firing host's recoil (`Bodies::recoil_ns`, mounts.rs), exact.
- To confirm on the GPU: tank-check style run, Tank 1 fires the main gun at Tank 2 parked 40 px away; record Tank 2's
  hull velocity before and after. Expected today: zero change (beyond ground noise).

## Design

One law, no per-weapon cases (Robin, 6 Nov, one physical system).

1. **Rounds meet bodies** (new `crates/play/src/hits.rs`, called from `Flight::step` before `strike_wet`): march the
   round's segment for the tick in half-pixel steps against `Bodies::body_at`. On the first body pixel the round is
   in steel (the slice's material from its mask), decelerated by the same force law as in ground (ADR 0066:
   `sigma = R_t + B v + 1/2 C rho v^2` from the material's props), for each step it is inside. The momentum it loses,
   `dp`, is applied to that body at that point as an impulse (`Bodies::impulse_at`, new, beside `add_force`;
   rapier `apply_impulse_at_point`). Sum over the body equals the round's loss, exact up to f32.
2. **Penetration**: armour along the shot line is the run of mask pixels times the pixel size. An over-match (the
   round still has speed after the run) leaves the far face and carries on with that speed; otherwise it stops in
   the slice and its remaining momentum goes to the body. Cross-check against Lanz-Odermatt (long rods) and a
   DeMarre-type law (bullets) in tests, the cited law as the band, not as a tuning knob.
3. **Damage**: the existing mask edit (`Bodies::edit`, ADR 0096, exact mass units, connected pieces come off as
   debris). A penetrating round removes the cells it bored; a slice cut into two pieces splits as edit already does.
   No hit points.
4. **Self-hit guard**: a round fired by `host_fire` carries its host's body ids (hull, gun, stations). It ignores
   those bodies until its march has once been outside all of them, then they are ordinary targets (an exclusion
   until clear of the hull, not a permanent pass-through).
5. **Blast**: `blast::rays` stops a ray at a body pixel; the ray's share of the blast impulse (the same per-ray
   momentum the ground gets) goes to the body at that point.
6. **Laser**: where the beam meets a body pixel it stops and its energy goes to the body's heat, through the thermal
   exchange the objects already use, if the body has one; otherwise recorded as a follow-up.

## The penetration law (written 7 Nov, before coding it)

A round entering a body pixel is decelerated by the law the ground already uses (impact.rs `poncelet_speed`, ADR 0066
in its Poncelet form): over each half-pixel step `dl`, `m v dv = -A g (R + 1/2 C rho v^2) dl`, with

- `R` the material's new column `target_resistance_pa` (solids only; zero means none: the round stops or turns as in
  step 2, which keeps every breakable body material as before). Steel: **4.5 GPa**, the middle of "RHA ~ 4 to 5 GPa",
  the dynamic target resistance the Lanz-Odermatt critique quotes for armour steel (search, 7 Nov:
  dergipark.org.tr/tr/download/article-file/3680363; Anderson, Walker and Hauver 1992 measure `R_t` for tungsten rods
  into S-7 steel, doi 10.1016/0029-5493(92)90281-Y). A body's steel is armour.
- `rho` the material's density, `C` = `CD_SOLID` (1.0), `A` the round's calibre area and `g` = `GROUND_AREA` (3.0),
  the ground's area growth as it stands. Nothing is fitted for bodies.
- The slice does not draw the armour, it carries the mass: a pixel holds `fill = rho_eff / rho` of its depth in its
  material, `rho_eff` the body's mass over its pixels (a vehicle part, whose mass is given) or the cell's represented
  units over s^3 (a placed body), at most 1. The step is `dl fill`. An MBT's hull slice is about a third full, so a
  15 cm pixel is about 5 cm of steel and the turret's 3 m run about 1 m: the order of a real turret front's line of
  sight against kinetic rounds.
- A square hit on a body of `R` from `HARD_PA` up glances under `GLANCE_DEG` as on hard ground; otherwise it bores.
  It stops where its speed reaches zero (the body takes all its momentum there) or leaves the far face with what is
  left along the same line (the body takes `m (v_in - v_out)`; any point on the line gives the same moment). It
  stops at the exit for the tick, as step 2 stops at the face.

Cross-check, the band, not a knob: Lanz-Odermatt (longrods.ch/peneq.php, from the equation image, 7 Nov):
`P / L = a / tanh(b0 + b1 L/D) sqrt(rho_p / rho_t) exp(-s^2 / v^2)`, `s^2 = (c0 + c1 BHN) BHN / rho_p`, tungsten:
a 0.921, b0 0.283, b1 0.0656, c0 138, c1 -0.10, rho in kg/m3 and v in km/s; valid L/D >= 4, 150 < BHN < 500,
148 tests at 3.9 % standard deviation. For tungsten rods (17600 kg/m3, 25 mm) of L/D 15 and 25 at 1.4 to 1.8 km/s into
BHN 300 steel, the law above comes 5 to 32 % deeper by hand (a rigid nose against an eroding rod; the test measures 10 to 32 %): the test holds it
within 35 %. DeMarre for bullets is not checked: no constants to hand that are not from memory.

Damage is not in this step: `Bodies::edit` re-inserts a part as a plain body (its joints to the hull and gun go, and
an unrepresented vehicle mask is re-massed at full steel density), and no shell takes an edit's removed matter into
the world with its units. A vehicle-aware edit and the shell's transfer come first; recorded as follow-ups.

## Damage to bodies and vehicle parts (pixel-game-4#259, written 7 Nov, before coding it)

Today `Bodies::edit` takes a body out and re-inserts each piece as a plain body: a vehicle part loses its handle, so its
joints (the stations' springs, the gun's trunnion) go with it, its drawn colliders are replaced by the mask's, and a
part whose mask carries no units is re-massed at full material density (an MBT slice is about a third full, so the
hull would triple). Nothing hands an edit's removed matter on. The design, the simplest that keeps mass exact:

1. **Which pixels a bore removes.** The round's swept strip: at each half-pixel step of `hits::bore` while the round
   goes on, the point and points across the line out to the calibre's half-width (half-pixel spacing and the two
   edges, so every cell the strip touches has a point in it; capped at `STRIP_MAX_PX` across). Only cells of the
   body being bored. The step where it stops is not taken: a round that stops leaves a blind hole up to where it
   rests, one that over-matches a channel through. GAME CHOICE: the bored channel's matter leaves the body (the
   crater's ejecta and the plug in one); real armour keeps most of a blind crater's metal as lips.
2. **The ledger.** Mass is the microgram unit (`KG_PER_UNIT`, ADR 0096). A body first damaged without units is given
   them then (`Mask::represent`): total `round(mass_kg / KG_PER_UNIT)`, spread by the body's own density rule, a
   vehicle part's evenly over its pixels (its mass is given and spread over its drawing, vehicle.rs), a placed
   body's by each pixel's material density (what `Mask::mass` gives it). From then on the body's mass is its units.
   Exact: units before = units kept + units in every new body, as `u64`, and each body's `mass_kg` is its units.
3. **Where removed matter goes.** Into debris bodies, one per connected piece of the removed cells (`Mask::edited`
   on the removed mask), each carrying its cells' units: equal mass by construction. Not into the matter: a world
   particle is a whole pixel of its material at full density, and a slice pixel is not. Each piece starts with the
   body's rigid point velocity at its own centre of mass, so the motion field is unchanged and momentum with it.
   Debris of a vehicle collides with everything but that vehicle (its collision group), as the vehicle's parts never
   touch each other: born inside the hull's drawn colliders, it would otherwise be thrown out by the contact solver.
4. **A vehicle part is edited in place.** Same id, same rapier handle, so its joints stay (its colliders are reshaped, point 7). Its
   mask keeps its frame (the joints' anchors and the colliders are in it); removed cells are zeroed. Its mass model is
   kept and only what left is taken out of it: `M' = M - sum m_i`, the centre `c' = (M c - sum m_i x_i) / M'`, the
   inertia by parallel axes about the frame origin, each pixel a square (`m s^2 / 6` about its own centre); if that
   comes out not positive the kept pixels' own moments are used. The rapier body's additional mass properties are
   set to that and its velocity moved to the point velocity at the new centre (spin unchanged), so no point of it
   changes speed. A plain body goes through `Bodies::edit` as before (now with units).
5. **Cut in two.** The largest piece (`Mask::edited`'s order) stays the part, as above; the other pieces leave as
   debris bodies like the removed matter, units and point velocity theirs. Found building it: a drawn part is
   already several four-neighbour pieces (a stair of pixels along a slope is joined only at corners), so the rule
   is per piece of the part as drawn: each keeps its largest remainder and only what a cut severed leaves; an
   untouched piece stays. A part of more than `SPLIT_PIECES_MAX` pieces is refused. A part with no piece left is not edited:
   the damage is refused and the round's other effects stand (a part never becomes massless).
6. **The shells.** `Matter::body_damage(id, points)` (world pixels), default none; the GPU shell calls
   `Bodies::damage` with the sim's table and settings. `hits::meet` calls it after the impulse, so the debris starts
   with the struck body's new motion. The renderer's per-body cache (jp-scene `Shape`) is keyed by id; a body now
   carries an `edits` count, and the cache is rebuilt when it changes, so the hole is drawn.

7. **A part's colliders follow its pixels** (#262). On each edit every drawn collider of the part that is not a belt
   (the hull's two convex shapes, the gun's capsule, a stand's cuboids) is replaced by a compound of rectangles over
   the part's remaining pixels whose centres that collider held, keeping its friction, restitution, groups and hooks
   (`damage.rs` `reshape`, the rectangles from `lib.rs` `cuboids`, the same merge `colliders()` uses for plain
   bodies). Chosen over rebuilding from the whole mask because the hull's drawn track pixels reach about 5 cm past
   the belt capsules: rectangles there would meet the ground before the belt and take the tank off its traction.
   Chosen over trimming the drawn shapes because a hull is not convex once holed, and a compound of rectangles is
   what plain bodies already collide as. The belt colliders (sprocket, idler, runs, shoes) stay as drawn, a recorded
   limit. An undamaged part is untouched; after its first edit a hull's belly between 0.48 m and the hull poly's
   lowest pixel row rises to that row, harmless since the road wheels fill it. The collider count is kept (one
   compound per drawn shape), but rapier swap-removes, so per-collider indices may reorder (only the harness's
   `track_contacts` reads them). CCD's reset key (`ccd_seen`) is invalidated so the solver sees the new shapes.

8. **A struck vehicle weighs its parts** (#262). After each part edit `Vehicle.weight_n` (the drive's traction cap,
   `max_tractive x weight_n`) is set to the sum of its hull's, stations' and gun's masses times g (`damage.rs`
   `reweigh`). Drawn, that sum is the class's mass by the slice's share, so an undamaged vehicle's value is as it was;
   only damage recomputes it. Debris of the vehicle does not count: it is no longer carried.

9. **A round that stops in a body stays there** (#262). Its units go into a debris body of one steel pixel holding
   exactly them (`Bodies::lodge`, `Matter::body_lodge`, default none), not world matter: a world pixel, like a body's
   cell, holds its material's density, and a round's mass is any. Steel for any round, a GAME CHOICE (the table has
   no tungsten; the units, not the material, carry the mass). It sits in the last cell the bore holed (the step
   before the one it stopped in), else just before the body, on that body's grid and turned with it, so it is not
   born inside pixels it would collide with; it is in the vehicle's group where the body is a part. At rest, because
   the round was stopped to rest and the body already took all it lost, so momentum stays exact. The round's own
   units go to 0 and the flight books them as `lodged_units`, one of `owned_units()`'s owners (the shell's objects
   ledger JSON gains it), so `source_units == owned_units` holds. Where the shell keeps no such matter (`Open`
   without damage) the round is retired as before.

Known limits, recorded: belt colliders do not shrink with their pixels; a lodged round is a loose pixel in its hole,
not part of the body it stopped in (it falls out under gravity once the hole lets it).

## What will be measured

- Unit test (jp-play + jp-bodies, CPU, no GPU): a round of the rifle row at a parked MBT hull at rest, no gravity;
  hull momentum change against the round's momentum change, tolerance 1e-3 relative.
- Unit test: a blast beside a hull; hull impulse against the sum of the rays' momentum that stopped on it.
- Unit test: the firing host is not hit at the muzzle; the same round turned back at its host is.
- GPU: mount-check gains "Tank 1 shoots Tank 2" (Tank 2's hull speed rises).

## Status

- Step 1: this plan (a45125b).
- Step 2 (694cabb; `cargo check -p jp-play -p jp-bodies` clean; no unit test yet, gate not run, not on the GPU):
  `crates/bodies/src/hit.rs` (`Bodies::hit_at`, `Bodies::impulse_at`, `Hit`); `Matter::body_hit` and
  `body_impulse` (crates/play/src/lib.rs, defaults none) with the GPU shell's impl (crates/webgpu/src/strike.rs);
  `crates/play/src/hits.rs` `meet`: marches a round's path for the tick against the bodies up to the first matter;
  on a body it stops the round at cos > STOP_COS or turns it with the ground's ricochet keep; the body gets
  m(v_in - v_out) at the point; sparks. Wired into `Flight::step` before `strike_wet`. `Round.host` is set by
  `host_fire` and cleared on the first march step outside every body; fragments carry no host. The impact.rs
  ricochet constants and `cells::{sparks, spark_count}` are now pub(crate).
- Step 3 (b17e634): unit tests in crates/play/src/hits_tests.rs (now crates/play/src/hits_tests/, #262). Two MBTs at x10, 20 m and 60 m, g 0, the rifle row
  (4 kg at 2846 m/s, spread zeroed): the round stops on the second tank, which takes 1362.81 N s, the slice share 0.11811
  of the 11538.46 N s the round lost (to 1e-3; the strike's `p_lost` agrees to 1e-4); the firing tank's momentum is
  unchanged across every fly step (exactly 0). Host exclusion: from inside its own barrel outward a round meets
  nothing and forgets its host; turned back at its gun from 5 px out it meets it; with no host it meets the barrel.
  Found and fixed: `impulse_at` gave a vehicle's slice the whole round's impulse; it now takes the slice share, as
  mass and recoil do (`Bodies::share_of`, `host_of`).
- Gate green at b17e634: fmt, clippy, clippy-wasm, tests 246 passed, 0 failed, 5 ignored.
- Step 4, blasts (e3c6074): crater rays stop at a body pixel (blast.rs `march`); `blast::push` gives each body a ray
  meets `P0/RAYS sin(atan(D/2r))` along the ray, `P0 = (2 W E_air)^(1/2)` (snowplow, a lower bound; #114's
  scaled-distance impulse would replace it), out to `PUSH_MAX_PX` = 256. Test: 1 kg with 2 MJ of air share at x 14, 10
  and 6 m, the MBT at 20: 42.81 N s (6 rays), 8.44 (3), 3.71 (2); the slice took its share to 1e-3; the tank behind
  untouched.
- Step 5, the penetration law (6dccdc3): `target_resistance_pa` column (materials, contract, steel 4.5e9, play
  `Props`); `Hit.kg_m3` (hit.rs: represented units over s^3, else body mass over pixels); hits.rs `bore`: Poncelet
  per half-pixel step over `dl fill`, stop below `SPENT_M_S`, exit along the line, glance under `GLANCE_DEG` from
  `HARD_PA` up; `Met.bored_m`. Tests: Lanz-Odermatt band, tungsten 25 mm at L/D 15 and 25, 1.4/1.6/1.8 km/s: ours
  279/329/376 mm against 237/295/343 (L/D 15) and 466/548/627 against 352/438/510 (L/D 25), 10 to 32 % deeper, band
  35 %. x10 main gun (4 kg, 2885 m/s, 57 mm) into a free steel plate at 1.5 cm pixels: 6 cm plate, out at 1642 m/s
  (the closed form to 1e-3), bored 0.060 m, the plate took 4969.1 N s = m (v_in - v_out) to 1e-3; 18 cm plate,
  stopped at 0.142 m (closed form within half a pixel), took 11538.5 N s. At 5 degrees to the face it glances,
  nothing bored. The MBT duel still holds (stops inside the slice, 1362.81 N s, round retired).
- Damage through `Bodies::edit`: deferred, reasons in the penetration-law section (joints lost, unrepresented
  vehicle masks re-massed, no shell transfer of removed matter). Follow-up.
- Step 6, the laser (31983d6): a ray stops at the first body pixel (checked once a world pixel, as the matter
  is); the body absorbs by its emissivity (steel 0.3) into the new `Ledger::body_j` and reflects the rest. Bodies
  hold no heat, so it is booked, not kept: no warming or cutting (follow-up, with damage). The shell's ledger array
  and viewer/laser.js `LEDGER` gain `body` before `blown`. Test: the 1 MW row on the 6 cm plate from 1 m: every ray
  stops at its face; 3000.0 J of the slab's 10000.0 J absorbed, the rest reflected, to 1e-9.
- Gate green at 31983d6: fmt, clippy, clippy-wasm, tests 251 passed, 0 failed, 5 ignored.
- Web build of 31983d6 committed (77c55fd) with docs/branches.md's `hits` section. Published with
  tools/branch-viewers.sh hits from ~/Projects/pixel-game-4; origin/hits's gpu/jp_webgpu_bg.wasm, jp.wasm and
  mt/jp_web_bg.wasm are byte-identical to public/b/hits/viewer/ (cmp).
- GPU checks at https://pixel-game-4.projects.localhost/b/hits/ (webgpu, apple metal-3): viewer-check exit 0 (120 fps,
  8.4 ms frames, sim/real 0.99); pad-check 87 ok, no misses; tank-check 19 ok (`?scale=10&start=tankfield`);
  mount-check PASS, no page errors.
- In the viewer, by hand (a scratch script, /tmp/hits-duel/duel.mjs, not kept): at tankfield x10 Turret 1 stands
  between the tanks and takes any low line from Tank 1 (its basalt base turns the round into the ground). With the
  turret removed and Tank 1 laid on a clear line to Tank 2 (55.5 px, 4.7 degrees): the 4 kg round stopped at
  (333.6, 51.6), Tank 2's front, speed 0; Tank 2's hull peaked at 0.125 m/s away from the shot, sampled each frame
  (the whole tank free would take 11486 / 55150 = 0.208 m/s; its tracks hold it on the ground).
- Follow-ups: bodies taking heat (the laser's `body_j`).
- #259, damage (built, the section above; unit tests green, GPU checks below): `crates/bodies/src/damage.rs`
  (`Bodies::damage`, `Damage`, `Bodies::joints_of`), tests in `damage_tests.rs`; `Body.edits`, and the jp-scene
  `Shape` cache rebuilds on it (keeping its contact history); `Mask::mass` of a mask with units weighs exactly its
  units (`sum u64 x KG_PER_UNIT`), so every body's `mass_kg` is its ledger; `Matter::body_damage` (default none,
  the GPU shell's in strike.rs); `hits::bore` collects the swept strip (`STRIP_MAX_PX` = 8, points 0.5 px apart and
  the edges, not the step it stops in) and `meet` calls `body_damage` after the impulse, `Met.holed` the count.
  Tests: jp-bodies `a_hull_struck_keeps_its_id_handle_joints_and_every_unit` (MBT x10 hull, 3 cells: same id,
  handle, 8 joints and colliders, only those cells empty, units before = kept + debris as u64, rapier mass to 1e-6,
  debris under 0.5 m/s ten ticks on), `a_barrel_cut_in_two_keeps_the_gun_and_sheds_the_muzzle`,
  `a_part_with_nothing_left_is_refused`, `a_placed_body_cut_through_keeps_every_unit`; jp-play
  `a_bore_strikes_out_the_pixels_it_crossed_and_keeps_every_unit` (x10 main gun round, 1.9 px half-width, through
  the 6 cm plate: rows 28..=32 x 4 columns = 20 pixels, the lower half keeps the id, 6 358 499 574 units across 3
  bodies before and after; 18 cm plate: 45 pixels, 9 columns blind against 9.5 px bored) and
  `a_round_holes_the_tank_it_meets_and_the_part_keeps_its_joints` (the duel with damage: it holes Tank 2's gun, all
  9 parts and their joints [8, 1 x 7, 1] kept, 6 513 779 786 392 units before and after).
  Gate green (258 passed, 0 failed, 5 ignored); web build eb1fc3c, published at /b/hits/ (the three wasm files cmp
  identical to origin/hits). GPU at https://pixel-game-4.projects.localhost/b/hits/ : viewer-check 0 (120 fps,
  8.4 ms frames, sim/real 0.98), pad-check 0 (87 ok), tank-check 0 (19 ok) and mount-check 0 (PASS, no page errors)
  at `?scale=10&start=tankfield`. In the viewer (scratch /tmp/hits-duel/hole.mjs, Turret 1 removed, Tank 1 laid on
  Tank 2): the round enters Tank 2's barrel end-on at (333.6, 51.6) and stops; `body_trace` shows body 17 (Tank 2's
  gun) at edits 1, 45 pixels left; 20 bodies (18 parts + 2 debris); the muzzle third is gone and its pieces lie on
  the ground under the tank's nose (stills in /Users/robin/Movies/jelly-hits/). `body_trace` lines now end with
  each body's edit count and pixels.
- #261, ricochet off a stand's foot (fixed): `Bodies::hit_at` took every cell outside its own mask as empty, so at a
  foot's bottom row the ground under it counted as face and the normal leaned 45 degrees down. `hit_at` now takes
  `matter(x_m, y_m)` from the shell (`jp_play::matter_at`: anything not empty, or past the world's edge) and also counts
  another body's pixel as filled. Test `a_round_skimming_the_ground_into_a_foot_is_not_turned_into_the_ground`
  (Turret 1 at x10 on basalt ground, the main gun's round half a pixel up): before, normal (-0.707, -0.707) and the
  round turned down; now (-0.832, 0.555), the foot-and-ground corner, and the round stops at the foot.
- Known limits of step 2: the rest of the tick's path after a body hit is not flown; a round that enters matter
  first goes to `strike_wet`, which does not see any body beyond the matter; breakable body materials are treated
  as unbreakable (they have no `target_resistance_pa`). A bore follows one body id: a round leaving the hull into
  the turret stops at the exit for the tick and bores the turret on the next.
- #262, follow-ups to #259 (in order; each step committed and pushed on `hits`):
  1. Colliders follow the pixels (design point 7). Tests (jp-bodies damage_tests.rs):
     `a_barrel_cut_across_no_longer_collides_past_the_cut` (MBT x10 gun, column 29 of 37 cut through: the tube at
     column 26 still collides, columns 29..37 on the tube row do not; before the cut all did) and
     `a_hull_with_a_hole_lets_a_body_in_if_the_hole_is_big_enough` (a 2 x 2 px steel block at 1 m/s into the hull's
     rear plate at hull row 9.5, g 0, 150 ticks, the pocket's debris removed: whole plate 0.000 m in, pocket rows 8..=10
     x columns 0..=3 0.600 m in (its 4 px depth), slot row 9 only 0.000 m). A 2D through-hole always cuts a part in
     two, so the hole is a blind pocket. The hull test keeps 6 colliders.
  2. Weight follows the parts (design point 8). Test `a_struck_vehicle_weighs_what_its_parts_kept` (MBT x10, g 9.81):
     drawn 63 900.182 N = parts 6513.779786 kg x g (to 1e-9); hull row 9 columns 0..4 struck and the gun cut at
     column 29: 62 779.165 N = parts 6399.506853 kg x g exactly, the drop equal to the 114.272933 kg of debris x g (to
     1e-9); the second tank's weight unchanged.
  3. A stopped round's mass stays (design point 9). Tests (jp-play hits_tests/damage.rs): `a_round_that_stops_in_a_tank_leaves_its_mass_there`
     (the duel with damage through `Play::fly`, ten ticks: bodies' + rounds' units 13 031 559 572 784 every tick,
     `source_units == owned_units` every tick, `lodged_units` = the round's 4 000 000 000, none retired; its body 1.12 px
     from the stop point, at rest, the stop point in the hole it bored in Tank 2's gun);
     `a_bore_strikes_out_the_pixels_it_crossed_and_keeps_every_unit` now counts the round (18 cm plate: lodged in a
     cell the bore emptied, at rest; 6 cm: the round keeps its units, nothing lodged);
     `a_round_holes_the_tank_it_meets_and_the_part_keeps_its_joints` counts the round's units in the debris.
  4. hits_tests.rs (531 lines after step 3) split into crates/play/src/hits_tests/: `mod.rs` (the `Open` mock shell,
     `duel`, `parts`, `host_p`, `plate`, `body_p`; 136 lines), `meeting.rs` (momentum to the tank met, the host spared,
     the blast push, the foot on the ground; 141), `penetration.rs` (Lanz-Odermatt, the plate bored, the glance, the
     laser; 115), `damage.rs` (pixels struck out, the tank holed, a round's mass left; 150). Same 11 tests, all green.
  Paused here at Robin's request (082735e, pushed; all four items done, jp-bodies and jp-play tests green, clippy
  clean). Not yet done, in order: tools/gate.sh; tools/build-web.sh and commit the wasm; from ~/Projects/pixel-game-4
  `tools/branch-viewers.sh hits`; cmp origin/hits's public/viewer/{gpu/jp_webgpu_bg.wasm, jp.wasm, mt/jp_web_bg.wasm}
  against ~/Projects/pixel-game-4/public/b/hits/viewer/; viewer-check, pad-check, tank-check, mount-check (tank and
  mount at `?scale=10&start=tankfield`, gpuwait first, each bounded); a before/after still of a holed hull in
  /Users/robin/Movies/jelly-hits/ under new names.

