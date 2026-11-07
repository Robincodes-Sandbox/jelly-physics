# pockets: #161 lava churn and pockets, #160 liquid rising out of sand

Branch `pockets` from master d6fbb07. Worker: pockets-worker. Also #162 stage H0 (docs/plans/instability-hunt.md on
master).

## Robin, 4 Nov, and progress on it

Order: (1) ledger NaN on viscous liquids, (2) #161 residual readback, (3) if confirmed, lava crust past a set point
as solid, (4) #160 stage 0 Darcy slip, (5) gate, branch viewer, viewer-check, layout-check. Commit and push after each.
Mud, soil and sand share one saturation field later (not this branch).

1. Ledger: DONE. `ledger.rs` `segment` skipped every extra named "viscosity", so the viscosity's pre-projection part
   (gather, slip_mu, `stiff`) never ran in ledger mode; the sweeps then read the plain face weight as 1 / rho and took
   rho - 4 k mu, negative for lava, as the row's diagonal: NaN and 190 m/s. Now only the sweeps at `friction_at` are
   held apart. pk-lava-drop (PIXEL_M 0.0075, HEAT=1) with and without `LEDGER=1.4:1.6`: peak 50.627 m/s both,
   substeps the same every sample, `series.csv` (KE per material) byte-identical; `run.csv` differs only in three
   vmax samples before 1.4 s, the asynchronous speed readback landing on a different tick. No NaN in `ledger.csv`.

2. Residual readback: DONE, hypothesis CONFIRMED in substance, corrected on where. The ledger's viscosity phase
   now reads back the rows' residual (`viscosity.wgsl` `residual`, the sweep's own `row`, into a third part of
   `fv`; never in the substep) before the sweeps, after the first red-black pair and after the 16th, and the stiff
   weights' contrast between neighbouring faces with mass (`ledger.rs` `residual_note`, line `viscous residual` in
   `ledger.csv`). `LEDGER` takes several windows now (`1.4:1.5,3:3.05,...`). pk-lava-drop, PIXEL_M 0.0075, HEAT=1,
   medians per window (tools: `/tmp/pk-res.py`-style parse of `ledger.csv`):

   | t s | run | solved faces | of them >= 1e5 Pa s | rN/r1 | rN/r0 | unbalanced force rms / lava weight | u rms m/s | k mu / rho max | contrast max | pairs > 1e3 |
   |---|---|---|---|---|---|---|---|---|---|---|
   | 1-2 | curve | 2400-2500 | 0 | 7e-4 - 4e-3 | 2e-4 - 2e-3 | 0.006-0.015 | 1.6-2.2 | 3-4 | 19 | 0 |
   | 3-14 | curve | 3260-3420 | all (3160 at 3 s) | 0.086-0.122 | 0.022-0.040 | 142-164 | 0.03-0.06 | 2e4 | 1.1e5 | 680-760 |
   | 3-14 | held 300 | 2980-3230 | 0 | 0.009-0.018 | 0.003-0.004 | 0.003-0.007 | 0.01-0.025 | 4-6 | 24-34 | 0 |

   "Unbalanced force" is the residual over dt against rho g: what the backward-Euler momentum rows are left owing.
   With crust, 16 pairs leave forces 150x the lava's weight unbalanced; at 300 Pa s, under 1 %. So the projection's
   1 / (rho + 4 k mu) assumes a resistance the sweeps do not deliver. Correction: by 3 s every solved lava face is
   already crust (the block chills in the sea), so the non-convergence is through the whole crust, not at a
   crust-melt seam; the high-contrast pairs are crust against water and carry ~20 % of the residual. The energy
   ledger shows no phase injecting energy after 3 s (viscosity -5 to -17 J/m a window, net negative): the churn is
   gravity's work (+200 J/m a window against +131 held) on a crust the projection leaves to the sweeps, not a source.

3. Crust as solid: DONE, through ADR 0048's pair (the one mechanism ice uses; #119's lava/basalt pair). Set point
   1070 C, the base of the rigid crust measured in Hawaiian lava lakes (about 1064 C in the Kilauea Iki drill holes,
   1067 C at Alae, Peck, Moore and Kojima 1965; https://npshistory.com/nature_notes/havo/vol4-2-7j.htm). Lava's cold
   point moved to it (1.9e3 Pa s, the old 300-to-1e6 line read at 1070 C, so nothing above changes), latent 400 kJ/kg
   (Turcotte and Schubert's figure for Kilauea Iki, from memory), `frozen = "basalt"`. New `basalt` row, granular
   (ADR 0082: solid rows are terrain only) at lava's 2700 kg/m3 so a pixel that sets keeps its kilograms and the
   enthalpy ratio is 1; c 840, k 2 (MATERIALS.md 2.5), phi 40, cohesion 1e4 and E 2e6 stand-ins as ice's. Basalt is
   not on the viewer's palette; it is only what lava becomes. The plateau holds lava at 1.9e3 Pa s, where the sweeps
   converge (held-300's k mu / rho of 4-6 becomes ~30, not 2e4).
   - pk-lava-drop, PIXEL_M 0.0075, HEAT=1: peak 50.63 -> 24.69 m/s (held-300 run 23.99); substeps up to 15 -> 7.
     Churn over 5 cm/s (pockets-map) at 10 s: lava 0.48 -> lava 0.00 (168 left on the plateau) and basalt 0.02
     (3672); at 12 s 0.42 -> 0.00 / 0.07; at 15.75 s 0.30 -> 0.00 / 0.02. pockets-map's `lava_T` column reads
     T = 20 + h / c with no plateau, so it shows 999 C for plateau lava that is at 1070 C.
   - Why it churned: the baseline dump at 10 s has the lava spread 1.9 m along the sea floor, under the soil (its top
     0.29 m, the soil's 0.36-0.49 m above it), 48 % moving: 2700 kg/m3 liquid sinking under 1300 kg/m3 soil, which
     the unconverged solve let it do at cm/s. Basalt is a grain and does not.
   - Case `phase/lava-sets` (data/cases/28-lava-sets.toml, new measure `churn`: the share over 5 cm/s at any pixel
     size): a 64 x 60 px block at 7.5 mm into 70 px of water over a 40 px soil bed. Before: WRONG, lava churn 0.93
     max over 10-12 s, 168 m/s, 64 substeps, 10 % of the heat lost. After: PASS, lava 0.00, basalt mean 0.03, 3709 of
     3840 set by 12 s, 6.2 m/s, 2 substeps, heat kept to 3e-4. Without the soil bed the old lava stops by 6 s too:
     the sinking is what kept it going.
   - Found on the way: `Traction::new` (crates/character/src/ground.rs) looped `0..table.len()` over 1-based ids,
     so the last row never had a traction (0, as a liquid) and was never reported; bean was last. Fixed to `0..=`,
     sole rows for bean (tan 24) and basalt (tan 40).
   - The 2D lava cases, against a run at HEAD's materials (tests/history's last runs are from October, so "change
     since last run" misleads): the pairs/, heat-fire/ and look/steam cases pass as before. Five whose laws were
     derived for lava with no latent heat and no set point broke (heat/lava-crust's grid law never reached 800 C;
     look/lava-water and the demo/lava-pool pair read a `material = "lava"` series that empties as it sets). They
     now carry `set` keys that give them the old lava (cold point 1e6 Pa s at 800 C, the pair moved out of reach at
     -200 C), and match HEAD's verdicts: heat/lava-crust 29.2 s (HEAD 29.3; its 1-D skin law WRONG as before),
     look/lava-water PASS, demo/lava-pool the same three WRONG, demo/lava-pool-cools the same one WRONG.
     look/lava-air (WRONG look, as before) moved from 100 to 180 s at its 20 s sampling. Rederiving these with the
     latent heat, and a series that follows lava into basalt, is open.
   - The flats lava cases and cost/robin-floor, now against HEAD's materials: the same verdicts (lava-mound WRONG,
     share 0.421 against 0.420; lava-look-columns WRONG; lava-stream-look WRONG, over_cols 78 both; lava-lip-look and
     mixed-pours PASS; robin-floor's speed WRONG, 2.05 against 1.94 us a pixel). Their lava is poured hot and does not
     reach 1070 C in their 5 s.

4. #160 stage 0, Darcy slip: DONE. A granular row carries `permeability_m2` (contract: granular rows must have it,
   0 to 1e-5 m2): sand 8.4e-12 (Carsel and Parrish 1988's sand-class K 8.25e-5 m/s as k = K mu / rho g), soil, turf
   and loose soil 2.9e-13 (their loam), gravel, ice and basalt 1e-9, snow 2e-9 (Calonne 2012, from memory), salt
   2.7e-10 and bean 8e-8 (Kozeny-Carman). `friction.wgsl` `gather` keeps the cell's least permeability in a fourth
   part of `gsum` (atomicMax over the bits of 1 / k), `column` clears it where the cell is not grain-majority or holds
   under a quarter of a pixel's mass that is not grain (a dry grain cell slips as before), and
   `g2p.wgsl` `slip` binds it (g2p's storage 8 -> 10, friction's was already at the limit of 10): a liquid particle in
   a grain-majority cell moves down at min(blob speed, k g rho / mu) and a grain there keeps its place. Water in sand
   8.2e-5 m/s, oil 2.3e-5 m/s (830 kg/m3, 3 mPa s), where the blob law floated both up at 0.2-0.3 m/s. The fluidity
   rho / mu is the spawn viscosity, not the temperature's.
   - Case file data/cases/29-pore-flow.toml, 7.5 mm, a 4 s sand pour on a floor then 3 s of liquid onto it, means
     over 15-20 s:

     | case | sand churn before -> after | liquid churn before -> after | verdict before -> after |
     |---|---|---|---|
     | granular/oil-into-sand | 0.041 -> 0.002 | 0.34 -> 0.07 | WRONG -> PASS |
     | granular/water-into-sand | 0.021 -> 0.000 | 0.34 -> 0.08 | WRONG -> PASS |
     | granular/sand-heap-rests (control) | 0.000 -> 0.000 | | PASS -> PASS |

     Bounds: sand churn under 1 % (draining liquid presses grains down; only upward seepage near Terzaghi's critical
     gradient fluidises), liquid churn under 15 % (it ponds and runs off). Not judged: the heap's centre of mass
     still drops from 7.3 px (control) to 4.3-4.6 px when the liquid lands, before and after alike: the pour falls
     0.75 m onto it at 3.8 m/s and spreads it.
   - Inspect, PIXEL_M 0.0075 HEAT=1, tools/pockets-map.py, churn means (share over 5 cm/s):

     | scene | 12-16 s sand | 16-20 s sand | 16-20 s liquid | heights 16-20 s, mean m |
     |---|---|---|---|---|
     | pk-sand-heap before / after | 0.20 / 0.06 | 0.19 / 0.05 | | sand 0.80 / 0.81 |
     | pk-oil-sand before / after | 0.43 / 0.21 | 0.52 / 0.08 | oil 0.85 / 0.77 | oil 0.99 / 1.00, sand 0.49 / 0.51 |
     | pk-water-sand before / after | 0.52 / 0.09 | 0.56 / 0.10 | water 0.91 / 0.82 | sand 0.49 / 0.53 |

     The island's sea churns in every run (water 0.33-0.6 in the control), which the poured liquid joins as it runs
     off the summit, so liquid churn there reads the sea. Sand at 16-20 s is now within 2x of the control (the
     ADR's stage 0 bar). Oil still lies above the sand: stage 0 makes it drain at 2e-5 m/s instead of floating, so
     it ponds and runs off as the ADR says; soaking in is stage 1. The before runs here read higher than the
     findings below (20-42 % sand at 20 s): the summit heap into the sea varies run to run.
   - CPU path: none (docs/backport.md row).
   - Grain-and-liquid cases, A/B against HEAD's code, same binary otherwise (deterministic; reruns match): verdicts
     are identical except flats. Fixed: flats/island-sleeps WRONG -> PASS (asleep1 mean 0.45 -> 1.0),
     flats/turf-heap-rests WRONG -> PASS. Broken, for Robin: flats/gravel-summit (gravel_y1 span 1.31 -> 3.25 px,
     bound 2), flats/water-on-sleeping-island settle=true (level_right span 1 -> 3: the right sea drops 40 -> 37 at
     14-17 s), flats/cross-grain-sub (back_soil 3484 -> 4744, bound 4000). The cause is stage 0's own: grains count
     full at bulk density, so liquid held in a grain cell is extra volume where the blob law used to push it out, and
     the islands' levels and back layers shift. Variants tried on the pore criterion:

     | variant | pore cases | gravel-summit | island-sleeps | water-on-island settle | cross-grain-sub |
     |---|---|---|---|---|---|
     | any grain-majority cell | PASS | WRONG 3.25 | PASS | WRONG | WRONG 4836 |
     | liquid capped at Darcy, direction kept, grains untouched | FAIL (liquid 0.28 / 0.20) | WRONG 6.3 | WRONG | | |
     | over 0.25 px non-grain mass (built) | PASS | WRONG 3.25 | PASS | WRONG | WRONG 4744 |
     | that, and count > 4 | FAIL (liquid 0.16 / 0.17) | WRONG 2.85 | WRONG | PASS | PASS 3908 |
     | that, and count >= 4 | oil liquid 0.199 WRONG | WRONG 3.13 | PASS | PASS | WRONG 4308 |

     Built the one where both pore cases pass. Stage 1 (pores take the liquid into the grain cell's volume) is what
     removes the extra volume; until then the three flats verdicts stand as known regressions.
   - Grain masks are 32 bits (`taken::grain_mask`, cfg.e in mix and g2p): basalt is id 31, the last that fits. A
     32nd granular row would be taken for a liquid there.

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
  at the pour where water meets lava.
- pk-water-on-lava (lava bed placed at 0.5 s, water poured 2-8 s): vmax 58.9 m/s, 17 substeps with heat; 28.4 m/s, 8
  substeps with KNOCK=heat. Voids are the same with heat on and off (40-75 born a half second during the pour, 11-26
  after it, in both), and boiling is over by 3 s (1.03 of 1.06 kg boiled by then) while voids keep being born to 8 s.
  So the boiling sink (`hand_back`) is NOT the pocket maker: the pour itself is. Lava churn at 16 s: 0.34 heat on,
  0.05 heat off.
- Knock-outs on pk-lava-drop, heat on (baseline vmax 50.6 m/s, lava 30 % moving at 16 s; heat off 27.8, 1 %):
  - no thermal expansion (water and lava `expansion_per_k` 0): vmax 31.9 m/s, lava still 23 % moving at 16 s, its
    hottest falling 1150 to 846 C. Expansion is a small part.
  - lava viscosity held at 300 Pa s (`viscosity_cold_pa_s` 300, heat and expansion on): vmax 24.0 m/s, 7 substeps,
    lava 0-2 % moving from 9 s, as with heat off.
  So the energy comes from lava cooling into its viscosity curve (300 to 1e6 Pa s by 800 C, ADR 0045), not from
  vapour or boiling. Where 1e6 Pa s crust sits next to 300 Pa s melt, the projection's face weights
  1 / (rho + 4 k mu) (viscosity.wgsl `stiff`, ADR 0047) vary by ~3000x between neighbouring faces, and the
  projection assumes the viscous solve will then hold those faces, but it runs a fixed number of red-black
  Gauss-Seidel sweeps (`gpu.viscosity_sweeps` = 16 pairs, sized for honey at coupling 0.1), far too few to converge at k mu / rho ~ 7e3. The likely injector is
  that mismatch: pressure solved for a viscosity the sweeps never deliver. The ledger's NaN in the viscosity phase
  (above) points at the same place. Not proven: the test is the sweep residual per substep on pk-lava-drop, read back
  in debug mode (H1), not a raised sweep count (a loop ceiling; not touched).
- Water KE late is 11-15 J/m in today's three knock runs; it does not separate cleanly from the baseline's 8 J/m, so
  the water's share of #161 is not attributed.

## Next

1. #161: done by steps 2-3. Open: rederive the five pinned lava cases with latent heat and a series that follows
   lava into basalt; basalt on the palette or not (Robin).
2. #160: stage 0 done (step 4 above); stage 1 (absorption, Green-Ampt) is next by the draft ADR.
3. #162 H0: the case measures already cover KE (`ke_j`), the speed bound (`speed_max`), churn at rest (`moving`),
   voids (`voids`) and inversion (`layer_order`); void births/deaths and energy-without-input are only in
   tools/pockets-map.py so far.

## #182 liquids through sand at Darcy's speed: hand-over (branch `darcy`, worktree `~/Projects/pixel-game-4-darcy`)

Brief: `docs/plans/round-two-claude.md` section 5. Rules: `docs/codex/2026-11-05-sol-objects.md` "Rules".

- Harness: `cargo run --release -p jp-harness --features gpu --example darcy [water|lava]-[down|side]-<head px> ...`
  (no args: water down 20 and 80, side 20 and 80, lava down 20 and side 20). Dry 40 px sand bed in a 120 px column
  with a pond on it, or a 30 px bed under a lid fed sideways from a reservoir through a grate; 1 s settle, 30 s run.
  Every tick to `target/darcy/<case>.csv`; at the end F (liquid depth through the face) against Green-Ampt with no
  suction (porosity 0.4) and K = k rho g / mu; stills to `~/Movies/jelly-darcy/`. Run it through gpuwait as
  `target/release/examples/inspect-darcy` (a copy) so other agents' gpuwait sees it: `/tmp/darcy-run.sh`-style.
- Cases now also `water-pile-<s>` (Robin's heap over a hole, tapped; `DARCY_DROP` sets the tap's height, default
  40 px) and `lava-under-<px>` (a lava pool with a heap placed on it). Over a shelf `sand_out_n` is sand through the
  hole. Pours spawn one whole row every third tick (`pour_rows` drops fractions: 20 rows/s poured nothing).
- Measured, 30 s (target/darcy/*.before.csv, *.after1.csv; F is liquid in sand-majority bins as a depth):

  | case | K m/s | Green-Ampt F | F before | front before | F after PIC | front after | notes |
  |---|---|---|---|---|---|---|---|
  | water-pour-4 | 8.24e-5 | 30 mm | 1.1 mm | 8 px in 1 s | 0.5 mm | 5 px peak, 1 at end | the impact shot (0.12 m/s) cut; then pushed back out |
  | water-pour-8 | | 41 mm | 1.1 mm | 8 | 0.4 mm | 2 | |
  | water-side-20 / 80 | | 34 / 55 mm | 1.0 / 3.0 mm | 1 / 3 | 0.5 / 2.0 mm | 1 / 2 | |
  | water-down-20 | | 26 mm | 0 | 0 | | | placed at rest: asleep, no pore cell forms |
  | water-pile-4 | | | | 50 px in 2 s | | 49 | 1714 / 1706 of 1920 out of the hole, before / after |
  | lava-pour-4 | 7.4e-10 | 0.08 mm | 4.6 mm | 40 (whole bed) | 4.4 mm | 40 | lava and sand swap places during the pour |
  | lava-hole-4 | | 0.08 mm | 3.8 mm | 40 | 3.3 mm | 40 | 1271 / 1157 lava out of the hole |
  | lava-side-20 | | 0.10 mm | 2.0 mm | 2 | 1.5 mm | 7 | |
  | lava-under-12 | | | 0 | 0 | | | placed under a heap it stays put |

- Done: harness; `g2p.wgsl` liquid in a pore cell takes the grid velocity (PIC, no FLIP), so it carries no momentum
  of its own through the grains; its only motion relative to them is the Darcy slip. This removes the impact shot
  (water front 8 px in the first second to 5, ending at 1) and changes nothing else measured. Gate not yet run on it.
- Found, not yet fixed:
  1. Water's bulk infiltration is about zero, not Darcy's: a liquid particle among grains adds a pixel of volume
     (stage 0), so the volume correction pushes it back out. Only the wetting step (absorption) can fix that.
  2. Robin's pile over a hole: controls run. Dry (`water-pile-0`) no sand goes through the hole in 30 s. Tapped from
     4 px up (`DARCY_DROP=4`, about 0.5 m/s, no jet) the water still reaches the hole: front 37 px at 2 s, 1183
     liquid and 596 sand through it by 4 s, 1673 of 1920 by 30 s. So it is not jet erosion: the water takes the
     heap's strength away and core and water drain through together, the same failure as 3.
  3. Lava swaps with the bed during a pour (sand parcels at 1600 kg/m3 float on 2700), not through FLIP. Suspect:
     friction.wgsl `column` sets `wet` for every cell below the first liquid in a column, at once, with u at the
     reference (water) density: pore pressure as if the bed were already saturated, at any permeability. Next: gate
     `wet` on the cell being a pore cell (that is friction.wgsl, the cohesion agent's ground: agree it first), measure.
- Tried and reverted: the `wet` gate in friction.wgsl `column` (coordinator-approved, minimal):
  `if (!g) { wet = true; } else if (!pore_liquid(c)) { wet = false; u = 0.0; }`, so a dry grain cell under liquid
  bears its full weight with no pore pressure. It changed nothing measured: water-pile-4 out 1687 (was 1706), front
  49; lava-pour-4 F 5.5 mm (was 4.4), front 40; lava-hole-4 out 1249 (was 1157). So the dry bed below is not what
  fails. What the 1 s still shows: the tap fills a crater and the crater's floor goes down about 22 px/s. Only the
  one cell at the floor has liquid in it, and there `wet` is right: under the water column p - u is about 0, so that
  layer has no strength and the flow over it carries it away, one layer after another. Even the "gentle" tap leaves
  the nozzle at 0.9 m/s (`pour_rows` gives rows_per_s * s), well over sand's critical scour speed (0.2-0.3 m/s), so
  scour is real; the rate is not.
- Next, in order:
  1. Look at the crater floor cell: is it granular, pore, or liquid-majority with suspended grains? Is the floor
     carried by the liquid's grid velocity (a liquid-majority cell gives its grains no friction at all)?
  2. Where the floor is a pore cell under a liquid column, the effective stress should come from the surface load
     until the liquid has infiltrated: u at Darcy's rate, not at once. That needs a per-cell infiltration state, which
     is the wetting step (stage 1). Likely the real fix for both the pile and the lava.
  3. Then the tests (water flux at two heads under Green-Ampt, lava F under 5x its Green-Ampt, mass exact), the after
     stills, the gate, the web build and the viewers.
- Stopped at the weekly hard cap (95 %), 5 Nov. Run artefacts: target/darcy/*.after1.csv (PIC); the after2 (wet gate)
  run was cut at lava-hole-4.

### The wetting step (#160 stage 1), written up, not built (it needs job 4, #183's settled cohesion)

What Robin asked for: sand holding 5 to 15 % water by volume at field capacity, turning damp and cohesive. The full
design is `docs/adr/draft-pore-water.md` (stages 1, 2 and 4); this is the order and the joins with what #182 built.

1. **State.** A saturation S in [0, 1] of the pore volume per grain particle, in `State.w` (16 bits of mass units;
   grains never boil, so the word is free on them; check every reader of `w` gates on a liquid first). The pore
   fluid's id in 8 bits of `State.s`. Porosity n per row (`porosity` on granular rows: sand 0.43, Carsel and Parrish
   1988). Water content theta = n S: field capacity 0.05 to 0.15 for sand is S 0.12 to 0.35.
2. **Absorption, once a tick, not per substep.** A liquid particle in a pore cell (the cells #182 already marks:
   grain-majority with liquid, `gsum` part 4) is taken into the cell's grains when their summed room
   sum (1 - S) n V covers its volume, at no more than the Green-Ampt rate f = K (1 + psi_f dtheta / F) (psi_f 4.95 cm,
   Rawls 1983; F from the cell column's mean S below). Mass exact by the #149 running balance: the particle retires
   whole, its mass units go into S of the cell's grains in integer units; the liquid count falls by exactly what
   the grains' S sum rises. This removes stage 0's extra volume (a liquid particle among grains stops being a
   particle), which is what turns flats/gravel-summit, water-on-sleeping-island and cross-grain-sub back.
3. **Drainage to field capacity.** Above S_fc the cell's surplus moves to the cell below at K(S) (Mualem-van
   Genuchten, alpha 14.5 /m, n_vg 2.68); at or below S_fc it stays. A grain at S = 1 with a pore cell under it full
   releases liquid as a particle at its top face (stage 3, needs the GPU spawn path shared with #158).
4. **Damp and cohesive: this is where job 4 comes in.** Capillary cohesion c(S): zero dry, about 1 kPa from a few %
   to most of saturation, zero at S = 1 (Richefeu et al. 2006). It enters the friction bound exactly as `cohesion_pa`
   does, per grain mass in `gsum` part 3, so it waits on #183: until cohesion of a few kPa settles instead of creeping
   (#140), damp sand would jitter. Once job 4 has soil at a sourced damp cohesion that rests, sand's c(S) uses the
   same path with S read per grain.
5. **Weight and look.** Grain density 1600 + n 1000 S (saturated 2030 kg/m3); the effective-stress column
   (`friction.wgsl` `column`) reads pore pressure where S = 1. Colour darkened by S (Lekner and Dorf 1988).

Case to judge it: water ponded on a dry sand bed (`darcy` example, `water-down-20`): infiltrated depth within 30 % of
Green-Ampt with suction (2.6 cm at 30 s with psi 0; more with psi_f), mass exact; a wetted column drains to theta
0.05-0.15 and a damp heap stands steeper than dry (repose up 10 to 30 degrees) and rests.

### 5 Nov continuation: crater-floor measurements; #182 still WRONG

Master cd050b6 merged into `darcy`; master itself is untouched. Rebuild the example before each comparison: the
inherited executable still contained the reverted wet-column gate and gave 1687 water out, not the source's 1706.

`DARCY_PROBE=1` now writes `<case>-cells-<second>s.csv` alongside the tick series. `GpuMatter::pore_cells()` reads
the actual last friction assembly (no extra simulation pass): total and grain mass in reference pixels, the pore
mask, effective projected pressure and grain weight. Grain laws are meaningful only in grain-majority cells;
non-granular cells retain unused law words from an earlier assembly. In the central crater strip x=202..212, at
1 s one of two mixed grain-bearing cells is liquid-majority, at 2 s four of ten are. Those cells have no cell
friction law; their grains move with the liquid field. Their neighbours include true pore cells carrying positive
grain-weight stress (44 Pa at 1 s; 247-439 Pa at 2 s). The floor is not simply an entire bed with zero strength.

Measured at 30 s, unchanged dry mass and exact particle counts over each judged window:

| candidate | water-pile-4 water out /1920 | water front px | lava-pour-4 F mm | lava F / Green-Ampt | lava front px |
|---|---:|---:|---:|---:|---:|
| rebuilt retained PIC baseline | 1706 | 49 | 4.375 | 52.70 | 40 |
| measured-grain return after matrix check | 1706 | 49 | 4.375 | 52.70 | 40 |
| vector Darcy driven by mixture-pressure gradient | 1772 | 47 | 5.125 | 61.64 | 40 |
| vector plus physical 0.4 mm quartz grains | 1711 | 50 | 4.750 | 57.18 | 40 |

All three solver/material experiments are reverted. The measured-grain return cannot explain sand: sand has no
`grain_diameter_m`, so it never takes that branch. The optional `DARCY_GRAIN_M` diagnostic can reproduce the final
row without changing data/materials.toml or dry particle mass. Its quartz density is 2650 kg/m3, diameter 0.4 mm
within medium sand's 0.25-0.5 mm class (USACE sediment properties:
https://www.hec.usace.army.mil/confluence/rasdocs/d2sd/ras2dsedtr/6.6/model-description/water-and-sediment-properties/sediment-properties).

The vector candidate used q=k/mu(rho*g-grad(p)), with two extra scratch words per cell and no extra dispatch or
binding. A test executing production WGSL passed two horizontal heads (1 and 2), hydrostatic rest, lava viscosity,
and a grain matrix. It was still wrong in the complete worlds: the projection's mixture pressure includes grain
load; it is not an independently solved pore-fluid pressure. Passing the isolated operator did not validate that
coupling, so neither the candidate nor its isolated test is retained. Darcy's pressure-head law reference:
https://pubs.usgs.gov/twri/twri3-b2/pdf/twri_3-B2_b.pdf .

Two-head bulk checks also remain WRONG: vector sideways water F 1.0/0.5 mm against 33.9/54.7 mm; placed downward
water F 0 at both 20 and 80 px heads against 26.0/50.4 mm. A whole free-liquid pixel still adds volume in a pore;
relative-slip changes do not create pore storage. Lava placed under the heap remains front 0 in every run.

Retained changes in this continuation are diagnostic only: the native pore probe, separate still directories with
`DARCY_STILLS`, optional physical-grain experiment, and an explicit 50 m/s/nonfinite/substep-cap stop before another
tick. Existing PIC change 906e054 is retained. No guards, bands, mass or material rows changed. Wetting is still only
the design above, as requested. The next implementation needs pore volume and a separate fluid-pressure/drag
coupling; #160 is the dependency. Do not mark #182 fixed or merge it as a drainage fix.

Raw comparisons: `target/darcy/before/`, `target/darcy/vector/`; stills:
`~/Movies/jelly-darcy/before/`, `after-grain-order/`, `after-vector/`, `measured-grain/`, and final `after/`.

Continuation gate: 191 passed, 0 failed, 3 existing ignored; native and wasm clippy and formatting green.

Review build 4e1e20d: full tools/build-web.sh complete; central tools/branch-viewers.sh darcy published. Viewer-check
passes on WebGPU (2 substeps, 8.3ms frame), pad-check passes, game-check --no-frames exits 0 with exactly the known
WRONGs walk, fire-recoil, blast-ground and pool. Final stills in ~/Movies/jelly-darcy/after reproduce 1706 water out
and lava-under front0; two stills attached to #182. URL: https://pixel-game-4.projects.localhost/b/darcy/ .
