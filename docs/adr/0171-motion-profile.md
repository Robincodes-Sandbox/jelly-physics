# 0171 · Runner motion profiles and input windows

17 December · #494 · High Meadow

The Workshop character already has coyote time, a landing queue, a release cut and helmet correction. A second queue in the game cannot shorten these windows and replayed presses can give a second jump. Keep the same player, collision mask, contact responses, heat and damage. Give a spawned runner an optional, validated profile through runner_motion_v1. No profile retains controls.toml unchanged. High Meadow supplies live values from public/game/feel.js. Neither camera zoom nor quality supplies any of them.

The eight values in order are grace and landing buffer in whole simulation ticks, tap rise and corner allowance in design pixels, downward gravity multiplier, apex ticks, downward limit in px/s and landing reach in design pixels. Zero disables an assist, except neutral gravity is 1. A disabled voluntary limit keeps the existing six-cell sweep safety ceiling. A missed landing must have a clear lateral sweep in the input direction and a new static sole contact. Never pull through a wall or grant support from air. Apply gravity changes to dry movement only.

Keep one intent per action in game time. Trigger ownership ends on release or change of weapon. Only buffer a single press near readiness. A swap requested during the initial kick may wait briefly. A small angular allowance on a pistol shot helps aim along a ledge. It cannot override the muzzle mask. A nearby explosion can hold a small fixed number of game ticks, retaining input, then resume at unchanged dt. Shake offsets pixels only. Decorative trails, dust and flash do no work on the world.

Record commands, actual ticks, player state and feedback on both sides of each window. Verify the real browser clocks separately. Repeat the nine-room route after changing any movement parameter. Check destructive play, confinement, input abuse and material scale with both visual and measured reviews.

## CPU backport

The shared Rust runner implements the optional profile. Only the WebGPU binding exposes it. No CPU browser or Workshop configuration change.
