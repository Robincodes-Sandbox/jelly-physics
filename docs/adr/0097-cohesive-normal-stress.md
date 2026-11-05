# 0097: Couple granular pressure and friction, and warm start the complete stress

5 Nov 2026, #183 and #140. GPU only. Measurements and rejected experiments: docs/plans/stability-140.md.

## Problem

The separate pressure projection makes velocity divergence-free, then friction changes it. The old friction law
inferred mean stress from max(projected pressure, column weight minus normal deviator). Increasing cohesion raised
its retained deviatoric impulses, while the balancing isotropic pressure was rebuilt by the separate projection.
A partial warm start therefore disturbed an otherwise static stress field every substep. At the actual1.5cm
scale, 5kPa soil still moved68.5% of its19.2k particles at+5s and16.4% at+15s after pouring. The inherited
JIT_COH harness had silently reset pixels to10cm and hidden this behaviour; preserve the scene scale on overrides.

## Decision

For cells with nonzero cohesion, solve an isotropic pressure correction in the existing cell colours of the55-sweep friction solve, before each
normal-deviator coordinate. Its face signs are negative divergence. The coordinate update is
lambda_new=max(lambda_old+rate/stiffness, -max(p_initial,0)*dt/h). Thus compression can balance the shear stress;
unloading can remove the initial positive pressure, without adding tensile pressure. Each update minimizes the
same face kinetic energy as a shear coordinate. The deviatoric yield radius is now
R=sin(phi)*max(p_initial+lambda*h/dt-pore_pressure,0)+cohesion*cos(phi). With pressure held, the normal coordinate
has the ordinary disc interval +/-sqrt(max(R^2-tau^2,0)); corner shear uses the adjacent cells' mean correction.
Column weight is an initial warm-start bound only. Wall Coulomb uses the resulting wall-plane normal stress.

Keep, scale and apply the complete tensor: isotropic correction, normal deviator and corner shear. Keeping only
shear, or clearing the pressure correction before the next substep, reintroduces the instability. The old
load-derived warm caps remain; the pressure predictor has a load-derived upper cap too. These cap an initial
guess, not the converged admissible set. No extra sweep, dispatch, storage binding, velocity cap or sleep rule.
The established zero-cohesion split solver is retained: applying the new coordinate to dry sand increased its
column runout from56.6 to92.1px, outside both unchanged case bands. Its generalization is a separate validation,
not a reason to retune those bands here. Mixed corners use the coupled law when their averaged cohesion is positive.
One extra f32 per cell in the existing accumulator. The final pressure is published to native stress diagnostics
by the existing keep dispatch; the next column pass rebuilds its initial values. APIC transfer is unchanged.

This is a staggered coordinate approximation to coupled frictional continuum mechanics, not DEM or a new clod
model. General motivation: Narain, Golas and Lin, *Free-Flowing Granular Materials with Two-Way Solid Coupling*,
ACM TOG29(6),2010, DOI10.1145/1882261.1866195. The precise discretization above is this engine's own.

## Material data

Soil, loose soil and broken turf use3kPa apparent cohesion. Schlosser and Unterreiner, *Soil Nailing in France:
Research and Practice*, TRR1330(1991), p76, report approximately3kPa in unsaturated CLOUTERRE sandy soil, falling
to zero on saturation: https://onlinepubs.trb.org/Onlinepubs/trr/1991/1330/1330-009.pdf . This is a representative
damp strength for our generic soil, not a measurement of this loam. Density and particle mass are unchanged.
Fixed packed soil and sod remain terrain; their debris rows carry matching damp strength. Actual water content,
porosity and saturation dependence remain #160; this change neither creates pore fluid nor accounts for it as mass.

## Verification and limits

The production WGSL is exercised directly: fixed-pressure disc admissibility, unilateral pressure update and
non-increasing kinetic energy, and a spatially varying static tensor whose normal and isotropic impulses cancel
exactly on all faces. The last fixture detects the incomplete warm start. Native scene bands are unchanged.
Cut and arch retain their original geometric bands; mass spans are exactly zero after filling/pouring stops.
The wall case measures the requested upper wall region on flat0, using the supported particles measure, with a
short enough pour that its basal heap cannot masquerade as adhesion. Dry soil is a negative control.

The harness guards non-finite data,50m/s and the existing substep cap before another tick. No guard or band is
relaxed. Moisture, clods/damage (#169), Beverloo and Janssen (#181) remain separate mechanisms. GPU/CPU mechanics
are intentionally different while the CPU oracle is frozen.

## CPU backport

Shared3kPa defaults apply to both paths. Backport the earlier disc/local-stress laws first, then add the coupled
isotropic coordinate and complete warm start to the CPU's own stress-row contract. Do not copy this pressure
coordinate onto its older box constraint in isolation.
