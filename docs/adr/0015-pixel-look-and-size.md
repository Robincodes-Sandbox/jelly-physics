# 0015 The pixel look and a hand-sized pixel: 1.5 cm, liquid drawn per pixel

Status: accepted, 2026-10-05. Amends brief 7 (liquids) and settles ADR 0005's open question.

## Context

Brief 7 draws liquids "as a surface, never pixel by pixel". ADR 0013's live view took that furthest, a smooth
field shaded by depth, and Robin rejected it: "fluid should act as fluid sure but should be pixel based still". The
same film showed the 0.1 m pixel reading as slow motion: a 38 m tank.

Robin approved the film `public/report/restart/dam-apic-vs-flip.mp4` (bottom pane): FLIP water (ADR 0014) at a
1.5 cm pixel, 3 screen pixels a world pixel, lone drops as single pixels.

## Decision

1. Every world pixel is drawn as one crisp square, an integer number of screen pixels, nearest-neighbour. Nothing
   is drawn between world pixels.
2. A liquid's body is still the thresholded density field (brief 7 steps 1 and 2), snapped to the pixel grid. A
   liquid particle whose pixel falls outside that body is drawn as a single pixel of its own colour lifted toward
   white: spray, drops, the broken sheet. Water is a body of pixels plus the pixels it throws.
3. The play pixel is 1.5 cm. The dam break tank (480 by 120 px) is 7.2 by 1.8 m, the column falls in about 0.4 s,
   9k particles. The 0.05, 0.1 and 0.2 m runs stay in `jp report` as the scale check.
4. Depth colour, foam and refraction (brief 7 steps 3 to 5) stay, applied per pixel.

## Consequences

- The web viewer and the coming sandbox page run at 1.5 cm by default.
- At 1.5 cm the CPU reference costs about 5 ms a tick on the dam break natively; a bigger world in a browser needs
  the GPU path, which must take ADR 0014 first.
- ADR 0013's smooth-field shading is retired with the GPU live window; its draw shader is to be redone per pixel.
