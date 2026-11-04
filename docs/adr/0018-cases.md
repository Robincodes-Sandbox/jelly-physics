# 0018 Cases: small worlds with expected outcomes, written as data

Status: accepted, 2026-10-05.

## Context

Robin (2026-10-05): a harness that measures and records every part of the system, sets up scenarios with specific
outcomes, parameters and constraints, runs them automatically across runs in small worlds for speed, and shows them in
a page with a select and left and right to step through, by category. His order of priority: speed, then look, then
physical accuracy. The report (`jp report`) judges five scenes at three pixel sizes; it is too slow and too coarse to
ask a narrow question such as "does the heap still creep with the density correction off".

## Decision

1. **A case is data**, `data/cases/*.toml`, read at run time so an edit needs no rebuild. A case has an id
   (`category/name`), title, the law or reason in a sentence, pixel size (default the play pixel, 1.5 cm), world size
   inside rock walls, duration, sample rate, actions (`fill`, `pour`, `body`, `push`, `erase`, each `at` a time),
   extra series and expectations.
2. **Overrides by key, through the normal parsers.** `set` replaces a key in the settings or material source text
   (`matter.elastic_cfl`, `sand.youngs_modulus_pa`), then `Settings::parse` and `Table::parse` read it. An unknown
   key or wrong type errors, so a typo cannot pass as a default. `sweep` expands one case into one per value; `jp
   cases --set key=value` overrides every selected case from the command line.
3. **Measures by name** (`case/measure.rs`), each one number from the world now over a filter (material, region,
   body): mass, energy, speeds, centre of mass, front, top, repose, heap aspect, packing, levels, body pose, outflow.
   Two follow particles by id, because jitter is what the eye judges: `flicker`, the fraction of particles changing
   pixel per tick, and `drift_px_s`, net movement over the last second. `minus` subtracts an earlier series.
4. **Every case records the same defaults**: ms a tick, microseconds a particle a tick, work (particle-substeps, the
   machine-independent cost), substeps, PCG iterations, grid cells, substep guard hits, particle count, mass, speeds,
   flicker, drift, awake bodies. And a film in two views: the look, and every particle coloured by speed on a log
   ramp, 0.1 mm/s to 1 m/s, over the dimmed look.
5. **Expectations** reduce one series over a time window (max, min, mean, median, first, last, span, settle) to one number
   and give a range, a kind and a basis. Kinds follow Robin's order: `speed`, `look`, `law`, `conservation`. Every
   case also expects the substep guard never to be hit. The verdict is the worst of them.
6. **Output.** `public/cases/data/` (ignored, regenerated): one JSON per case, two sprite sheets, an index.
   `tests/history/cases.jsonl` (tracked) gets one line per case per run with commit, verdict, cost, hash and every
   judged value; `jp cases` prints the change against the last run. The page `public/cases/` shows one case at a
   time: select by category, left and right, films with a scrub and play, a chart per series with the expectation
   windows and ranges drawn, the expectation table, parameters and history.
7. **Bands are not tuned to pass.** A failing case stays WRONG with its numbers; a band from memory says so in its
   basis.

## Consequences

- A question about a mechanism becomes a sweep: `9-diagnosis.toml`. The first run showed the resting heap's jitter
  follows the density correction (ADR 0012): flicker 0.088 at 0.3, 0.060 at 0.1, 0.015 at 0. Neither substep size
  nor stiffness moves it.
- Timings are wall clock with every core busy; `--jobs 1` when the milliseconds matter. `work` does not depend on
  the machine and is the one to compare across runs.
- The case files duplicate nothing in the brief; a case is a check, the brief is the reason.
