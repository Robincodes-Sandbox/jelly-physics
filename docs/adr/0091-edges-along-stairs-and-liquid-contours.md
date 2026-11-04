# 0091 Edges along stairs, and liquid edges from their density

Status: accepted on the branch `smoothing`, 2026-11-04 (ticket pixel-game-4#157). Extends ADR 0079.

## Context

Robin, 4 Nov: "it'd be good to try and do some aliasing or anti-aliasing across the board because everything does
look a little bit jaggy ... make things look kind of smoother without losing the accuracy of the pixels". ADR 0079's
EPX rule cuts only the corner of each single step, so a shallow slope keeps its treads with rounded ends, and a
liquid's surface is drawn on the pixel grid wherever its particles actually sit.

Options: xBR level 2+ or ScaleFX (longer neighbourhoods, fixed patterns, several passes); an MLAA-style rule that
follows each stair along its run and cuts along the line it approximates, in the one fragment pass; for liquids, an
edge from the particles themselves, since the view already box-sums them into a density field to make the body.

## Decision

Two rules in `draw.wgsl`, after ADR 0079's `smoothed`, chosen by `ctl.aa` (`Smoothing`, `Live::set_smoothing_rule`):

- `slopes` (2): across the edge on the fragment's side of its pixel, the edge is followed along the row or column
  up to 12 px each way. Each end steps into one side, into the other, or stops; a step is one pixel across, or up to
  3 where the far end steps the other way (a steep stair seen along its risers). Opposite steps are a slope: the
  line through the edge's middle, its slope from the end steps or, where both are one pixel, from the next treads
  (so 30 degrees' uneven 2, 2, 1 treads average out). The same way at both ends is a bump or a dent: a parabola, as
  curved as the next tread says (a disc's top). The row's or column's longer run decides; coverage by distance
  past the line, antialiased over one screen pixel. An edge with no step at either end, and any edge of a pixel one
  thick across it (a line, a lone grain, a one-pixel gap), stays crisp. ADR 0079's agree rule (`same`, 0.3 summed
  RGB) and the `clear` premultiplication are kept.
- `contours` (3): slopes, and where the bilinear cell of four pixel centres has only liquid and air corners, the
  edge is the half-bulk crossing of the view's box-summed density (`boxsum`'s 3x3 sum, the field whose threshold
  makes the body), bilinear between the centres, antialiased over one screen pixel by its gradient. Each corner is
  held on the side the picture drew it (LEVEL 0.5 +- 0.05), so drops and thin streams are never lost: the contour
  only moves the edge between pixel centres. `view.wgsl` writes the field (x4096, 16 bits) and a liquid-drawn bit
  past `max(npix, 6 * nseg * vw)` of `dens`, which grows by npix words; the draw binds `dens` read-only (binding 4),
  so the view module stays at ten storage buffers. The four field words are read first and a cell all liquid or all
  not goes to slopes before any colour is read.

`set_smoothing(true)` now means `contours`. The viewer's `smooth` toggle is unchanged; `?aa=off|epx|slopes|contours`
picks the rule it turns on, for comparing them (`GpuView::set_smoothing_rule`).

Grains are left to slopes: their particles sit one a pixel on the grid, so their density says nothing the picture
does not, and a heap's top is speckle the agree rule treats as one. The flats view is not smoothed (as ADR 0079): a
rule there would read neighbours inside each flat's band and composite partial coverage front to back across up to
five flats, about five times the reads, over HIDDEN pixels that are stale behind nearer flats.

## Measurements

`cargo run --release -p jp-harness --features gpu --example aabench`: per tier at 1920 x 1080, mean |drawn - true
coverage| over screen pixels within 3 px of the true edge. Concrete stairs at 5 to 45 degrees (45 over four sub-pixel
offsets), a concrete disc, a settled water pool's flat top (the particles' level, 28.00 px at low), and a disc of
water particles on a rotated lattice. Draw ms: 200 draws a submission, best of five; Apple M5 with other agents on
the GPU, so upper bounds.

| tier | rule | ms 1920 | ms 2560 | 5 | 10 | 15 | 20 | 30 | 45 | disc | pool | water disc |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| low | off | 0.085 | 0.139 | 0.209 | 0.206 | 0.203 | 0.199 | 0.203 | 0.200 | 0.185 | 0.042 | 0.272 |
| low | epx | 0.145 | 0.244 | 0.195 | 0.175 | 0.158 | 0.140 | 0.133 | 0.144 | 0.132 | 0.042 | 0.244 |
| low | slopes | 0.337 | 0.539 | 0.071 | 0.068 | 0.064 | 0.065 | 0.092 | 0.155 | 0.074 | 0.042 | 0.202 |
| low | contours | 0.383 | 0.650 | 0.071 | 0.068 | 0.064 | 0.065 | 0.092 | 0.155 | 0.074 | 0.007 | 0.127 |
| high | off | 0.093 | 0.154 | 0.113 | 0.110 | 0.110 | 0.108 | 0.110 | 0.104 | 0.112 | 0.042 | 0.150 |
| high | epx | 0.151 | 0.254 | 0.104 | 0.094 | 0.087 | 0.079 | 0.074 | 0.082 | 0.087 | 0.042 | 0.133 |
| high | slopes | 0.327 | 0.512 | 0.045 | 0.037 | 0.036 | 0.037 | 0.048 | 0.077 | 0.059 | 0.042 | 0.105 |
| high | contours | 0.380 | 0.597 | 0.045 | 0.037 | 0.036 | 0.037 | 0.048 | 0.077 | 0.059 | 0.007 | 0.063 |
| ultra | off | 0.094 | 0.153 | 0.082 | 0.085 | 0.082 | 0.083 | 0.079 | 0.075 | 0.081 | 0.042 | 0.100 |
| ultra | epx | 0.152 | 0.256 | 0.077 | 0.074 | 0.067 | 0.063 | 0.055 | 0.049 | 0.063 | 0.042 | 0.088 |
| ultra | slopes | 0.325 | 0.502 | 0.038 | 0.035 | 0.035 | 0.032 | 0.038 | 0.048 | 0.039 | 0.042 | 0.073 |
| ultra | contours | 0.377 | 0.592 | 0.038 | 0.035 | 0.035 | 0.032 | 0.038 | 0.048 | 0.039 | 0.007 | 0.042 |

(epx ms from the run before the contours unrolling; off, slopes and contours from the last run.)

- Stairs from 5 to 30 degrees: slopes is 2 to 3 times nearer the true edge than EPX at every tier (low 10 degrees
  0.175 to 0.068, ultra 20 degrees 0.063 to 0.032). The concrete disc: 0.132 to 0.074 at low.
- 45 degrees: about EPX (low 0.155 against 0.144, high 0.077 against 0.082, ultra equal). A stair of single steps
  is the same picture for edges across half a pixel of offset, so no rule reading only the picture can do better
  on average; the bench's four offsets measure that, not one lucky one.
- Liquids: the pool's flat top, which every picture-only rule leaves where the grid put it (0.042, half a pixel's
  offset from the particles' level), goes to 0.007; the water disc 0.244 to 0.127 at low and 0.088 to 0.042 at
  ultra against EPX.
- Cost: contours 0.38 ms at 1920 and 0.59 to 0.65 ms at 2560 on the M5, about 0.24 ms more than EPX; the view's
  extra writes are inside its kernels (one store a pixel in `boxsum`, one OR in `drops`). On the RTX 5060 Ti about
  0.1 ms of an 8.3 ms frame, not measured there.

Stills (`--example aabench_stills ~/Movies/jelly-smooth`): a sand heap, gravel, a basin of water with a splash and a
drawn concrete disc at each tier, the same frame under each rule, and a crop sheet per tier.

## Consequences

- One pass, no new buffers beyond `dens`'s npix words; the picture tests still compare the unsmoothed picture
  (smoothing off by default in `Live`).
- 45-degree stairs stay at EPX's quality. A liquid against matter that is not air (water on sand, in a basin) keeps
  slopes' edge: the field there says where the liquid is, not where the other matter's edge is.
- The draw now reads the view's `dens`, so the view's reuse of it (column passes, glow) has to stay below `edge_at`.
- Not in the view budget's kernels: the draw's fragment pass is outside `jp budget`.

## CPU backport

None, as ADR 0079: the CPU viewer's picture goes to a 2D canvas the browser scales and the toggle is disabled on the
CPU path. Row in docs/backport.md.
