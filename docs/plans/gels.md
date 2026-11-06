# Gels: jelly and slime (pixel-game-4#237)

Branch `gels`, worktree `~/Projects/pixel-game-4-gels`, from master 3bc9518. ADR 0100.

Robin, 6 Nov: "oh let's add jelly and slime, jelly should sort of come out of the nozzle in irregular clumps. similar
for slime but rounder. figure out properties of those and if similar can be applied to any other materials"

## Design

- Two row keys, both optional, absent on every older row (`crates/materials/src/gel.rs`):
  - `pour = { kind = "clumps", width_share = [lo, hi], irregularity }`: the hose and the tap let the material out as
    whole clumps, each one connected piece, lo to hi times the nozzle across (die swell), the outline a circle
    whose radius strays by the 2nd to 4th harmonics up to `irregularity`.
  - `piece = { shear_modulus_pa, tear_strain, relax_s }`: clumps and pen blocks are held soft in shape-matched
    pieces (ADR 0086's beans passes): an implicit damped spring at the shear wave speed over the piece's radius, a
    particle pulled past `tear_strain` radii torn off for good, and with `relax_s` the rest shape relaxing towards
    the current one (a Maxwell gel's memory).
- Jelly: a cohesive grain (Mohr-Coulomb, as every GPU grain) plus soft pieces; a pen block is set in pre-cut lumps
  (a game choice). Slime: a 745 Pa s liquid plus soft pieces relaxing over 0.48 s.
- Foam takes clumped pour too.
- Emission: `crates/gpu/src/live/clumps.rs`, called from `jet` and `pour_rows` in `live/pour.rs` when the row has a
  pour; pen lumps from `edit.rs`'s `place`.
- Measures: `crates/harness/src/case/flats_gel.rs` (lumps, lump sizes and spacing, height and width, pieces).
- Cases: `data/cases/32-gels.toml`.

## State

- Done: rows and keys (b0952bc); shader, emitter, pen lumps, measures, cases, palette (74c96a3); results and the
  check against master in ADR 0100.
- Cases: eight of nine PASS. `flats/jelly-stand` width 15.4 px against at most 15.0 is WRONG; the band stays.
  Height passes. The foot spreads under the grain's own pressure against the soft hold. Possible fixes, untried: let
  the hold also take the grain stress (the pieces' particles skip friction's lateral push), or a stiffer piece.
- Gate green; web builds committed (e1be69f); published at https://pixel-game-4.projects.localhost/b/gels/,
  viewer-check clean; stills in docs/shots/gels/ from `tools/gel-stills.mjs`.
- Open: jelly-stand's width; torn jelly is drawn as spiky grains (the grain look), which reads as red sand once it
  has splattered. A softer look for torn gel, or a lower drop in play, is Robin's call.
- Not merged; matedit's editor entries wait on the merge (below).

## Material editor (matedit, #229)

matedit (d6726e7, not merged here) edits Table rows field by field with a bound and a description each. When the two
branches meet, the new keys need entries; bounds as `gel.rs`'s `check` enforces them:

- `pour.kind`: one choice, `clumps`.
- `pour.width_share`: two numbers, 0.5 to 3, lo no more than hi; clump width over the nozzle's.
- `pour.irregularity`: 0 to 0.5; how far a clump's radius strays from round.
- `piece.shear_modulus_pa`: 10 to 1e6 Pa; the soft hold's stiffness, c_s = sqrt(G / rho).
- `piece.tear_strain`: 0.05 to 5; how far, in piece radii, a particle is pulled before it tears off for good.
- `piece.relax_s`: 0 (never) to 1e4 s; a Maxwell gel's relaxation time.

Both keys are optional tables: the editor needs "absent" as a state, and a row with neither is the old row.

#238 (matedit): a heap does not hold a friction angle under about 25 deg (22 settles at 15.6). Jelly's 10 deg is the
cut faces' slide; a heap of torn jelly will stand steeper than 10. Jelly blocks stand by their pieces, not by friction,
so the stand case does not lean on it.
