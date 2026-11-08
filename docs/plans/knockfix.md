# knockfix: a pistol round knocks a figure once (pixel-game-4#314)

Branch `knockfix` from train ad23269b. ADR 0118 addendum.

## The bug

characters-check at `?start=tankfield&scale=2.5&figure=1`: "the round knocks it away ... no faster than knock_max"
(6 m/s). Peak 5.72 m/s on /b/characters and /b/cpu-loop, 10.5 on /b/chipfix, 11.5 on master and train.

## Cause (recorded, `hits_tests/figure.rs`, a 1.172 kg puppet and the x2.5 pistol round)

The round is 0.125 kg at 576.9 m/s, 72.12 N s. The figure's puppet is driven and keeps up to its room,
knock_max x mass = 7.03 N s a tick, the world taking the rest. Its mass is exact (1.172 kg from its units), so it
is not the wrong mass, and `carry` plays no part (a puppet lodges nothing).

Since chipfix `held` bounds the take as two free masses meeting, so the round lost 65.17 N s, not 72.12, and was
left flying at 55.6 m/s (6.95 N s); a puppet refuses the lodge, so nothing retired it.

| tick | round in m/s | lost N s | puppet took N s | round out m/s |
|---|---|---|---|---|
| 0 | 576.9 | 65.17 | 7.03 (room) | 55.6 |
| 1 | 55.6 | 5.60 | 5.60 | 10.8 |
| 2-29 | 10.8 to 0.26 | 0.01-0.17 each | the same | |

The puppet took 13.96 N s in all from one round: its room filled twice. The momentum stayed exact (the round never
gave more than it had); the figure was knocked twice. With the figure's decay the knock reaches about 2 x 5.7.

## Fix

`hits.rs meet`: a driven body (`Matter::body_driven`, `Body::driven`; a puppet is one) is not cut by `held`, as ADR
0118 meant ("fixed and driven bodies are unchanged"). The round stops in the first meeting and loses all 72.12 N s;
the puppet keeps its 7.03, the world the rest. The new trait method defaults to false; the GPU shell (strike.rs),
the preview's ghost and the test shell give it.

Test: `hits_tests/figure.rs a_pistol_round_fills_a_figures_room_once` (fails before: three meetings, 12.6 N s).

## Status

- [x] cause from data, fix, test
- [x] gate 399 passed, 0 failed, 6 ignored; build-web (only the GPU wasm changed); branch viewer; three wasm cmp same
- [x] characters-check all ok, knock peak 5.772 m/s (was 11.543 on train), get-up 0.817 s; artillery 28 ok; tank 19
  ok (x10); viewer-check clean
- [x] duel `?start=duel&play=turns&cpu=1,2&cpuerr=0.3` to 30.48 s page time, no guard pause, fastest body 7.99 m/s
  at 16.35 s (3644 frames), as on train

## Open

- Other driven bodies take no impulse (`impulse_at` returns None for a non-dynamic body but a puppet), so the
  puppet is the only one this changes.
- The puppet is a slab to the round: the figure is knocked, never holed or lodged in (ADR 0112).
