# Body friction: sand's friction pushes on a body (pixel-game-4#313)

ADR 0121. Branch `bodyfriction` from train, footing merged in (its bearing lock, `body_load`, the plate cases).

## Design
- `matter.body_friction` (off by default, GPU only): grip.wgsl `open` and `mark` put each body's velocity, spin and
  mobility h^2 s / M, h^2 s / I, and each face's body, into the friction rows before the friction. Faces between a
  body's cell and an open one and between two of one body's cells take the body's velocity in the sweeps
  (friction_grip.wgsl), a row's stiffness gains n_b j W j^T, and the rows' j dp fold into the body colour by colour
  through integer sums. After the friction (and the lock's `after`) grip.wgsl `push` gives each body face's final
  impulse to the body's force sums, then `kick` and the faces. ADR 0119's `react` is gone.
- Off, nothing new is encoded and the friction list is train's: its own module, friction.wgsl with
  friction_grip_off.wgsl's empty hooks, so the compiler drops them. With the hooks in and a uniform test on cfg.b the
  rows cost 24% more (below).
- Shaders: grip_layout.wgsl (the region), friction_grip.wgsl (in the friction module), grip.wgsl (its own, 7 buffers).

## Measured (8 Nov), tanksand_footing, x2.5, base.sh; series in bodyfriction/before and bodyfriction/after
| case | before (merge bf971b4d) | after (3c57f783) |
|---|---|---|
| slide 2 m/s, lock off, body friction on | 1.914 m (friction off: ratio 6.10) | 0.332 m, ratio 1.06 to Coulomb 0.314 m |
| slide 2 m/s, lock on, body friction on | 0.721 m (react), ratio 2.30 | 0.135 m, ratio 0.43 |
| eccentric plate (0.2 W, 10 px), lock on, 8 s | turns -399 mrad, sink 1.68 cm | -479 mrad, rises 9 cm (tips onto its edge) |
| eccentric plate, lock off, friction on | -407 mrad | -431 mrad |
| tank x2.5 parked 20 s, lock on | sink 3.03 cm, 7.0 mm over the last 5 s | 3.15 cm, 7.5 mm |
| tank x10 parked 20 s, lock on | 2.43 cm, 9.5 mm | 2.49 cm, 9.5 mm |
| slide, everything off | 1.914 m | 1.924 m (noise: the base binary twice gave 1.933 and 1.793 m) |

The slide is the friction's and is fixed. The plate's turn and the tank's creep are not: the body's base now has
Coulomb friction and neither moved, so the moment a footing fails to resist is in the normal stress (the lock and the
pressure), not the shear. GPU test: crates/harness/tests/gpu_body_friction.rs (0.336 m on, 1.908 m off).

## Cost (jp budget, busy machine, against 38f818a6 built alongside)
| friction, ms a frame | base | hooks in, cfg.b 0 | off module |
|---|---|---|---|
| sand | 2.06, 2.58, 2.11, 2.05 | 2.59, 3.00, 2.57, 2.58 | 2.07, 2.07 (base 2.07, 2.06) |
| island | 3.83 | 5.01 | 3.53, 3.77 (base 3.55, 3.58) |

Dispatches are unchanged (sand 1619, island 1755). Island's friction is over its 3.0 ms on base too. With body
friction on, the friction with a body on grains is not measured yet (no budget pour has one).

## Status
- Implemented, measured, gate: see docs/branches.md.

## Next
- The lock-on slide stops at 0.43 of Coulomb: under a locked footing the sand the rows drag is put back still by the
  lock's `after` each substep, so the base and the block's front both resist. Look at it with #258.
- The eccentric plate and parked creep (#258): the normal stress under a footing, not friction. The eccentric plate
  with the lock tips onto its edge.
- body_friction on by default: wants 33-bearing's bands and the tank checks with it on, and the friction budget with
  bodies on grains measured.
- #311 (normal half, bodies.wgsl `push`): see ADR 0121 for how it fits; not taken here.
