# 0092 Pool sources in the gas column

2026-11-04, steam-detail, #154. Robin's 3D gas / 2D containment model.

A slice consumes its own fuel. A round pool of in-plane diameter D also has fuel behind that slice. Its source into
our gas column scales by max(1, min(D, scene depth)/pixel). D comes from the existing fixed-ceiling pool_width scan.
The slice's particle depletion, latent heat and physical mass remain unchanged. The extra off-slice fuel is an
explicit external source, not silently created slice mass; whole source units arrive and the exact same integer
extra goes into its ledger. Combustion produces the corresponding soot, water and heat once, using the existing law.
Blocked vapour feedback and the departing parcel's sensible heat get the same source scale, with an extra-heat tally.
Steam sources and the separate fire-pixel renderer keep their existing scale.

The air's conservation contract is fuel_now + fuel_out + burned = slice_boiled + off_slice_fuel, to the mass unit.
Thermal input into air is tallied separately from latent heat removed from matter, which is not stored as thermal
air heat. Record heat_now + out + radiated + clamped - pilot - thermal_input - combustion = rounding residual.
Source counters reset in gas_move, before conduct and hand_back; the slot clock and persistent guard counters keep
their meanings. No new GPU pass, buffer, loop ceiling or guard change. Pool helpers move to pool.wgsl to keep heat
under the hard 600-line limit. The source scale is bounded by the allocated world's fixed depth.

This is a stateless source-depth model. The growth seam remains per-column effective plume depth / gas state, not
material-specific branches. It does not implement a finite off-plane pool reservoir: identical off-plane fuel follows
the slice's burn history, and its external source is reported until the slice is depleted.

Heskestad's height relation and Babrauskas's mass-flux cap remain independent checks; no appearance band is widened.
Heskestad reference: NIST TN1926, https://nvlpubs.nist.gov/nistpubs/TechnicalNotes/NIST.TN.1926.pdf .
The min(D, depth)/pixel convention is Robin's requested model, not the exact chord integration of a sphere.

## CPU backport

Shared AirStats only gains source readings with zero defaults. The CPU oracle remains unchanged. A backport needs
an air grid, integer source ledgers and the GPU's existing combustion/entrainment model; not a small isolated port.
