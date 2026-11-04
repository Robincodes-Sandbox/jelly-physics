# pockets: #161 lava churn and pockets, #160 liquid rising out of sand

Branch `pockets` from master d6fbb07. Worker: pockets-worker. Also #162 stage H0 (docs/plans/instability-hunt.md on
master).

## Tools built

- `crates/harness/examples/inspect/plan.rs` `pockets()`: `pk-lava-drop`, `pk-lava-pour`, `pk-sand-heap`,
  `pk-lava-sand`, `pk-oil-sand`, `pk-water-sand` (one flat, the island; sand heap on the summit 0-4 s, the liquid
  into it 5-8 s, 20 s).
- `PARTS_HZ=1` on inspect: every particle dumped each quarter second, `target/inspect/<sc>/parts-q<n>.bin`.
- `tools/pockets-map.py <sc> [--png]`: per sample KE by material, vmax and where, enclosed voids (count, births,
  deaths, largest), churn share over 0.05 m/s, heights by material, water's held vapour; `--png` per-cell panels
  (material, speed, voids, lava T / held vapour) to ~/Movies/jelly-hunt/<sc>/.
- Run: `/tmp`-style script with gpuwait, then
  `PIXEL_M=0.0075 PARTS_HZ=1 TRACE=20 HEAT=1 ./target/release/examples/inspect pk-` (matches the gpuwait pattern).

## Findings (inspect at PIXEL_M=0.0075, quarter-second dumps, tools/pockets-map.py)

### #160 liquid in sand: cause confirmed in the model

- Sand particles count full at bulk 1600 kg/m3 (p2g weights by count), so a liquid particle among grains is an extra
  particle in a full cell; and `g2p.wgsl` `slip` moves it at the Newton terminal speed of a pixel blob: oil in a
  half-sand cell rises at 0.27 m/s, water at 0.22 m/s. Real Darcy: water drains down at ~1e-4 m/s, buoyant oil in
  saturated sand rises at ~5e-6 m/s.
- pk-sand-heap (control): sand over 5 cm/s 2-11 % from 8 s. pk-oil-sand: 20-42 % of the sand and 80 % of the oil
  still moving at 20 s; oil ends on top (mean 0.99 m, p10 0.89) over sand (mean 0.48, p90 0.97). pk-water-sand: sand
  14-32 % moving at 12-20 s.
- Design: `docs/adr/draft-pore-water.md` (per-grain pore saturation with #153; stage 0 Darcy slip, stage 1
  absorption by Green-Ampt, then drainage, release, cohesion, oil trapping, slider, look).

### #161 lava and water: partial

- pk-lava-drop (a 32x30 px lava block dropped into the left sea at 1 s): substep vmax 50.6 m/s, 15 substeps at
  1.5 s; water at 24 m/s along the floor where the block lands. KNOCK=heat (heat pass off): still 27.8 m/s and 16 m/s
  water up the wall at impact, so the impact jet is mechanical; heat adds to it.
- Afterwards, with heat: at 16 s water KE 8 J/m and 86 % of water over 5 cm/s, lava 30 % moving, 1.4e6 J/m still
  held as vapour in the water. Heat off: water 3.9 J/m, 78 %, lava 1 %. Control (no lava): water 0.4-1.4 J/m.
  So heat keeps the lava moving (x8 KE) and doubles the water's.
- Voids (enclosed empty bins, 1.5 cm): peak 97 bins at 3 s, mostly the splash's curled cavities; 5-13 born a
  quarter second afterwards against 0-10 in the control.
- `LEDGER=1.4:1.6` on this scene blows the run up (190 m/s, 53 substeps by 1.67 s) and the ledger reads NaN from the
  first measured substep's viscosity phase: the ledger mode is not safe with a viscous liquid (lava). Needs fixing
  before H1 can attribute #161 by stage.
- Not yet reproduced: Robin's 62 m/s with lava under sand (pk-lava-sand peaks 6.6 m/s).
- Robin's frame (+13 s) is the EMPTY scene, high, a lava bed with water poured on it by the 64 px brush; the voids are
  at the pour where water meets lava. Water at an open hot surface boils off (heat.wgsl `hand_back`: particles
  retired), a volume sink at the interface; the likely pocket maker. Next experiment: count retired water particles
  per bin against void births.

## Next

1. Run pk- at high detail, analyse, name the cause of #161.
2. #160: confirm the buoyancy cause with numbers; design the pore-water model (Robin's direction in #160's last
   note, with #153) as an ADR draft.
3. #162 H0 detectors in crates/harness/src/measures.rs.
