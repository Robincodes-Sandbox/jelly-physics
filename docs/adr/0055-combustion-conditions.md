# 0055 Combustion conditions: low flickering flames, spread, smothering

Status: proposed, 2026-10-08, on branch `reactions`. GPU path (ADR 0035). Amends ADR 0052 and 0054. Not built yet.

## Context

Robin, 2026-10-08: the fire reads as a gas rising high into the air. He wants a lower, flickering flame; oil that
catches across its surface quickly; water and other things poured on changing the flame; the oxygen supply
mattering. And the same principles applied to every material, not special cases for these examples.

The look harness (`data/cases/17-look-air.toml`) says the same in numbers:

- `look/fire-pool`: the flame is a column 0.96 m tall over a 0.9 m pool, with no puffing (height span 0).
- `look/fire-spread`: lit at one end, the flame never gets wider than 0.24 m and goes out at 15 s.

The causes, read off the air dump:

1. The plume doesn't mix. Carry is donor-cell with no turbulent diffusion, so hot, sooty air rises as a laminar column
   at about 1100 C up to the top of the box. A real plume entrains cold air and is below 500 C a flame height up.
2. Vapour burns slowly (`burn_s` 8 a second is a time constant), so unburnt fuel rides up and burns high, which
   makes the flame tall.
3. Nothing perturbs the flow, so the flame is steady. Real pool fires puff at f = 1.5/sqrt(D) Hz (Cetegen and Ahmed
   1993), about 1.6 Hz for 0.9 m.
4. Oil gives off vapour only at its boiling point. Below it, nothing evaporates, so there is no flash point, and the
   flame can't run across a warm surface ahead of the boiling region.
5. Combustion needs only fuel and heat. Oxygen depletion is counted but nothing in the air can stop a flame: no lean
   limit, no oxygen limit, no dilution by steam.

## Physics

**Flame height** (Heskestad 1983): L = 0.235 Q^(2/5) - 1.02 D, L and D in m, Q in kW. A 0.9 m kerosene pool burning
at 0.038 kg/m2 s releases about 1 MW, so L is about 2.8 m. That is a real 1 MW fire's continuous plus intermittent
flame. The box is 3.4 m tall and a pixel deep, so that height reads as the whole sky on fire. Appeal over accuracy
(CLAUDE.md, Robin 2026-10-08): the look target is a flame about half the pool's width tall, flickering in height by
half again.

**Spread over a liquid** (Glassman and Dryer 1981, Ross 1994):

- Below the flash point the liquid has to be heated ahead of the flame, by surface-tension flow in the liquid, and
  spread is slow and pulsating, 1 to 10 cm/s.
- Above the flash point there is already a burnable vapour layer over the surface. The flame runs through it as a
  premixed flame, at a few times the laminar flame speed: about 1 to 2 m/s.
- Kerosene's flash point is about 40 to 70 C, diesel's 52 to 96 C, cooking oil's about 300 C (it smokes first), and
  petrol's -43 C, which is why petrol flashes over at once at room temperature.

**What puts a flame out**, three independent conditions, each a mechanism:

- Fuel vapour below its lean limit (about 1 % by volume for most hydrocarbons; the lower flammability limit). A
  flame can't cross air too lean to burn.
- Oxygen below the limiting oxygen concentration, about 12 to 15 % by volume for hydrocarbons (NFPA 69, NIST water
  mist work). Below it, the flame can't stay hot enough.
- The mixture too cold: heat lost to diluents and to evaporating water faster than the reaction releases it.

**Water on a fire** acts through all three (NIST water mist reports):

- Evaporating it takes 2.26 MJ/kg plus its heating, which cools the flame.
- Steam is about 1700 times water's volume. It displaces air and lowers the oxygen fraction locally.
- On a pool, it cools the fuel's surface below the flash point.

On hot oil, water sinks, as it is denser, then boils under the oil all at once. The burst throws burning oil up into
fresh air, which is a grease fire's flare-up, and it should come out of the same rules without a special case.

**Sand** smothers: it covers the surface and cuts evaporation, and it takes heat.

## Decision

These are general rules, each per family or per material setting.

1. **Evaporation below boiling.** Every liquid gives off vapour at its open surface at a rate set by its vapour
   pressure. The vapour pressure comes from Clausius-Clapeyron: p_v = p_atm exp(-(L M / R)(1/T - 1/T_b)), from the
   material's boiling point and latent heat, both already settings. The mass flux is h_m (rho_v,sat - rho_v,air),
   with the mass-transfer coefficient h_m from the heat-transfer coefficient by the Lewis analogy.
   - Water gets humidity and fog near warm pools from it.
   - Oils get a vapour layer over a warm surface, so a flash point arises without being a setting.
   - Boiling stays as the limit where p_v reaches 1 atm.
2. **Combustion conditions in `combust`.** An air cell burns when three things hold:
   - its fuel fraction is at or above the material's lean limit;
   - its oxygen fraction is at or above the limiting oxygen concentration;
   - it is above the ignition temperature.

   The steam a cell holds counts in its volume fraction, so steam smothers by dilution, with no water-on-fire rule.
   The burn rate becomes mixing-limited: a cell's rate rises with the turbulent mixing rate, not a fixed `burn_s`.
   This burns vapour low and makes the flame short.
3. **Premixed spread.** Where a cell above the lean limit borders a burning cell, it ignites within a tick
   (flame speed of order 1 m/s across a 6 cm cell is about 4 ticks). This is the existing ignition test against a
   neighbour's temperature, made explicit for flammable mixtures, so that a vapour layer over warm oil flashes across.
4. **Turbulent mixing.** An eddy diffusivity in carry and an eddy viscosity in advect, both scaled by the local
   buoyancy, nu_t = C (g beta dT)^(1/2) l^(3/2) with l the cell side (a setting). Hot air entrains, cools and slows
   with height, and smoke spreads into a plume rather than a column.
5. **Puffing.** A forcing on the air's vertical velocity at the flame: travelling value noise, from a hashed lattice
   (deterministic per device), rising at about 2 m/s, with a period from Cetegen and Ahmed's f = 1.5/sqrt(D), D the
   burning width the frame measures. This is a look device, sanctioned by appeal over accuracy, bounded so it adds at
   most a fraction of the buoyant speed. It needs a time word in the air header (24 words, written each tick).

## Look targets (`data/cases/17-look-air.toml`, kind `look`)

| case | measure | target |
|---|---|---|
| `look/fire-pool` | flame height, mean 4 to 12 s | 0.12 to 0.45 m (half the pool's width at most) |
| `look/fire-pool` | flame height, span 4 to 12 s | at least 0.12 m (it flickers) |
| `look/fire-spread` | flame width, max 5 to 20 s | 0.5 to 1.8 m (crosses the pool) |
| `look/fire-flash` (new) | oil pre-warmed past its flash point, lit at one end: time for the flame to cross 1 m | 0.5 to 2 s |
| `look/fire-water` (new) | water poured on a burning pool | flame area down by half within 2 s of the pour, and a flare above the pool first if the oil is above 100 C |
| `look/fire-sand` (new) | sand poured over a burning pool | flame out within 3 s of the pool covered |
| `look/fire-starve` (new) | a fire in a closed box | oxygen fraction falls and the flame goes out below 13 % |

The pool fire's burning-rate band from ADR 0054 stays a law band and must still hold.

## Order of work

1. Turbulent mixing and the mixing-limited burn rate (rules 2 and 4): the low flame.
2. Puffing (rule 5): the flicker.
3. Evaporation below boiling (rule 1), then premixed spread (rule 3): the flash across warm oil.
4. The oxygen and lean limits with steam dilution (rule 2), then the water, sand and starve cases.

Each step is measured against the table before the next, and each costs time from `data/budget.toml`; mixing is a
stencil in carry, so it should cost little.

## Rejected

- **A flame drawn on top of the air** (sprites, particles): it looks like fire, but it would not respond to water or
  oxygen, and it would be a second mechanism.
- **A finer air grid** (`cell` 1, 3 cm): four times the cost for a sharper column. The column is wrong because it
  doesn't mix, not because it is coarse.
- **Column radiation onto the matter** (up to 8 cells along an open face's normal; tried 2026-10-08): it doubled the
  burning rate past the Babrauskas band (fuel boiled 5 to 12 s 0.0091 kg against 0.0025 to 0.0046). The single-cell
  path stays.

## CPU backport

None: the CPU path has no heat or air (ADR 0035). Once it does, every rule here is local per cell or stencil and
ports as written. Row in `docs/backport.md` once built.
