# 0003 Data format and the first dependencies

2026-10-05. Accepted.

## Decision

Materials and solver settings are TOML files in `data/`, loaded with `serde` and `toml`. Every numeric key carries its
unit in its name (`density_kg_m3`, `friction_angle_deg`), and every measured constant has a `source` string.

Dependencies, pinned exactly:

| crate | version | why |
|---|---|---|
| `serde` (derive) | =1.0.228 | the standard serialisation framework; the most depended-on crate in the ecosystem |
| `toml` | =1.1.2 | the reference TOML implementation for Rust, maintained with Cargo |

Only `jp-materials` depends on them. The simulation crates below and above it use plain structs.

## Reasons

- TOML has comments, which constants need for their sources and caveats.
- `serde` with `deny_unknown_fields` gives typed loading and errors that name the field and line.
- Hot reload is a re-parse of a string; the web build embeds the same files with `include_str!`.

## Alternatives

- RON: Rust-flavoured, less familiar to edit by hand.
- JSON: no comments.
- A hand-written format: no dependencies, but its parser and error reporting would be ours to maintain.
