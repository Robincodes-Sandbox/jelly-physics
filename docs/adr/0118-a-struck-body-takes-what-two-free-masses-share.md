# 0118 A struck body takes no more than two free masses meeting can share

2026-11-07, chipfix, pixel-game-4#295 (plan `docs/plans/chipfix.md`). Amends the hit law of `crates/play/src/hits.rs`
(pixel-game-4#248, docs/plans/hits.md) and the lodge of pixel-game-4#262.

## The bug

The viewer's duel at cpuerr=0.3 paused on the runaway guard at page clock 9.733 s. A body moved at exactly rapier's
`max_speed_m_s` (400 m/s) and spun at 47 rad/s. It was a 1 pixel turret chip (0.0998 kg) that tank 1's turret had
shed at 9.683 s. The main gun's 4 kg round bored the barrel twice, turned down, bounced off the ground, struck the
barrel's underside and came back down at about 15 m/s. It stopped in the chip.

`meet` gave the struck body what the round lost, `m (v_in - v_out)`, here 60.7 N s. That is the law for a body
held still, infinitely heavy against the round. The chip took all of it: 608 m/s, about 40 times the round's 450 J
as kinetic energy, cut to 400 m/s by rapier the next tick. None of the suspects was the cause. There was no overlap
ejection (no matter pushed), no degenerate inertia (2.34e-5 kg m2, as `pixel_inertia` gives) and no ADR 0042 late
push. The instrumented impulse log is in the ticket.

## Decision

- **The limit.** A round of mass `m` meeting a point of a free body takes at most the impulse of a collision of two
  free masses: `j = (1 + e) u / (1/m + 1/M')`. `u` is how fast the round and the point close along the push. `1/M'`
  is the point's inverse mass along the push, `share (1/M + (r x j)^2 / I)`, from the body's own mass, inertia, pose
  and velocity (`Matter::body_state`), and its share (`Matter::body_share`, 1 off a host). `e` is 0 for a bore or a stop,
  and the ricochet's `keep` for a turn. The momentum the round loses is cut to that where it would exceed it.
  The round's velocity follows, so the body still takes exactly what the round lost.
- **Free bodies only.** A host's part (a tank's hull, barrel or station, a machine's part) is joined to the rest of
  its host, which the struck point also moves, so the free-body bound is too tight for it. The barrel slice alone
  would have cut the duel test's round by 0.12% and left its lodged pixel drifting at 3.5 m/s from a barrel the
  joints held. Parts are not cut. Debris has no host, so it is cut.
- **Where it binds.** It binds only where the body is light against the round. A plate the round goes through
  does not notice it. A one pixel chip does. So does the 19 kg free test plate a 4 kg round at 2.9 km/s
  "stops" in: the two now share 502 m/s, where before the plate took the round's whole 11.5 kN s and the round
  stood still.
- **Fixed and driven bodies are unchanged.** Where `body_impulse` says the body took nothing (fixed, driven), the
  world takes the uncut amount, as before.
- **A lodged round keeps what it kept.** A round that stops leaves its matter as a 1 pixel steel body. The lodge
  puts that body at rest. A round a light body could not stop to rest still has `m v_out`. `carry` hands that to
  the lodged body at its centre of mass, and the round flies no further. Momentum is kept to 1e-3 in the
  regression test.
- **A body is weighed when it is made.** Rapier gives a new body an inverse mass of 0 until the next step
  (`RigidBody::apply_impulse` multiplies by `effective_inv_mass`). An impulse in the same tick as the body's making
  was lost without trace: the lodged pixel's `carry`, or a push on debris just shed. `Bodies::insert` now calls
  `recompute_mass_properties_from_colliders` at once.
- **No matter conversion.** The chip stays a body. Simulated at the speed the law gives (13.6 m/s in the test, 14.6
  m/s for the duel's chip), it is stable. `[hold] body_min_px` still decides when a falling piece becomes debris
  matter.

## Not changed

The viewer's runaway guard, `max_speed_m_s`, the substep cap, the loop ceilings and every case band. Masses stay
exact.

## Consequences

- The bore depth is still taken against a body at rest (Poncelet in the world frame). Against a light body that
  recoils, the true depth is shallower. Only the momentum is bounded here.
- Vehicle debris carries a slice-scaled mass but takes the full impulse (`share_of` is 1 with no host). The blast's
  push (`blast.rs`) hands light bodies impulses with no such limit. Both are logged as their own tickets.
