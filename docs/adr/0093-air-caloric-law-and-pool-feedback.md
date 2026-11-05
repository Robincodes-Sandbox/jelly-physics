# 0093 Air caloric law and symmetric pool feedback

2026-11-04, steam-detail, #154 Left4.

The column-source prototype exposed a feedback amplifier: air lost one slice's convection/radiation into a pool,
then the rejected pool heat returned multiplied by D/s. Apply the same column factor in both directions. The
2D pool still receives its slice's heat; a fuel-cell flag in the existing heat gather identifies column exchange by
property. Divide the gas-side heat-capacity stability bound by the same factor before scaling the exchange. The
extra signed heat is accounted as exchange with off-slice matter; rejecting it back no longer creates free energy.
The source ledger is physical: it can be negative when off-slice fuel absorbs heat. No new pass or relaxed guard.

Air cp(T) uses cp0(1+beta dT), beta1.6e-4 /K, so stored H/cp0=dT+beta dT^2/2. Invert that quadratic stably everywhere:
air forces, ignition/radiation, heat feedback, view shader, pilot thermostat and native field/totals readback. The
2000 C guard is unchanged; its energy threshold follows this caloric law. Old configurations default beta0.

The fit is to NIST/JANAF Shomate sensible enthalpy, Chase1998, mass fractions .755 N2/.232 O2/.013 Ar (monatomic
Ar cp5R/(2M)). Integrating from293.15K gives752831 J/kg at1000K,1342576 at1500K,1958526 at2000K and2302056
at2273.15K. The beta1.6e-4 fit with cp0=1005 is within1 percent over300..2273K; a native test checks independent
reference energies, inversion and cold/ambient behaviour. It replaces the handover's unchecked1.9e-4 estimate.
Sources:
https://webbook.nist.gov/cgi/cbook.cgi?ID=C7727379&Mask=37&Units=SI
https://webbook.nist.gov/cgi/cbook.cgi?ID=C7782447&Mask=7&Units=SI

All gas species, including fuel, use the same plume exchange. Keeping fuel while heat and oxygen exchanged trapped
unburned vapour beyond its physical residence time. Integer fuel outflow uses the existing exact ledger. Pressure
and containment still use the 2D grid; this does not yet supply an enclosure-connectivity rule for front/back flow.

The surface heat tool samples the exposed face, as its W/m2 contract says, rather than a full heat cell inside the
liquid. This matters for a subcell brush. The width-sweep ignition beams are resolved on the heat grid, at least8 px;
16 px pools use a beam covering that pool,64 px pools keep24 px. Height-law bands stay unchanged.
An exploratory uniform900 C pilot (no power override) did not solve the column caloric-mass mismatch. Changing
chemistry fixtures would obscure that defect, so their original maximum-power igniter and original5..12 s boil
windows are retained for direct before/after comparison. An explicit zero-clamp expectation now exposes #167.
A separate inert-pilot case tests transport heating without any combustion. No old band is widened.

## CPU backport

The shared thermodynamic functions/settings have beta0 defaults. The CPU matter oracle is unchanged and has no air
step. A backport needs the whole air model; the WGSL common helper has a checked native counterpart for readback.
