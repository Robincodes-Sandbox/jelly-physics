# Perf snapshots

`tools/astra-metrics.sh <ref> docs/perf/<name>` records one build on a fixed set: `jp budget`, `jp budget blasts
--pixel 0.0075`, four inspect scenarios with a speed guard (x-k1-hose-blast, x-k1-hose-bursts, k1-lava-sea,
x-draw-lava-sea) and `jp cases --gpu`. The card images stay local (gitignored); the series and text are kept.

- `pre-astra/`: tag `pre-astra`, master f0bf926, 4 Nov 2026 08:54 to 09:06. The machine was busy (load 14 to 62
  from other projects' cargo builds, GPU 60 to 79 % at the bookends), so the ms columns are high and noisy.
  Dispatches, substeps, vmax and case values do not depend on load. Compare timings A B A B on a quiet machine
  before quoting a gain.
