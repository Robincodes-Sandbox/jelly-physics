# ricochet: a round that ricochets off a figure into it knocks it once (pixel-game-4#316)

Branch `ricochet` from master 0318d403. ADR 0118, second addendum.

## The bug

figure3's records (/tmp/fig2probe/kr25-1..4.json), characters-check at x2.5: with the shooter at y 38 (aim -0.133)
the pistol round meets the figure at (339.6, 43.4), is turned down (574 m/s in, (334, -340) out) off a face whose
normal points down and left, and the next tick strikes the figure's legs and is turned up again. Peak knock 6.28 m/s
against knock_max 6; the figure slides to the wall and stays down. With the shooter at y 37 (aim -0.077) the round
stops in it (5.80, gets up).

## Cause

A puppet keeps what it is given up to its room (knock_max x mass) between takes, and the figure takes once a tick
(`Bodies::take_puppet`), so the room is fresh every tick. knockfix (#314) stopped a round flying on through a driven
body by not cutting it (`held`), but a ricochet off a driven body is still a ricochet: the round leaves with part of
its speed, and where the turn sends it back into the same body (off an arm's underside into the body below) it meets
it the next tick and fills the fresh room a second time. Nothing tied the room to the round.

Recorded in `hits_tests/figure.rs a_pistol_round_ricocheting_into_a_figure_fills_its_room_once` before the fix: an
arm-and-body puppet, 1.172 kg, room 7.03 N s, the x2.5 pistol round rising at 15 degrees. Tick 0 it glances off the
arm's underside at (103.0, 16.0), (557, 149) -> (332, -89) m/s; tick 1 it meets the body at (110.2, 13.8). The puppet
took 14.06 N s, two rooms.

## Fix

`Round::knocked` (flight.rs): the driven bodies a round has knocked, empty until it meets one. In `hits.rs meet`, a
driven body that takes from the round is added to it; met again, by a ricochet or any other path, it takes nothing
(`body_impulse` is not called) and the world takes what the round loses, as with a fixed body (`Met::taken` false).
The hit law is untouched: the round still stops, turns or bores as before, and its momentum is exact (the test checks
lost + kept = had). Only driven bodies are recorded, so tanks, turrets and loose bodies are untouched. A Vec, empty
and unallocated for every round that meets no puppet. ADR 0118, second addendum.

## Status

- [x] test, failing before the fix (14.06 N s against a room of 7.03)
- [x] fix: the test passes, the puppet takes one room (7.03 N s), the later meeting goes to the world
- [ ] characters-check x2.5, six runs
- [ ] gate, build-web, branch viewer, light set
