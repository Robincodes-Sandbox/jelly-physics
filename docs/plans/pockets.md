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

## Findings

(in progress)

## Next

1. Run pk- at high detail, analyse, name the cause of #161.
2. #160: confirm the buoyancy cause with numbers; design the pore-water model (Robin's direction in #160's last
   note, with #153) as an ADR draft.
3. #162 H0 detectors in crates/harness/src/measures.rs.
