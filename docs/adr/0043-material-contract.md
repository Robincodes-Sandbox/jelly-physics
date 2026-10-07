# 0043 The material contract: a material is a row, checked at load

Status: accepted, 2026-10-07. Stage 0 of ADR 0030 as amended: the shape every later stage adds to.

## Context

ADR 0030's amendment: "A material is a family (which law moves it), properties in SI with sources, its state
(enthalpy, moisture, damage) and a transition table. A new material is a row in `materials.toml`, never code."

Today a row is a serde struct with every property defaulting to zero, so a liquid without a viscosity, or a grain
with a viscosity nobody reads, loads without complaint. Each GPU feature builds its own per-material array from the
table (`taken.rs`: density excess and viscosity; `friction.rs`: sin phi and cohesion). Enthalpy and moisture exist
as f32s on the CPU's particles and pixels, unread. The GPU particle (40 bytes) has neither.

## Decision

**A row is the material.**
- Its **family** says which law moves it: solid (anchored pixels, or a rigid body when it moves), liquid, granular.
  Families are closed and in code. Gas joins with the air grid (stage 5, own ADR). A material changes family only
  through a transition.
- Its **properties** are SI values with units in the key names and a `source`. Each family has keys it must name
  and keys it may, and nothing else. A key no solver of that family reads is an error, not a silent zero.
  `crates/materials/src/contract.rs` holds the lists and the ranges, and refuses a bad row at load with its name
  and key.

  | family | must | may |
  |---|---|---|
  | all | name, family, density_kg_m3, colour_rgb, colour_spread, source | |
  | liquid | viscosity_pa_s, deep_rgb | absorption_per_m |
  | granular | friction_angle_deg, cohesion_pa, youngs_modulus_pa, poisson_ratio | |
  | solid | friction_angle_deg, restitution | |

  Each later stage adds its keys to this table in the same commit as their first reader. Stage 2 adds
  `specific_heat_j_kg_k` and `conductivity_w_m_k` to every family. Stage 4 adds `porosity` to granular.
- Its **id** is its position in the file, from 1, and saves store ids. Rows are appended, never inserted or
  reordered. A reorder is a save-format change.

**State rides on the matter, not in the row.**
- On the GPU, beside `parts` and indexed by the same particle, there is one more array of two words a particle:
  - enthalpy as f32 J/kg relative to 20 C, so a zeroed array is ambient and "skip tiles at ambient" compares to
    zero;
  - a packed word: moisture as a u16 count of 1/1024 of a pixel of water (exact mass, ADR 0030 stage 4), damage as a
    u8, and 8 spare bits.

  It is kept apart from `Part` so the per-substep transfers do not move it. Only the once-a-tick passes of stages
  2 to 4 read it. It is allocated by the first stage that writes it.
- Settled pixels keep the world's `enthalpy_j_kg` and `moisture` channels, with the same meaning. Moisture becomes
  the integer count at stage 4 (a save-format change, recorded there).
- Temperature is not stored. It is read from enthalpy through the material's curve.

**Transitions are rows too** (built at stage 3, with the first ones):

```toml
[[transition]]
from = "water"
to = "ice"
below_c = 0.0
latent_heat_j_kg = 334000.0
source = "..."
```

- One pixel becomes one pixel of the target: mass exact, position kept, and the enthalpy carried across with the
  latent heat accounted.
- The loader checks that both names exist and that exactly one of `above_c` and `below_c` is set. It also checks
  that a pair's thresholds leave a plateau: water to ice below 0 and ice to water above 0 is one plateau, crossed by
  the latent heat.
- Products that are not one pixel (steam's 1,700 volumes, smoke) wait for the air grid.

**The GPU reads one material buffer.** Stage 2 builds a single struct per material id from the table: density
excess, viscosity, sin phi, cohesion, heat capacity, conductivity, transition thresholds. It is uploaded once and
indexed by the word's low 16 bits. The arrays in `taken.rs` and `friction.rs` fold into it then, rather than
growing a fourth and fifth beside them.

**Overtaken:** ADR 0030's "stage 1's friction fix lands on the CPU before grains are ported to the GPU". Grains are on
the GPU (ADR 0038) and the CPU is frozen (ADR 0035), so stage 1 lands on the GPU path.

## Consequences

- The table that ships today meets the contract unchanged. The loader test `rows_keep_the_contract` refuses a
  missing key, a key from another family, an out-of-range value, an empty source and a repeated name.
- `jp cases --set` and `jp twin --set` replace keys a row already has, so they cannot break the contract.
- No physics changes: PHYSICS_VERSION stays.

## CPU backport

The contract lives in `jp-materials`, below both paths, so it already holds for the CPU. The state array is the
GPU's. The CPU has its own f32 channels per particle and pixel, and a backport of a stage maps them to the same
meanings (enthalpy from 20 C; moisture in 1/1024 units once stage 4 lands). Row in `docs/backport.md`.
