# HDR and auto exposure

Ticket pixel-game-4#195. Branch `hdr`, worktree `~/Projects/pixel-game-4-hdr`, agent hdr-agent (opus-5.5).

## Design

- `img` stays exactly as it is: packed sRGB rgba8, alpha for air coverage and flags, the CPU renderer's picture.
- The over-white part goes in an emission buffer beside it, rgb9e5 (shared exponent, 4 B a pixel, `emit.wgsl`).
  The view module already binds ten storage buffers, so it lives in the view density buffer past the edge field:
  `emit_at() = edge_at() + npix()`, the buffer grown by a word a pixel. `clear` zeroes it.
- Writers, each only while `ctl.hdr != 0`:
  - `overlay.wgsl` `glow`: hot matter, glow colour times the glow times (T/T_ref)^4 (Stefan-Boltzmann), T_ref the
    lava's spawn 1150 C.
  - `gasview.wgsl`: flame and sparks, by their colour and age.
  - `airview.wgsl`: hot soot, by its glow.
  - `sun.wgsl` `sun_shade`: what the sun pushes past white (rim, shimmer), and a glint on near-white lit edges
    (snow, ice, salt).
- `hdr.wgsl` `meter`: one workgroup of 256 threads samples a 64 x 64 grid of the picture, decoded to linear with the
  emission added, and takes the mean log2 luminance. It adapts in the log domain, 0.4 s brightening and 1.2 s
  darkening, by the time since the last picture, and writes the exposure to a small buffer the draw reads. The
  first frame snaps.
- `draw.wgsl` `fs`: the old `fs` became `base`; with `ctl.hdr` on, decode sRGB to linear, add emission, times the
  exposure, tonemap, encode sRGB by hand (the surface is Bgra8Unorm with the suffix stripped).
- `ctl.hdr`: 0 off, 1 ACES fitted (Narkowicz), 2 AgX. Replaces one pad word in `Ctl` (live.rs, ctl.wgsl,
  draw.wgsl).
- Viewer: key `Y` and the footer button `hdr`, saved in prefs; `?tonemap=aces|agx` picks the curve.

## Steps

1. Plan (this file).
2. Engine: Ctl field, emission buffer and writers, meter, draw path, Live API (`set_hdr`, `exposure`).
3. Viewer: wasm bindings, key and button.
4. Checks: `crates/harness/examples/hdrstrip.rs` (lava pour in a dark room, bright scene into a cave), series,
   stills to `~/Movies/jelly-hdr/`, frame cost.
5. Gate, build-web, commit the wasm, publish, viewer-check.

## Done

- 1. Plan.
