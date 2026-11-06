# 0099 Creamed corn and coffee, for Twin Peaks mode

Status: accepted on the branch `twinpeaks`, 2026-11-06 (ticket pixel-game-4#204). Three rows appended to
`data/materials.toml` (ids 40 to 42, the others unchanged); no engine code.

## Context

Robin, voice note 6 Nov: "for Twin Peaks mode, which will be a URL parameter, there's only a few materials. There's the
weird corn stuff. There's oil, there is coffee, and something else." Then: "oil should just be crude, like the tar pit
in the forest", so the oil place was the `crude` row. Superseded 6 Nov (#252): the oil place is now `engine oil`, a row added for it
(used SAE 30, 880 kg/m3, 0.2 Pa s, sources in its `source`), shown "scorched engine oil"; coffee is shown "coffee (black)".
Creamed corn and coffee are new rows. The fourth, Douglas fir, is the `wood` row (below). And "garmonbozia" for the corn (below).

## Decision

### Creamed corn: a shear-thinning cream carrying kernels (ADR 0086's shape)

- The cream is a liquid row that `carries = "corn kernel"` at `carries_share = 0.3`. The kernels are what make it read
  as corn rather than custard; a single viscous liquid would need a per-particle speckle the liquid look does not
  have. A kernel is about 1 cm, a piece two 1.5 cm pixels, 3 cm: the same stretch as ADR 0086's 1.2 cm bean.
- Rheology. US patent 4990347 (Rasmussen et al., 1991) gives cream-style corn as a power-law fluid, K = 8.5 Pa s^n,
  n = 0.315 at 190 F (88 C). Taken to 20 C by Arrhenius at 9 kJ/mol (native corn starch dispersions 6.4 to
  11.5 kJ/mol), a factor 2.0: K = 17 Pa s^n, so 82 Pa s at 0.1 /s, 17 at 1 /s and 3.5 at 10 /s. The engine's
  shear-rate rows are a Cross step (ADR 0077): rest 110 Pa s, sheared 2 Pa s, critical 0.18 /s, exponent 1, which
  gives 71, 18.5 and 3.9 Pa s at those rates, within 15 % of the power law over 0.1 to 10 /s. The cold point, 144 Pa s
  at 0 C, is the same Arrhenius. No yield stress: the patent's fit has none, and the engine has no yield row.
- Density 1080 kg/m3 and c 3630 J/kg K from USDA FDC 11174's composition (water 78.7, carbohydrate 18.1, protein 1.7,
  fat 0.4 g/100 g) by Choi and Okos. Pale yellow cream (238, 214, 132), deeper (212, 178, 88) where thick.
- Corn kernel: a granular row, 1090 kg/m3 (USDA 11167 by Choi and Okos, from memory), no cohesion, deeper yellow (236, 176, 34).
  Carried only; not on any palette.

### Coffee: water at 85 C

- Brewed coffee is about 1.3 % dissolved solids, so it is water at its temperature: 968.6 kg/m3 at 85 C plus about 4
  for the solids, 973; 0.33 mPa s, under settings.toml's 0.01 Pa s floor, so inviscid as water is; c 4200 J/kg K,
  k 0.67 W/m K; expansion 4.7e-4 /K, water's secant from 85 to 20 C. Boils at 100 C to steam as water does. No frozen
  row, so it does not freeze.
- Poured at 85 C (served 80 to 85 C) by the row's `temperature_c`, the spawn temperature lava's 1150 C and liquid
  nitrogen's -196 C already use. The spawn temperature control (#198, unmerged) is a per-pour override and is not
  needed for this.
- Dark brown where deep (34, 19, 10), lighter (150, 92, 46) where thin, absorption 120 /m: a 1.5 cm film is about
  a sixth as dark as a deep pool.

### Douglas fir is the wood row

`wood` is 500 kg/m3 (pine, 400 to 600). Coast Douglas fir is specific gravity 0.48 at 12 % moisture, about
530 kg/m3 (USDA Wood Handbook, FPL-GTR-190, table 5-3a): within 6 %. The row stays as it is and the mode names it
"douglas fir". It does not burn: solids carry no heat on master (MATERIALS.md F8, ADR 0082), so crude on fir burns as
a fuel fire (its vapour is `fuel`, boiling from 300 C) and the fir under it neither chars nor ignites.

### Display names

The mode shows `creamed corn` as "garmonbozia" (the show's spelling) and `wood` as "douglas fir": the short name in
the list, the picked label, the right-button menu and the name card (#212). The rows and the palette buttons' text stay
`creamed corn` and `wood`, which the tools and viewer.js pick by. The facts line keeps the real properties.

## Results

GPU, 6 Nov 2026, under four other agents' load (ms per tick are not compared).

- `twinpeaks/corn-slump`: a 10 x 10 px block on a 120 px floor. Huppert's 2D viscous current,
  x = 1.411 (rho g A^3 t / 3 mu)^(1/5), gives 30.6 px at 10 s at the rest 110 Pa s and 68.3 px at the sheared 2; a
  current 0.04 m deep moving 0.012 m/s shears at about 1 /s, where the Cross step is about 19 Pa s and Huppert 43 px.
  Measured 42.1 px. Band 30.6 .. 68.3, PASS. Mass kept exactly.
- `twinpeaks/coffee-hot`: 40 x 10 px of coffee in 20 C air. 85.00 C at the first sample, 84.994 C at 4 s; a 0.15 m
  layer losing about 17 W/m2 K over 65 K cools 0.008 K in 4 s. No steam. PASS.
- `twinpeaks/crude-on-coffee` (was oil-on-coffee): 5 px of crude under 10 px of coffee, 14 s. The faces start flat, so the
  Rayleigh-Taylor overturn grows from almost nothing: the crude's centre moves 2.6 to 3.7 px in the first 3 s, then
  1 to 2 px/s, 8.4 px at 6 s, level by 11 s. Ends 12.57 px (12.5 for a layer on top), the coffee 4.98 (5); mass kept.
  PASS, the same series on two runs. Oil (0.003 Pa s) had finished inside 6 s: 12.67 and 4.89.
- `flats/corn-pour` (the viewer's path, 3 s from the hose at the middle of the bare floor, 7 s alone): 7200 particles,
  5116 cream and 2084 kernel (a 0.289 share against 0.3), 1042 pieces, the same counts every sample after the pour.
  Torn share at most 0.00096 (one sample, 3.25 s), settled gap 1.00 to 1.015 px. It covers the floor (400 columns at
  4.75 s), 18 px deep: 3 s of the hose is 1.62 m2 in the plane, which Huppert spreads to the walls 3 m out within
  2.5 s even at 110 Pa s. A control at a Newtonian 110 Pa s (sheared set to rest) covers it by 10 s. Settle: the 90th
  percentile speed is under 10 px/s from 6.0 s, 3 s after the pour, and 3.95 px/s at 10 s; viscous diffusion through
  the 0.27 m layer takes rho h^2 / mu, 0.7 s at 110 Pa s and 4 s at 19. PASS.
- `flats/coffee-pour`: the same pour of coffee. 7200 particles, the same after the pour; 400 columns at 3.5 s; level
  17 px (18 for 7200 over 400 columns); it does not settle in the 7 s, nor should it: 0.27 m deep in a 6 m box the
  slosh's period is 2 L / (g h)^(1/2) = 7.4 s. Level spread 11 to 22 px from 6 to 10 s and 90th percentile speed
  33.6 px/s at 10 s; water from the same hose 5 to 17 px and 42.6 px/s. PASS (spread not judged).

## Consequences

- Creamed corn and coffee are on the GPU path's offered list (`GPU_LIQUIDS`), so the normal game's right-button menu
  lists them as it lists every offered material; they have no places on its palette.
- The flats measures have no temperature, so the 85 C pour on the live path is checked in the viewer, not a case.
- The kernels share ADR 0086's limits: they come apart on save and reload and across the flats crossing.

## CPU backport

Coffee needs nothing beyond heat (backport ledger: heat). Creamed corn on the CPU is the cream alone, as baked beans'
sauce: `carries` is ignored and the CPU has no shear-rate step, so it pours as a 110 Pa s liquid. The kernels follow
ADR 0086's backport row.


## Amendment, #252 (6 Nov)

The case `twinpeaks/crude-on-coffee` is now `twinpeaks/engine-oil-on-coffee` (engine oil, 880 kg/m3, 0.2 Pa s). Its
numbers above are the crude's. 
Steam is placeable after all, as a source rather than matter (6 Nov): the `steam` row is a placeholder and a pour of it
goes to `Live::pour_steam`, which puts 6 g/s of vapour at 100 C into the air's steam slot through the puff path (ledger
tally `T_STEAM_PUFF`), no particles. Test `crates/harness/tests/gpu_steam_pour.rs`. Hot steam is clear in the physics
(ADR 0052); a faint pale shimmer in `airview.wgsl` is look only, handing over to the fog under 100 C. The fir is dropped
for the purple sea (a row of water's constants in dark plum). The wave maker is not built: it needs a kinematic body.
