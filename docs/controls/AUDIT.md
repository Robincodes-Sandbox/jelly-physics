# Workshop controls at 7530aab7

Corrected after FIX-C1. The first audit used the right browser builds but the wrong cell size for its controlled fixtures. That invalidated the movement conclusions. Use S0 (7530aab7), S1 (2464e0c3) and S2 (d8c7c522) for all physics measurements. C0, C1 and C2 tick files at 15 mm are preserved only to explain the earlier results. The original live keyboard, mouse, touch, frame-time and HUD captures already used the shipped page at 37.5 mm. Their values are retained in each S summary.

14 December 2026. C0 uses the shipped page and WASM. The playable Workshop runs in the browser. The native harness runs the simulation and tests and has no interactive Workshop front end.

[Desktop film](shots/C0-desktop.webm) · [frames](shots/C0-desktop-sheet.jpg) · [touch film](shots/C0-phone.webm) · [frames](shots/C0-phone-sheet.jpg) · [measurements](data/S0-summary.json)

## How to repeat

Serve public with COOP and COEP, branch notes and build stamp. With URL set to its root including a trailing slash, run these commands with a fresh tag in place of C0 to preserve the originals.

```sh
node tools/controls/capture.mjs "$URL" C0
bash tools/controls/sheet.sh C0
node tools/controls/trace.mjs "$URL" C0 .0375
node tools/controls/trace.mjs "$URL" C0 .0375 extra
node tools/controls/layout.mjs "$URL" C0
node tools/controls/contact.mjs "$URL" C0
node tools/controls/reach.mjs "$URL" C0
node tools/controls/report.mjs C0
node tools/controls/plot.mjs C0
FRAMES=docs/controls/shots/C0 node tools/overlap-check.mjs "$URL" many pivot crossing
```

Chromium on Apple Metal, 1 CSS pixel per device pixel. Phone is an emulated touch viewport with browser touch events. Both videos include entry, run, jump, contact with a walker and sustained water. The [desktop](data/C0-desktop.json) and [phone](data/C0-phone.json) files give events, HUD text, inputs, robot states and display samples. Position is in world pixels, velocity in m/s. Each robot occupies eight values from id through flash. The separate [tick file](data/S0-ticks.json) uses the shipped .0375 m for both cell and play pitch at 60 Hz. [Extra approaches](data/S0-extra.json) vary the obstacle, drop height and attacker spacing. These wait for GPU completion and exclude the HUD. Use the films for appearance and the tick file for timing.

## Movement

![Measured input and trajectories](shots/S0-motion.svg)

| Measure | Result | Evidence |
|---|---|---|
| Right press to first changed position | Desktop 6.19 ms, phone 8.10 ms. Both one display sample and one simulation tick | First D or touch-right down, one trial each. Excludes display scanout |
| Start, release, reverse | 5 ticks to 1.820 m/s, 5 to stop with 1.49 px drift, 5 to cross zero, 10 to full reverse | stop, turn at ticks 10 and 32 |
| Jump, 1 / 5 / 12 / 40 ticks held | All 30.03 px high, 57 ticks to ground, 11 within 1 px of apex | jump-* from tick 10. Same 0.1635 m/s gravity step throughout. [Tap](shots/S0-jump-1-28.png) and [hold](shots/S0-jump-40-28.png) |
| Walk off edge | Only +2 succeeds of +1 through +8 from first unsupported sample | edge-*, includes any trailing footprint support |
| Input before landing | 0 of 8 accepted, including 1 tick early | buffer-* aligned with drop landing at tick 71 |
| Air steering | First tick adds 0.0471 m/s vs 0.3924 on ground. Reversing after 12 ticks right takes 13 ticks to go left | air from ticks 16 and 28. Starting at full speed takes 39 ticks to cross zero in airturn |
| Falling, head catches | Fall clamps at −8 m/s (213 px/s). [Offset ceiling](shots/S0-corner-21.png) cuts height to 18.59 px, x stays 64 | drop, corner |
| Terrain | The single-pixel path and [1 in 4 stair slope](shots/S0-slope-63.png) reach x 145. Moving the step start through x 91–102 stops 8 of 12 approaches at 3 px and 11 of 12 at 4 px. A single successful stride was misleading. The 1 in 1 descent loses support for 33 ticks | chip, step-*, slope. No isolated pixel snag seen |
| Rest | y ranges 19.564–19.927 on the flat. Even during the initial stance vertical speed ranges from −0.4905 to 0 | stop. Subpixel solver motion warrants a check for visible shimmer |
| Water | Swim reaches y 89.69, +5.82 m/s peak, then descends | [water](shots/S0-water-43.png), hold 25–74 |
| Sand | 102 ticks right gain 8.64 px. Top speed 0.593 m/s and HP stays 100 | [sand](shots/S0-sand-43.png), shallow bed |
| Jelly | Peak y 31.40 with 4.62 m/s initial rise. Wet fraction stays 0, resisting movement without swim | [jelly](shots/S0-jelly-43.png), same hold as water |

## Play feedback and framing

- [Desktop entry](shots/C0-desktop-start.png) lists A, D, W, S and click. Space and arrow alternatives are absent. Five labelled slots. Keys select and move, with no independent keyboard aim in Workshop. Mouse input starts at (271,97). [Phone entry](shots/C0-phone-start.png) has four motion pads but no instruction to aim on the scene, still labels Esc and sends (0,0) before any scene touch. The first pose angle is −1.985 rad. These are cues present on screen, not a survey of new players.
- [Contact](shots/C0-desktop-contact.png) shows the existing flash, carried animation and path. Controlled slot 4 at tick 10 drops walker HP from 100 to 68 and starts a 0.18 s kick. The first flash lasts four ticks. Peak backward speed 0.925 m/s, target reaches x 202.37 from 177 before removal. Each live recording has 24 samples of enemy flash. The tick trace continues moving during the hit. No separate hit marker, pause or sound cue. No audio elements in either recording.
- [Desktop stream](shots/C0-desktop-jet.png) and [touch stream](shots/C0-phone-sustained.png) show the blue water itself. The 30-tick jet fixture peaks at 824 particles, pushes back at up to 0.264 m/s and records zero carried kick. Both layouts lack a dedicated aim point to distinguish contact in the spray.
- Camera origin spans 0 × 0 CSS px across both recordings while player travel spans 20.57 × 30.03 and 16.56 × 30.03 world px. Whole-room view throughout. No observed follow, lead or shake. No deadzone transition within that travel.

## Load, graphics and stability

| 120 kPa water | Frames timed | Frame interval median / p95 / worst (ms) | Simulation Hz | Particle gain |
|---|---:|---:|---:|---:|
| 1440 × 900 | 140 | 8.3 / 9.5 / 10.1 | 60.40 | 1,867 |
| 390 × 844 | 139 | 8.3 / 9.0 / 9.6 | 60.06 | 1,889 |

Desktop starts with four robots and has three at the timed start. Phone goes from three to two. Each interval covers 70 simulation ticks after spin-up, with recording on and screenshots outside the timed window. Maximum two substeps. No device loss, crash or speed guard. These short display samples cannot establish long-session stability or physical phone performance.

[Overlap log](data/C0-overlap.log) and [many](shots/C0-many.png) reproduce #411. All 60,940 water particles remain at tick 505 but 154 exceed the allowance of eight per 2 × 2 pixel bin and the worst bin (192,72) holds 47. Settled RMS 0.009 m/s. [Pivot](shots/C0-pivot.png) and [crossing](shots/C0-crossing.png) retain 24,800 each, maxima 9 and 7, RMS 0.004 and 0.001. Zero slit and dry samples in both deck checks, four halo samples on crossing. Local packing is the strongest reproduction of apparent loss. No evidence here of a global mass leak. The local static server also needed the usual generated viewer notes and stamp and a response for the missing favicon.

## Review at the playable scale

Run `node tools/controls/check.mjs S1 FIX` and repeat for S2. All 25 items now have at least one failing check on both original builds. Individual route checks that already worked are retained. Item 25 checks the disclosure only. [C1](data/S1-check.txt) · [C2](data/S2-check.txt) · [C2 contact frames](shots/S2-fight-sheet.jpg) · [touch HUD](shots/S2-phone-hud-hose.png). A failure can be one part of a combined requirement.

- Two walkers hit on ticks 140 and 146. Each robot retreats independently. The phone tour reaches 88 HP after 3.7 s. Both high-pressure spray targets still have 100 HP. C2 adds visible contact markers, but lacks hit stop, sound and a distinct defeat burst.
- Both C1 and C2 run at 48.52 px/s. A full jump takes 62 ticks and a tap reaches 68.3% of its height. An air reversal from full speed takes 12 ticks to change sign in the controlled trace. The crossing time depends on initial speed and where reversal is counted. The full-speed test uses the first opposite velocity.
- A 35 px pit traps the player at the rim. Dive produced negative velocity here. Crossing the bank is possible but the shallow loose bed holds the player back. Flat drops at 60 and 80 px cost 7.22 and 13.11 HP. The reversed damage order reported independently did not occur on this floor. Landing still lacks feedback.
- C2 already enlarged the movement pads. Its slots and slider remain small. C2 coverage is 27.84% on phone, 31.67% with the hose. Desktop is 5.30% and 9.18%. The measurement clips rectangles to the visible surface and counts overlaps once. Read the per-group bounds in [S2 layout](data/S2-layout.json). The editor and explicit help are separate states.

## Comparisons

[Celeste's movement notes](https://maddymakesgames.com/articles/celeste_and_forgiveness/index.html) motivate edge grace, buffered landings, gentler held apex and ceiling correction. Five ticks is the brief's target. The quick direction changes associated with [Hollow Knight](https://www.hollowknight.com/) and [Dead Cells](https://80.lv/articles/dead-cells-hidden-tricks-that-make-the-game-feel-fair) suggest measuring the whole reversal. Keep a material-dependent stop and swim in the spirit of [Noita](https://noitagame.com/press/) and [Terraria](https://terraria.org/).

[The Art of Screenshake](https://www.youtube.com/watch?v=AJdEqssNZ-U) and [Juice it or lose it](https://www.youtube.com/watch?v=Fy0aCDmgnxg) suggest combining short, distinct signals. Keep existing recoil, flash, particles and enemy response. Separate confirmation from the start of an action. Use a brief visual hold on contact so fluid time keeps running. Respect reduced motion and keep the silent viewer silent. [Work plan](PLAN.md).
