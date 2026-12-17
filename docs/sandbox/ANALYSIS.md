# Sandbox material analysis · #500

[Interactive chamber matrix](../receipts/GAME-5/sandbox/index.html) · [Raw measurements](../receipts/GAME-5/sandbox/matrix.json) · [Browser stress traces](../receipts/GAME-5/stress/index.html)

**After #502** — Replaying the 360-tick mixed run now matches at every sampled chamber. The [phase comparison](../receipts/GAME-5/sandbox/phase.json) records 10,301 → 0 mismatches across 26,180 chamber snapshots, or 627 → 0 affected chambers. The matrix deliberately retains the original measurements. The outstanding investigations are listed below.

The regression test freezes a 64 × 64 patch of cold molten glass in one tick. Reversing the column order changed 223 surviving cells on the original solver and zero after the fix. Both retained the expected 3,850 glass pixels. [ADR 0174](../adr/0174-phase-replay.md) explains how the 1/65,536-particle balance now picks survivors in physical order. This keeps the existing quantity calculation. The shader caps each bucket walk at 8,192 candidates, deferring an overflowing bucket intact. No bucket approaches that bound in these trials.

Two 90-tick runs per version in old/new/new/old order, discarding ten warm ticks per batch, gave 1,120 timed ticks per version. Median tick cost changed from 8.715 to 8.688 ms and p95 from 11.694 to 11.086 ms. A prior sequence overlapped a camera replay and was excluded from this comparison. These measurements show no regression on the mixed load. They do not establish a speedup. The comparison preceded the explicit shader loop ceiling. The final shader passed the same reversed-glass test.

Run `cargo test --release -p jp-harness --test gpu_phase_replay -- --nocapture` on Metal. For the full comparison, run `python3 tools/sandbox-lab/phase_check.py --capture --control /path/to/pre-fix-sandbox_lab`. The control is the release example built before the solver edit. Without the optional control executable the script verifies determinism and skips the performance comparison.

**Verdict before repair** — Short cross-preset replays matched. Long mixed replays diverged when two chambers froze molten glass together. There was no measured wall penetration in the final samples. The material system still has independent settling, displacement and phase accounting issues.

## Fix order

1. **#502, determinism. Fixed.** 19 chambers first differed at batch 3 tick 358, then 21 by tick 360. Only the steel and sod chambers with molten glass showed a heat mismatch at first. The pressure solver spread small motion differences beyond these chambers. After Live.reset, 606 later comparisons already differed on tick 1. The 627 replay flags include these consequences. The atomic retirement in heat.wgsl picked which parcel left by thread arrival.
2. **#503, shelf deletion.** The browser collapse test showed sand disappearing on the edit tick. Isolate the mask edit and deletion order before changing the sleeping solver.
3. **#288, wet snow.** Lava + snow ended at 32 lava, 10 snow and 2 water with 63.62 g held in pores. The net loss was 74.55 g. The phase-change code clears held liquid and uses a batch-wide fractional retirement balance. Attribute each separately before treating the net loss as a pore leak.
4. **#504, persistent lava motion.** Pure lava remained awake after 6 s. Peak stored velocity was 0.683 px/s and the final surface range was 1.26 px. Confirmed independently in the source and sink test.
5. **#501, shallow sand.** The short sand flank measured 25.16° against 33° internal friction. The wider independent tap-pour test is the better measure of repose.
6. **#506, reflection.** Five horizontal mirrors exceeded 1 px centre error. Clerici solution against glass reached 2.657 px and against C4 reached 2.496 px. Investigate contact order after #502. A heavy liquid holding a cohesive block can have multiple stable outcomes.
7. **#505, sleep state.** Eight chambers moved between successive samples with all particle sleep bits set. Peak movement was 0.05637 px in liquid nitrogen + bromine. Inspect the cell's rest state and transitions separately from stale particle velocities.

## Capture and checks

Run `python3 tools/sandbox-lab/run.py`, then `python3 tools/sandbox-lab/analyse.py` and `python3 tools/sandbox-lab/report.py` at the worktree root with Metal available. Each run is serialized. Raw GPU snapshots stay under `target/sandbox-lab`. The sampler stops on nonfinite values, capacity violations or speed over 40 m/s. The 37.5 mm Sandbox runs at 60 fixed steps/s. Each of seven batches holds 220 sealed 16 × 16 chambers with 4 px walls inside the 400 × 220 tank. Each starts with two adjacent 4 × 8 deposits. Static materials occupy fixed ground masks. Steam enters via the real tap, one chamber per tick after placement. Gas shares the atmosphere. Pressure iterations and phase bookkeeping are shared across a batch.

The 55 materials and 1,485 distinct pairs give 1,540 trials. 120 contain only static masks or gas. Of 1,420 trials with particles, 1,273 reported uninterrupted sleep at all samples from at least tick 330 through 360. Peak movement is the symmetric nearest-neighbour distance between consecutive position sets over ticks 358–360. Median was zero and p95 was 0.0608 px. Eight 2 px surface bins gave pure water a spread of 0.182 px. The mean height of occupied bins changed by more than 0.5 px over the last second in three trials, led by steel + molten glass at 1.990 px during phase change. The flank fit uses the longer occupied slope, a small chamber indicator only. Cohesive blocks can keep their shape.

Left-right reflection gave median/p95 centre errors of 0.039/0.358 px. The vertical swap keeps gravity downward, so compare horizontal bias separately from real stratification. Median/p95 horizontal change at 90 ticks was 0.017/0.232 px. Moving chambers one row and column in row-major order shifts by half an 8 px sleep tile. Median/p95 centre distance at 90 ticks was 0.039/0.425 px. Twelve exceeded 1 px. This also changes neighbours and colour seeds, so the shift alone cannot prove a seam fault.

Low, high and ultra at simulated presentation rates of 30, 60 and 144 Hz rendered the actual offscreen view. All nine sorted particle and thermal snapshots matched at ticks 1, 5, 15, 18, 19 and 20 across all cases. The browser stress run compared 200 motion checksums over 240 ticks including a repeat and stalls. All matched. This short test misses #502. Snapshots exclude air and internal pressure buffers.

## Mass, heat and reactions

The matrix records nominal particle kg corrected for pore water and oils, salt given and taken and partial boil-off. The heat pass uses full particle mass until retirement. Each chamber reports particle enthalpy and inventory separately. The seven independent batch ledgers add heat to air, guard clamps, phase bookkeeping and evaporated mass from the solver every tick. Residuals between ticks 1 and 360 range from −108.11 to +55.37 g and −2,497 to +4,183 J against 680–1,109 kg and 132–181 MJ. This is a particle budget. Shared gas, buoyancy and off-slice combustion prevent a closed per-chamber atmospheric audit.

Water + salt moved 70.36 g of salt into solution while preserving inventory. Sand + water retained 210.94 g in pores, exactly four water pixels. Lava + water lost 49.63 g into vapour. Contact with molten glass turned eight glass parcels solid in the water chamber. Lava melted one ice parcel. No unexplained product species or runaway was seen in this six-second contact window. No forced ignition, weapons or externally triggered explosive chemistry runs in this native particle path.

## Cost and stress

The matrix includes 55 repeated-material stress batches and eight specific contacts with GPU timestamps. Each repeats one pair across 220 chambers, up to 14,080 active particles. After four warm-up ticks the median for thermite reached 13.17 ms, turf 13.12 ms and water + ice 12.96 ms. On thermite the separately timed friction sweep was 2.07 ms across 220 dispatches. Pressure multigrid led the water + lava contact. These measurements include concurrent work, retained solver features across resets, GPU submission and waiting. They exclude readback. Rerun idle before making performance claims.

The browser full-width pour retained all 51,480 parcels after 720 ticks, p95 12.6 ms. Mixed chaos peaked at 30,373 and ended at 27,496 with 3,565 water depth exports, p95 15.6 ms. Over 600.27 seconds of idle, 36,000 steps retained all 1,400 particles. All 600 second samples preserved count and the motion checksum stayed constant from second nine onward. Peak sampled speed after minute one was 5.81 × 10⁻⁸ m/s.
