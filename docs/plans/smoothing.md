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

## Numbers (M5, other agents on the GPU, so ms are upper bounds)

Second rule version (wide steps, next-tread slopes, parabola bumps) and step 3, 45 degrees averaged over four
sub-pixel offsets (`/tmp/smooth/run-contours1.txt`):

```
tier  rule        ms  ms2560   5deg 10deg 15deg 20deg 30deg 45deg  disc  pool  blob
low   off      0.084   0.139  0.209 0.206 0.203 0.199 0.203 0.200 0.185 0.042 0.272
low   epx      0.145   0.244  0.195 0.175 0.158 0.140 0.133 0.144 0.132 0.042 0.244
low   slopes   0.294   0.494  0.071 0.068 0.064 0.065 0.092 0.155 0.074 0.042 0.202
low   contours 0.634   1.097  0.071 0.068 0.064 0.065 0.092 0.155 0.074 0.007 0.127
high  off      0.087   0.143  0.113 0.110 0.110 0.108 0.110 0.104 0.112 0.042 0.150
high  epx      0.151   0.254  0.104 0.094 0.087 0.079 0.074 0.082 0.087 0.042 0.133
high  slopes   0.287   0.444  0.045 0.037 0.036 0.037 0.048 0.077 0.059 0.042 0.105
high  contours 0.647   1.072  0.045 0.037 0.036 0.037 0.048 0.077 0.059 0.007 0.063
ultra off      0.087   0.143  0.082 0.085 0.082 0.083 0.079 0.075 0.081 0.042 0.100
ultra epx      0.152   0.256  0.077 0.074 0.067 0.063 0.055 0.049 0.063 0.042 0.088
ultra slopes   0.284   0.432  0.038 0.035 0.035 0.032 0.038 0.048 0.039 0.042 0.073
ultra contours 0.627   1.069  0.038 0.035 0.035 0.032 0.038 0.048 0.039 0.007 0.042
```

The pool settles to whole pixels (bulk 1.000 a pixel), so its top is a straight row that off, epx and slopes leave
crisp; its 0.042 is that row's half-pixel offset from where the particles put the level, and contours (which draws
the level) takes it to 0.007. So it is not a bench floor, as the first version of this file said.

At 45 degrees every rule sees a stair of single steps whose sub-pixel offset is ambiguous (the same picture for
offsets across half a pixel); slopes is about EPX there (low 0.155 vs 0.144, high 0.077 vs 0.082, ultra equal).

`/tmp/smooth/emu.py` is a CPU port of `slopes` on a binary picture, for trying rule changes in seconds.

## Step 2: the slopes rule

`draw.wgsl` `slopes` (`Smoothing::Slopes`, `ctl.aa == 2`), MLAA-style, described in the comment above it. Follows
the edge along its row or column up to RUN 12 px each way; each end steps into p, into q, or stops; a step is one px
across, or up to DEEP 3 where the far end steps the other way. Opposite steps: a slope, from the next treads where
both ends are one-pixel steps (so 30 degrees' 2, 2, 1 treads average out). Same way: a parabola bump, curvature
from the next tread. Thin pixels and straight edges stay crisp; `same()` and `clear` as EPX.

## Step 3 design (density contours for liquids)

- `dens` grows by `np` words past `max(npix, 6*nseg*vw)` (`edge_at`); view.wgsl `boxsum` writes the smoothed
  density (quantised x4096, bits 0-15) there and `drops` sets bit 16 where the final pixel is drawn liquid.
- The draw binds `dens` as binding 4 (`fitted(..., 5)`); the view module stays at ten storage buffers.
- `Smoothing::Contours` = slopes everywhere plus, where the bilinear cell of four pixel centres has liquid and air
  corners only, coverage = smoothstep over 1 screen px of (D - 0.5)/|grad D|, each corner's D held on the side its
  pixel was drawn (LEVEL +- HOLD 0.05) so drops and streams are not lost. The four field words are read first and
  any cell all liquid or all not falls to slopes before a colour is read.
- Grains are left to slopes: their particles sit a pixel each on the grid, so their density adds nothing slopes
  does not already see in the picture, and a heap's top is speckle that the agree rule already treats as one.
- Flats view: not smoothed. Each flat is a band of `img` drawn smaller and raised; a rule would have to read
  neighbours inside each flat's band and composite partial coverage front to back across up to five flats, about
  five times the cost, and the HIDDEN pixels behind a nearer flat are stale. Not cheap; left as ADR 0079 left it.

## Status

- [x] Step 1 aabench extended
- [x] Step 2 slopes rule, measured
- [x] Step 2 30 degree weakness (30: 0.126 -> 0.092 at low); 45 is ambiguous, about EPX
- [x] Step 3 contours, measured; cost being cut
- [ ] Step 4 stills, branch viewer, checks, gate
- [ ] Step 5 ADR, backport row, branches.md, tix note
