# Speed

## Robin's floor, 2026-10-06 (voice note 09:02; case `cost/robin-floor`)

The viewer's whole sandbox, sand floor, lava pool, water over both, a tap: 40 to 60 ms a tick in the browser at 11k
to 15k particles, sim/real 0.33. Native, the case runs 14 to 15 ms a tick at about 4,900 awake particles of 9,300.

- **Why it stays awake.** At 7 s, 3 s after the tap stops, tiles are blocked by matter that really moves: the water
  layer sloshes at a median 5.5 px/s (p90 31) and drags the sand surface with it. The inversion rule is not what
  holds it (66 particles of 4,900 sit in ready tiles). A 6 to 12 px layer over 6 m sloshes for many seconds in life
  too, so this is not a settling bug.
- **Why each awake particle is dear.** Awake sand sets 13 substeps for everyone (elastic wave), and every pass runs
  13 times. Standing in a sand that needs no elastic substep (`--set matter.elastic_cfl=4.0` or
  `sand.youngs_modulus_pa=1.25e5`, 4 substeps): 6.1 and 5.5 ms, 2.4 to 2.7 times faster, the same scene.
- **Profile** (`/usr/bin/sample <pid> 6`): transfers 25 %, pressure solve 26 %, extrapolation 14 %, grid passes
  (classify, solids, advect) 10 %, lava viscosity 9 %, grain elastics 9 %. Nothing dominates.
- **Extrapolation over a band, not the box: slower** (14.9 against 14.4 ms). The box is already tight around the
  matter (cells are 2 px; a floor is 20 cells tall), so the band is most of it and sorting it costs more.
- **Granular over a liquid must still count as inverted.** Counting only liquids above (so sand on water may
  sleep) freezes a sand layer filled on water for good (case `settle/sand-on-water`).

## Frictional grains (ADR 0020), what did not work on the way

The model that holds: PGS friction rows after the projection, terrain as held faces, overburden as the normal stress
floor, free faces invalidated. Tried and reverted, each measured on `rest/sand-heap`, `settle/heap` and
`granular/column-collapse`:

- **Projecting again after friction.** The second projection removes the friction's shear along with its divergence;
  the heap slumps as if frictionless.
- **Corner normal stress over grains only (air excluded).** Surface corners read the full step's weight and the
  flanks over-stick; worse on every heap band.
- **No density correction for grains.** Perfectly still heaps that compact to 6.5 px peak (20 wanted).
- **Correction on overfill only, a yield gate, a sliding gate on speed, 3 deg hysteresis, a stronger correction.**
  None moved the creep: the correction's churn and the surface slide are the same 1 to 2 px/s, and each gate either
  let it through or froze heaps mid-slump.
- **Invalidating free faces under the elastoplastic model too.** Regressed its bands, which were measured with the
  leak; gated to frictional.
- **Sweeps.** 30 is as good as 50 or 100 on the laws and up to 1 ms a tick cheaper on a sand pour.

## In the browser, frictional against elastoplastic (2026-10-06, f8f504d)

Headless Chromium on the viewer at 1.5 cm, the same scripted drags (three sand pours, gravel, two water pours, then
still), ms a tick from the inspector: peak 25.5 against 7.5, after the pours 12 to 16 against 1.4, and the elastic
build fell behind real time (sim 24.6 s at 25 s wall) where the frictional one kept up. Script: drag with Playwright,
read `.label` each second; swap the wasm by building with the other `granular_model` and restore after.
