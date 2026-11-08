# chipfix: a round stopping in a one pixel chip threw it at the speed cap

pixel-game-4#295, branch `chipfix` from train at 9c254e66. ADR 0118 holds the law.

## Repro

https://pixel-game-4.projects.localhost/b/cpu-loop/?start=duel&play=turns&cpu=1,2&cpuerr=0.3 paused on the runaway
guard at page clock 9.733 s, every run.

## How it was found

On a throwaway local branch of cpu-loop (never pushed, deleted after), `strike.rs` `body_impulse` logged every impulse
into `body_trace`. A Playwright probe stepped the page and printed every body each tick near the pause. The bodies
were turret body 8 (61 px, 6.09 kg), chips 18 and 19 shed at 9.667 and 9.683 (1 px, 0.0998 kg, inertia 2.34e-5), and
the ground's cells x122..142.

- No matter push touched the chips, and the ground under them never changed. So it was not overlap ejection.
- The inertia was what `pixel_inertia` gives. So it was not degenerate inertia.
- There was no late push.
- The impulses, in order: body 8 took -17.9/-3.9, -18.4/-4.0, -11.7/-36.8 and -7.2/+59.0 N s (the round bored the
  barrel, bounced off the ground, struck its underside). Then body 19 took -0.44/-60.74 N s.
- 60.7 N s on 0.0998 kg is 608 m/s. Rapier cut that to 400 the next tick. CCD then put the chip on the ground's
  surface at y 25, spinning at 47 rad/s.

`meet` hands the body all the round lost, the law for a body held still. See ADR 0118.

## Fix

- `hits.rs` `held`: the most the met point can take, `(1 + e) u / (1/m + 1/M')`. `carry`: a lodged round's kept
  momentum goes to its pixel.
- `bodies/src/lib.rs` `insert`: mass properties are computed at once, so an impulse in the tick a body is made is
  not lost.

## Check

`hits_tests/chip.rs` `a_round_stopping_in_a_one_pixel_chip_by_the_ground_does_not_throw_it`. A 10 px steel bar lies
2 px above anchored ground at 3.75 cm pixels. It is struck, and the 4 kg round comes down on its 1 px end chip at
15 m/s.

| | before | after |
|---|---|---|
| chip took | 60.0 N s (145 m/s) | 5.54 N s, the limit 5.54 |
| chip speed after | 145 m/s | 13.6 m/s |
| fastest body over the next second | over the guard | 17.3 m/s (cap 400, guard 75) |
| momentum kept | | to 1e-3 |

`penetration.rs` plate test: the 18 cm plate is free and 19 kg, so the round stays in it at the shared speed.

## Next

- Bore depth against a recoiling light body: Poncelet is still taken in the world frame.
- Vehicle debris mass versus its share (tix).
- The blast push on light bodies (tix).
