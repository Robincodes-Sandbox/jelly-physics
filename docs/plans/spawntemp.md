# spawntemp (pixel-game-4#198)

Branch `spawntemp`, from origin/master. A spawn temperature bar beside the brush, like the water-content bar on `wetting`.

## Done
- `Live::set_spawn_temperature(Option<f32>)` (C; None = the row's own). The value rides in the tally's last word (`Count.spawn_t` in pour.wgsl, byte 28, formerly the unused `_p`; nothing read or wrote it: grep of crates/gpu shows only the declarations in pour.wgsl and cross.wgsl). Initialised to the bits of NaN in pour.rs. Turns the heat pass on, since an ambient row otherwise never runs it. Held to the heat tool's range (-50..3000 C), which the heat sums are sized for; not held to the row's form.
- pour.wgsl `spawn_h`: the inverse of heat.wgsl `temp` (+ `boiled`). Below the melting point h_lo + (T-tm)c, above h_hi + (T-tm)c, at it mid-plateau; past the boiling point the vapour plateau's width lv/c is added, so `temp` reads T back.
- Phase change is not clamped: water over 100 C is all heat held as vapour and boils off the surface in a few ticks; lava under its solidus becomes rock on the first heat tick (lo_to).
- `Live::spawn_marks(id)` -> `SpawnMarks { default_c, melt_c, freezes, boil_c }`; webgpu `set_spawn_temperature(c)` (NaN = default) and `spawn_marks(id)` JSON.
- UI: `#temp-set` / `#temp-s` under the brush, `public/viewer/viewer.js` `tempFor`: stops default, -20, -5, 0, 20, 40, 80, 95, 200, 600, 1000, 1400, kept to what suits the material (top: boil+150, else melt+300, else 600; bottom: -50, or ambient for rows that melt over 100 C), plus the material's melt/freeze and boil points, marked with an accent underline and named. `[` and `]` step it. Reset to default when the bar is hidden (other tools).
- Tests: crates/harness/tests/gpu_spawntemp.rs.

## Left
- Gate, build, wasm commit, publish, viewer-check, stills in ~/Movies/jelly-spawntemp/.
