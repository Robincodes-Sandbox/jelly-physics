# weaponscale (pixel-game-4#281, the weapons part of #264)

Branch `weaponscale` from `train`, worktree ~/Projects/pixel-game-4-weaponscale. Decision: docs/adr/0110.

## The ask (Robin, 7 Nov)

> yeah weapons should scale with the world

At x2.5, the game's default, no weapon broke a concrete or brick platform. At x1 the rpg and the launcher did.

## Design

- A weapon at world scale k is the x1 weapon k times bigger: one rule, `guns::at_scale` / `by_laws` (lengths k, masses
  and charges k^3, speeds and times sqrt(k)). The rpg and the launcher lose `unscaled` in data/guns.toml, which had
  made them toys (b = k / 10) below x10. Nothing else changes: no weaker ground, no charge setting.
- The charge readout shows the real scaled value (5.6 kg for the rpg at x2.5).
- The coax and micromissile stay `unscaled`, since they ride the tank, which is drawn at x10.
- Guards unchanged. The rpg's top speed is 300 sqrt(k) m/s (949 at x10), below the rifle rows'.
- Blast seat fix (blast.rs): a charge's own chips back in its bore are not its bed. Without it, an rpg into concrete
  broke 0 cells at any scale whenever the gravel read back before the burst.

## Status

- [x] Rows scaled, guns.rs test `a_world_scale_takes_the_rows_by_the_laws`, preview_tests at x10 on lower power.
- [x] Native measure, crates/play/tests/weaponscale.rs (solids 0.9 to k^(2/3), sand 5%, charge 2% + 1 px).
- [x] Blast seat fix with a unit test (crates/play/tests/blast.rs).
- [x] Viewer check, tools/weaponscale-check.mjs: passes at x1, x2.5, x4, x10.
- [x] ADR 0110. Stills in ~/Movies/jelly-weaponscale/ (x1 left, x2.5 right).

GPU numbers (three rounds a slab; solids px gone, sand px thrown; arc from the range mount at 40 degrees, power 0.1):

| weapon | target | x1 | x2.5 | x4 | x10 |
|---|---|---|---|---|---|
| rpg | concrete | 564 px | 1.12 | 1.33 | 1.49 |
| rpg | brick | 844 px | 1.23 | 1.27 | 1.41 |
| rpg | sand | 3165 px | 1.00 | 1.00 | 1.00 |
| rpg | arc apex / range (coast) | 202 / 972 px | 1.006 / 1.004 | 1.009 / 1.005 | 1.007 / 1.006 |
| launcher | concrete | 48 px | 0.83 | 1.42 | 2.50 |
| launcher | brick | 108 px | 0.96 | 0.89 | 1.48 |
| launcher | sand | 488 px | 1.02 | 1.03 | 1.01 |
| launcher | arc apex / range | 82 / 392 px | 1.000 / 1.002 | 1.001 / 1.003 | 0.996 / 1.003 |

## Next

- pixel-game-4#290: on the GPU where a round bursts in sand grows with k (the rpg 19 px deep at x1, 38 at x10; the
  launcher's grenade sinks for its fuse), so the lasting surface crater in sand varies between runs.
- The rpg is 62 px at every scale, longer than the toy tank. A smaller drawn rpg would be its own row (Robin's call).
- The coax and micromissile are real at x1 against a toy tank; harmless at a test scale.
