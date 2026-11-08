# chipfix: a round turned back inside the turret threw a one pixel chip at the speed cap

pixel-game-4#295, branch `chipfix` from train at 9c254e66. ADR 0118 holds the law.

## Repro

https://pixel-game-4.projects.localhost/b/cpu-loop/?start=duel&play=turns&cpu=1,2&cpuerr=0.3 paused on the runaway
guard at page clock 9.733 s, every run.

## How it was found

On a throwaway local branch of cpu-loop (never pushed, deleted after), `strike.rs` `body_impulse` and `hits.rs`
`meet` logged every impulse and every meet: the round's mass, speed, the hit normal, cos_i and the arm taken. A
Playwright probe stepped the page and printed every body each tick near the pause. The bodies were turret body 8
(61 px, 6.09 kg), chips 18 and 19 shed at 9.667 and 9.683 (1 px, 0.0998 kg, inertia 2.34e-5), and the ground.

- No matter push touched the chips, and the ground under them never changed: not overlap ejection.
- The inertia was what `pixel_inertia` gives: not degenerate inertia.
- There was no late push.
- The meets, in order: the 62.5 g round bored the barrel twice and went on inside the turret at 698 m/s, down and
  left. The next turret pixel's normal pointed down, along its path (cos_i -0.45), and `meet` took that as a glance
  and turned it back up, keeping 0.95. The next did the same (cos_i -0.74) and turned it down again: body 8 took
  -7.2/+59.0 N s. It came down at 630 m/s into chip 19, whose top touched the turret, normal down again
  (cos_i -0.79). Turned back, the round lost 60.7 N s and the chip took it all: 608 m/s, cut to 400 by rapier.

The normal comes from a pixel's empty cells, and another body is no face, so a pixel reached through a body, or from
inside one, can have its normal along the round's path. Taking that as a glance turned the round back into steel.

## Fix

- `hits.rs` `meet`: a normal facing along the round's path is taken as no normal, so the hit is square (steel
  bores). The round is never turned back the way it came.
- `hits.rs` `throw`: met square, the round bores the chip and strikes its pixel out at 196 m/s, real but past what
  the rigid step and the guard hold. A piece the bore cuts loose with fewer than `[hold] body_min_px` pixels and
  faster than `SPENT_M_S` leaves the bodies and flies on as a fragment round with its exact units (`Strike::thrown`,
  booked in `Flight::source_units` and `thrown_units`).
- `hits.rs` `held`: a free body takes at most `(1 + e) u / (1/m + 1/M')`. `carry`: a lodged round's kept momentum
  goes to its pixel. Not the duel's cause, but the same chip with a round that stops in it.
- `bodies/src/lib.rs` `insert`: mass properties are computed at once, so an impulse in the tick a body is made is not
  lost.

## Check

`hits_tests/chip.rs`. A 10 px steel bar lies 2 px above anchored ground at 3.75 cm pixels and is struck, leaving a
1 px end chip beside it.

`a_round_coming_into_a_one_pixel_chip_through_the_body_beside_it_does_not_throw_it`: the duel's 62.5 g round at
630 m/s comes to the chip through the bar, the chip's normal along its path, the chip weighing the duel's 0.0998 kg.

| | before | face rule only | after |
|---|---|---|---|
| the meet | glance, turned back | bore | bore |
| chip took | 27 N s (about 270 m/s) | 19.6 N s, struck out | 19.6 N s, struck out |
| fastest body over the next second | over the guard | 727 m/s (the struck-out pixel spinning) | 1.31 m/s |
| the struck-out pixel | | a body at 196 m/s | a fragment round at 196 m/s, its units exact |

`a_round_stopping_in_a_one_pixel_chip_by_the_ground_does_not_throw_it`: a 4 kg round stops in the chip at 15 m/s.
Before `held` the chip took 60 N s (145 m/s); now 5.54 N s, the limit, and the fastest body over the next second is
17.3 m/s (cap 400, guard 75).

The duel on cpu-loop with chipfix merged (throwaway, never pushed, deleted) runs to 30 s with no pause; the fastest
body is 7.99 m/s, at 16.35 s. With the face rule alone it ran to 120 s, fastest 6.97 m/s.

artillery-check 28 ok, tank-check 19 ok on the chipfix viewer; stills in /tmp/chipfix/stills.

`penetration.rs` plate test: the 18 cm plate is free and 19 kg, so the round stays in it at the shared speed.

## Next

- A small body struck whole (a stop or ricochet, no pixel struck out) is still a body at whatever speed the limit
  gives it (#309).
- Bore depth against a recoiling light body: Poncelet is still taken in the world frame.
- Vehicle debris mass versus its share (#305). The blast push on light bodies (#306).
