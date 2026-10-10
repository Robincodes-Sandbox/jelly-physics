# Bands that read one sample of a chaotic run

## 2026-10-10: two flats cases flipped when the pressure solve stopped breaking down

ADR 0060's anchor and CG's breakdown guard each turned two flats cases WRONG that passed at HEAD. Neither was a
regression in what they judge:

- `flats/lava-stream-look`, `v_streaks` max: all of it came from one frame, the falling lava head at 1 s, two dark
  stripes inside it. 90 px at HEAD, 522 with either change, the head looking the same in both. The band (400) was
  set from one run (180) against a failure of 2 to 3 thousand.
- `flats/water-on-sleeping-island` (sleep on), `spread_left` min over 12 to 16 s: the slosh's phase moved. At HEAD
  the solve broke down 15 times in the run; without that, 12 to 16 s held 3 to 7 px and the sea reached 2 at 17 s.

How it was found: each change alone gave the same WRONG and all of them off together gave the PASS, and `SOLVER=<file>`
showed the breakdowns at HEAD. These two repeated exactly run to run (the hose cases do not), so any change to the
solve, even one that only removes a breakdown, picks a different trajectory, and a band on one sample (a `max` that
one frame sets, a `min` over a few samples of a slosh) flips with it.

What to do with such a band: judge it against the failure it was written for, with a margin that run-to-run spread
does not eat, and say in its basis what it reads now. A `min` over a slosh wants a window long enough for its period.

## 2026-10-10: a sign of zero moved a grain by 1.2 s

`salt/grain-used-up` (GPU) went WRONG with every new mechanism off: grains settled at 57.9 s against a band to 57.3,
56.05 at HEAD. The cause was ADR 0061's source written as `b1 = q - div` with q zero: `0 - x` is `-x` except at
x = 0, where it gives +0 for -0 (`-div + 0` the same). That alone took the run onto another trajectory, 56.7 to 57.9 s.
Fixed by adding the source only on a pour tick, so a world with no pour gives HEAD's bits. The band's edge is within
rounding of this case: the grain's settle time is a single sample of a chaotic flow, about 1 s wide across rounding.

When a change is meant to be inert where it does not act, check that it is bit-exact there (`jp hash`, or a
deterministic GPU case before and after) rather than equal in value.

The same day, `flats/water-level`'s `look_miss0` (the look's sea more than 3 px from the particles' top), a mean of
three samples over 5 to 6 s, read 0.014, 0.036 and 0.061 with the same physics and different rounding, against 0.05.
The slosh's crests sit 3 px off in a few columns, so the mean read the phase. Run to 8 s, two periods: 0.026 and
0.029, before and after.

## Two ways a toggle silently does nothing

- `data/settings.toml` and the materials are compiled into `jp` (`SETTINGS_TOML`): an edit there needs a rebuild
  before a run sees it. `--set section.key=v` needs none.
- In zsh an unquoted `$s` does not split on spaces: `jp cases x $s` with `s="--set a=1 --set b=2"` passes one
  argument, which `jp cases` takes as a filter, and the run goes ahead with nothing set. Spell the flags out or use
  an array. Both bit on 2026-10-10: a round of "mechanism off" runs of a flats case had changed nothing.
