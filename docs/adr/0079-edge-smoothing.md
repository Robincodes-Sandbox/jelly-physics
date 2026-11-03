# 0079 Edge smoothing on screen

Status: accepted on the branch `lighting`, 2026-11-03 (ticket pixel-game-4#67).

## Context

Robin: "add sensible antialiasing too please to reduce the jaggies, like upscaling". The plain view is a grid of
world pixels fitted to the screen at 1.6 to 6.3 screen pixels each (ultra at 1920 x 1080 to low at 2560 x 1440), so
every slope of matter and ground is a stair. Wanted: smoother edges without blurring the pixels.

Options: sharp bilinear only softens each step's one-screen-pixel boundary and leaves the stair; a blur or MSAA-like
filter softens the pixels themselves; smoothing the ADR 0073 surface at screen resolution would need the particles in
the draw. An xBR/ScaleFX-style edge rule in the draw's fragment shader changes only the corners of stairs.

## Decision

`draw.wgsl` `smoothed`, the plain view only, when `ctl.aa` is 1: an EPX corner rule made continuous. In the quarter
of a world pixel nearest a corner, if its two neighbours across that corner agree with each other and not with it,
and neither agrees with the pixel beyond it on the other side (so lines and straight edges are left alone), the
corner is cut along the diagonal through the quarter's edge midpoints, antialiased over one screen pixel. "Agree":
both air, or both matter within 0.3 summed RGB, so grain speckle and the sun's gradients (ADR 0076) count as one.
Convex corners of matter round off, concave ones fill in; a stair of single steps becomes a slope. Premultiplied
throughout, so `clear_air` still blends with a page's backdrop.

`Live::set_smoothing(on)`, off by default (the picture tests compare the unsmoothed picture); the wasm `GpuView`
turns it on for a canvas; the viewer's header has a `smooth` toggle beside quality, kept in the prefs. It is one
button with one call, `set_smoothing`, so it moves to a settings page as it is.

## Measurements

`cargo run --release -p jp-harness --features gpu --example aabench`: a concrete disc, per tier and screen size, the
draw's wall time (200 draws a submission, best of five; Apple M5, other agents on the GPU, so an upper bound) and the
mean |drawn - true coverage| over screen pixels within 3 px of the true circle.

| tier | screen | scale | draw off ms | draw on ms | edge error off | on |
|---|---|---|---|---|---|---|
| low | 1920x1080 | 4.71 | 0.101 | 0.207 | 0.181 | 0.125 |
| low | 2560x1440 | 6.27 | 0.158 | 0.308 | 0.238 | 0.166 |
| high | 1920x1080 | 2.35 | 0.082 | 0.158 | 0.109 | 0.084 |
| high | 2560x1440 | 3.14 | 0.116 | 0.333 | 0.136 | 0.105 |
| ultra | 1920x1080 | 1.57 | 0.082 | 0.178 | 0.081 | 0.063 |
| ultra | 2560x1440 | 2.09 | 0.170 | 0.320 | 0.099 | 0.074 |

The edge is 22 to 31 % nearer the true circle; it costs 0.08 to 0.22 ms a frame here, most at low quality on a
large screen. On the RTX 5060 Ti (about 4x the M5's fill rate) that should be about 0.02 to 0.05 ms of an 8.3 ms
frame, not measured there; it is not nothing, hence the toggle. Crops: `target/aabench/disc.png`.

## Consequences

- Rough: slopes shallower than one in one keep their steps, each step's corner softened (a level-1 rule; xBR level 2
  or ScaleFX would follow longer runs at about twice the reads). The flats view and the 3D look are not smoothed.
- Not in the view budget's kernels: it is the draw's fragment pass, outside `jp budget`.

## CPU backport

None: the CPU viewer's picture goes to a 2D canvas the browser scales. A JS or wasm pass over the scaled frame would
cost far more on the CPU than it buys; the toggle is disabled on the CPU path. Row in docs/backport.md.
