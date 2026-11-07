# Twin Peaks mode (`?twinpeaks`), branch `twinpeaks`, pixel-game-4#204

## Status, 7 Nov: merged with train at 0d00e29c

Merge fabea87e: Body has train's `edits` and this branch's `path`; `insert` takes the path and train's edit and
debris pieces pass `None` (so a struck or edited paddle's pieces are ordinary dynamic bodies, as before); the coupling
rebuilds a shape on each edit (train) and still gives a driven body mass 0; the start's `apply` keeps train's tank
call (no `SCALE >= 10` test) and adds the paddle. Gate green, 295 passed, 0 failed, 6 ignored. Viewer 37b053ce,
published, the three wasm files cmp equal. Checks on https://pixel-game-4.projects.localhost/b/twinpeaks/ all exit 0:
viewer-check, pad-check three times, tank, mount at x10 and x2.5, artillery, twinpeaks-check, twinpeaks-sea.

Open, needs a call: train's default world scale is x2.5 (ADR 0107), so `?twinpeaks` now opens at a 3.75 cm pixel.
The paddle runs its path exactly in pixels (span 12.0 px, about 15 px/s at peak, per frame series) but its stroke is
22.5 cm and it peaks at 0.57 m/s; at `&scale=1` it peaks at 0.23 m/s as designed. The sea is 2.6 m deep in a 14 m box,
so long waves go at 5.1 m/s, a 2.5 s period is 12.7 m long and the box's sloshing mode is 5.6 s; the 60 s series
below was measured at x1 and does not describe the default any more. Either the mode pins x1 or the period is
retuned for x2.5 (Froude: x sqrt(2.5), about 3.95 s, keeps the x1 swell's shape). The rest of the mode (corn slump,
pours) also runs at x2.5 by default now; the cases in data/cases/32-twinpeaks.toml run at x1 and still pass.

## Wave maker (7 Nov, #252): built and measured

Code: `jp-bodies` has a driven kind (`Bodies::add_driven`, `Path`, `Body::driven()`): rapier's
`kinematic_position_based`, `can_sleep(false)`, moved each rigid step by `set_next_kinematic_translation` along
`origin + stroke sin(2 pi n dt / period)`, n counting steps since it was added (so every run is the same and no
clock is needed). `Sim::add_paddle` (crates/sim/src/command.rs) makes one from a solid; `Coupling`
(crates/scene/src/bodies.rs) hands the GPU mass 0 and inertia 0 for a driven body, which `Live::set_bodies` already
reads as infinitely heavy (`inv` of 0), and skips the matter's push on it. `bodies.wgsl` is untouched. The wasm entry
is `view.paddle(material, x0, y0, w, h, stroke_px, period_s)` (crates/webgpu); starts.js `apply` takes a `paddle`
row (`['paddle', material, x, y, w, h, stroke, period_s]`; the stroke scales with density, the period does not), and the
viewer passes it only on the GPU path. "The viewer stepping the path" is therefore the rigid step the viewer already
runs each tick (webgpu `tick_once` -> `Coupling::tick` -> `Bodies::step`); no JS clock. The CPU path has no paddle.

The start "the purple sea": sea 70 rows deep from x 20 to the wall, a steel paddle 8 px wide and 100 px tall (above the
surface, so nothing overtops it) with its left edge at x 10, stroke 6 px either way, period 2.5 s. Why: the sea is 1.05
m deep, so long waves go at sqrt(g h) = 3.2 m/s; a 2.5 s period is 8 m long, longer than the 5.7 m box, so what the
eye sees is a travelling swell that bounces off the far wall (a standing-wave mix) rather than ripples. It sits off the
box's sloshing mode (2L/c = 3.6 s) so it does not build up. A stroke of 12 px peak to peak (18 cm) gives a swell of
about 12 to 18 px peak to peak (18 to 27 cm), clear on screen and gentle on the solver
(no runaway, peak speed 0.23 m/s). The sea starts 2 px right of the paddle's rest face so the first stroke pushes into
water and not through it. Not handled: erasing part of the paddle splits it into ordinary dynamic pieces
(the edit path in crates/bodies/src/edit.rs inserts its pieces with no path); saving a world with a paddle (the GPU path has no save anyway).

Tests: `crates/bodies/src/driven_tests.rs` (900 steps with a 1e6 N shove and torque every step: position error 0, velocity
within 0.005 m/s of the path's derivative, stroke 12 px) and `crates/harness/tests/gpu_wavemaker.rs` (GPU, 60 s: paddle
within 2.2e-8 m of its path, 26,600 particles at every sample, outflow 0 kg, all heights finite and in the box).
`WAVE_CSV=<path>` writes the series, `WAVE_SECONDS=<n>` shortens the run.

### 60 s surface measurement

Series: `docs/plans/twinpeaks/wavemaker-60s.csv`, every 0.1 s: time, paddle x offset (px), and the sea's surface height
(px above the floor) at three 20 px wide columns, near (world x 60), middle (200) and far (340), taken as particles per
column / 20 (one particle a pixel, so it is the column's mean fill height, which is what a wave reads as). Resting
height is 70 px.

| column | mean | p2p 0 to 10 s | 10 to 20 | 20 to 30 | 30 to 40 | 40 to 50 | 50 to 60 | dominant period |
|---|---|---|---|---|---|---|---|---|
| near | 69.56 | 13.2 | 8.5 | 6.2 | 7.2 | 6.2 | 4.9 | 3.75 s (weak, 1.5 px) |
| middle | 69.70 | 18.4 | 15.1 | 15.1 | 12.9 | 12.5 | 13.0 | 2.50 s (5.4 px amplitude) |
| far | 69.69 | 15.0 | 14.4 | 13.9 | 10.8 | 12.1 | 11.5 | 2.50 s (4.6 px amplitude) |

Mean upcrossings of the middle column: 23 cycles at 2.48 s on average (2.3 to 2.8), so the swell keeps the paddle's
period. Height settles to about 13 px peak to peak (20 cm) in the middle and 11 to 12 at the far end, down from 18 and
15 in the first ten seconds (the start-up slug). The window means stay 69.5 to 70.0 px (the 0.3 px under 70 is the
count method) from first to last ten seconds: no drift. No blow-up: the guard never fired in 60 s. Near the paddle the
column is mostly the paddle's own displacement, so it reads small and slow (a node of the box's mode). Mass: exact by
count (26,600 particles at every sample, outflow 0 kg); the paddle is not in the ledger (it never falls out and it
has no matter of its own to the solver).

Done after the measurement: gate green (247 passed, 0 failed, 5 ignored) at c0a5a65, wasm rebuilt and committed, published
with `tools/branch-viewers.sh twinpeaks` (the three wasm files cmp equal to origin/twinpeaks). `tools/viewer-check.mjs`
cannot run at `?twinpeaks` (it clicks water, which this palette lacks), so it was run on the plain
`/b/twinpeaks/` (pour 0 to 1048 particles, keys ok) and `tools/twinpeaks-check.mjs` passes on the mode. New
`tools/twinpeaks-sea.mjs` reads the paddle from `body_trace()` in the browser: 6 s, x 8.0 to 20.0 px (span 12, as the
path), peak 0.23 m/s, no page errors. Stills in ~/Movies/jelly-twinpeaks: `purplesea-swell.png`,
`purplesea-swell-full.png` (2560 x 1440 viewport; there is no fullscreen control), `steam-plume.png` (retaken). The
full still caught the sea at a calm moment about 9 s in (swell about 2 px at that column); the series, not the
still, is the measure. Steam-plume look change (hot shimmer) still proposed, not done.

Robin, voice note 6 Nov: "for Twin Peaks mode, which will be a URL parameter, there's only four materials. There's the
weird corn stuff. There's oil, there is coffee, and something else." The fourth was left to us: Douglas fir.

## What it is

`?twinpeaks` (or `?twinpeaks=1`) makes a session whose palette holds a few materials on digits 1 to 5 (the fir was replaced by the purple sea on 6 Nov, #252; steam still to come as the fourth, see Third round):

1. creamed corn, shown as "garmonbozia" (new: a liquid carrying corn kernel pieces, ADR 0099)
2. engine oil, shown "scorched engine oil" (#252; was crude, before that oil)
3. coffee (new: a liquid poured at 85 C, ADR 0099)
4. douglas fir (the existing `wood` row, shown under that name in this mode)

Everything else is off the palette, the right-button menu and the controller's Start menu; Start's scenario list
offers only starts made of these four. Tools are unchanged. Its settings live under their own storage key, so the
normal game's saved prefs are never overwritten. It asks for backdrop `lodge` (branch `lodge`, #203) through
`backdrop.use`, which ignores a name it lacks, so on this branch it falls back quietly to the stored backdrop.

## Decisions

- Creamed corn takes ADR 0086's shape (a liquid `carries` a grain): the cream is the liquid, kernels are two-pixel
  pieces held as one. A kernel is about 1 cm, a piece 3 cm by 1.5 cm; beans are the same stretch (1.2 cm bean, 3 cm
  piece). The kernels are what make it read as corn rather than custard, and it is data only, no engine code. A single
  viscous liquid would need per-particle speckle in the liquid look, which the look does not have.
- Cream rheology: US 4990347 (Rasmussen et al. 1991) gives cream-style corn K = 8.5 Pa s^n, n = 0.315 at 190 F
  (88 C). Taken to 20 C by Arrhenius at 9 kJ/mol (native corn starch dispersions 6.4 to 11.5 kJ/mol, MSU dissertation),
  a factor 2.0: K = 17 Pa s^n. The engine's shear-rate rows are a Cross step (ADR 0077); fit to the power law over
  0.1 to 10 /s: rest 110 Pa s, sheared 2 Pa s, critical rate 0.18 /s, exponent 1 (within 15 % over that range).
  Density 1080 kg/m3 from USDA FDC 11174's composition (water 78.7, carbohydrate 18.1, protein 1.7, fat 0.4 g/100 g)
  by Choi and Okos; c 3630 J/kg K the same way.
- Coffee: brewed, about 1.3 % dissolved solids, so water's properties at 85 C: 969 kg/m3 (+ a few for the solids:
  972), 0.33 mPa s (below the engine's 0.01 Pa s floor, so inviscid as water), c 4200 J/kg K, k 0.67 W/m K. Spawn
  temperature is the row's `temperature_c` (as lava's 1150 C and liquid nitrogen's -196 C): 85 C. #198 (spawntemp,
  unmerged) is a per-pour control and is not needed for this. Expansion: water's secant 85 to 20 C, 4.7e-4 /K.
  Boils at 100 C to steam as water does. Does not freeze (a phase pair needs its own frozen row).
- Douglas fir: `wood` is 500 kg/m3 (pine, 400 to 600). Douglas fir (coast) is specific gravity 0.48 at 12 % moisture,
  about 530 kg/m3 (USDA Wood Handbook): within 6 %, so the row stays and is named "douglas fir" in this mode only.
- Lodge: master has it since 24a45bf; the mode passes `saved.backdrop ?? 'lodge'` to `backdrop.choose`, which ignores
  a name it lacks, and `?backdrop=` still wins. Coordinator, 6 Nov: open on the lodge by default; give the three
  FACTS rows (master's palette is a list).
- The mode is `public/viewer/twinpeaks.js` (places, facts, starts, backdrop); viewer.js swaps PLACES, FACTS and the
  start names when it is on, and filters the radial. `prefs.scope('twinpeaks')` keys the settings
  `jp.prefs.twinpeaks`. The buttons keep the row name `wood` (prefs and checks pick by it); the list, the picked
  label and the radial show "douglas fir".
- Creamed corn and coffee go on GPU_LIQUIDS, so the normal game's radial lists them as it lists every offered
  material; they get no places on the normal palette.
- Burning: on master solids carry no heat (MATERIALS.md F8, ADR 0082) and wood does not burn (F05). So crude on fir
  burns as a fuel fire; the fir under it neither chars nor ignites. Not fixed here (it is the solid heat work); noted
  for Robin.

## Steps

1. Plan (this file). Done when committed.
2. Rows in `data/materials.toml` (appended, ids unchanged): creamed corn, corn kernel, coffee; ADR 0099. Cases in
   `data/cases/32-twinpeaks.toml`. Gate.
3. The mode in `public/viewer/viewer.js` (+ `prefs.js` key), GPU_LIQUIDS. build-web, commit wasm.
4. Publish, viewer-check both URLs, recorded data, stills, `docs/branches.md`, tix review.

## State

- Steps 1 and 2 done: rows, cases (all five PASS, numbers in ADR 0099), ADR 0099, branches and backport rows.
- Step 3 done: the mode is in, master merged (1af314c), gate green (191 passed, 0 failed, 3 ignored), wasm built
  and committed (8410974), published to /b/twinpeaks/ at d8df400.
- Step 4 done: viewer-check passes on the plain /b/twinpeaks/ (webgpu, all keys); `tools/twinpeaks-check.mjs` exit 0 on
  ?twinpeaks (palette, keys 1 to 4, a 2 s corn pour, radial, starts, lodge, prefs kept apart) and on the plain URL
  (28 places from water, no corn or coffee). The stock viewer-check cannot run on ?twinpeaks: it clicks water.
- Stills in ~/Movies/jelly-twinpeaks/ (1 to 7). The heat tool's fire on the fir shows no flame in 6 and 7: the fir
  carries no heat (F8), so the oil on it is not lit from it. Lighting the oil itself is untested.
- Waiting on Robin: the look, and whether the fir should burn (it needs solids with heat, F8).

## Second round (twinpeaks2 agent, 6 Nov): #204 crude and garmonbozia, #212 name card, #213 isometric lodge

1. Crude for oil, and "garmonbozia" for creamed corn (display only: the row and the button text stay `creamed corn`,
   tools pick by it). twinpeaks.js, twinpeaks-check, the case `twinpeaks/crude-on-coffee` (was oil-on-coffee; 14 s,
   bands unchanged: the flat-faced overturn takes 3 s to start at 0.5 Pa s and is level by 11 s, ends 12.57 / 4.98,
   PASS), ADR 0099, branches.md.
2. Name card: `public/viewer/namecard.js`, a heavy system serif bottom left of the play area on a pick by click, key
   or radial, held 1.2 s and faded 1.5 s, restarted by a new pick; reduced motion shows it and drops it, no fade.
   On in ?twinpeaks only (`namecard.enable()`); viewer.js `announce(id)` after a pick, `quietly()` for the palette
   rebuild's own clicks so a load or rebuild shows nothing.
3. Isometric lodge: references and the redesign in docs/plans/lodge.md; `public/viewer/backdrops/lodge.js`.

State: step 1 done (fc8183d). Step 2 done: the card's opacity sampled at 10 Hz holds 1.00 for 1.2 s and falls
to 0 by 2.6 s; key, palette click and radial each show it with the display name; a re-pick holds again; reduced
motion 1.00 to 1.9 s then 0.00, no steps between; none on load, none on the plain URL. twinpeaks-check asserts the
card. Step 3 done (d081a60): the lodge redrawn as a 2:1 iso corner from The Return's Part 2 stills, references,
design and how close each figure is in docs/plans/lodge.md. All three wait on Robin's look (`tix review` 212, 213).

## Third round (#252, 6 Nov): coffee (black), scorched engine oil, steam

Robin, 6 Nov: "twin peaks scene change coffee to coffee (black) and oil should be burnt engine oil (check spelling in
twin peaks lore) find a 4th liquid, not wood", then "actually make it steam. does that fit?". Lore: "scorched engine
oil" is the Log Lady's jar Cooper and Truman name in the season 2 finale, and it marks the Lodge entrance in
Glastonbury Grove. This supersedes "oil should just be crude" above.

1. Coffee is shown "coffee (black)" (FACTS and the name card); the row stays `coffee`.
2. The oil place is a new row `engine oil` (data/materials.toml, appended): used SAE 30, 880 kg/m3 (860 to 885 across
   new and used engine-oil blends, Acta Univ. Agri. Silvic. Mendel. Brun. 2013), 0.2 Pa s at 20 C (SAE 30 is about
   0.1 Pa s at 40 C; roughly double at 25 C, my estimate), near black. No boil or burn modelled. Still lighter than
   coffee (973). Shown "scorched engine oil". The case is `twinpeaks/engine-oil-on-coffee` (was crude-on-coffee).
   No existing row fitted: `oil` is kerosene (830 kg/m3, 3 mPa s), `crude` is 0.5 Pa s.
3. Steam: not placeable without new physics, so the fourth place is still douglas fir for now. How steam exists:
   there is no material row. It is a mass field in the air grid (slot STEAM, `air.wgsl`), made only when a row with
   `vapour = "steam"` (water, coffee) boils at 100 C; the heat pass moves that mass out of the matter into the air.
   It is shown only as fog once it falls below 100 C (hot steam is clear, ADR 0052), carries no volume (MATERIALS.md
   F1), and never condenses (F16). The palette places matter (particles); nothing lets a tool write into the air grid.
   What it would take: an air-source tool or a gas row that deposits steam mass at 100 C or more in the air cells under
   the brush (a heat.rs/air.wgsl input and a mass ledger entry so mass stays exact), plus a hot-steam look, since it is
   invisible above 100 C. Boiling the coffee with the heat tool already makes real steam.
4. Namecard and FACTS use the display names above.

### Steps 1-4 done (cbcc627 gate green, 6ddd7b4 wasm): engine oil and coffee (black) in, checks pass. Not done, restart here

Robin's later messages, 6 Nov, change the mode to FIVE places on digits 1 to 5: garmonbozia, scorched engine oil, coffee
(black), steam, purple sea. The fir is to go (it is still the 4th place; the check, FACTS, PLACES, STARTS and the doc
comments say four and must become five).

- Steam, "pour out steam like a liquid but gas; think of Jeffries as a kettle" (fact line e.g. "steam · water vapour at
  100 C · ask Jeffries"; a start "the kettle", steam rising over black coffee). Finding: no gas can be poured; pour.wgsl
  only offers particles. Vapour exists only as the air grid's STEAM mass, written by `hand_back` in heat.wgsl when a
  surface particle holds heat past its boil (`past_boil`, ADR 0057). Candidate with no new physics, to test first: a
  `steam` row = water with `boil_c` 100, `vapour = "steam"` and a spawn `temperature_c` of about 640 C, where
  c (T - 20) = latent 2.257e6 + c x 80 K, i.e. exactly the enthalpy of steam at 100 C, so the pour flashes to hot steam
  at the surface and mass and energy are kept. Unknown: it must reach an air-open surface before it flashes, and the
  2000 C guard and conduction into neighbours will change what the air gets. Measure with `air_steam_kg`, `mass_kept`,
  `temp_max_c` in a `twinpeaks/steam-pour` case. If it fails, what is missing is a source kernel writing STEAM mass
  into the air cells under the nozzle from the pour (air.wgsl + pour.wgsl + a ledger entry), i.e. new plumbing.
- Purple sea: water's row shown "purple sea" with a dark desaturated plum look in this mode only (like garmonbozia's
  shown name; "liminally purple, darkly tinted"), pourable like the others, a start "the purple sea" filling the
  lower world, kept waving by a kinematic paddle body at one edge on a sinusoid (period 2 to 4 s, a few px), no edit to
  bodies.wgsl (report if it needs one), no clamps. Measure surface height at three x over 60 s: no drift or blow-up,
  mass exact. Backdrop `purplesea` beside the lodge (own hand: dark plum sky, a small dark block on the horizon, faint
  sheen on crests), selectable where the lodge is, a still at default size and full screen, in twinpeaks-check.

### Fir dropped, purple sea in (6 Nov, #252)

The fir is gone from the palette and the starts (wood and its fir starts removed). `purple sea` is a row of its own
with water's constants and a dark plum look (data/materials.toml; water's own row is untouched, so the normal game
keeps its blue), on digit 4 for now; steam goes in front of it when it exists, making it digit 5. Starts: empty, a pot
of coffee, oil on coffee, the purple sea (a plain fill, no wave maker yet).

Wave maker, what the code says: a body is a dynamic rapier body (`RigidBodyBuilder::dynamic()`,
crates/bodies/src/lib.rs:139); `Live::set_bodies` (crates/gpu/src/live/bodies.rs) takes a pose and velocity from the
host each tick and treats a body with no mass (`inv` of 0) as infinitely heavy, so the GPU side already copes with a
driven body (BRIEF.md "a driven axle is a kinematic body"). Missing: a kinematic kind in jp-bodies (rapier's
`kinematic_position_based`), a start op that makes one with a path, and the viewer stepping that path each tick. No
change to bodies.wgsl is needed on that evidence.

### Steam as a poured gas, backdrop, state (80a8fef, 6 Nov, #252)

Done: five places on 1 to 5 (garmonbozia, scorched engine oil, coffee (black), steam, purple sea). Steam is a source,
not matter: `Live::pour_steam` (crates/gpu/src/live/edit.rs) puts `STEAM_KG_S` 6 g/s of vapour at 100 C straight into
the air's steam slot over 6 cm, with its sensible heat (2.01 kJ/kg K x 80 K, steam tables from memory); the existing
puff path carries it (air.wgsl puff word 5, tally T_STEAM_PUFF, `AirReading::puffed_steam_kg`, heat.rs `puff_steam`).
The `steam` row is a placeholder (palette identity and swatch); tick.rs routes a pour of it to `pour_steam`, so no
particles. Test `crates/harness/tests/gpu_steam_pour.rs`: asked 12.000 g over 2 s, put 11.996 g, 3.6 g still in the air
after the last tick (the air's own decay at 2 alpha w / d takes the rest, ADR 0052), 0 particles. A `[[case]]` cannot
drive it (the case runner's `pour` spawns particles), hence a test. What Robin sees: steam at or above 100 C is clear
in the look, so the pour is invisible until the air has cooled it under 100 C and it fades in as fog (20 C span); with
a 6 g/s source into 54 cm3 cells it cools fast, so expect a faint fog plume. Not looked at yet: a still of the plume.
A look change to show hot steam (a faint luminance or refraction shimmer above 100 C in airview.wgsl) is proposed, not
done. The steam does not rise as a buoyant gas in a measured way beyond what the air solver does with its heat.
Purple sea backdrop: public/viewer/backdrops/purplesea.js, in the picker and the check, still
~/Movies/jelly-twinpeaks/purplesea.png (default size; full screen not taken).

Still open: the wave maker (needs a kinematic body kind, see above) and the 60 s three-point surface measurement, a
start "the kettle" (starts cannot pour; steam over coffee is poured by hand with 4 over "a pot of coffee"), a still
of the steam plume, a full-screen still of the sea.
