# spawntemp (pixel-game-4#198)

Branch `spawntemp`, from origin/master. A spawn temperature bar beside the brush, like the water-content bar on `wetting`.

## Done
- `Live::set_spawn_temperature(Option<f32>)` (C; None = the row's own). The value rides in the tally's last word (`Count.spawn_t` in pour.wgsl, byte 28, formerly the unused `_p`; nothing read or wrote it: grep of crates/gpu shows only the declarations in pour.wgsl and cross.wgsl). Initialised to the bits of NaN in pour.rs. Turns the heat pass on, since an ambient row otherwise never runs it. Held to the heat tool's range (-50..3000 C), which the heat sums are sized for; not held to the row's form.
- pour.wgsl `spawn_h`: the inverse of heat.wgsl `temp` (+ `boiled`). Below the melting point h_lo + (T-tm)c, above h_hi + (T-tm)c, at it mid-plateau; past the boiling point the vapour plateau's width lv/c is added, so `temp` reads T back.
- Phase change is not clamped: water over 100 C is all heat held as vapour and boils off the surface in a few ticks; lava under its solidus becomes rock on the first heat tick (lo_to).
- `Live::spawn_marks(id)` -> `SpawnMarks { default_c, melt_c, freezes, boil_c }`; webgpu `set_spawn_temperature(c)` (NaN = default) and `spawn_marks(id)` JSON.
- UI: `#temp-set` / `#temp-s` under the brush, `public/viewer/viewer.js` `tempFor`: stops default, -20, -5, 0, 20, 40, 80, 95, 200, 600, 1000, 1400, kept to what suits the material (top: boil+150, else melt+300, else 600; bottom: -50, or ambient for rows that melt over 100 C), plus the material's melt/freeze and boil points, marked with an accent underline and named. `[` and `]` step it. Reset to default when the bar is hidden (other tools).
- Tests: crates/harness/tests/gpu_spawntemp.rs.

## Checked
- Gate green (193 passed, 0 failed, 3 ignored). Wasm built and committed; published at https://pixel-game-4.projects.localhost/b/spawntemp/ (build 4a095fc). viewer-check passes.
- Stills: ~/Movies/jelly-spawntemp/ (cold-water-minus5, hot-water-95, steam-water-200 .png).
- A 12x2 px strip of water at 150 C: all of it boils off as steam within the 12 ticks, 24 whole pixels of mass back as steam; a 6x6 block keeps its interior (it has no open face to boil from) at 100 C.

## Merged with train (7 Nov, through shapes)
- In shapes, merged with train at 0d00e29c. The tally's spare word is still free on train (cross.wgsl keeps `_p`, no
  writer). gpu_spawntemp green in the gate (318 passed); the bar works in shapes-drive (hot-core sand, snow at 20 C).

## Left
- Robin: look at the bar; decide whether the stop filter (top: boil+150, else melt+300, else 600) suits.
