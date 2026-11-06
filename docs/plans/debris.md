# Debris and sparks (pixel-game-4#206, after #144), branch `debris`

Hand-over. Robin's voice note of 6 Nov: too many sparks, they pass through everything; a spark is an object; debris
falling into water should be real particles that float or sink; small cosmetic bits should stay a few seconds and fade
slowly; the smoke stays.

## Changes (#206)
- c1825da Sparks counted at the source. `sparks_per_hit` per material in data/materials.toml (rock 1.0, concrete 0.6,
  packed gravel 0.4, brick 0.3, steel 5.0; everything else none) is the mean for a 5.56 round's whole energy, 1620 J.
  A strike throws in proportion to the energy it dissipates there (Finney et al. 2013, USDA RMRS-RP-104), +-40%, then
  dithered. The SPARK event's sixth number is the struck material. `material_at(x, y)` and the physical columns
  (density, friction, viscosity, c, k, emissivity) go to the page. `public/viewer/motion.js` is the one set of laws
  for every overlay piece: gravity; Schiller-Naumann drag floored at Cd 1 (Hoerner); Archimedes with added mass 0.5
  (Batchelor); a march of at most 1 px a step against the occupancy map; a bounce by the struck row's restitution and
  Coulomb friction; rest under sqrt(2 g px); cooling by Ranz-Marshall convection plus radiation.
- 00daee7 `public/viewer/sparks.js`: each impact spark is an object. It flies, bounces and slides by motion.js, cools
  from 1000-1500 C, and is gone under the Draper point (525 C). It dies at once in a liquid (quenched) and is never
  drawn inside matter. Debris that reaches a liquid floats or sinks by its density against the liquid's, with drag from
  the liquid's density and viscosity. Dust lives 3-4 s and fades over 2. Muzzle and tracer flecks are halved and are
  killed on matter.
- 357039e A piece in a liquid gets 20 s to reach the bottom before its clock starts. A 2 mm concrete chip sinks at
  ~0.2 m/s, so a 2 m tank takes ~10 s. One still carried after that is `adrift`.
- 1a63909 Sparks come from every bored entry, by what the round met, not only from strikes with no other events.
  This is what gives concrete its occasional spark. Law test `concrete_throws_a_spark_now_and_then_and_soil_none`.
  The draw keeps a colour string per fade step: this paid for the longer lives.

## Sparks from a rifle burst (25 rounds, 2 s hold), before (7e3d9b7) and after
| Target | Before: sparks per round | Before: inside matter / crossing | After: sparks per round | After: per strike | After: inside / crossing |
|---|---|---|---|---|---|
| Steel plate, level | 17.9 (18 every strike) | 827 / 618 of 20139 drawn samples | 4.9 | 3-7, median 5 | 0 / 0 |
| Steel block, 10 deg below | 52.2 (8 to 296 a strike) | 46086 / 1079 of 50509 | 2.8 | stops 3-7, glances 1-4 by energy | 0 / 0 |
| Concrete block, 10 deg below | 8.6 | 8172 / 382 of 9686 | 0.38 (rock floor 6, concrete 3) | 0-2, 18 of 24 none | 0 / 0 |
| Concrete over water, level | 0 | - | 0.16 | 0-1, 21 of 25 none | 0 / 0 |
| Soil | 0 | - | 0 | 0 | - |

- Spark life, steel: median 1.5 s on the block, 0.28 s over water (80 of 122 quenched); capped at 2 s for sparks
  lying in still air (cooled 42, capped 28 of 70). Start temperature median 1240-1280 C.
- Muzzle flecks went from ~125 to ~50 a burst, tracer flecks from ~105 to ~37.

## Debris in a liquid (oil on water start, the block above the surface)
| Block | Outcome | Time from entering liquid to rest |
|---|---|---|
| Concrete (2400) | 480 sank to the bottom, 100 landed on dry matter, 0 adrift | median 7.9 s, max 10.4 |
| Gravel (from the crater) | 255 sank, 0 adrift | median 10.1 s, max 12.6 |
| Wood | 443 floated | median 0.45 s, max 2.0 |

Every piece settles and then stays 3 s and fades over 2 s (Robin: "stay for a few seconds before fading slowly").
None ended inside matter. Accounting balances: events = traced + dropped over the cap, 0 alive at the end. 1-6 of
900 crossed matter between two tick records (the check interpolates a straight line, so a bounce inside a tick
counts as a crossing).

## Frame cost (rifle, 10 deg below, 2 s hold, 3 runs alternating, branch now vs after, tick + draw mean ms)
- Steel: before median 0.490 (0.440-0.521), after 0.485 (0.438-0.586).
- Concrete: before 0.454 (0.444-0.477), after 0.437 (0.408-0.506).

No worse than the branch was. The first after build was +0.06 (concrete) and +0.19 (steel), from longer-lived pieces
building a colour string each frame; 1a63909 fixed it. The frame was 8.33 ms in every run.

## Where debris uses its own rule, not a material property (for #208)
- Air has no row in materials.toml: the air film constants (600 K, Incropera A.4) and air density are in motion.js.
- Drag is floored at Cd 1.0 for rough chips (Hoerner). Added mass is 0.5 for a sphere.
- Sparks: the starting temperature (1000-1500 C), the size range (0.3-1 mm), the Draper cutoff and the 2 s life cap
  are spark constants. The round's own material is not in the table, so a spark takes the struck material's row
  and the energy scaling only.
- A resting spark does not heat what it lies on: heat flows only out to the air or liquid.
- Granular rows have no restitution and default to 0. The floor's row is the contact fallback when a struck pixel
  has none.
- `liquid_trail` (bubbles) only on entry, not every step in the liquid.
- REST_S, FADE_S, WET_S and FLIGHT_MAX_S are game timers. Dust is non-interacting except that it stops on matter, and
  its grain mass is a constant.
- Muzzle-flash and tracer flecks are drawn effects, not objects (they die on matter but do not bounce).
- A liquid's own droplets fly hidden while inside their liquid and rejoin the first liquid they reach.
- The `sparks_per_hit` magnitudes come from Robin's counts (steel 3-8, rock-like 1-2 at most and often none). The
  sources (NIOSH RI 7713/7930, Finney 2013) give which materials spark and the energy scaling, not counts.

## Remainder
- Concrete sparks are often seeded under the crater's rubble (3 of 9 buried in the block run). They are never drawn
  there, but those are lost.
- Ricochets off steel throw only their share of the energy (1-4 sparks), so a burst at an angle averages under 3 a
  round. That follows the source.

## Checks
- `cargo test -p jp-play --test laws`: 21 pass. Gate: see the hand-back.
- Stills (before/after): ~/Movies/jelly-debris/before206-{steel-water,concrete-water,steel,concrete,soil}.png and
  after206-*.png. The `-after` ones are 1.5 s after letting go.

---

# Earlier: debris landing and rest (pixel-game-4#144)

Hand-over. JS only (`public/viewer/debris.js`, `tools/debris-check.mjs`); no wasm rebuild.

## Changes
- 24bcd5d trace hook (`globalThis.jpDebrisTrace = {rec:[], occs:[]}`).
- 4082ce8 unbury seeds along their direction of travel (then straight up, else drop), 1 px substeps, land and rest 3 s then fade 1 s, flight capped at 4 s.
- 7e3d9b7 a piece on an open pixel is `out` at once. Before this, an unburied seed whose first step went into solid kept `out=false` and flew through matter unchecked until the flight cap: that was the whole "ended inside matter" remainder (58 sand, 25 soil, 81 snow).

## Results (rifle 10 deg below level, one run each, 900 pieces = FRAG_MAX; baseline counted 1600)
| | Sand before | Sand after | Soil before | Soil after | Snow after |
|---|---|---|---|---|---|
| Landed | 1398/1600 | 900/900 | 1398/1600 | 900/900 | 900/900 |
| Seeded inside matter | 1165 | 643 | 1136 | 654 | 699 |
| Landed on open pixel | 1334 (soil) | 890 | 1334 | 888 | 898 |
| Open pixel, solid directly below | 1148 | 732 | 1123 | 728 | 776 |
| Open pixel, solid in any of 4 neighbours | - | 899 | 1364 | 897 | 900 |
| Ended inside matter | 888 | 0 | 844 | 0 | 0 |
| Crossed 1-2 px of matter | 140 | 4 | 158 | 10 | 10 |
| Never landed | 202 | 0 | 202 | 0 | 0 |
| Rest median / max | 0.70 / - | 4.0 / 5.46 s | 0.68 / 0.87 | 4.0 / 5.66 s | 4.0 / 4.01 s |
| Released again after landing | - | 100 | - | 201 | 0 |

Snow before: the baseline run produced no number (its output file has soil only). Laser into snow: the laser throws no debris (0 pieces), so there is nothing to land.

Rest of 4.0 s is REST_S 3 + FADE_S 1, measured to the last record. Max 5.5-5.7 s is pieces released by a slumping pile and landing again.

## Remainder
- Open pixel, solid directly below is 81-86% rather than ~100%: the rest land beside a wall or diagonal (any of 4 neighbours: 99.9-100%). Hits resolve against the vertical first, else the wall.
- Crossed 1-2 px: 4-10 of 900. The check interpolates a straight line between two tick records, so a bounce inside the tick looks like a crossing; not confirmed as a real tunnel. 0 was not reached.
- Pieces never expire: none. Landing resets `f.t`, and re-release only happens when the 8 neighbours are empty; max rest 5.7 s, no loops.

## Frame cost (burst, sand, rifle, 2 s hold; branch vs master viewer, 3 runs alternating, other agents on the GPU)
Frame 33.3 ms on both (30 fps vsync-bound) every run, max 35.3-37.4.
- debrisStep mean ms: branch 0.058 / 0.108 / 0.102 (median 0.102), master 0.062 / 0.048 / 0.037 (median 0.048). Max 0.8-1.5 ms on both.
- debrisDraw mean ms: branch 0.293 / 0.467 / 0.422, master 0.277 / 0.229 / 0.211 (pieces live longer). Occupancy reads 0.47-0.83 vs 0.52-0.84 ms.
Roughly +0.05 ms step and +0.2 ms draw per frame: no change to the frame interval.

## Checks
viewer-check.mjs against https://pixel-game-4.projects.localhost/b/debris/: passes (992 particles after 3 s).
Stills: ~/Movies/jelly-debris/after2-{sand,soil,snow}[-after].png against before-*.png.
