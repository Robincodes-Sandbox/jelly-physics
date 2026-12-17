# 0170 · One simulation across presentation presets

17 December · #495, #491, #494 · audit at bc210587 before implementation

## Contract

Simulation settings belong to the world. A new sandbox has 400 × 220 interior cells plus walls, one simulation pixel per design pixel, 0.0375 m per pixel at x2.5, 60 steps/s. A level can explicitly author another size, scale, seed, material table or boundary. Keep the same authored values on all devices. Existing snapshots and recordings carry their original dimensions and units. Reconstruct those units on load only. Never migrate a physical save by changing its density or dropping matter. Fixed rules include gravity, contact masks, heat, viscosity, damage, projectile parameters, pressure, sleep and wake, source and drain rates, CFL policy, solver iterations, capacity and regional budgets. A state-dependent substep count is legitimate. Display speed must never be an input to it.

Presentation settings include backing resolution, sampling, lighting, tone mapping, edge smoothing, decorative particles and dust, overlay maps, post effects, scenery detail, parallax, sound and shake. Default to High. Low can omit render work. A quality change never resets or resizes the world, modifies aim coordinates, changes actual smoke, cuts debris, changes the simulation backend or calls the solver. Inputs are commands at fixed steps. Keep a logical camera for aiming and budget policy independent of presentation. The same seed and commands must agree at matched ticks. Human input sampling and different CPU/GPU numerical implementations are separate comparisons.

## Crossings and disposition

Line references below use the audited revision. Paths beginning with viewer, game and demo are under public. Rust paths are under crates.

| Path | Observation and action |
|---|---|
| public/index.html:412–423, viewer/simple.js:120, viewer/prefs.js:38, viewer/viewer.js:59,919–924,1201,1547–1563,1698 | Menu, G, pad, phone and stored density choose 1/2/3 physics samples per axis and restart. Store a visual preference only, keep the explicit world-scale control separate. |
| viewer/viewer.js:535–541,577–582,613,625–630,658–672,1450–1458,1592–1595, viewer/simple.js:147–155 | Phone and viewport choose grid dimensions and rotation can recreate a world. Ultra failure downshifts grid. Fix logical extents, fit the canvas only, remove quality fallback. Report a device failure separately. |
| viewer/viewer.js:60,177–178,591,821,847–859,1239,1294, viewer/workshop.js:72–75, viewer/starts.js:81, viewer/margin.js:27–28 | Density multiplies brush, vessel radius and thickness, actor units, walls, placement and CPU stream rows. Retain conversion for explicitly authored files only. |
| viewer/setups.js:160,221,319–324, viewer/viewer.js:1681–1693,1799–1809 | Restore and replay read geometry as quality. Keep metadata as file geometry, separate from visual prefs. |
| viewer/gpu.js:8–12,55–75, web/src/lib.rs:61–82, scene/src/start.rs:11–22, scene/src/scenes.rs:91–105,168–180, webgpu/src/lib.rs:107–157,399–402 | Cell size alters mass, lattice, scene, commands, heat multiplier and capacity (524288 times density squared). Bind a fixed new-world configuration. Preserve physical scale factors for old files. |
| data/settings.toml:4–51, data/materials.toml, sim/src/lib.rs:116,183, web/src/lib.rs:189, gpu/src/lib.rs:365,421–451,567, gpu/src/live/pour.rs:55–68,84–124 | No separate quality branch. Tick, gravity, correction, friction, viscosity, pressure, rigid solve and pour bounds depend on simulation units and settings. Fix the cause at allocation. No speed-based iteration or particle cut. |
| gpu/src/live/tick.rs:14–17,75–93,155–194, live/bodies.rs:466–519, live/readback.rs:155–166,243–247, gpu/src/heat_env.rs:119–127 | Earlier speed, force, particle and heat copies are consumed when available. A slower display or queue changes the tick that sees them. Use a completion fence after submission, including requested observations. Advance only after prior work is ready. Never busy-wait on the main thread. |
| webgpu/src/lib.rs:350–381,630–695, webgpu/src/strike.rs:303–351, webgpu/src/controls.rs:45–73,171–214 | A batch can reuse stale sensed matter for pressure, actors, contact, cuts and counts. Step one tick, schedule feedback, wait asynchronously and present independently. Provide a general completion API for both clients. |
| viewer/viewer.js:1317–1368,1390–1446,1460–1486, viewer/cursor.js:35–51 | CPU already steps at fixed dt. GPU batches phone and desktop differently. Heat ramp, edits, sparks and input are display-driven. Use per-tick tool progression and fixed increments. Preserve explicit paused edits. Display slowdown and retain safety stops. |
| viewer/workshop.js:233–249, viewer/characters.js:136–157, viewer/control.js:192,275, viewer/gamepad.js:58,114, viewer/match.js:163, viewer/guns.js:308 | Move pending actor retries, command consumption and mount updates to simulation time. Controller polling produces input, previews and HUD are visual. Do not advance gameplay from draw. |
| viewer/record.js:126–170, demo/demo.js:225–270, viewer/compare.js:149–171 | Legacy frame logs batch ticks. Preserve event order, execute recorded ticks separately, guard feedback. Apply the same rule to demo and comparison stepping. Timings decide when to show the next state. |
| viewer/viewer.js:810–814,1129–1135, gpu/src/live/look.rs:362–375, live/hdr.rs:105,130–154, gpu/src/live.rs:652–676 | Lighting, smoothing, metering and exposure are draw controls. Use for quality. Keep thermal light, air, material generation and physical wetness separate. |
| game/main.js:84–122, game/camera.js:20–53, game/engine.js:12–25,73–111, game/budget.js:12–46, game/ordnance.js:10–31, game/spring.js:5–25 | Game has no preset yet. Camera easing and region selection run per display frame. Readback age up to five steps changes chip count (#492), stock and drains. Tick the logical camera and update regions per step at a canonical view. Fence observations. No quality or wall time in budgets, aim or collisions. |

## Verification before acceptance

Commit this contract first. Record a failing cross-preset check on the old viewer, then repeat with the same scripted commands. Compare particle material, coordinates and velocities, player state, step and substep counts and relevant budget fields. Test 30, 60 and 144 Hz presentation and a restricted CPU with delayed GPU completion. Include a mid-run switch. Use the device's actual GPU for all paths and state the limits of the throttle model. An overloaded host slows the clock openly. It never buys back time by dropping interactions. Compare like backends on one device. A cross-vendor bitwise guarantee would need separate evidence.

## CPU backport

No new material law or CPU solver fork. Both callers keep the fixed tick. GPU completion is a submission boundary specific to the asynchronous backend.

## Follow-up from the burial replay

At df28e1b9 the sand-pile test exposed a crossing even with the same render cadence. crates/gpu/src/shaders/pour.wgsl:77 assigns append slots by atomic arrival. bodies.wgsl:186–231 and 239–245 use the resulting index to choose a subpixel destination on a mask hit or an edit. A presentation workload may change scheduling. Preserve the nearest free destination, the sweep and the velocity law. Derive the rotation within that pixel from incoming coordinates and the particle material/seed word. Compare sorted or order-independent hashes of all particle records plus the exact actor state on every tick. Keep the original mismatched recordings.

Regression check. Hashing the raw floating-point position broke the native sinking-disc band (1.710 m/s). A rotation shared by all particles in a pixel also missed it (1.500 m/s). The final key packs the incoming integer pixel and the existing eight-bit particle colour seed. This avoids subpixel jitter and gives co-located particles their own offset. The native disc now peaks at 1.570 m/s within the existing 1.595 ± 0.0715 band. No tolerance changes.

## Feedback delivery order · #495

The 664577b0 jet playback applied zero horizontal push on tick 17 in one
run and accumulated it on tick 18. Delaying only the delivery of actual
body force maps by 12 ms reproduced the first divergence at tick 9
and a final x of 87.440 instead of 88.095. Queue completion alone leaves
the client's mapping callbacks outstanding.

Extend the existing completion promise to join exactly the in-flight
maps that feed back into the next tick. Include the particle copy,
tally and speed, rigid force ring and environmental heat exchange.
Keep the asynchronous callback lifetime independent of the mutable
view, propagate mapping errors, and avoid polling or a wall-clock sleep.
Hold the input stream fixed and compare all 64 states with and without
delayed force notifications. Repeat ordinary jet, burial and firing runs.
