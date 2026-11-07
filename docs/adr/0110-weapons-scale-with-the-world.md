# ADR 0110: the weapons scale with the world

Status: proposed (pixel-game-4#281, the weapons part of #264), 7 Nov 2026. Branch `weaponscale`.

## Context

At the game's x2.5 no weapon broke a concrete or brick platform; at x1 the rpg and the launcher broke 16 cells. Both
were `unscaled` rows (ADR 0107): the real round at x1 (`at_scale` returns a row unchanged at k = 1) and a toy taken
by b = k / 10 below x10, so at x2.5 the rpg was a quarter-size round with a 5.6 g charge and a 1.2 px crater, against
the real 360 g round's 8 px reach at x1. Robin, 7 Nov: "yeah weapons should scale with the world". Not weaker ground and
not a separate charge setting.

## Decision

- **A weapon at world scale k is the x1 weapon k times bigger.** One rule, `guns::at_scale` / `by_laws`, already used
  by every turret row, now takes the rpg and the launcher too (`unscaled` dropped from their rows in data/guns.toml):
  lengths k, masses and charges k^3, speeds and times sqrt(k), rates 1/sqrt(k), motor thrust k^3 over a burn
  sqrt(k) long, fragments their speed (Gurney) at k^3 the mass. In pixels the round does the same thing at every scale:
  the same size, the same arc (gravity's pixels a second squared go as 1/k, the speed's as 1/sqrt(k), so the arc's
  curvature in px is fixed) and the same blast crater.
- **The charge readout shows the scaled real value** (viewer.js `CHARGES_G` times SCALE^3, unchanged): at x2.5 the
  rpg says 5.6 kg, which is what the world sees. The x1 figure is the row's `charge_g`, in its `source`.
- **The rows that ride the tank stay toys** (the coax, the micromissile): the tank is drawn at x10 and they keep their
  size against it (ADR 0107). The tank's main gun is the `rifle` row, an x1 row already.
- **Guards unchanged.** Mass exact (a row's units round once where it is made), the CFL and stream caps, BLOB_MAX,
  rapier `max_speed_m_s` and the viewer's runaway guard are as they were. Rounds in flight are not guarded; the rpg's
  top speed is 300 sqrt(k) m/s (474 at x2.5, 949 at x10), below the rifle rows' 900 sqrt(k).

## What is scale-free and what is not

Measured natively (crates/play/tests/weaponscale.rs, four rounds straight down from 40 px into a plain grid of the
real material, pixels dug a shot; x1 then the share of x1):

| weapon | target | x1 px | x2.5 | x4 | x10 | bound |
|---|---|---|---|---|---|---|
| rpg | concrete | 186 | 1.27 | 1.37 | 1.66 | 0.9 to k^(2/3) |
| rpg | brick | 286 | 1.21 | 1.32 | 1.52 | 0.9 to k^(2/3) |
| rpg | sand | 1072 | 1.00 | 1.00 | 1.00 | 5% |
| launcher | concrete | 11 | 1.36 | 1.45 | 3.55 | 0.9 to k^(2/3) |
| launcher | brick | 31 | 1.23 | 1.45 | 2.03 | 0.9 to k^(2/3) |
| launcher | sand | 202 | 1.00 | 1.00 | 1.00 | 5% |
| charge | concrete, sand | | 1.00 | 1.00 | 1.00 | 2% + 1 px |

Before this change the rpg dug 0 px of concrete at x2.5 and x10 and the launcher 1 px of sand.

- **A blast is exactly scale-free.** Its energy goes as k^3 and so does each pixel's cost (the cratering energy a cubic
  metre times the pixel's k^3 volume), with the vent and crack lengths taken by k: the same crater to the pixel.
- **Grains and liquids are scale-free** (the gravity regime, docs/plans/ejecta.md).
- **A round's bore into a solid is not, by physics.** Its kinetic energy goes as m v^2, k^4, against the k^3 cost of
  the pixels in its way, the strength regime of Housen and Holsapple (2011): an energy-limited crater's volume goes as
  E / Y, k^4 in m^3, k^(1/3) in px across, and the pixels it covers in a slab as k^(2/3). A round that bores then
  bursts lands between the blast's 1 and k^(2/3): it digs more at a bigger scale, never less. The arc needs the speed
  to go as sqrt(k) and a scale-free bore needs it fixed, so this residue is the price of a scale-free arc; weaker
  ground was ruled out.
- On the GPU (tools/weaponscale-check.mjs, three rounds a slab in the viewer, 7 Nov) the same holds: the rpg broke
  564, 632, 752 and 840 px of concrete at x1, x2.5, x4 and x10 (1, 1.12, 1.33, 1.49), brick 844 to 1188 (1 to 1.41);
  the bursts threw 3165 px of sand within 0.1% at every scale and the launcher's 488 within 3%; the arc from the range
  mount at 40 degrees and a tenth power peaked at 82 px and came down 392 px out (launcher), 202 and 972 px (the rpg's
  coast), within 1% at every scale.
- **The blast's seat** (blast.rs `rays`) no longer counts a charge's own chips as its bed. An rpg's bore chips into
  concrete come back as gravel in the hole before the burst; the seat took the gravel, so the concrete read as hard and
  every ray stopped at the crack length: 0 cells, at any scale, depending on readback timing. The seat now leaves out
  grains that are the debris of ground the charge touches (blast.rs test
  `a_charge_in_its_own_chips_breaks_the_concrete_round_it`).
- The rpg is 62 px long at every scale now, longer than the toy tank (about 47 px). Robin, 6 Nov, on x10: "rockets
  way too big for 10x view ... rpg is generally a lot smaller". A smaller drawn rpg would be a separate x1 row.

## Consequences

- At x10 the launcher is ten times its x1 self, so preview_tests.rs fires it at a tenth and a fifth of its power to
  keep it in the floor.
- The coax and micromissile are real at x1 against a 0.1 toy tank (the k = 1 early return); harmless at x1, a test
  scale, and left alone here.
- On the GPU where a round bursts in sand is not scale-free (the rpg 19 px deep at x1, 38 at x10; the launcher's
  grenade sinks for its fuse, 11 to 79 px), though what the burst throws is: pixel-game-4#290.
