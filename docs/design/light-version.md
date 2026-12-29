# Light version for phones and slow devices

Plan, 29 December 2026. Steps 1 to 4 of the order of work are built, 5 and 6 are not. Rule: "High vis tools" in `~/Projects/.worktrees/LEADS.md`.
Read from the code on `1437ff86`. Three things were also tried in a headless browser with WebGPU removed, 390 by 844, marked *tried*.

## What a phone without WebGPU gets today

- It opens on Twin falls. Four scenes: Twin falls, Levels, Particle sorter, Platforms. A link to another scene opens Twin falls.
- Pour, Draw, Erase, Undo, Clear, Pause and the size slider work. Hose, Push, Spark, Blob and the other scene cards are hidden.
- Drawn solids stay in the air where they are drawn. Lava never cools, so its note, "crusts as it cools", is left out.
- If no engine loads: a Start again button over a picture.
- The same version is used when WebGPU is there but its limits are too low (`check()` in `gpu.js` asks for 10 storage buffers in
  a stage, where WebGPU promises 8), and when the graphics chip is lost part way. In the second case what the person made goes, without a word.

A phone with WebGPU gets a box of about 48,000 play pixels against the desktop's 88,000 (the solver's cells are 2 pixels a side, so about 12,000 and 22,000 cells), one canvas pixel per screen point, and one step a
frame. Nothing times it and steps down. When it can't keep up, the game runs in slow motion.

## Figures

| What | Figure | From |
|---|---|---|
| Files, compressed with gzip: WebGPU phone | about 3.0 MB (solver 1.95, second engine 0.87, scripts 0.20) | file sizes; the scripts figure counts every viewer script |
| Files, no WebGPU | about 1.1 MB, if the single-threaded engine is the one loaded | file sizes |
| Time to fetch on 1.6 megabits a second | about 15 s and 5 s | worked out from the sizes, not timed |
| No WebGPU, slow 4G, until a first useful picture | 12.6 s; 1.3 MB and 129 requests; the engine is 940 KB and is only asked for at 6.4 s, after 91 small files | timed in the audit, 29 December, on 7f8a0b1b |
| The same on the merged build (0cf8d1f8), until the box answers | 12.5 s in both of 2 loads; asked for at 6.4 s after 77 scripts (293 KB), arrives at 12.3 s | `tools/front/load.mjs`, memory level 2 |
| After step 2, the same page and speed | page drawn 1.4 s (was 1.25), materials, tools and size can be picked at 4.0 to 4.4 s, the box answers at 8.9 to 9.3 s (3 loads, 1,257 KB) | the same |
| The engine file, 960 KB as served with gzip | 646 KB with Brotli | file sizes |
| No WebGPU, processor slowed 6 times, at rest | middle 41.8 ms a frame, worst 5% 50.1 ms, about 24 a second | the same audit; memory level 2, so rough |
| The same while pouring | middle 49.7 ms, worst 5% 50.9 ms, about 20 a second; slowest answer to a touch 248 ms | the same audit; targets are 30 a second and 100 ms |
| **After step 4's first part**, slowed 6 times, phone, at rest / pouring | 60 pictures a second in both (was 25 and 21), middle gap 8 and 9 ms, touch to picture 31 to 47 ms (was 135 to 193) | `tools/front/slow-frames.mjs`, 17:52, memory level 2, load 4 to 5. Its helper threads are not slowed, so the next line is the fairer one |
| The same with one thread, at rest / pouring | 40 and 39 pictures a second (was 14 and 13), touch to picture 70 to 99 ms (was 182 to 249) | the same. Pouring runs at 0.66 of real speed, the opening at 0.53: slow motion, smoothly |
| The same with one thread, 1440 by 900 | 42 and 39 pictures a second, touch 56 to 95 ms | the same, 17:55 |
| Engine without WebGPU, desktop box, Apple M5 | 6.3 ms a step, 67 to 69 frames a second, 16,000 particles | `docs/learnings/speed.md`, 3 November |
| The same on the phone box, at rest | step 2.7 ms, picture 5.6 to 6.0 ms | *tried*, computer busy (load 12), so only the proportion is of use |
| WebGPU cost | follows the number of cells more than the number of particles | `docs/learnings/speed.md` |
| Cost by box size and by fewer steps, both engines | measured on an M5, below | the `steady` lead, final figures, 29 December |
| Any real phone | *not measured* | |

The 3 second target for a first picture is missed on both, so the first picture can't wait for an engine.
Without WebGPU, making the picture used to take five times as long as the physics at rest on a slowed phone (31 ms against 6). It now takes about 5 to 8 ms.

### Box size and steps, from the `steady` lead

M5, memory pressure 1, whole tick in ms, middle / worst 5 percent. Final: `docs/measurements/2026-12-29-steady.md` on `steady`
(23d6fdb9). Nothing was timed on a phone. A 30 a second frame has 33 ms.

| Box, play pixels | WebGPU, 30% full (3 rounds) | WebGPU, 60% full (3 rounds) | CPU engine, one thread, water, 30% full, one round: step + picture |
|---|---|---|---|
| 88,000 | 7.9 / 9.3 | 9.1 / 10.0 | 9.0 + 13.8 |
| 48,000 | 6.1 / 6.6 | 6.9 / 7.3 | 5.2 + 7.7 |
| 24,000 | 5.7 / 6.0 | 6.0 / 6.5 | 2.4 + 3.9 |
| 12,000 | 5.4 / 5.9 | 5.7 / 6.0 | 1.2 + 2.9 |

| WebGPU with fewer steps, 30% full, 2 rounds, middle | 48,000 | 24,000 |
|---|---|---|
| As it is | 6.4 | 5.6 |
| Friction sweeps 28 instead of 55 | 5.3 | 4.9 |
| Pressure 5 instead of 8 | 5.5 | 5.1 |
| Viscosity 8 instead of 16 (may be no real gain) | 6.0 | 5.5 |
| All three | 4.5 | 4.1 |

- **WebGPU: at 48,000, fewer steps save more than a smaller box.** All three take the time to 0.71 and 0.73; going from 48,000 to
  12,000 takes it to 0.89. In 16 checks one thing changed: a poured gravel slope stands 1.9 degrees flatter. The `steady` lead says
  the coordinator accepts that for the light version only. A phone chip has fewer lanes, so size will matter more there; how much is
  unknown, and 24,000 stays a guess for where to start.
- **Lava will be among the slow scenes on a phone.** A lava pour now costs what sand costs, because its rock has friction.
- **CPU engine: size does matter, and for water the picture costs more than the step.** Slowed 6 times, 24,000 works out at about 38 ms a
  tick, over the 33, and 12,000 at about 25. That is multiplication, not a measurement, and leaves out the browser's own work.
  With three kinds of matter at 60% full, 24,000 costs 1.6 times as much as 12,000, 48,000 2.8 times and 88,000 4.8 times (taken at
  memory pressure 2, so only the proportions are of use).
- The CPU box is half the WebGPU one since 29 December: about 24,600 on a phone, 44,000 on a desktop. Each side is at least 120, so a phone's can't go smaller today.

## The versions

| | Full | Light | Light, no WebGPU | Picture only |
|---|---|---|---|---|
| Used when | there is room to spare | first visit on a phone or an unknown device | WebGPU missing, refused or lost | no engine will load |
| Engine | WebGPU | WebGPU with fewer steps (28, 5 and 8, above) | the CPU engine | none |
| Box | 88,000 play pixels desktop, 48,000 phone | about 24,000 to start with: **a guess** until a real phone is timed | about 12,000, once sides under 120 are allowed; until then 24,600 | |
| Picture | as now | no edge smoothing, no HDR, a still backdrop | flat colours, still backdrop, 30 pictures a second, none when nothing moves | a still of the opening scene |

**Kept in both light versions:** the same layout, the same buttons in the same places, every material that works there, the size slider,
Pour, Draw, Erase, Undo, Clear, Pause, the opening line and the scenes. A smaller box has larger pixels, which suits the look.

**Dropped in Light:** smoothing, HDR, moving backdrops and high particle counts. Hose, Push, Spark, Blob and all eight scenes stay.

**Dropped with no WebGPU:** Hose, Push, Spark and Blob, and heat, so lava is poured but doesn't cool and its note has to change.
Four scenes stay, because they are only painted ground and loose material: Twin falls, Levels, Particle sorter and Platforms (its beams
fixed). Water wheels, Sand mill, Blob lagoon and Lava cube need parts this engine lacks, so their pictures go from the list. The page
opens on Twin falls instead of Water wheels. Undo and Clear put
back the engine's own save through one new export, `jp_restore(h)` (e95e8608, #526). Built 29 December.

**Picture only:** the opening scene as a still, one line saying what happened, a Try again button and the text below. No toolbar.

**WebGL is skipped** (agreed with the coordinator, 29 December). The rule is that people always get something that works. The CPU engine on
a plain canvas meets it: it already runs the sandbox with no graphics chip at all. The physics is the heavy part, and doing it in
WebGL would mean writing a third engine.

**The hose is lost without WebGPU.** Robin asked on 28 December to keep a hose that sprays at any angle with pressure that can be changed.
WebGPU phones keep it in both Full and Light. The CPU version has only the straight-down pour, so Hose is hidden there, not greyed
out, and so are Push, Spark and Blob (true today).

A simple CPU hose, if Robin wants it:
- Engine: a pour with an angle and a speed. New matter already leaves with a downward speed (`spawn()` in `crates/sim/src/command.rs`), so it
  needs a sideways one too, rows laid across the aim, one new command and one export in `crates/web`. Both CPU builds are then
  rebuilt (`jp.wasm` and `mt/`). That is a change to an engine that was frozen on purpose (ADR 0035), and the `steady` lead owns engines.
- Page: `front/hose.js` sends its aim and pressure to that export. Aiming, dots, Stop and Remove are there already. The dots were fitted to
  WebGPU jets and would need checking.
- Running cost: not measured. A long spray fills the box, so it needs the same stop when nearly full, and a lower top pressure,
  because fast matter may need more steps to stay stable.
- Left out: jets that shove blobs or drawn shapes. This engine has no blobs, and drawn solids stay put.

## Choosing

1. A still of the opening scene is in the page itself, about 20 KB, and shows before any script. The engine takes over from it.
2. A phone or an unknown device starts Light. The last result is remembered on the device, so a second visit starts right.
3. Real frames are timed while the opening settles and for as long as someone plays.
4. Built as `front/quality.js`. The opening is timed while its loading picture still covers it. If Full runs under 0.6 of real time the box is
   made again as Light behind that picture, and only then shown.
5. During play only the picture steps down (edge smoothing, moving backdrop), at once. The box and the solver's steps change at the
   next visit, not at Clear or a new scene as first planned: Undo can bring back what was cleared, and a save only fits the box it
   came from. Twice too slow, and the device stays Light. 20 s of busy play at full speed in Light, and the next visit opens Full.
6. WebGPU lost part way: the no WebGPU version opens and one line says the drawing was lost.
7. `?quality=light` and `?quality=full` force each; `?gpu=0` stays for the version without WebGPU.
8. A phone without WebGPU never fetches the 1.95 MB solver (true today). With WebGPU, try fetching the two engines at once instead of in turn.

## Order of work

1. Done in d4a5c875: without WebGPU the scene pictures are hidden, and a failed load offers Start again over a picture.
2. The wait. **Built 29 December, tried without WebGPU only.** Target: something to see and a working control within about 4 s on slow 4G.
   A picture of the box shows from the first paint, the engine is asked for in the page's head (`jpEarly` in `index.html`), all scripts are
   asked for at once instead of in seven waves, and the bar works before the engine is in; what is picked is in hand when the box
   arrives. Pause and Clear wait for the box. The box itself can't answer in 4 s: the engine alone is 5.3 s at this speed, or
   about 3.6 s if the live server used Brotli (worked out, not timed). With WebGPU the solver is now asked for beside the first engine
   (`early()` in `gpu.js`): run at 18:34, each file fetched once, the solver asked for before the first engine is in. A new script goes on the list in `index.html`; `tools/front/early.mjs` remakes the shelf's pictures.
   Left: "about 3 MB" is wrong without WebGPU, where it is 1.3; the wording is Robin's.
3. **Built 29 December** (e95e8608, e43370c5): the four scenes, Undo and Clear without WebGPU, lava's note left out. `tools/front/scenes-cpu.mjs`
   passes at phone, desktop and sideways sizes.
4. **Built 29 December.** The frame rate without WebGPU. The renderer stops looking at the first way that settles a pixel (`contiguous.rs`, same
   picture), no picture is made without a new tick, and the box is half the size (4698ae3e). Processor slowed 6 times, memory
   pressure 2, load 6 to 9, so rough. Pictures a second with the scene moving, at rest, and pouring:

   | | Moving | Rest | Pouring | Touch to picture, ms | Speed against real time |
   |---|---|---|---|---|---|
   | Phone, one thread, full box | 24 | 28 | 24 | 119 to 156 | 0.40 to 0.46 |
   | Phone, one thread, half box | 37 | 40 | 34 | 52 to 88 | 0.58 to 0.64 |
   | Phone, threads, half box | 59 | 60 | 59 | 18 to 71 | 1.00 |
   | Desktop, one thread, half box | 38 | 44 | 44 | 52 to 102 | 0.63 to 0.84 |

   Left: on one thread it still runs slower than real time. A box with sides under 120 is the next thing to try, if a real phone shows it.
5. **Built 29 December.** `?quality`, and Light with WebGPU: half the box, no edge smoothing, a still backdrop, and fewer solver steps
   (`crates/webgpu/src/steps.rs`: friction 28 of 55, pressure 5 of 8, viscosity 8 of 16). `tools/front/quality-trial.mjs` checks each kind of visit.
6. Checks: `check.mjs` with WebGPU removed (today's `--cpu` run doesn't tap a scene), the processor slowed 6 times, one run with
   software drawing. None of these is a real old phone. That needs one in Robin's hand.
