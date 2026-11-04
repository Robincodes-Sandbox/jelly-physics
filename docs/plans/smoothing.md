# Smoothing (pixel-game-4#157), hand-over

Branch `smoothing`, worktree `~/Projects/pixel-game-4-smooth`. Robin, 4 Nov: everything looks a little jaggy; make
it smoother without losing the accuracy of the pixels. ADR 0079's EPX corner rule only cuts single-step corners.

## How it is measured

`cargo run --release -p jp-harness --features gpu --example aabench [off|epx|slopes|contours]`. Per tier (low, high,
ultra; 1920x1080) it draws concrete stairs at 5, 10, 15, 20, 30, 45 degrees, a concrete disc, a settled water pool
and a disc of water particles on a rotated lattice (not pixel-aligned), and records the mean |drawn - true
coverage| over screen pixels within 3 world px of the true edge, with the draw's ms at 1920x1080 and 2560x1440 (n
draws per submission, best of five). Water is drawn flat-coloured in the bench so the depth ramp does not count as
error. Output: `target/aabench/errors.csv`, `target/aabench/crops-<tier>.png` (rows shapes, columns rules).

## Step 1 and 2: numbers (M5, other agents on the GPU)

```
tier  rule        ms  ms2560   5deg 10deg 15deg 20deg 30deg 45deg  disc  pool  blob
low   off      0.083   0.134  0.209 0.206 0.203 0.199 0.203 0.166 0.185 0.042 0.272
low   epx      0.163   0.246  0.195 0.175 0.158 0.140 0.133 0.113 0.132 0.042 0.244
low   slopes   0.257   0.438  0.081 0.070 0.068 0.069 0.126 0.120 0.091 0.042 0.215
high  off      0.097   0.158  0.113 0.110 0.110 0.108 0.110 0.084 0.112 0.042 0.150
high  epx      0.172   0.279  0.104 0.094 0.087 0.079 0.074 0.044 0.087 0.042 0.133
high  slopes   0.251   0.400  0.045 0.038 0.037 0.043 0.066 0.036 0.067 0.042 0.111
ultra off      0.096   0.153  0.082 0.085 0.082 0.083 0.079 0.089 0.081 0.042 0.100
ultra epx      0.170   0.284  0.077 0.074 0.067 0.063 0.055 0.060 0.063 0.042 0.088
ultra slopes   0.248   0.384  0.038 0.037 0.036 0.036 0.050 0.074 0.044 0.042 0.076
```

The pool settles exactly to whole pixels (bulk 1.000 a pixel) so its top is a straight edge every rule leaves
alone; its 0.042 is the bench's floor (colour reference), not a rule's error.

## Step 2: the slopes rule

`draw.wgsl` `slopes` (`Smoothing::Slopes`, `ctl.aa == 2`): MLAA-style. Follows the edge on the fragment's side
along its row or column up to 12 px each way, classifies each end (step into p, step into q, stop), cuts along the
line through the end steps' midpoints, longer run of row/column decides, smoothstep over one screen px. Thin pixels
(lines, lone grains, gaps) and straight edges stay crisp; same `same()` agree rule and `clear` premultiplication as
EPX. Weak spots: 30 and 45 degrees at low, 45 at ultra, where runs are one or two pixels and the row/column choice
flips.

## Step 3 design (density contours for liquids)

- `dens` grows by `np` words past `max(npix, 6*nseg*vw)` (`edge_at`); view.wgsl `boxsum` writes the smoothed
  density (quantised x4096, bits 0-15) there and `drops` sets bit 16 where the final pixel is drawn liquid.
- The draw binds `dens` as binding 4 (`fitted(..., 5)`); the view module stays at ten storage buffers.
- `Smoothing::Contours` = slopes everywhere plus, where the bilinear cell of four pixel centres has a liquid and an
  air corner, coverage = smoothstep over 1 screen px of (D - 0.5)/|grad D|.

## Status

- [x] Step 1 aabench extended
- [x] Step 2 slopes rule, measured
- [ ] Step 2 30/45 degree weakness
- [ ] Step 3 contours
- [ ] Step 4 stills, branch viewer, checks, gate
- [ ] Step 5 ADR, backport row, branches.md, tix note
