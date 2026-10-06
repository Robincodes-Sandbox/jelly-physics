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
