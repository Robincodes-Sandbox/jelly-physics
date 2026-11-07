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

## One intent for every kind (after the merge with train, 7 Nov 2026)

Train brought three intents: jp-bodies `machine_drive::Intent` (ADR 0113, "the intent a player or the CPU fills"), jp-character
`controller::Intent` (ADR 0112, a figure driven through its own intent) and this ADR's `control::Intent`. Three seams for
one job means a CPU that drives a tank cannot drive a Loader or a figure without a second controller for each.

- **The seam is `jp_play::control::Intent`, and only it.** `Player` and `Cpu` fill it for every kind: tank, turret,
  machine, figure. The other two are kept as what they are, each kind's actuator, below the seam: the page turns the
  one intent into `view.drive` (tank, turret), `view.command` (a machine, which becomes `machine_drive::Intent` through
  `Bodies::command`) or `character_intent` (a figure, which becomes `controller::Intent`), and the trigger goes through
  the kind's mount (a `Mount`, or the figure's hand). Neither actuator changed, so a machine and a figure behave
  bit for bit as they did on train (machine_tests TANK_HASH and TURRET_HASH unmoved).
- **Why this one.** `machine_drive::Intent` is a drive and an arm: no aim point, no trigger, no weapon, and jp-bodies
  sits below jp-play, so it cannot know about turns or weapons. `controller::Intent` is a figure's walk, jump and hand,
  in jp-character, which jp-play does not depend on and should not: a tank has no legs. `control::Intent` already
  carries throttle, lay, aim, trigger, slot, power, jump and steer, the union of what every kind needs.
- **Hosts are read through `control::Hosts`.** `Vehicles` (jp-play) answers for tanks, turrets and machines from
  `Bodies`; `Seatable` (webgpu `game_loop.rs`) adds figures from the character cast. A figure's `HostView`: centre at
  half its height, trunnion at the shoulder, muzzle where the aim clears its silhouette, elevations -80 to 260 degrees
  (it turns round), and `full_charge`, since a hand fires at full power: the CPU searches its elevation alone.
- **Ids.** Vehicles and bodies number apart, so a figure's game id is `FIGURE_HOST` (2^20) plus its body id;
  `host_of` maps a struck body to its host (the vehicle's, else the figure's), and a figure's rounds carry that id so
  the game sees its own shot land.
- **A host with no weapon** (the Loader: no loadout row) is still the CPU's to take. It drives toward the nearest
  enemy up to `moves_max` times, then passes its turn (`Controller::passed`), so turns run on without it.
- The panel lists every host the page has: the tanks, the turrets, the Loader, each figure.

Gaps: a figure's health stays at 1, since its puppet mass is redrawn every tick, so a match against a figure does not
end by knockout (a POTENTIAL in game.rs); the CPU does not jump, run or steer a figure; its muzzle is estimated from
the current pose, not the pose it will have when the hand fires.

Weapons scale with the world (ADR 0110): the CPU's oracle is `Play::preview` after `at_scale`, so its arcs are the
scaled flight with no assumption of its own; `cpu_match` and the page's duel at x2.5 confirm it.
