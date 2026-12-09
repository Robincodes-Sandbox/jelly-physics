# 0124 Liquid seams and live render work

9 December 2026, feat/rendering, #341. Extends ADR 0073.

The liquid display builds a solid-looking surface from density and uses the nearest particle contribution for colour. A sealed pixel can be four pixels from a dense neighbour, which can in turn be one pixel from its contributing splat. The previous two-pixel colour search sometimes left a pixel classified as liquid with no colour to draw. The renderers now use the derived five-pixel limit for colour. They also leave zero-weight taps untagged, so a neighbouring liquid cannot claim a pixel to which it contributed no density. These changes affect pictures and their provenance. The simulation runs as before.

Splat and spray now dispatch from the same conservative live particle bound as the solver. That bound includes possible births since the latest tally and remains safe while a readback is pending. Surface and offscreen diagnostics use the same pass selection. In a browser fixture with 262,144 reserved slots, each pass ran 1,024 workgroups before, and now runs one in an empty scene and two with 400 particles. This measures submitted work, so it does not imply an equivalent frame-rate change.

The native picture regression draws water below a roof into a seam that needs a farther colour lookup. It checks the visible liquid, zero-weight tags, and CPU/GPU agreement. The browser regression covers capacity, placement while matter is held, reset, and backdrop switching.

## CPU renderer

The reference liquid renderer mirrors the colour lookup range and ignores zero-weight taps. Workgroup sizing is specific to the GPU renderer.
