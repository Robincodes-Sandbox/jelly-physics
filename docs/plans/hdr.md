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
  emission added. Air is left out: see-through over a backdrop without emission, or off the terrain and within
  AIR_LIFT (4x) of the background's luminance, which catches the faint halo and haze over the dark air. The dark air
  is the night around the scene; metering it, or the lava's halo over it as dark matter, made pouring lava dim the
  picture the wrong way. The level is half the
  mean log2 luminance (the scene key, Reinhard et al. 2002) and half the log2 of the mean (which a small bright patch
  moves); under 10% matter it leans to REF. It adapts in the log domain, 0.4 s brightening and 1.2 s darkening, by
  the time ticked since the last meter (`Hdr::owe`, `pay`), and writes the exposure, KEY of the way from the adapted
  level to REF, clamped to -3..+1.5 stops, to a 32 B buffer the draw reads. Turning HDR on snaps it.
- The meter is its own op list (`hdr_ops`) after the view's kernels, since `view_kernels` drops its last op with
  heat off. `Live::exposure` reads it back without waiting, a frame or two late, for the viewer's backdrop.
- `draw.wgsl` `fs`: the old `fs` became `base`; with `ctl.hdr` on, decode sRGB to linear, add emission, times the
  exposure, tonemap, encode sRGB by hand (the surface is Bgra8Unorm with the suffix stripped).
- Emission colours (`glow_colour`, `glow`, the gas colours) are display colours: each writer decodes them with
  `to_linear` first. Before that, AgX took lava to cream.
- `ctl.hdr`: 0 off, 1 ACES fitted (Narkowicz), 2 AgX. Replaces one pad word in `Ctl` (live.rs, ctl.wgsl,
  draw.wgsl).
- Viewer: key `Y` and the footer button `hdr`, saved in prefs; `?tonemap=aces|agx` picks the curve. The backdrop
  (backdrop.js `expose`) takes a CSS brightness of 2^(ev / 2.2) so the sky dims with the scene.
- Not covered: the laser beam (laser.js, drawn in JS over the picture) and the flats/3D look get the tonemap and
  exposure but no emission.

## Steps

1. Plan (this file).
2. Engine: Ctl field, emission buffer and writers, meter, draw path, Live API (`set_hdr`, `exposure`).
3. Viewer: wasm bindings, key and button.
4. Checks: `crates/harness/examples/hdrstrip.rs` (lava pour in a dark room, bright scene into a cave), series,
   stills to `~/Movies/jelly-hdr/`, frame cost.
5. Gate, build-web, commit the wasm, publish, viewer-check.

## Done

- 1. Plan.
- 2, 3. Engine and viewer toggle (6a82fd0), backdrop exposure (264f31d).
- 4. Tuning and checks (3799499). Look numbers, all set by `hdrstrip`: REF -2.0 and KEY 0.6 (`calibrate`: the lit
  sandbox with sand and water at ev +0.004, mean luma 42.2 on against 42.4 off), AIR_LIFT 4, HOT_GAIN 4 (lava's
  emission peaks at 2.4, a stop and a quarter over white), AGX_SAT 1.4.

## Tonemap: AgX

ACES fitted against AgX, stills in `~/Movies/jelly-hdr/` (`<scene>-off|agx|aces.png`). Luma 0-255 over the frame:

| Scene | Off mean | AgX mean, p5 | ACES mean, p5, under 8 |
|---|---|---|---|
| lava, dark room, 9 s | 35.7 | 34.4, 17.1 | 20.8, 4.1, 80% |
| fire, oil, 6 s | 38.0 | 43.4, 21.1 | 27.8, 6.1, 69% |
| cave (ev +1.18) | 44.3 | 73.0 | 55.2 |
| snow field (ev -0.43) | 103.1, p95 235 | 86.6, p95 182 | 83.1, 45% under 8 |
| lit sand and water | 42.4 | 42.2, p5 19.9 | 81% under 8, p5 5.1 |

AgX, because ACES crushes the darks: its toe takes the sandbox's dark air (21) to 4-8, so 70-96% of the picture
goes black in dark and ordinary scenes alike, and every material with it. AgX leaves the lit sandbox where it was
(mean change 2.5) and puts the over-white in the lava, flame and glint. Its costs: diffuse white rolls to about 0.79,
so snow reads greyer (p95 235 to 182); AgX desaturates hot colours toward yellow, so it has the punchy look's
saturation (1.4) without its power, and lava reads gold-orange rather than the off picture's orange. The dark cave's
air lifts with the +1.2 ev. If Robin wants snow whiter, the punchy look's power (contrast) is the lever, at the mid
tones' cost. `?tonemap=aces` shows ACES.

## Checks (hdrstrip, AgX, every 0.1 s)

- Lava pour in a dark room (pour 1-4 s): ev +0.843 before, falling monotonically to -0.146 at 4.1 s and -0.259 at
  9 s; within 0.05 of final from 5.1 s, 1.1 s after the pour stops; largest step 0.054 per 0.1 s; no reversals over
  0.003. Emission max 2.36, about 2980 pixels over white.
- Bright snow into a cave and out (walks 2-3.5 s and 9-10.5 s): snow ev -0.434; in, the cave's level -3.97 takes ev
  to +1.182, within 0.05 from 7.1 s (3.6 s after the walk, darkening at 1.2 s); out, back to -0.444 within 0.05 by
  11.4 s (0.9 s after, brightening at 0.4 s). No reversals. Glint about 25 pixels over white on snow, max 2.8.
- Fire on oil: ev +0.69 falling to +0.13; two reversals of 0.004-0.006 ev at 2.3 s while the flames flicker.
  Emission up to 4.8, 180-540 pixels over white.
- Cost, lava room at 5 s, 1225 x 672, 7 runs, medians (range); the GPU is shared with other agents' jobs, so these
  are noisy: view kernels off 0.246 ms (0.242-0.254), on 0.249 (0.248-0.256); meter 0.015 (0.015-0.016); draw off
  0.049 (0.047-0.051), on 0.092 (0.090-0.094). About 0.06 ms a frame in all against the 10 ms budget.

## Merged with train (7 Nov)

- Train merged at 28726234 (50ea97e0), a7c82d28 (52b8f801, machines and characters) and 7a511266 (9c254e66,
  weaponscale). Status: merged, checked, waiting on review.
- Re-homed: emit.wgsl's `emit_at` follows train's 7-word segment layout (`max(n, 7 * nseg * vw) + n`); look::Built
  carries the pixels and the hdr ops and density; the backdrop's expose sits beside train's zoom; `hdr` is back in
  prefs.js's boolean keys.
- Gate 358 passed, 0 failed, 6 ignored. Published viewers byte-identical to the branch's.
- hdrstrip after the merge: calibrate, lit sandbox AgX mean luma 42.1 against 42.3 off, ev +0.013; lava, ev -0.258 at
  9 s, emission max 2.37, about 2980 pixels over white; no NaN. Stills in ~/Movies/jelly-hdr/train-merge/.
- Checks on https://pixel-game-4.projects.localhost/b/hdr/ : viewer-check, pad-check x3, tank-check, mount-check at
  x10 and x2.5, artillery-check (?start=tankfield), ?gpu=0 and ?tonemap=aces viewer-check, no page errors. In the
  browser: mean luma 39.4 off, 40.1 AgX, 39.5 ACES, 39.3 off again; exposure finite over 3 s.
