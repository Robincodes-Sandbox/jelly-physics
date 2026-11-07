# ADR 0111: controllers, the CPU player and turns

Status: accepted (pixel-game-4#273, #274), 7 Nov 2026. Branch `cpu-loop`.

## Context

Two tanks on the tankfield could be driven by one person at a time, in real time, and nothing ended. #273 asks for a
CPU player that aims with the engine's own ballistics and can be beaten; #274 for a turn-based mode beside real time,
and health so a match ends. Characters (#271) and machines (#272) are being built in parallel and must be able to sit
in the same seat later. The headless harness has to run a CPU-vs-CPU match without the page.

## Decision

- **The seam is in Rust** (`crates/play/src/control.rs`). A `Controller` turns what it sees (`Seen`: its host as a
  `HostView`, the others with their teams, whether it may act, whether a turn just began) into an `Intent` per tick:
  throttle, lay, aim point, trigger, weapon slot, power, jump, steer. Nine floats on the wasm boundary. `Player` passes
  the page's wants; `Cpu` (`cpu.rs`) plans. An `Oracle` flies a candidate shot; `Preview` is the engine's own
  `aim_preview`, so the CPU's arc is the arc the shot flies.
- **The page applies intents through the mounts it already had.** Keys, pad and pointer go through `match.player`,
  which asks the game (`player_input`) and passes them on as they came, or held while it is another's turn. With
  nothing seated (real time, every tank the player's, the default) the game returns them unchanged: no behaviour
  change. The CPU's intents are applied in `match.step` through the same `Mount`, so it fires by the same reloads.
- **The CPU** picks the nearest host of another team, grid-searches elevation and charge per weapon (main gun, rifle)
  then refines about the best, spread over ticks (`evals_per_tick`). An on-target plan scores the line
  of its last arc segment against the target's centre, plus a small preference for a full charge (flat, fast).
  Off-target, it drives toward the target and searches again, `moves_max` times. Its error is a normal draw on
  elevation and charge scaled to `spread_m` at the target's range: the page's slider, 0 to 3 m. The gun droops under
  its weight, so it trims its aim slowly and fires once the bore has held within `lay_tol_deg`.
- **Turns gate who acts; the engine always runs in real time.** Aim (`aim_s`), fire, settle: nothing in flight, bodies
  and matter calm for `quiet_s` (speeds at the reference pixel, Froude-scaled), `settle_max_s` at most. Then the next
  live seat.
- **Health** is the share of the knockout's mass loss not yet lost: the damage path strikes pixels out of the parts,
  the game reads the parts' mass. Out at `knockout_share`; the match is over with one team left.
- Numbers in `data/match.toml`, each a game choice.

## Consequences

- A character or machine plugs in by giving `host_view` its kind and the page's `apply` its fields (jump, steer are
  already in the intent).
- The match result does not depend on the frame rate beyond what the engine already does: turns are counted in
  engine ticks.
- Health counts the mass struck out, not hits: a glancing round that strikes few pixels does little, as it should.
- Any host can be seated: the page numbers the tanks, then the turrets, and each is the player's, the CPU's or out
  of it (a placed turret is out unless put in, and stands as a neutral obstacle). On the tankfield the turret blocks
  every line between the tanks, so tank against tank is played on `duel`, the course without it.
- The CPU searches the main gun and the rifle; the micromissiles are left out until their preview is the flight
  they fly (docs/plans/cpu-loop.md).
- Rough: the CPU does not read wind or lead a moving target; it may pick another host's grenade as its own landing
  when two are in flight (real time only).
