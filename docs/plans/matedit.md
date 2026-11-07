# Material editor and the full-window view

Robin, 2026-11-05, pixel-game-4#229: "can you let me adjust the params of all materials? save locally, let me reset
to default too (a toggle switch on each to use defaults or my custom) let me export all or individual". On the same
branch, pixel-game-4#231: "can we also adjust the canvas to be full screen with the e.g. material palette a floating
window to the left", then "can make the palette 2/3rd height too and scrollable still". Branch `matedit`.

## Design

### The table, edited (crates/materials/src/edit*)

- An edit is a set of override rows over the built-in table, in data/materials.toml's own row format:
  `[[material]]`, `name = "water"`, then only the keys that differ. `key = ""` takes an optional key out. A value
  set back to its default drops out of the row.
- `Overrides::parse(rows)` reads the rows; `Overrides::table()` merges them into the built-in text and loads it
  through the same parse every built-in row goes through, so the contract (`contract.rs`) checks an edit exactly as it checks the shipped
  table. On top, `edit/sanity.rs` holds the bounds the contract leaves open because no shipped row is near them,
  each sourced: density from steam (0.598) to osmium, Young's modulus up to diamond, specific heat up to hydrogen, conductivity
  up to diamond, liquid viscosity up to the GPU's fixed-point ceiling (ADR 0045), grains denser than their heap, boil
  above melt. The built-in table passes them all (`builtin_is_sane`).
- `edit/fields.rs`: every editable key with its kind, group (mechanics, grains, compaction, pores, viscosity, heat, phase, look, record), unit
  (as the key's name spells it), the range the panel states, and a slider where the range is clear (lin or log).
- Export: one material, all custom, or every row; diff rows by default, whole rows as an option. Every row whole is
  byte-identical to data/materials.toml's rows (the check compares them).
- Nothing in the editor touches the substep cap, the loop ceilings or the runaway guard. When the guard stops a run
  while custom rows are on, its line names them ("; custom materials: water, sand").

### Into the wasm

- jp.wasm (CPU and mt): text in through `jp_inbox`, out through `jp_outbox`; `jp_materials_defaults` (the panel's
  JSON), `jp_materials_check`, `jp_materials_use`, `jp_materials_import`, `jp_materials_export(every, whole)`.
  Failure returns u32::MAX (JS: `>>> 0`), the reason from `jp_error`. The table in use is a thread-local; every sim
  the viewer creates (`jp_create`, `jp_load`) is built over it (`new_sim_with`, `load_state_with`).
- WebGPU: `use_materials(rows)` stores the rows; `GpuView::create` and `create_flats` build over them.
- **Every field restarts on Apply.** Nothing is live: the CPU sim derives per-material constants at creation and the
  GPU bakes the table into its buffers, so Apply re-creates the view (same scene, same quality). Typing a value only
  marks the editor "not applied".

### The panel (public/viewer/materials.js)

- One versioned key, `jp-materials-v1`: `{version: 1, rows: {name: {on, values: {key: value | null}}}}`. Switching a
  row to "default" keeps its values and stops using them.
- Left: every material with its default/custom toggle; a mark on the palette's row (and "edit all") for each custom
  one, which also opens the editor on it. Right: the material's fields by group, each with its unit, its default,
  its range, a reset for that field, typed entry and a slider where there is one. A value is checked against the
  whole custom set as it is typed; a refusal stays on the field in red with the table's reason, and is not saved.
- Reset a material; reset all (asks first). Export one, all custom or all, diff or whole, to the text box or a file;
  import text or a file, checked whole, nothing kept on any error.
- Not on the phone: the editor window and its marks are hidden there.

### Full window (#231)

- The view fills the window. The sim grid keeps its size; it is drawn at the largest scale that fits with square
  pixels and the aspect kept (crisp), and the margin is filled with the scene's background (`margin.js`), static.
- `screen.js` is the one place the screen maps to cells (groundwork for #221).
- Floating windows: tools, materials (2/3 of the window's height, scrolls inside itself, collapses), hints, the
  footer, and the editor beside the materials. A press, drag or wheel on any of them does not reach the view.
- Keyboard and pad unchanged; the phone layout unchanged.

## Checks

- Native: `crates/materials/src/edit/tests.rs` (no overrides export the built-in file, the built-in table is sane,
  export then import gives the same table, a change back to the default is dropped, bad values refused with the
  reason, a whole row takes out the keys it leaves out, the panel JSON names every row).
- `tools/materials-check.mjs [url]` (CPU path, 1920x1080):
  - sand repose from a slow pour, built-in 37.2 deg, with friction 45 deg 46.9;
  - water spread over 24 ticks, built-in 5.47 m/s, at 1000 Pa s 1.27;
  - a refused value (friction 95) stays refused and unsaved;
  - after a reload the same numbers; water switched to default spreads at exactly 5.47 again while sand stays 46.9;
  - export custom diff and every row whole, reset all, every row whole equals data/materials.toml, import both back,
    identical; a bad import refused and nothing kept;
  - GPU path: water and oil at twice their density leave the hose at 0.7071 of the speed (sqrt(2 p / rho),
    crates/gpu/src/live/pour.rs): water 2.000 to 1.414, oil 2.195 to 1.552, so the GPU table carries the rows.
- `tools/screen-check.mjs [url]`: at 1920x1080, 2560x1080 and 1366x768, a click a fifth of a cell inside each corner,
  each edge's middle and the middle turns the cell under it to steel, read back from the frame; on each floating
  window a held press with the hose on, a drag across and a wheel over the list move neither the particle count (by
  a hose row), the brush nor the pointer's "inside".
- `tools/layout-check.mjs`: the materials window's height against the window's at every size.
- fps at full window on HIGH, 1512x982 at dpr 2, three runs each: master 120/120/120 (surface 2320x1274); matedit
  102 (88 to 120)/120/120 (surface 2856x1568, 1.51x the pixels). Two of three at the refresh rate; the first dipped.

## Results on the branch (63fff49, https://pixel-game-4.projects.localhost/b/matedit/)

- Master merged in first (e34505a; one source conflict, the module list in crates/webgpu/src/lib.rs). Gate green at
  e34505a: 236 passed, 0 failed, 5 ignored. Viewers rebuilt (single, threaded, WebGPU) and published.
- viewer-check ok. layout-check ok at 1920x1080, 2560x1080, 1366x768, 390x844, 844x390; materials window 720 of 1080
  and 512 of 768 (66.7 %), scrolling. screen-check ok at all three sizes. materials-check ok, numbers as above.
- pad-check ok on the GPU and CPU paths.
- game-check (`--url .../b/matedit/demo/`): WRONG walk, fire-recoil, blast-ground, pool, the four known; the rest ok.
- Stills: ~/Movies/jelly-matedit/ (1920x1080, 1920x1080-editor, 2560x1080, 1366x768-editor).

## Merged with train (7 Nov)

- Train merged at 7ff1838a (50ea97e0, wetting included) and again at 2af2c5e6 (52b8f801, machines and characters).
  Status: merged, checked, waiting on review.
- Re-homed: `crates/scene/src/start.rs` has one constructor, `new_sim_with(scene, pixel_size_m, play_pixel_m,
  table)`; `jp_create`, `jp_create_scaled`, `GpuView::create` and `create_flats` build over the editor's table at
  train's world scale. The twin and compare views stay on the built-in table. index.html keeps train's temp and wet
  rows in the tools window; viewer.js keeps train's zoom, backdrop and control mount beside the margin and screen.js.
- The editor takes train's new keys: `target_resistance_pa` and `loosens` (a bool) in mechanics; void ratio,
  compression index and stress, and dense density in a compaction group; `pore` and `wetting` as tables (a field per
  part, `Kind::Table`) in a pores group. The density floor is 0.5 kg/m3, from steam's 0.598 (`builtin_is_sane`).
- Gate 363 passed, 0 failed, 6 ignored. Published viewers byte-identical to the branch's.
- Checks on https://pixel-game-4.projects.localhost/b/matedit/ : viewer-check, pad-check x3, tank-check, mount-check
  at x10 and x2.5, artillery-check (all at ?start=tankfield, x10 unless said), ?gpu=0 viewer-check with no page
  errors. mount-check's turret-tool click was at 0.2 across, under the floating materials window; it now takes the
  first point right of 0.2 the view gets.
- materials-check at train's x2.5: repose 37.8 to 47.7 deg with friction 45; water spread 6.75 to 3.00 m/s at
  1000 Pa s; reload, switch, export, reset, import identical; GPU hose ratio 0.7071 for water and oil.
- screen-check passes at ?scale=1. At x2.5 its control pour measures nothing: the CPU hose pours nothing over x1
  (#293, train's too: one Pour a tick at 38 rows/s owes 0.63 rows and starts each tick from 0).
- layout-check: 390x844 fails "the top bar overflows" (header 468 px, train's scale menu and map buttons; #294, train
  the same). The other four sizes pass.
- Still: ~/Movies/jelly-matedit/train-merge-tankfield-editor.png.

## Open

- pixel-game-4#238: a heap does not hold a friction angle under about 25 deg (22 gave 15.6, 20 gave 8.0, 15 gave 1.8
  and still flowing). The check uses 45 deg, which holds. A physics finding, not the editor's.
- The guard's blame line is in the code path and unit-free, but no check trips the guard to see it.
- Scale (#218) came in through train and is resolved as planned: one constructor, `new_sim_with(scene, pixel_size_m,
  play_pixel_m, table)`; `new_sim` and `new_sim_scaled` call it over the built-in table.
- backdrop.js is untouched; #235 (backdrops following the world scale) is separate. The full-window margin is the
  scene's background, static, not the backdrop.
- Size limits: crates/materials/src/lib.rs is 611 lines (610 on master; one `mod edit;`), public/viewer/viewer.js
  1089 (1083 on master). Both were over before; the editor's weight is in its own files.
- The palette's captions (viewer.js, "heaps at 33°") are hand-written and stay the built-in numbers when a
  material is custom; the amber edit mark is what says it is custom.
- The phone has no editor (its marks and window are hidden), by choice: the panel wants a pointer and room.
