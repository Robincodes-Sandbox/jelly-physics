# 0096 Flatworld: a local disturbance in the liquid loses the energy its 3D ring carries out of the slice

2026-11-06, flatworld, #215. Plan and numbers: `docs/plans/flatworld.md`.

The slab is a slice through a world W deep (`Settings::world_depth_m`: `air.depth_m` when set, else the world's
height; the air uses the same function). A source of half-width r0 in 3D sends its waves out as a ring, and the slice
through the source keeps r0 / r of their energy until the ring meets the world's faces at W / 2 (Lamb 1932,
Hydrodynamics, art. 255-256). As a rate on a packet at the group speed c_g: dE/dt = -(c_g / r) E for r0 <= r < W / 2.
Matched 2D and 3D landslide tests (Heller and Spinneken 2015, Coastal Eng. 104, doi:10.1016/j.coastaleng.2015.06.006)
put the decay exponent at x^-0.30 in a flume and r^-0.67 to r^-1.0 in a basin; geometric spreading alone changes it by
0.5, inside their 0.37 to 0.70.

## Decision

`[flatworld] on` (default on in `data/settings.toml`, off in `FlatworldSettings::default`). Four kernels once a tick in
`tick_ops`, before the substeps, on the last substep's grid (`crates/gpu/src/flatworld.rs`, `shaders/flatworld.wgsl`):

- `mark`: per 8 px block (the sleep's regions), the rms speed of its cells under pressure (phi over half a cell of
  hydrostatic head) and its average over the last LTA = 1 s.
- `spread`: a block over the wake speed is a source when it is the fastest within SEED = 4 blocks, at least twice the
  wake speed, at least CONTRAST = 2 times the blocks SEED past either end of its row's half-speed run (deep-water
  waves move the water at one speed along their length, so trains and seiches run to the walls and make no source),
  and driven: its speed CONTRAST times its LTA (the STA/LTA onset trigger, Allen 1978), or a driven source next to it
  last tick. A block already more than a block outside a source's run is in that source's waves and cannot be one.
  r0 is half the run. Other disturbed blocks take the shortest r through disturbed neighbours, and q, the time since
  the source was last driven. A block calm for a wave period forgets.
- `keep`: copy.
- `damp`: liquid particles (not grains, not frozen, not in the band) in cells under pressure get v.y and its affine
  column times exp(-2 (c_g / r) dt), c_g = (1/2) sqrt(2 g r0 / pi) (deep water, length 4 r0), while r0 <= r < W / 2
  and c_g q < W / 2, down to the wave's depth, 2 r0 below the surface (phi under 2 r0 / h cells of head): below half
  a wavelength the wave's motion is under 4 % (exp(-k z), Lamb 1932 art. 229) and what moves is a current or a
  body's flow. Not within NEAR = 2 blocks of a body's cell (the terrain word, slot plus 2): a body's own flow is its
  speed and drag, which the slab already gets per slice; without this a brick sinking through water ran 1.552 m/s
  against 1.462 (`gpu_bodyvisc`). A quarter of a gravity wave's energy is vertical motion, so 2 gamma on v.y is
  gamma on the wave.

Only factors at most 1 on velocities: mass and positions untouched, energy never rises. Grains are left (slides thin
in 3D, they do not slow; terminal velocity is intensive). Free motion is left: jets, crowns, spray and falling streams
are at zero pressure, and their heights are set by impact speed. Currents keep their horizontal speed.

One storage module of 10 buffers (the WebGPU limit); three block-sized buffers (16 + 16 + 16 bytes a block). No atomics, each block reads
only the previous pass: deterministic per device. No loop ceiling, substep cap or guard moved; the run walk is
capped at RUN = 64 blocks each way and only taken by blocks that are a local maximum.

## Consequences

- The static rise of the level by the pour's displacement (0.33 m, mass) is not energy and stays. In 3D a round
  stream of the nozzle's width would bring about (pi / 4)(d0 / W) of the slab's sand; that is the tool's mass share,
  for Robin (plan).
- The first crest of a pour is mostly the displaced water pushed out before the source is seen (about 0.1 s after
  the sand lands), so the 1 m gauge moves little; energy after the source is driven falls as the law says.
- Thresholds use the sleep's `wake_px_s` in pixels a second. At a larger world scale (#218) the threshold grows as
  the scale and Froude speeds as its root, so the law sees fewer disturbances there. Noted in the plan for #218.
- Cost: 0.04 ms a frame in the reference pours (0.10 in honey on a busy GPU), four dispatches a tick. `jp budget`
  times it as its own phase; its 0.05 ms comes from the overfill solve (1.70 to 1.65), whose worst pour reads 0.83 to
  1.13. A transfer from a line with headroom rather than one made cheaper first: Robin's to confirm.
- CPU backport: the CPU path is frozen; the law is GPU only (`docs/backport.md`).
