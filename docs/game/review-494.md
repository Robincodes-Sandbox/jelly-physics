# High Meadow play review · seed 487

## First pass at 27619fd7

The seven trenches span only 52–58 px across and 28–31 px deep. The route never requires a tool. Mountain silhouettes and a pale sun repeat in enclosed spaces. An eight-pixel floating turf step has no visible support. The rock lenses read better than the soil, but the straight strip boundaries, repeated pit profiles and tiny summit cue leave little incentive to dig.

Scores out of ten against a finished destructible-world game, from the nine parked views in GAME-4/before. Number rooms from zero at lower left. A five is readable but lacks a memorable action. An eight needs a distinctive silhouette, a legible route, useful material interactions and a payoff for exploration.

| Room | Score | Weakest feature |
|---|---:|---|
| 0 | 5 | The player reads clearly but nothing invites a first cut. |
| 1 | 3 | Nearly identical pits and no exposed seam to follow. |
| 2 | 4 | The first switchback appears unsupported. |
| 3 | 4 | The second ascent is a mirror of the first. |
| 4 | 2 | The central gallery is empty. No shortcut, water or reason to dig. |
| 5 | 3 | A flat approach under a uniform ceiling. |
| 6 | 3 | The upper exit has no distinct landmark. |
| 7 | 3 | Another trench with no hazard or reward. |
| 8 | 4 | A tiny glowing marker does little to announce the finish. |

## Movement review

The game and runner had separate early-jump queues. A UI toggle could never turn both off by adjusting one. Moved the window into the runner and tested the first refused tick. A first version of the landing assist counted only the lowest mask row. The leading boot of pose 4 starts one pixel above the trailing boot. Include those sole pixels after sweeping the full mask sideways. On the edge at x520, starts x491–493 now land with three pixels of help, x490 misses, x494 needs none. The four-pixel helmet correction clears x294 under the x300 roof but still blocks x296.

The 40 traces in feel.json contain tick, axis, press, hold, then the full runner binding state. A press five ticks off a ledge launches, six fails. Eight ticks early launches on landing, nine expires. Disabled, even one tick misses each window. The held jump lasts 40 ticks with two ticks of low acceleration at the apex. A 202 px fall deals 47.6 HP whether the voluntary cap is on or off. All 69 shelf approaches escaped, worst blocked run three ticks.

Second route review against the same nine images leaves the art scores unchanged. All nine rooms in 2,297 ticks versus 2,321, full health on both legs, aim error at most 0.213 px. The six 48 px steps remained reachable. All existing pits are on the walking route, so keep hazards off the mandatory floor. Next test structure loss, bypasses and combat under pressure.

## Combat and abuse review

An expired swap could be treated as a new request every tick. Keep the last input distinct from the equipped slot until the next real change. A press against a blocked muzzle could also fire later when the player cleared it. Cancel a queued shot on obstruction, blur or death. Hits use actual blast events. Shake never changes aiming or the budget camera.

Recheck with action.json and abuse.json. A pistol press four ticks early fires on readiness at tick 23, five early expires. Swapping three ticks before the end of recoil works with a three-tick window and fails with two. Alternating slots and pressing every tick yielded shots at 0, 20, 40, 60, 80. The rifle interval was seven. One degree of pitch was assisted, two left alone. The nearby blast at tick 31 held two ticks, retained a jump, then decayed from 1.5 px over nine running ticks. Both effects disappear when disabled.

The 222 px wall defeated repeated jump presses. Peak feet reached y84.2 from y24. Turning away escaped. Straight down against the boots the launcher was obstructed and emitted nothing. The angled blast case covers a valid ground shot. A 475-particle stream pushed the runner from x82 to x89.4 and left room to escape. A 5,568-grain pile trapped the runner, reducing HP to 99.3 by tick 160, without teleporting. Lava caused ignition and death. Restart remains available even when buried. The initial storage-order correction gave byte-identical repeats. The refined placement rule in 13ef2ea5 kept all four burial comparisons identical.

Run node tools/feel-check.mjs from the branch to start an ephemeral loopback server and replay headlessly. Supply individual names to select a subset. The browser requires WebGPU and the workspace Playwright installation. Exact traces go in target/feel-check.

## Repeatability after the terrain pass

Run node tools/feel-check.mjs --repeat for two independent launches of each deterministic case. Timing and screenshot probes belong in a separate single run. The command checks the entire JSON file, including per-tick positions and recoil.

The original fire probe ran ten ticks between paints and skipped the client completion step. Matching the client fixed its recoil discrepancy. The jet probe already waited, but a repeat missed a push at tick 17 and received two at tick 18. With notifications held for 12 ms in feedback.mjs, the first mismatch moved to tick 9 and 55 of 64 states differed. The queue had completed while a body force buffer was still pending. The new completion promise also joins the actual buffer maps, with each notification tied to one submission.

The delayed and undelayed runs now both end at x88.0954 with no differing state. A hot jet run separately held back 64 force, 64 particle, 64 tally and 16 heat notifications, with the same state in both runs. This tests delivery latency on a real Metal device. It does not emulate a different GPU architecture.
