# 0066 Impacts by force: a round is a body decelerated by what it is in

Status: proposed, 2026-10-26 (ticket pixel-game-4#36). Supersedes the energy model of ADR 0064; keeps its packed
ground, its debris materials and its cell-at-a-time breaking. Robin, 2026-10-26: *"do real physics to scale,
calculate force, motion etc"*; *"when a projectile hits e.g. particle matter it has to react realistically, not just
a simulated force, actually simulate the force of that projectile. make some assumptions and optimisations ofc but
generally speaking this is an entirely force-based world we're building here. even enemies will react similarly."*

The evidence and every number's status are in `docs/research/2026-10-26-impacts-and-enemies.md`.

## Context

ADR 0064 breaks ground when a round's accumulated energy reaches `impact_pa x s³`, a column tuned for feel. It
throws ejecta with 15 % of the break energy, capped at 6 m/s; it sets water moving at lost momentum over pixel mass,
capped at 2.5 m/s; it glances any solid over 30 MPa under 22° and stops an unbreakable one at cos > 0.8
(`crates/webgpu/src/strike.rs`, constants at the top). Each of those numbers is a feel choice or a guard. Rifle
rounds bury about 30 cm in sand; a measured 7.62 ball round goes 12.6 cm. The kick *sets* the velocity of whatever
the eraser rectangle holds, from a particle map that can be frames old, so momentum handed out is not the momentum
lost. Grenades bounce in the page with fixed coefficients and never meet water or sand (review finding 6, #19).

Engine-design G11 now asks for masses in kg, forces integrated at `tick_s`, no assigned velocities and
momentum-conservation tests.

## Decision

### The round is a body

A projectile is a record: `mass_kg`, `diameter_m` (frontal area `A0`), `strength_pa` (`Y_p`, the nose stress at
which it deforms), `area_cap` (how far its presented area can grow, mushroom and yaw together), `cd_air`. Rounds,
fragments, grenades and enemy blaster slugs are rows of the same record (G4, G5).

In matter it is decelerated by the target's resistance, every half-pixel step `ds`:

    σ  = R_t + B v + ½ C ρ v²             # stress on the nose, from the material in this half-pixel
    A' = A + (A0 area_cap - A) min(1, ds / length)   if σ > Y_p    # the nose flows
    F  = A σ                              # along -v̂ inside matter; see Contact for entry
    ΔE = F ds          Δp = F ds / v      # exact for a step short enough that v changes little
    v  = sqrt(max(0, v² - 2 F ds / m))

`R_t`, `B`, `C` and `ρ` are the material's (below). The round stops when `v² - 2F ds/m ≤ 0`; the stopping step
spends exactly the momentum left. In air it has `cd_air` drag and gravity, integrated at `tick_s` (ADR 0065 G5).

The law gives, with the material values below and nothing tuned per round: 7.62 ball into sand about 128 mm
(measured 126), 7.62 AP 198 mm (fit), 5.56 M855 about 108 mm, 5.56 into steel under 2 cm, water decay length 1.05 m
for 5.56, 0.5 g fragments into sand about 5 cm, a 0.23 kg grenade at 22 m/s a 2.5 mm dent.

### Contact, glancing and ricochet

On entering a material the nose is only partly immersed. The resistance acts on the immersed part, and its
direction is between the surface normal `n̂` and `-v̂`:

    f     = immersed fraction of the nose, 0 to 1 over one diameter of travel along -n̂
    dir   = normalize((1 - f) n̂ + f (-v̂))
    F     = f A σ dir

If the normal component of the round's velocity reverses before `f` reaches 1, the round has ricocheted: it leaves
with the velocity it has, having handed the target the impulse it took. The tangential component of the impulse is
limited by Coulomb friction, `|J_t| ≤ μ |J_n|`, with μ the material's `friction_angle_deg`. A dense, strong target
gives a large normal force on a small immersion and so a larger ricochet angle; water and sand give small ones. The
tests check the angle against Johnson-Reid (18°/√σ for water) and Soliman (about 7° for lead into sand). The
`GLANCE_DEG`, `HARD_PA` and `STOP_COS` constants go.

A body that cannot penetrate at all (a grenade on concrete) is the limit `f` stays near 0: it bounces with the
material's `restitution` on the normal and friction on the tangent, which replaces the page's fixed -0.35 and 0.8.

### Momentum goes where the round lost it

Each step's `Δp` (a vector, `-F dt`) goes to matter, all of it:

- **Loose pixels** (grains, liquid, debris) on the nose's half-pixel and its eight neighbours, by a fixed kernel
  (centre 1/2, edges 1/12, corners 1/24). Each gets an **impulse**, not a velocity: `Live::impulse(x, y, px, py)`
  adds `p / m_present` on the GPU, where `m_present` is the mass actually in the pixel at apply time. A stale map
  cannot make momentum, and an empty pixel returns its share.
- **Ground that holds** (static solid, packed ground not yet broken) passes its share to the world: the momentum
  ledger, counted per tick.
- **The entry splash**: in loose matter and liquid the cavity throws matter back out. The first ring of pixels around
  the entry gets an outward speed from Housen and Holsapple (dry sand: μ 0.41, C1 0.55), and the same total momentum
  is added forward to the pixels in front of the nose, so the sum is still the round's loss. Kinetic energy handed
  out (Σ p²/2m) must not exceed the energy lost, `ΔE`; if it would, the splash scales down. What is left over is
  dissipation, counted per tick (it can feed heat later, ADR 0045).
- **Enemies**: a step inside an enemy's skin hands `Δp` to that enemy, which splits it between the skin pixel (if it
  breaks off as debris) and the segment it is bound to (ADR 0067).

The ledger rows per tick: momentum to static ground, momentum unplaced (empty pixels, over limits), energy
dissipated. Across a hit, `Δp_round = Σ impulses applied + ledger`, within float error.

### Breaking

A solid pixel breaks by one of two criteria, both physical columns:

- **Stress** (brittle: plaster, concrete, brick, rock, ice, packed ground): the crushed radius around the path is
  `r_c = a sqrt(σ / σ_c)`, where `a` is the nose radius and `σ_c` the material's `compressive_strength_pa`: the
  stress falls from `σ` at the nose as `(a/r)²`, and the material is crushed where it still exceeds `σ_c`. The
  pixel's damage gains the crushed volume over the pixel volume; at 1 the pixel breaks. For a 5.56 at 940 m/s in
  30 MPa concrete `σ` is 1.4 GPa and `r_c` about 2 cm, so a 3 cm pixel along the path goes in one or two rounds.
- **Work** (ductile: steel, aluminium, armour, wood): the pixel's damage gains `ΔE` spent in it over
  `toughness_j_m3 x s³`. Steel takes 2.7 kJ a 3 cm pixel, so a 5.56 dents it and several break it.

Packed ground also unjams: if the impulse it receives would move the pixel faster than its `jam_speed_m_s`, it
breaks into its loose debris, which then takes the impulse. Breaking is a cell at a time and chips join only open
pixels, as in ADR 0064's revision. Debris stays cohesionless until the jam lands (docs/learnings/grains.md).

### The one stability bound

The solver must not be handed a pixel faster than it can carry:

    v_solver = substeps_affordable x cfl x cell_m x tick_hz

`substeps_affordable` comes from data/budget.toml (the substep cost that fits the 10 ms frame, ADR 0040); `cfl` and
`cell_m` from settings.toml. At a 3 cm pixel with 4 affordable substeps it is 58 m/s; at 1.5 cm, 29 m/s. This is a
derived bound (rule 7.2), not a feel cap. When an impulse would give a pixel more than `v_solver`, in order:

1. The kernel grows (3x3, 5x5, then 7x7, the ceiling) to share it among more mass.
2. A loose pixel that would still be too fast is lifted out of the grid and flies as a fragment in `jp-play`, a
   body with its own mass and velocity under the same air drag and the same march, and returns to the grid with
   `place_moving` in an open pixel once it is under `v_solver` (ADR 0064's chips already fly this way in the page).
   At most `lift_per_tick` a tick (data, starting at 64), counted.
3. What still cannot be placed is unplaced momentum in the ledger, logged with the pixel and tick. At the 3 cm pixel the H&H splash from a
5.56 is 8.6 m/s in the first ring and nothing reaches the bound; at 1.5 cm the first ring wants 47 m/s and the
kernel spreads it. EJECT_MAX_M_S, EJECT_SHARE and SPLASH_MAX_M_S go; WAKE_PX is replaced by the kernel.

The viewer guard (pause past 30 m/s for 0.5 s, past 200 m/s at once) reads `v_solver` instead of 30.

### Materials

`impact_pa` is removed. New columns in data/materials.toml, all SI, each with a source in the row:

| Column | Meaning | Source |
|---|---|---|
| `resist_pa` | `R_t`, resistance at zero speed | Forrestal `S f'c` for concrete, plaster, brick, rock; cavity expansion `(2/3) Y (1 + ln(E/3Y))` for metals; bearing strength for soils |
| `resist_linear_pa_s_m` | `B` | Moxnes 2016 (form); fitted to the 7.62 AP depth for sand |
| `resist_drag` | `C` | 0.65 sand and soils (Moxnes), 0.30 water and gel, 1.0 solids |
| `compressive_strength_pa` | `σ_c`, the stress criterion | handbook values per material |
| `toughness_j_m3` | the work criterion | from yield, ultimate strength and elongation |
| `jam_speed_m_s` | packed ground's unjam speed | to be measured: the speed at which a placed grain leaves its neighbours (grains.md) |

`youngs_modulus_pa` stays the softened engine value for the solver; the real modulus used for metals' `R_t` goes in
the row's comment with its source. `density_kg_m3`, `friction_angle_deg` and `restitution` are already physical and
are used as they are.

Starting values (the research doc says which are checked):

Density stays each row's `density_kg_m3`; the two new materials give theirs.

| Material | R_t | B | C | σ_c | toughness |
|---|---|---|---|---|---|
| sand, packed sand | 1 MPa | 6.5e5 | 0.65 | 1 MPa packed, 0 loose | - |
| soil, loose soil, packed soil, sod, turf | 2 MPa | 6.5e5 | 0.65 | 2 MPa packed | - |
| gravel, packed gravel | 3 MPa | 6.5e5 | 0.65 | 3 MPa packed | - |
| water, brine | 0 | 0 | 0.30 | - | - |
| plaster | S f'c at 5 MPa | 0 | 1.0 | 5 MPa | - |
| concrete | 390 MPa | 0 | 1.0 | 30 MPa | - |
| brick | S f'c at 20 MPa | 0 | 1.0 | 20 MPa | - |
| steel | 1.1 GPa | 0 | 1.0 | - | 100 MJ/m³ |
| wood | 10 MPa | 0 | 1.0 | - | 5 MJ/m³ |
| gel (new, test material, 1040 kg/m³) | 3 MPa | 0 | 0.30 | 6 MPa | - |
| aluminium plate (new, 2700 kg/m³) | 1.0 GPa | 0 | 1.0 | - | 35 MJ/m³ |

The soil and gravel strengths are bearing-strength estimates; the rest of the liquids and solids (oil, tar, honey,
ice, snow, salt, rock, lava) take values by the same rules when a test needs them.

Concrete's S formula is fitted for 13 to 100 MPa; plaster and brick extrapolate it and are flagged. Projectile rows
go in `data/guns.toml` (ADR 0065 G1) under `[[projectile]]`: 5.56 M855 (4.0 g, 5.7 mm, 940 m/s, Y_p 0.2 GPa, cap
1.7), 7.62 M80 (9.65 g, 7.82 mm, 845 m/s, 0.2 GPa, 1.7), fragment (0.5 g, 4.5 mm, Y_p 1 GPa, cap 1), grenade
(0.23 kg, 55 mm, cap 1).

### The code

The march moves into `jp-play` (#14) with one projectile owner (#19), in lockstep at `tick_s` (#17):

- `crates/play/src/projectile.rs`: the record, the per-tick step in air, and `march(p, matter, dt)`.
- `crates/play/src/resist.rs`: the force law, contact and the breaking criteria, pure functions of a material row
  and a state. No engine types.
- `crates/play/src/handoff.rs`: the kernel, the splash, the ledger.
- `crates/play/src/lib.rs`: `trait Matter { fn at(&self, x, y) -> Cell; fn impulse(&mut self, x, y, p) -> Placed;
  fn break_cell(&mut self, x, y) -> Debris; fn ledger(&mut self, row) }`. `Cell` gives the material, its state
  (static, packed, loose, liquid, body id) and the mass present when the query can know it.
- GPU `Live` implements `Matter` in crates/webgpu: `impulse` is a new eraser word (add momentum, not set velocity),
  in the same rectangles under the same `ERASE_RECTS` limit; past the limit the impulse returns unplaced and goes
  to the ledger. A CPU oracle implementation of `Matter` lives in jp-play's tests over a plain grid.
- `strike.rs` keeps only the wasm glue: it builds the `Matter` adapter and returns events to the page. `kind()` reads
  the authoritative ground, not the loose map (review finding 3).
- Rounds, fragments and grenades are all stepped by `jp-play`; the page draws them and plays sound. One loop bound
  per projectile per tick, `march_steps_max = ceil(v_max tick_s / (s/2))` for the fastest row, counted in the
  ledger if reached (the old uncounted 4000).

### Order of work

1. Material columns and projectile rows, with the old `impact_pa` kept beside them until step 4.
2. `resist.rs` and `projectile.rs` with native tests on a plain grid: depths, decay length, ricochet bands.
3. `handoff.rs` and the ledger, the conservation test.
4. `Matter` for `Live` with the impulse word; strike.rs reduced to glue; `impact_pa` removed.
5. Grenades and fragments through the same march; the page's bounce goes.
6. Bands updated (below) and the game harness rerun.

## Measures (physical laws are the tests)

Native, `cargo test -p jp-play`, on the CPU `Matter` over a plain grid at 3 cm and at 1.5 cm:

| Test | Band |
|---|---|
| momentum across any hit: `Δp_round - Σ applied - ledger` | under 1e-4 of `|p0|` |
| kinetic energy handed out | ≤ energy lost, every step |
| 7.62 ball into a deep bed of sand, normal | 126 mm ± 30 % |
| 7.62 AP into sand | 198 mm ± 20 % |
| 5.56 M855 into sand | 8 to 18 cm (anecdotal band, to tighten when FM 5-103 or Børvik 2015's numbers are found) |
| 5.56 along 3 m of water | speed falls to 1/e in 0.8 to 1.4 m |
| 0.5 g fragment at 1500 m/s into sand | 3 to 8 cm; into water, stops within 0.5 m |
| ricochet off water, lead round | skips under 4° to 8° grazing, enters above |
| ricochet off sand | skips under 5° to 10° |
| 5.56 into steel | stops inside one pixel; momentum to the ledger as static ground |
| no grid pixel handed a speed over `v_solver` | zero violations; lifted and unplaced counts reported |
| everything finite | no NaN or infinity in any state after 10,000 random hits (seeded) |

Game bands that change (data/game-bands.toml, owned by the harness agent): `vmax_peak`'s 12 m/s becomes
`v_solver`; `ejecta_p90` and both `flight_peak_m_s` bands lose the "inside the 6 m/s cap" reason and take H&H
ranges at the scenario's pixel size; `water_peak_m_s` loses the 2.5 m/s cap; `rifle_cells_per_shot` should fall,
since rounds stop at half the old depth; `splash_px` is re-derived from the splash energy. New: `momentum_ledger_share`
(unplaced over total, under 1 %).

## Budget

The march is CPU and small: a 5.56 crosses at most 1000 half-pixel steps in a tick at 3 cm, each a few dozen flops
and one `Matter` query. A burst of 20 rounds and a grenade's 200 fragments is about 50k steps a tick, well under a
millisecond native. GPU cost is the impulse words in the eraser rectangles already paid for; the kernel can grow
the word count by up to 49 per step, which is why `ERASE_RECTS` is a counted limit.

## Consequences

- Rounds bury half as deep, water slows them over metres instead of 30 cm, and splashes and ejecta come from the
  momentum the round actually lost. Some of ADR 0064's look (the 6 m/s spray) will be smaller at 3 cm and larger at
  1.5 cm, because that is what the physics gives at each scale.
- Breakage depends on two strengths a material really has, so a new material needs handbook values, not a feel pass.
- The ledger makes every place momentum leaves the simulation visible; a large share is a bug to chase.
- Not modelled yet: yaw in gel and water (rounds go sideways after a neck; the area cap stands in), shattering of
  ball rounds on hard targets, heat. Each is a later row or column, not a change of law.

## Revision, 2026-10-26: as built (branch impacts-force)

What the build settled that the proposal left open or got wrong:

- **No rebound once the nose has flowed.** A body whose area has grown past its strength turns off a rigid face only
  while it has not flowed; after that it stops or goes on in.
- **Grains have no strength at the surface.** Before the nose is a diameter into loose grains the stress is the
  inertial term only, `C rho v^2 / 2` (`resist::surface_stress`): grains' strength is friction under overburden and
  grows from zero with depth (Katsuragi and Durian 2007, Nature Physics 3:420). `R_t` and `B` are fitted to bulk
  penetration. With them at the surface lead skipped off sand under 2 degrees; without them the critical angle is
  6.5 (7.62) to 9.8 (00 buck), against Soliman, Reid and Johnson's about 7 for lead.
- **A rigid turn at the surface leaves the surface.** A body turned outward at zero depth is moved off along its new
  velocity and its contact reset, and counts as a ricochet; before this it slid along inside the first pixel with the
  resistance off (`rigid && pn_in > 0`).
- **The splash budget counts ground.** The forward balance of a splash lands on any pixel the kernel covers, packed
  ground included, which may unjam and break; the budget now counts every non-empty pixel's share, so the energy
  handed out as motion never exceeds the energy lost (it did by 4 % at 7.62 into packed sand at 1.5 cm).
- **Lifted pixels.** A lifted pixel's momentum is the body's while it flies and is counted where it lands (applied)
  or leaves (the new `departed` row, also for rounds that leave the world or age out); only its energy is counted at
  the lift. Past the world's edge holds whatever it is handed and never breaks or chips.
- **A round is handed to the matter under `v_solver`.** `v_solver = substeps_affordable x cfl x cell x tick_hz`
  (`data/budget.toml` `substeps_affordable = 4`; 28.8 m/s at 1.5 cm): a lifted pixel or chip slower than it rejoins
  the solver; nothing is handed a faster speed.
- **The impulse word.** On the GPU an impulse is an eraser rectangle with word `(px, py, 2, 0)`, momentum over
  `rho_ref s^3`. `impulse_sum` adds `(1 + d)` of each particle inside to a per-rectangle sum (fixed point, a 1024th),
  kept at the end of the tally because pour.wgsl is at Chrome's ten storage buffers a stage; `leave_count` adds the
  momentum over that mass to each particle's velocity; `leave_commit` clears the sums. With no particle there by
  then (the game's loose map is a few frames old) the momentum is lost and not counted: a known gap, to close with a
  readback of the empty rectangles.
- **`fly()` record 3** is a chip of broken ground: `3, x, y, vx, vy, material`. The demo counts it and the recorder
  files it with the tick's impact. Grenades report their body's position.
- **A grenade bursts on the tick nearest its fuse**, not a tick late to rounding.
- **Bands corrected from the research note.** A fragment in water: the note's 6 cm does not follow from its own law;
  `L = 2m / (C rho A)` gives 0.21 m, and the test asks under 1 % of the energy past 0.5 m. Steel: 2.4 to 2.6 cm at
  both pixels, the band is under 3 cm (the note's 1.5 to 2 cm is the crater, not the dent the march measures).
  7.62 off water: Johnson and Reid's law for the sphere of the same mass per presented area, 2.9 degrees, within
  20 %.
- **`impact_pa`** leaves the page's materials JSON. The column stays in `data/materials.toml` and the materials crate
  while `crates/harness/examples/debris.rs` (ADR 0064's prototype) reads it; drop both together.

Open after the build (game harness on the branch viewer, 3 seeds):

- `cover`: 7 of 10 rifle rounds through 45 cm of packed sand, median depth 0.28 m, as before the change. One round
  goes about 11 cm (the law's 103 to 118 mm); each breaks 2 x 2 px cells, 3 cm wide against a 5.7 mm bore, and the
  chips leave the bore, so the next round finds a tunnel. The cavity should mostly close behind the round.
- `settle`: still 4.4 to 5.4 s after the last blast against 3 (before: 2.15); the rubble stops moving by the end.
  Not diagnosed.
- Unchanged from master: `walk`, `fire-recoil`, `blast-ground`, `pool`. Now in band: `blast-wall`, `mass`.

## CPU backport

The CPU sim is the oracle and frozen (ADR 0035), but this rule lives above both: jp-play's `Matter` has a CPU
implementation over `sim.world` (impulse: add `p/m` to the particles in the pixel; break: the existing CPU erase),
used by the native tests. A row for docs/backport.md: *impacts by force (ADR 0066, proposed): the march, breaking by
stress and work, the impulse hand-off | planned | planned | small: jp-play is engine-free; CPU `Matter` is the test
oracle*.
