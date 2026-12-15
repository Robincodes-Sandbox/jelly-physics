# Workshop release receipt

15 December 2026 · #449

**Final build to deploy** `bc6420eeb5fc008eb84e2e2deba5e99bd7996ec4`. The subsequent receipt commit has identical application files. Deployment is left to the overseer.

Merged `origin/master` at `2b5186f4` into `controls` in `b8d06673`. The merge had no conflicts. All work used the controls worktree. The final push to remote master is fast-forward only.

## Default-on switches

`public/viewer/flags.js` reads URL overrides such as `?flags=-enemies,-lighting`. Unavailable placements are removed before mobile controls are copied. Scenes with missing requirements drop out of the shared list.

| Key | Mount |
| --- | --- |
| player | Player placement, controls and Workshop |
| enemies | Walker and drone placement and patrol |
| machinery | Platform, pins, motor, hammer and catapult tools and dependent scenes |
| gelatin | Liquid-filled cubes and their scene |
| pressure | Firmness for newly placed blobs |
| lighting | Material lighting and its button |
| presets | Built-ins in Load, guide and direct links |
| intro | First-visit guide and Guide button |

## Character pressure

There was no user-facing jelly pressure slider. I used the blob personality bounce range in `data/entities.toml` as the closest reference. It was 0.73 to 1.25. The new placement adjustment runs from 0.1825 to 2.50 with a default of 1.25, shown as 18.25%, 250% and 125% respectively. It scales rebound, compression and recovery while keeping the personality differences. ADR 0146 describes the limits. Hose pressure remains 1 to 120 kPa with a 6 kPa default.

[Two four-second drops](WORKSHOP-LIVE/pressure.json) at 60 Hz and 37.5 mm per play pixel, with the same initial position and rocky floor at 19 px.

| Pressure | Restitution | Peak speed m/s | Upward peak m/s | Peak compression | Lowest bottom px |
| --- | ---: | ---: | ---: | ---: | ---: |
| 18.25% | 0.2435 | 7.6845 | 2.1212 | 40% | 19 |
| 250% | 0.9000 | 7.6845 | 4.0779 | 18.34% | 19 |

All 480 samples were finite. Neither drop crossed the floor or hit a substep limit.

## Scenes and guide

Six new scenes in `public/viewer/workshop-scenes.js` join four existing layouts in `playgrounds.js`. Load and Guide rebuild the same clean world. The desktop play area clears the palette. The phone reserves the tool strips. Workshop starts in play mode. Direct setup links skip the first-visit dialog.

| Scene | Direct link | Try |
| --- | --- | --- |
| Workshop | `?setup=@workshop` | Cross the bridge above the lava. |
| Sand mill | `?setup=@mill` | Feed sand into the motorised hammers. |
| Water wheels | `?setup=@rotors` | Pour water between the counter-rotating paddles. |
| Particle sorter | `?setup=@pegs` | Pour sand over the pegs. |
| Blob lagoon | `?setup=@lagoon` | Lift the blobs with a wave. |
| Lava cube | `?setup=@chamber` | Push the cube with water. |
| Twin falls | `?setup=@spillway` | Wash sand off the ledge. |
| Levels | `?setup=@levels` | Flood the top left shelf. |
| Platforms | `?setup=@platforms` | Drop gravel on the beams. |
| Landscape | `?setup=@landscape` | Fill the pond from the hill. |

[Desktop, 1440 by 900](WORKSHOP-LIVE/desktop.png) and [phone, 390 by 844](WORKSHOP-LIVE/phone.png) in Chromium on Metal. Guide reopens the existing intro. The checkbox persists in `jp.intro.hide`. Controls and the optional phone tour remain under Help.

## Verification

- `tools/gate.sh` passed formatting, both Clippy checks and 490 tests with seven ignored.
- Viewer, Workshop entry, playground and all 22 Workshop cases passed. The runner check now samples the jump at tick 12 and the released platform at tick 160, with the original height thresholds and explicit grounded and health checks.
- `node tools/workshop-live-check.mjs http://127.0.0.1:8796/` passed. The ten scenes loaded through both paths on both viewports. No PHP request or console error. Both motor layouts changed shaft angle by more than 0.02 radians. The mill fits two hammers on desktop and one on a narrow phone. Both paddles turned on both sizes.
- Defaults, each flag, combined overrides, keyboard activation, Tab in both directions, Escape, focus return, reload persistence and touch activation passed. Phone checks used emulation.
- `tools/upload-check.mjs` passed 51 checks on the local static viewer. The checker now honours its supplied URL without a screenshot argument and covers the current 32 loose and four fixed materials, wheel and stress toggle.
Default blob pressure raised from 125% to 250%, the top of the range (Robin, 15 Dec 2026: "pressure yes please"). Saved preferences keep their own value.
