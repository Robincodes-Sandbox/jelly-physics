# 0098: Granular hose agitation and conservative parcel splash

5 Nov2026, #179. Hand-over and recorded measurements: docs/plans/spray.md. GPU only; CPU matter remains frozen.

## Nozzle

A pressure-driven granular hose has a table-supplied median grain size distinct from the liquid-settling opt-in.
Constant-speed rotations have angular RMS0.8sqrt(d/D), capped at0.35rad RMS. These are MODEL choices for a hose,
not a claim that freely falling hopper streams always fan. Paired counter-based angles cancel lateral momentum;
the nozzle supply owns the axial reaction. Speed, individual KE, particle count and mass stay unchanged.

## Contact cell

One fast incident hose parcel per2x2-cell contact patch/pass interacts with its granular bed parcels. Two fixed shifted partitions cover cell-boundary contact. The scope is
explicit hose parcels; a general neighbour-density DEM switch is deferred. Record a bounded32-parcel neighbourhood,
sort by particle slot for deterministic reductions, then solve the cell once. An overflow keeps the ordinary MPM
response and increments a fallback counter; no partial neighbourhood is used. Other incidents wait a substep.
Six dispatches while a granular pressure hose is active; no storage binding is added (g2p remains at ten).

An incident must exceed20sqrt(gd), move downward, and lose over half its squared speed to the grid. Its response
normal is the grid's velocity change. Restitution is a granular table property. The nominal ejected count is
0.03v_relative/sqrt(gd), dithered by a stable independent seed, bounded by the actual available bed parcels while
retaining bed mass for reaction. Ejecta leave at0.2 of relative speed, around60deg above the contact plane with
20deg spread. These coefficients are MODEL choices anchored in splash experiments, not measured loam data:
Beladjine et al.2007 doi10.1103/PhysRevE.75.061305; Ammi et al.2009 doi10.1103/PhysRevE.79.021305.
A numerical parcel represents many real grains, so counts reported here are parcel counts, not resolved pebbles.

The remaining bed receives exactly the momentum left after rebound and ejection. Scale all velocity differences
about the cell's centre-of-mass velocity if needed to stay within the incoming cell KE (including this substep's
gravity) and the existing calm-speed boundary. Scaling about COM preserves total linear momentum. If COM itself
is too fast for that boundary, count a fallback and use ordinary MPM. Unspent incoming KE is dissipated in the
collision; the law test uses the production WGSL, checks mass unchanged, momentum, energy, nominal restitution,
ejection speed/count, and the calm bound for two grain sizes and three speeds. No bands or guards are loosened.

The new velocities use one motion owner: g2p reads the resolved values once, clears their flag and advects them.
An outward ejectum enters explicit bounded ballistic flight, excluded from pressure/friction/sleep counts until contact. This prevents the next PIC gather from erasing its rebound. The next dense contact returns it to the existing granular solve. This is a coarse contact closure, not a resolved DEM
bed or a bonded clod model. Momentum inside a contact cell is conserved; anchored ground still supplies the
existing pressure/contact reaction. Remaining work: measured live survival of ejecta, dust, cost and regressions.

## CPU backport

The optional material properties are shared data. Port the bounded contact-cell contract after the CPU's own
granular velocity gather; do not copy GPU storage offsets or replace its oracle by a native clone of WGSL.

## Owned mineral dust

An integer source quota marks whole parcels of fines (1% sand,0.5% gravel,5% soil; MODEL aerosolizable fractions,
FHWA clean coarse materials<5%fines is a range anchor). On energetic contact a marked parcel transfers its scatter
mass units to the air inbox and retires exactly once. A full/closed inbox refuses the transfer and preserves the
source. The parcel's enthalpy follows it. Ordinary phase changes invalidate a nozzle profile; bean rest coordinates
are never interpreted as flags.

Dust is a separate conservative air quantity with unit rho_reference*s^3/2^20kg. Face fluxes limit donor and receiver
capacity symmetrically; blocked/covered dust deposits, not drains through terrain. Deposits and injection/outflow
tallies use64-bit low/high words. The existing gas species' units and indices are preserved; burn diagnostics move
after the new carried dust slot.5um quartz at2650kg/m3 with mu_air1.81e-5Pa s settles at about0.002m/s by Stokes.
Sources and the single mineral-tint look choice are in spray.md. The production law checks exact units, fall speed,
wall blocking, full-inbox ownership and bean-state exclusion. The live fixture checks integer dust closure every
tick while recording at10Hz. No loop ceiling or guard is widened.


## Flight and cost

Ordinary loose parcels (b==0) use r flags/seed; beans retain their own r meaning. Launched ejecta use the existing
bounded gravity/drag walk on the GPU outside the pressure grid. They must first leave their source bed, then touch
coupled matter to re-enter; anchored contacts use the row's restitution. A subpixel hop returns to dense contact.
Separate flight-speed/finite/walk counters preserve the50m/s and WALK guards without using airborne speed for
pressure CFL. The viewer still sees the combined fastest speed; re-entry publishes pressure speed again. No loop
ceiling, substep cap, guard, mass or expectation band was raised. General density-based DEM remains deferred.

Checkerboard lane packing from the verified cohesion optimization is applied to the existing dry friction law,
without importing cohesive pressure or3kPa soil. This removes unused lanes to pay for the contact/dust work.
Odd/even rectangular coverage is exercised on production WGSL. Budget figures and legacy overruns are recorded
in spray.md once measured. Dust's lost kinetic energy becomes drag heat; air is the existing carrier, without a
new particle-to-air momentum solve (#115). Mineral mass ownership and thermal/drag energy are explicit.
