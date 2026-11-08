# 0118 A round meets the face that faces it, a free body takes no more than two free masses share, and a piece too fast for a body flies as a fragment

2026-11-08, chipfix, pixel-game-4#295 (plan `docs/plans/chipfix.md`). Amends the hit law of `crates/play/src/hits.rs`
(pixel-game-4#248, docs/plans/hits.md) and the lodge of pixel-game-4#262.

## The bug

The viewer's duel at cpuerr=0.3 paused on the runaway guard at page clock 9.733 s. A body moved at exactly rapier's
`max_speed_m_s` (400 m/s) and spun at 47 rad/s: a 1 pixel turret chip (0.0998 kg, its slice's share of a turret
pixel) shed at 9.683 s, lying under the turret, just above the ground.

The instrumented viewer logged every meet. The main gun's round, 62.5 g at the viewer's world scale, bored the
barrel twice and was still inside the turret, moving down and left at 698 m/s. There the turret pixel it met had a
normal, from its open cells, pointing down: along the round's path, the face it would leave by. `meet` read that as
a glance (cos_i -0.45) and turned the round back up into the turret, keeping 0.95 of its speed. The next pixel did
the same and turned it back down (cos_i -0.74), and the turret took 59 N s upward. It came down at 630 m/s into the
chip, whose top touched the turret, so the chip's normal pointed down too (cos_i -0.79). Turned back again, the round
lost 60.7 N s, and the chip took all of it: 608 m/s, cut to 400 by rapier the next tick, and the guard paused.

None of the named suspects was the cause. No matter pushed the chip (no overlap ejection). Its inertia was 2.34e-5
kg m2, what `pixel_inertia` gives. There was no ADR 0042 late push.

## Decision

- **The face a round meets faces it.** The normal `Bodies::hit_at` gives comes from the struck pixel's empty cells;
  another body or matter is no face. So a pixel the round comes to through a body beside it, or from inside a body
  it is boring, can have a normal along the round's path. Such a hit (normal · path >= 0) is taken square, as one
  with no normal: steel bores, anything else stops. It is never turned back the way it came.
- **The limit.** A round of mass `m` meeting a point of a free body takes at most the impulse of a collision of two
  free masses: `j = (1 + e) u / (1/m + 1/M')`. `u` is how fast the round and the point close along the push. `1/M'`
  is the point's inverse mass along the push, `share (1/M + (r x j)^2 / I)`, from the body's mass, inertia, pose and
  velocity (`Matter::body_state`), and its share (`Matter::body_share`, 1 off a host). `e` is 0 for a bore or a
  stop, and the ricochet's `keep` for a turn. The momentum the round loses is cut to that where it would exceed it,
  and the round's velocity follows, so the body still takes exactly what the round lost.
- **Free bodies only.** A host's part is joined to the rest of its host, which the struck point also moves, so the
  free-body bound is too tight for it (the barrel slice alone would have cut the duel test's round by 0.12% and
  left its lodged pixel drifting at 3.5 m/s). Parts are not cut. Debris has no host, so it is cut. It binds only
  where the body is light against the round: the 19 kg free test plate a 4 kg round at 2.9 km/s "stops" in now
  shares 502 m/s with it, where before the plate took the round's whole 11.5 kN s and the round stood still.
- **Fixed and driven bodies are unchanged.** Where `body_impulse` says the body took nothing, the world takes the
  uncut amount, as before.
- **A lodged round keeps what it kept.** A round a light body could not stop to rest still has `m v_out`; `carry`
  hands that to its lodged pixel at its centre of mass.
- **A body is weighed when it is made.** Rapier gives a new body an inverse mass of 0 until the next step, so an
  impulse in the tick a body was made was lost. `Bodies::insert` calls `recompute_mass_properties_from_colliders`.
- **A piece too fast for a body flies as a fragment.** Met square, the duel's round would bore the chip and strike
  its pixel out; that pixel keeps the 19.6 N s it was given, 196 m/s and 10,000 rad/s. That is the right physics,
  and past what the rigid step holds (a 3.75 cm pixel goes 3 m a tick) and what the viewer's guard allows. So a
  piece a bore cuts loose (`Damage::debris`) with fewer pixels than `[hold] body_min_px` (the size under which a
  falling piece is debris matter, not a body) and moving faster than a round is spent (`SPENT_M_S`, 30 m/s) is
  taken out of the bodies and flies on as a round, as a burst's fragments do (`hits.rs` `throw`). It keeps its
  units exactly (booked in the flight's `source_units` and `thrown_units`), its centre of mass and its velocity
  there; its calibre is the diameter of a disc of its pixels' area, and its spin is let go. It is a round, not
  grains, because grains weigh a full pixel of their material and a vehicle's pieces weigh their slice's share:
  as a round the mass stays exact. A round's march is built for its speed. Only new pieces are thrown, never the
  body struck, which may be a character's or a resting projectile's.

## Not changed

The viewer's runaway guard, `max_speed_m_s`, the substep cap, the loop ceilings (a fragment with no room under
`ROUNDS_MAX` is refused and its units retired, as a burst's are) and every case band. Masses stay exact.

## Consequences

- The bore depth is still taken against a body at rest (Poncelet in the world frame). Against a light body that
  recoils, the true depth is shallower. Only the momentum is bounded.
- A small body struck whole (a stop or a ricochet, no pixel struck out) still stays a body at whatever speed the
  limit gives it: a light chip a non-resisting material stops in could leave over the guard. Not seen; #309.
- Vehicle debris carries a slice-scaled mass but takes the full impulse (#305). The blast's push hands light bodies
  impulses with no such limit (#306).

## Addendum, 2026-11-08: a driven body is not cut (knockfix, pixel-game-4#314)

`held` was applied to every body not a host's part, a character's puppet included. A puppet is driven: its figure
poses it, and it keeps what it is given up to its room (knock_max times the figure's mass) and leaves the rest to the
world, as a fixed body. Cut as a free 1.172 kg body, the x2.5 pistol round (0.125 kg, 72.12 N s) lost only 65.17 N s,
flew on at 55.6 m/s (a puppet lodges nothing) and met the puppet again the next tick, filling its room a second time:
13.96 N s from one round, and characters-check saw 10.5 to 11.5 m/s against knock_max 6. The momentum was exact; the
figure was knocked twice. So, as "fixed and driven bodies are unchanged" meant, a driven body (`Matter::body_driven`,
`Body::driven`) is not cut: the round stops in it, the puppet keeps its room and the world the rest. Test:
`hits_tests/figure.rs`.

## Addendum, 2026-11-08: a driven body takes from a round once (ricochet, pixel-game-4#316)

Not cutting a driven body closed the fly-through, not the ricochet. A puppet's room is fresh every take (the figure
takes once a tick), and a round turned off a puppet can be turned back into it: figure3 recorded the x2.5 pistol
round glancing off a face whose normal points down and left at (339.6, 43.4), down into the figure's legs the next
tick, and a peak knock of 6.28 m/s against knock_max 6. So a round carries the driven bodies it has knocked
(`Round::knocked`, pushed when one takes from it); met again by any path, such a body takes nothing and the world
takes what the round loses, as to a fixed body. The hit law (stop, turn, bore) is unchanged and the momentum exact.
Test: `hits_tests/figure.rs a_pistol_round_ricocheting_into_a_figure_fills_its_room_once` (two rooms, 14.06 N s,
before).
