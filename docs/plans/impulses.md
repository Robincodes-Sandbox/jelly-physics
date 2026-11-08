# impulses: every edit rect a particle is in applies (pixel-game-4#315)

Branch `impulses` from master 0318d403.

## The finding

`pour.wgsl` `leave_count` takes the first edit rect holding a particle (`edit_at`) and applies that one alone. Every
edit of a tick shares the one list (`Live::erase`, `ERASE_RECTS` = 1024): erase (z 0), kick (1), scorch (2), impulse
(3). So:

- two impulse rects over the same grains give them the first one's change of speed and lose the rest;
- an impulse under an earlier scorch or kick is lost entirely, and a stain queued after a round's push never marks the
  pushed grains (impact.rs: `hand_over` pushes, then `stain` scorches the same pixels).

Who uses impulses: the vehicles' loose-ground reactions (scene/bodies.rs `react`, from bodies/loose.rs: the hull's
footprint patch and each loaded station's patch, a machine's wheels' patches), the figure's feet and its round
reaction (webgpu/character.rs, through the same `react`), and the rounds' pushes (play impact/push.rs `hand_over`
through `Matter::push`, one 1 px rect per pixel). Blasts use kicks (heave.rs), not impulses.

## Step 1: the test (fails before)

`crates/harness/tests/gpu_impulses.rs`: a sand bed, two impulse rects (0.4 and 0.6 m/s along x) overlapping over its
middle, a third (0.5) under a scorch rect. Before the fix, master 0318d403:

| part of the bed | grains | mean vx | owed |
|---|---|---|---|
| rect 1 alone | 400 | +0.400 | +0.400 |
| both | 400 | +0.400 | +1.000 |
| rect 2 alone | 400 | +0.600 | +0.600 |
| under the stain | 800 | +0.000 | +0.500 |

## Status

- [x] test, failing before
- [ ] what is lost in practice
- [ ] the fix, frame cost before and after
- [ ] gate, re-pins, viewer, checks
