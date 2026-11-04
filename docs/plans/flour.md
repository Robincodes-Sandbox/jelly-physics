# Dry cornflour (#163)

Branch flour. Dry row implemented; water sinking remains blocked by #160.

Native corn starch, not wheat flour. Append-only material id; optional measured grain diameter and solid density
are separate from bulk density, leaving #160's pore state independent of identity. Warm matte ivory with 1.5 percent
seed spread, versus sand's 16 percent. No added per-pixel grain noise.

Sources: Stasiak et al (2013), doi:10.17221/390/2012-CJFS, table 2 (aerated 444-510, packed 725-847 kg/m3,
repose 52.2-56 degrees), dry internal friction 35-42 degrees; Processes 11 (2023) 1966 table 6 (689 Pa maximum
untreated starch cohesion); Rowe (2009), Starch monograph (13 um, true density 1478); Choi/Okos carbohydrate
at 20 C (1586 J/kg K); conductivity 0.10 W/m K is an explicitly estimated porous powder value, not a measurement.
Bulk 550 and true 1500 are representative round values. E=2 MPa is the existing softened parcel approximation.

ADR 0038's grain-size slip was specified but absent on this base. Optional fields now feed Ferguson/Church on GPU,
without changing existing unmeasured rows or the CPU oracle. No extra dispatch, one small static material buffer.
Water case must expose the missing pore-density physics rather than relabel dry bulk as solid density.

Heat: existing conduction is supported. Solid starch scorch, pyrolysis, char residue and dust combustion cannot be
represented by the liquid fuel-vapour burner. No invented boil point: these remain follow-ons.

## #160 follow-ons

- Per-particle pore fluid (air/water), pore volume and saturation: dry bulk density 550 is not true starch density
  1500. Saturated parcel mass and displaced liquid must follow conserved pore water, before claiming suspension.
- Aeration: sifted flour flows almost as a liquid then de-aerates, roughly 450 to 700 kg/m3; density, packing and
  strength must follow pore air/compaction, not a new fixed row or a timer changing mass.
- Dust transfer to the air grid and deposition: Stokes settling at D=10 um rho=1500 mu_air=1.81e-5 gives
  4.5 mm/s (order of the brief's 3 mm/s); grain size distribution, drag and turbulent entrainment matter.
- Oobleck: conserved starch/water fraction, frictional contacts/dilatancy and shear thickening (existing oobleck
  row is a preset, not a mixture). Connect through pore state; do not convert touching pixels into a fixed mixture.
- Solid pyrolysis and char with heat/mass accounting, then suspended dust combustion; no oil constants.

## Verification

- Measured 689 Pa retained unchanged. Live jitter: 5760 parcels, 3 s pour, 15 s settle, 0.5 s tap, 5 s after.
  All parcels asleep by settle+6 s; last >0.1% colour changes at +5.85 s. Interior 7-15 s change 0.00 percent.
  Immediately pre-tap 1 s displacement p99=0.000 px. Tap interior quiet by +1.9 s. Two substeps throughout.
  Summary: docs/measurements/flour-689.json. No sleep settings changed. Notes on #163 and #140.
- `flour/heap` on live GPU: PASS, repose 55.4776 deg [45,60], speed 0 px/s [0,0.05], asleep share 1 [1,1]
  over 15-18 s. No guard/nonfinite events; peak speed 5.966 m/s.
- `flour/water/gpu`: WRONG, COM height 48.0917 px versus [20.5,22.1] after 8 s (starts 22). Projection
  floats a dry bulk parcel. Physical 13 um starch settling speed ~0.046 mm/s would move only 0.024 px in 8 s.
  This is the existing #160 density/pore defect, noted there; changing dry density to 1500 would create mass.
- Diagnostic awake-only small heap: repose 40.708 deg, drift 0.267 px/s, flicker 0.0898 at 15-18 s. Standard
  `jp cases --gpu` disables sleep; the shipped case deliberately uses Live, as the viewer and jitter do.
  This residual friction motion remains #140; never conflate the two paths or claim the awake friction is fixed.
- Existing #164 voids remain: jitter 24 enclosed air pixels/frame, 93 percent vertical pairs. Noted on #164.
- Full gate passed: 148 tests, 0 failures, 2 existing ignored; native and wasm clippy and fmt green. Viewer controls green on WebGPU; layout green at all five sizes including 1366x768.
  Full single/GPU/threaded web build completed (nightly manifest warning
  about pre-existing unused jp-character workspace dependency). Heap and water stills viewed and saved to ~/Movies/jelly-flour/ (heap-strip.png, water-strip.png,
  individual stills and jitter-689.mp4), attached to #163.
- `jp budget water sand`: all allocations within limits, worst totals 3.39/5.90 ms, gather 0.30/0.19 ms versus
  0.35 ms. Load10.2/GPU81%, explicitly BUSY, not a quiet-machine verdict. No budget allocation changed.
- Source/web build commit a7baf9a pushed to origin/flour. All generated viewer output stays in this worktree:
  https://pixel-game-4-flour.projects.localhost/b/flour/ . `tools/build-web.sh` (all paths), then
  `tools/branch-viewers.sh flour` archive the freshly built committed viewer. The brief's central --build command
  writes outside the two allowed worktrees; clarification requested, not run. Central /b/flour is not published here.

## Remaining

#160 must supply conserved pore water and saturated density before the slow-sink case can pass. Existing #140
awake-friction creep and #164 interior voids remain. No oobleck, dust, aeration or solid charring is claimed.
The overall physical verdict remains WRONG because the water case fails; dry row is ready for review, not merged.
