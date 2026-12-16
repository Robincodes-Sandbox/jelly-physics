# Front-plane experiments

Use the controls viewer at http://127.0.0.1:8796/ and run from the repository root with Python 3.12, Node, Playwright Chromium and WebGPU on Metal. Supply another viewer root as the first argument or set VIEWER_URL.

```sh
node tools/front-plane/run.mjs --list
ARCHIVE=1 node tools/front-plane/run.mjs
node tools/front-plane/run.mjs --replay lake-07-chamber-0-water-300
DENSITY=1 LAKE_TICKS=1200 node tools/front-plane/run.mjs --replay lake-15-chamber-0-water+jelly+oil-300
node tools/front-plane/run.mjs http://127.0.0.1:8796/ target/drops '^lake-'
```

The default target/front-plane output holds a plan, raw paired runs, viewer results and verdicts. A failing check returns 1. RECORD=1 keeps the same verdicts and allows baseline capture. RESUME=1 skips completed recipes only for matching WASM, material data and probe hashes. SHOTS=0,3,60 records unlit canvas samples. Timing includes queue completion, excludes setup readback and may vary with system load. Seeded placement does not guarantee bit-identical GPU schedules.

A generated name runs both densities. A saved failing name in setups/TEST-W3.json includes a density suffix and selects that exact recipe. Re-run the entire pair for a density comparison and both signs for mirror. Only the full command exercises all viewer routes. Regenerate the checklist with python3.12 tools/front-plane/plan.py checklist before expanding the grid. Re-evaluate a full recording with ARCHIVE=1 node tools/front-plane/judge.mjs target/front-plane.

The scene cases measure native alpha and colour against a dry reference at each tick. The open run omits the obstruction. In lakes the named layers run bottom to top. Time is 60 ticks/s, scale 0.0375 m/play px. The lake guard watches each step and the mesh velocity uses each step. Snapshots every five steps record the surface, fluid and boundary energy. The signed centre velocity integral is in metres, not volume transported. Mechanical energy excludes internal strain, slosh and heat. Compare each density to its own baseline since the out-of-plane cell thickness changes.

See docs/receipts/TEST-W3.json for the measured failures, known limitations and open tickets.

For #467 use the same pulses with an unregistered wall, a higher launch above the obstacle, and the Workshop scale. These runs isolate registration, contact and scale while retaining the original thresholds. The raised pulse clears the silhouette so the low foreground window can stay empty. Compare transported counts directly. The pulse probes also measure forward and reverse velocity sums, downstream counts and native opacity in a 3 by 3 sample around each particle. Opacity cannot establish material identity inside a solid.

```sh
CONTRAST=terrain RECORD=1 node tools/front-plane/run.mjs http://127.0.0.1:8796/ target/plain '^flow-'
CONTRAST=clear RECORD=1 node tools/front-plane/run.mjs http://127.0.0.1:8796/ target/raised '^(flow|through)-'
CONTRAST=workshop RECORD=1 node tools/front-plane/run.mjs http://127.0.0.1:8796/ target/workshop '^(flow|through)-'
```

For #468 and #469 record both qualities. The test-only readback copies the heat counters and the air field after the timed frame. The steam source is external. Nitrogen uses the same gas grid in a separate scene. Compare the signed stock changes, phase rounding and partial particle debits with the gas ledger. A missing reaction sink stays flagged.

```sh
RECORD=1 node tools/front-plane/run.mjs http://127.0.0.1:8796/ target/reactions '^(change|contact)-'
node tools/front-plane/transfers.mjs target/reactions
```

The second command requires both densities and writes cases.json and totals.json under the transfers receipt. It can also read a complete run.

Measure only the original timing selection on a quiet Mac. This starts one browser at a time. The scheduler waits for two successive samples with CPU idle at least 85% and GPU use at most 15%. If the host stays busy it fails without publishing a result. IDLE_SAMPLES sets the maximum wait in samples. Every trial must include the original 298 keys and meet the safety guards. A repeat exceeds the original 120% bound at least twice in three trials.

```sh
python3.12 tools/front-plane/isolate.py http://127.0.0.1:8796/ target/isolated
python3.12 tools/front-plane/performance.py target/isolated
cp tools/front-plane/timing.html docs/receipts/TEST-W3/timing/index.html
```

For the steam source control use STEAM_X=80 (outside), 84 (the scored location) and 96 (in the cavity). The standard run still uses 84. Compare the sum of transfer.puff on frames and control independently at each quality.

```sh
for x in 80 84 96
do
  STEAM_X=$x RECORD=1 node tools/front-plane/run.mjs http://127.0.0.1:8796/ target/steam-$x '^change-46-ring$'
done
```

A standalone replay may place different pieces in a suspension. The particle placement sequence advances across resets. PREFIX=1 restores the preceding non-lake cases on the same page and quality before a saved example. It disables resume and limits pictures to the target. The output includes the earlier cases. For example, the HIGH ring has 2,612 bean pixels after the standard sequence. Running the ring first placed 2,642. GPU contact order can still vary.

```sh
PREFIX=1 RECORD=1 SHOTS=0 node tools/front-plane/run.mjs --replay bank-30-ring-2 http://127.0.0.1:8796/ target/beans
```

Rebuild the investigation after a sweep. Supply measured folders in order. Run review.py with a separate stage name for each full run. It preserves the original receipt. findings.py adds the final per-key ledger and a comparison for each original flag. It stops on an unrecognised failure. Energy recovery uses both the original subtotal and the same subtotal with half the chamber lifting work. Its second series is a sensitivity check. The original 1% rule still scores the full series.

```sh
export PYTHONDONTWRITEBYTECODE=1
RECORD=1 ARCHIVE=1 node tools/front-plane/run.mjs http://127.0.0.1:8796/ target/sweep
DENSITY=1 LAKE_TICKS=1200 RECORD=1 node tools/front-plane/run.mjs http://127.0.0.1:8796/ target/long '^lake-(05-chamber-2-water|15-chamber-0-water[+]jelly[+]oil|07-chamber-0-mercury[+]honey[+]water[+]oil|02-none-0-water[+]jelly[+]oil)-300$'
python3.12 tools/front-plane/review.py energy target/sweep
python3.12 tools/front-plane/energy.py target/long
python3.12 tools/front-plane/findings.py energy
```

samples.mjs takes the original raw directory (with tick 0 screenshots), then the flow, boundary, wake, transfer and final sweeps. It reads the photographed bean patches and the full blob path at both densities. boundaries.mjs takes the wake and final screenshot directories (SHOTS=3,15,35), followed optionally by the original nested case and the two PREFIX=1 bean runs (SHOTS=0). The two geometry and motion shots use the same camera coordinates at HIGH. Rebuild the gallery HTML from tools/front-plane/{transfers,energy}.html when updating the measurements.

## Passage and motion (#467 and #464)

Use two locally served viewer roots. BEFORE is controls at 43598e4b with the
52186183 GPU build. AFTER is the current player build. Use the current tools
for both. The runner-only selection matches the page history on each side.
The remaining 188 pulses have no player. Their code path is unchanged and
the contact and raised pair is measured once. These jobs do not measure #470.

```sh
export PYTHONDONTWRITEBYTECODE=1
python3.12 tools/front-plane/routes.py
export RECORD=1 SHOTS=0,6,9,15,25,26,32,33,35,59
PATH_GRID=1 node tools/front-plane/run.mjs "$BEFORE" target/contact '^(flow|through)-'
CONTRAST=clear node tools/front-plane/run.mjs "$BEFORE" target/raised '^(flow|through)-'
PATH_GRID=1 node tools/front-plane/run.mjs "$BEFORE" target/old runner
PATH_GRID=1 node tools/front-plane/run.mjs "$AFTER" target/player runner
CONTRAST=clear node tools/front-plane/run.mjs "$AFTER" target/lift '^through-.*runner'
node tools/front-plane/flanks.mjs target/contact
python3.12 tools/front-plane/passage.py target/contact target/raised target/old target/player target/lift
cp tools/front-plane/paths.html docs/receipts/TEST-W3/paths/index.html
```

The 57 keys come from energy/explained.json, including the 20 residence
flags. Seed history can move a count across the old 25% cut. Preserve the
original gain and the replay gain. The added check rejects any connected
runny case below half of the raised peak downstream gain. The original
W3 judge and its empty-lane reference are unchanged.

In paths/grids.json.gz each key holds an ordered series of downstream,
raised, inside, visible and empty-lane counts. Each distinct grid records
the ticks that used it. Rows start at the bottom. Runs are [start, end,
bits] in row-major order, end exclusive. Bit 1 marks a pressure stop,
2 an owner with a connected half section, 4 a native pixel stop. Route
points are cell coordinates at direction changes. Each pressure cell is
two native pixels wide. Shortest paths use only faces. A path within the
launch height also proves a path in the unrestricted grid.

## Dry clearance and paired discharge (#467, ADR 0156)

Use an empty output directory per hash. BEFORE is the 9b746576 viewer,
AFTER the changed build. Keep the raised run separate even for powders.

```sh
rx='^(flow-(03|07|08|09|10|11|14|16|17|21|26|31|32|33|37|38|39|41|42|47|49|50)-|through-03-)'
python3.12 tools/front-plane/clearance.py
for stage in before after; do
  url=$BEFORE
  if [ "$stage" = after ]; then url=$AFTER; fi
  dst=target/grains-$stage
  RECORD=1 PATH_GRID=1 SHOTS=6,15,35,59 node tools/front-plane/run.mjs "$url" "$dst" "$rx"
  RECORD=1 CONTRAST=clear SHOTS=35,59 node tools/front-plane/run.mjs "$url" "$dst-raised" "$rx"
  python3.12 tools/front-plane/grains.py "$stage" "$dst" "$dst-raised"
done
```

The four-pixel check uses the narrowest width over time, in play pixels.
See grains/index.html for every gain and the per-tick compressed archives.
The dry/powder gate compares integer counts before rounding. The original
empty-lane judge remains separate. Run volume-check (dig), depth-visual-check
(wet) and workshop-motion-check (walk-fresh-sand and swim-2x) as controls.

## Inspect one frame (#477)

```sh
node tools/inspection-check.mjs "$AFTER" target/picture-check
INSPECT=1 RECORD=1 SHOTS=35 node tools/front-plane/run.mjs "$AFTER" target/marked '^flow-03-vessel--1$'
```

INSPECT adds seven presentations of the same selected frame to SHOTS.
Measurements use the original frame. The script turns off the markers
and compares the restored PNG byte for byte before it can advance.
Use this with selected non-lake cases only. Do timing separately.

## Matched inspector sweep (#479)

Use two fixed builds, before and after. For each STAGE run

    MARKERS=1 RECORD=1 node tools/front-plane/run.mjs "$URL" "target/wake-$STAGE"
    INSPECT=1 MARKERS=1 RECORD=1 SHOTS=15,25,35 node tools/front-plane/run.mjs "$URL" "target/shot-$STAGE" '^flow-03-vessel--1$'

Then compare with

    python3.12 tools/front-plane/wake.py target/shot-
    python3.12 tools/front-plane/wake.py target/wake-before target/wake-after

The marker pass doubles the number of presentations. Ignore timing in
these runs. Count pink seam and strand pixels separately, using the
unmarked frame to exclude small drops. See ADR 0158.

## Dig to bedrock (#480)

Run the current test script on a fixed build from before and after the change.

    RECORD=1 node tools/volume-check.mjs "$BEFORE_URL" target/old-cut undercut
    node tools/volume-check.mjs "$AFTER_URL" target/new-cut dig undercut
    python3.12 tools/front-plane/dig.py target/old-cut target/new-cut

The first two cuts under a roof must keep the background out. The third
cut opens the shaft to the sky. Inspect 23, 40 and 49 in w3/dig/.

## Rank the inspector markers (#479)

Repeat with STAGE set to before and after and URL set to the matching
viewer. Keep the full matrix in its original order. The extra HIGH replays
share a fixed six-case order including a water control. Their peak times
can differ from the full sweep. Save all ticks on a new baseline.

    MARKERS=1 RECORD=1 node tools/front-plane/run.mjs "$URL" "target/rank-$STAGE"
    DENSITY=2 INSPECT=1 MARKERS=1 RECORD=1 SHOTS=16,18,22,30,31,32,33,35 node tools/front-plane/run.mjs "$URL" "target/frames-$STAGE" '^flow-(41|30|36|34|45|02)-vessel--1$'

Compare both full matrices and both sets of captures.

    python3.12 tools/front-plane/sources.py target/rank-before target/rank-after target/frames-before target/frames-after

This checks the top five from 07684bfe. For a different baseline run
rank() first and update the capture selection. All five pairs must have
matching downstream and material counts on all 36 ticks. Extra renders
invalidate timing measurements.

## Reproduce the four added motion flags (#464)

The original and reviewed full runs are target/w8before (22c76aa1)
and target/w8complete (07684bfe). Both used MARKERS=1 RECORD=1. For
fresh recordings, the exact set difference can change. The two original
key sets and the differences are preserved in w3/motion-base/comparison.json.
Use a fresh viewer directory served under the same local root.

```sh
mkdir -p public/b/w9base
git archive 22c76aa1 public/index.html public/viewer/gpu | tar -x -C public/b/w9base --strip-components 1
RECORD=1 MARKERS=1 SHOTS=18,21,24,25,26,27,28,36 node tools/front-plane/run.mjs http://127.0.0.1:8796/b/w9base/ target/w9F0 '^(move-02-runner-land|move-02-crate-fall|through-05-runner--1|through-54-runner-1)$' >target/w9F0.log 2>&1
RECORD=1 MARKERS=0 SHOTS=18,21,24,25,26,27,28,36 node tools/front-plane/run.mjs http://127.0.0.1:8796/b/w9base/ target/w9F1 '^(move-02-runner-land|move-02-crate-fall|through-05-runner--1|through-54-runner-1)$' >target/w9F1.log 2>&1
RECORD=1 MARKERS=1 DENSITY=2 SHOTS=18,21,24,25,26,27,28,36 node tools/front-plane/run.mjs http://127.0.0.1:8796/b/w9base/ target/w9F2 '^through-54-runner-1$' >target/w9F2.log 2>&1
RECORD=1 MARKERS=1 DENSITY=2 SHOTS=18,21,24,25,26,27,28,36 node tools/front-plane/run.mjs http://127.0.0.1:8796/b/w9base/ target/w9F3 '^through-' >target/w9F3.log 2>&1
python3.12 tools/front-plane/motion-base.py target/w8before target/w8complete target/w9F{0,1,2,3}
```

The comparison checks both hashes against Git and verifies the recipe,
density, tick sequence and missing-pixel categories. It requires every
addition to occur on the base at least once. Runs 0 and 1 are the two
columns A and B. Runs 2 and 3 examine order sensitivity for HIGH jelly.
A non-reproduction leaves the attribution open.

## Check the hollow under the baked beans (#479)

Use the viewer built into the two commits. Supply the matching original
marker matrices (07684bfe in target/w8complete and 2b754dd1 in
target/w9complete). Inspection saves same-tick JPS1 centres in native
canvas coordinates. Only the coverage comparison uses the new blank
counter. This leaves the original 240 alpha threshold untouched.

```sh
for v in 07684bfe 2b754dd1; do
  mkdir -p public/b/w10$v
  git archive "$v" public/index.html public/viewer/gpu | tar -x -C public/b/w10$v --strip-components 1
  url=http://127.0.0.1:8796/b/w10$v/
  DENSITY=2 INSPECT=1 MARKERS=1 RECORD=1 SHOTS=16,18,22,30,31,32,33,35 node tools/front-plane/run.mjs "$url" target/w10$v '^flow-(41|30|36|34|45|02)-vessel--1$'
  MARKERS=1 RECORD=1 node tools/front-plane/run.mjs "$url" target/blank$v '^flow-'
done
node tools/front-plane/bank.mjs target/w1007684bfe target/w102b754dd1 target/w8complete target/w9complete target/blank07684bfe target/blank2b754dd1
```

The comparison requires both archived alpha planes, the same material
IDs and native centre locations on both builds, and zero centres in the
lost pixels. Pixel colours need not be identical. A coverage sample can
belong to another object, so a blank neighbourhood is a stronger warning
than a below-threshold one. Neither measures depth.

## Water in motion (#479 and #464)

The baseline W3 run in target/w9complete was captured on 2b754dd1.
For the short motion comparison use the later stride viewer at 00742db9
as BEFORE and the same build with the 0164 immersion change as AFTER.
Run from the project root, with both URLs ending in a slash.

```sh
INSPECT=1 SHOTS=8 MARKERS=1 RECORD=1 node tools/front-plane/run.mjs "$BEFORE" target/w10walkBefore '^move-'
INSPECT=1 SHOTS=8 MARKERS=1 RECORD=1 node tools/front-plane/run.mjs "$AFTER" target/w10walkPool '^move-'
MARKERS=1 RECORD=1 node tools/front-plane/run.mjs "$AFTER" target/w10matrix
python3.12 tools/front-plane/water-wake.py target/w9complete target/w10matrix target/w10walkBefore target/w10walkPool
```

Use short as the second directory to run just the motion checks in
a scratch checkout. That mode writes only the short data. The complete
comparison checks all sample indices, both raw and filtered marker
counts and matched player positions. Keep the two sand runs in the
page history before extracting the 24 water cases. GPU timings in
these reports include extra draws.

## Rank the original 99 non-timing cases

Run `python3.12 tools/front-plane/non-timing.py target/w9complete` with
the original 2b754dd1 recording. The program checks the embedded viewer
hash against Git. It keeps every triggered rule per case, verifies the
motion peak and records the largest category by cumulative missing
samples. The geometric and material classifications come from the
earlier paths and grains studies. Run
`python3.12 tools/front-plane/non-timing.py target/w10matrix ad107f4f`
for the later comparison saved separately in current.json.

## Enclosed contacts (#464, #479)

Use w9complete from 2b754dd1 and w10matrix from ad107f4f, as above.
For the archived pool exit use the HIGH inspector replay in w10walkPool.
Point AFTER at the viewer with ADR 0165. Preserve the order of scenes
in the short recording. Their ticks differ from the full matrix.

```sh
python3.12 tools/front-plane/enclosed.py target/w9complete target/w10matrix
node tools/front-plane/exit.mjs target/w10walkPool
CONTACT_PAIR=1 INSPECT=1 MARKERS=1 RECORD=1 SHOTS=8,22,26,27,30,32 node tools/front-plane/run.mjs "$AFTER" target/w11contact '^(pour-03-blob-onto|move-02-runner-exit|flow-30-vessel--1)$'
node tools/front-plane/contacts.mjs target/w11contact
MARKERS=1 RECORD=1 node tools/front-plane/run.mjs "$AFTER" target/w11matrixFinal
python3.12 tools/front-plane/enclosed.py target/w9complete target/w10matrix target/w11matrixFinal
```

CONTACT_PAIR omits the two named GPU dispatches on extra draws of the
same paused state. It checks dispatch order and restores the ordinary
image at the same tick. Only the separate full sweeps supply matrix
totals. Repeated GPU runs can move loose particles across pixel edges.
The paired check compares the same state, including the previous bank
hollow and the exit opening down to the floor.
