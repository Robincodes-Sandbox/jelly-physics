# CPU control and the game loop (pixel-game-4#273, #274)

Branch `cpu-loop`, ADR 0111. #273: a controller seam with a Player and a CPU that aims with the engine's own arc and
can be beaten. #274: a turn-based mode beside real time, and health so a match ends.

- https://pixel-game-4.projects.localhost/b/cpu-loop/?start=duel&play=turns&cpu=2 (you against the CPU, tank on tank)
- https://pixel-game-4.projects.localhost/b/cpu-loop/?start=duel&play=turns&cpu=1,2 (CPU against CPU)
- https://pixel-game-4.projects.localhost/b/cpu-loop/?start=tankfield (real time; the panel bottom right switches)

## Status (8 Nov 2026)

Merged with train at acaa2a83, viewer build d508aefa. One intent seam for every kind at c623d223, viewer build 8bfe4b27
(ADR 0111, "One intent for every kind"). Gate 370 passed, 0 failed, 6 ignored, machine hashes unmoved, wasm cmp same.
All of the train check list green plus cpu-loop-check and cpu_match; on the tankfield with `?figure=1` the panel offers
Tank 1, Tank 2, Turret 1, Loader 1 and Figure 1, and a CPU Loader (drives 19 px toward the player, then passes) and a
CPU figure (two shots in two turns) take their turns. Open: figure health (stays 1), the CPU does not jump, run or
steer a figure, the figure's muzzle is read from its current pose.

## What is where

- `crates/play/src/control.rs`: `Intent` (throttle, lay, aim x/y, trigger, slot, power, jump, steer; nine floats on
  the wasm boundary), `Seen`, `HostView`, the `Controller` trait, `Player`, the `Oracle` trait and `Preview` (the
  engine's `aim_preview`).
- `crates/play/src/cpu.rs`, `search.rs`: the CPU. Target the nearest host of another team; grid then refine over
  elevation and charge per weapon; lay, trim against droop, fire once the bore holds; off target, drive (hill-climb on
  the best score, reversed on a worse result or a tip past `move_tilt_max_deg`), `moves_max` times.
- `crates/play/src/game.rs`, `game_json.rs`: seats, turns (aim, settle, next), health from the parts' mass, the log,
  the landings, and the JSON the page and the checks read.
- `crates/webgpu/src/game_loop.rs`: `game_mode`, `game_seat`, `game_clear`, `game_cpu_error`, `player_input`,
  `game_tick`, `game_state`.
- `public/viewer/match.js`: the panel (real time or turns; each host player, CPU or out of it; the CPU's error), the
  banner, `jpMatch.state()` and `jpMatch.set()`, URL `?play=turns`, `?cpu=`, `?player=`, `?off=`, `?cpuerr=`.
  control.js routes keys, pad and pointer through `match.player`.
- `public/viewer/starts.js`: `duel`, the tankfield without the placed turret and with rock where the sand pit is.
- `data/match.toml`: every number, each a game choice or a measured threshold.

## Findings

- **The turret blocks the tankfield.** At x184 on the plateau its head stands across every line the tanks' -9 to +20
  degree lay can take at each other, so tank against tank there never lands a hit; rounds strike the turret. Hence
  `duel`, and the turret as a seat: with all three CPUs the tanks knock the turret out (in about 190 s at 0.3 m
  error); the turret's rifle cannot depress far enough to reach tank 1 at its start and lands on the left wall.
- **Settle ran to the cap every turn** at the first thresholds. Measured on the tankfield at x2.5 with nothing fired:
  a tank resting in sand rocks at 0.08-0.10 m/s and never sleeps; the fastest grain (live.vmax, global, one
  jittering grain is enough) reads 0.1-0.93 m/s. calm_body 0.1 and calm_matter 0.8 m/s at the reference pixel
  (0.16 and 1.26 at k 2.5) sit above both; settles now run about 2-3 s.
- **Micromissiles are out of the CPU's list.** A burst planned onto the far tank (preview end 24 px off the centre,
  on the barrel) flew to the box's top above it on the page. The preview flies the first pellet with a copy of the
  draws, but the flown burst did not follow it. Not chased here.

## Numbers (7 Nov 2026, tools/cpu-loop-check.mjs)

- CPU v CPU on `duel` at 0.4 m error: 29 turns, strictly alternating, every one fired; settles 0.5-2.2 s, none at the
  8 s cap; landings 1.59 m from the target's centre on the median, 12 of 29 struck; health 0.22 and 0; tank 1 wins at
  86 s page time. At 0.25 m one hit (2.2% of the mass) ends it in four turns.
- At 0.3 m the second shot throws a 1 px piece of tank 1 to rapier's 400 m/s cap and the viewer's runaway guard pauses
  the world at 9.7 s (pixel-game-4#295); the check stops on any guard notice and reports it.
- Player v CPU on the tankfield: the CPU holds on the player's turn, F fires and passes the turn, the player's F does
  nothing on the CPU's turn, the CPU fires.

## Rough, next

- The CPU on the move drives toward the target, which on the tankfield takes tank 2 into the sand pit: 75 px in its
  1.5 s move, 0.56 m below the rim, hidden from tank 1 and unable to climb out. A stop on a 0.3 m drop came too late
  (momentum carried it in), so `duel` fills the pit with rock instead. A move that reads the ground ahead would let
  the tankfield itself end.
- From the pit, tank 2's rounds struck tank 1 low (on the running gear) again and again with nothing bored out, so no
  health lost. A plan that prefers ending on the hull would make struck shots count.
- The turret seat targets the nearest host only; a turret that turns to the one it can reach would make the
  three-way end sooner.
- Micromissile preview against flight (above).
- Characters (#271) and machines (#272) are seated (above); jump and steer are in the intent but the CPU does not use
  them yet.
