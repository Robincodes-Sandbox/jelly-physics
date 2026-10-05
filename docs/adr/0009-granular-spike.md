# 0009 Granular spike: candidate B, elastoplastic grains

2026-10-05. In progress. B is the default (`granular_model = "elastoplastic"` in `data/settings.toml`); A stays
selectable for side-by-side films. The spike has not passed.

## What B is

Brief 5.4 B. Each grain particle carries an elastic deformation gradient F (`fe_xx` .. `fe_yy`) and a dilation
(log of volume lost to separation). Per substep:

1. Kirchhoff stress from Hencky strain, tau = U diag(2 mu e + lambda tr e) U^T, enters P2G as a shift of the APIC
   affine term, c -= dt 4 / (h^2 rho0) tau (MLS-MPM).
2. Grain cells are AIR in the pressure solve: grains carry their own stress, and liquid sees them as a free surface.
3. Coulomb friction against terrain on the grid, bounded by tan(phi) times the into-wall normal speed, before the
   walls take the normal velocity.
4. After G2P, F = (I + dt C) F, a 2 x 2 SVD (sqrt only), and the Drucker-Prager return mapping on the log strain
   (Klar et al. 2016): tension returns to the tip, shear beyond the cone is cut back to it.
5. Volume correction (Tampubolon et al. 2017): what the return mapping removes from the trace is stored as dilation
   and counts as stretch next time, so separated grains can close up again without stress.

The substep is bounded by the elastic wave: a wave crosses at most `elastic_cfl` of a cell. E is softened to
2 MPa (real sand 10 to 100 MPa); at that stiffness a 4 m heap compresses about 3 percent, and the wave speed is
42 m/s. `ln` and `exp` are series in `jp_base::dmath`, so native and wasm agree.

## Measured

Sand pour, 1,920 particles, judged at 12 s. New measures this round: `surface_profile` (top resting particle per
column; the flank angles are now read from it) and `packing` (particles per pixel under the surface).

| | 0.05 m | 0.1 m | 0.2 m |
|---|---|---|---|
| A: repose | none (never rests) | none | none |
| A: speed in the last second | 3.35 m/s | 1.85 | 3.24 |
| B: repose (band 30 to 36) | 20.7 deg | 18.6 | 11.8 |
| B: packing (band 0.9 to 1.05) | 1.17 | 1.27 | 1.43 |
| B: speed in the last second (band to 0.02) | 0.007 m/s | 0.027 | 0.120 |
| B: ms/tick | 2.6 | 1.8 | 0.8 |

B heaps and nearly holds; A splashes and never comes to rest. B passes the aspect check everywhere and fails repose,
packing and (above 0.05 m) creep. The stream gap fails for both (2.0 to 3.6 px) and is a pour-command matter, not
a grain one.

## Findings

- **Resolution sets the angle.** The heap is about 8 grid cells tall at every pixel size, since the scene is in
  pixels. Tripling the pour (5,700 particles) raises B's angle from 17 to 25 deg with nothing else changed, and the
  flanks turn straight: the small heap is inside the kernel and the floor's boundary layer. A real angle of repose
  does not depend on heap size, so the band is right and the test scene is too small for the method. Either the
  repose scene grows, or grains need more cells per heap than 2 x 2 px gives.
- **F drifts from the packing.** With the volume correction, mean det F at rest is 0.995 while the geometry is
  packed to 1.27 (1.51 in the large heap) and the mean dilation is 0.12 to 0.14. Small numerical stretches return
  to the cone tip and bank dilation; the bank then lets grains pack tighter than their rest volume with no stress.
  The heap looks porous because over-packed particles overlap and leave holes in the one-per-pixel render.
- **Two volume mechanisms fight.** Letting grain cells join the overfill position correction (pressure solve
  unchanged) pushes the packing to 0.58: the correction moves grains, F never hears of it, and the elastic memory
  holds the froth up. Feeding the correction's gradient into F as well injects energy (grains boil at 3 to 7 m/s
  and never settle): the correction's no-kinetic-energy property holds only while nothing turns displacement into
  stress. Both reverted.

## Next in the spike

1. One volume mechanism for grains. Candidate: volume from the geometry, shear from F. The overfill correction (or
   a unilateral pressure, after Narain et al. 2010) owns the packing, F keeps only its deviatoric part, and the
   cone takes its pressure from the packing solve rather than from tr F. This retires the dilation bank.
2. A repose scene big enough for the method, as well as the small one: report both, so the resolution limit
   stays visible.
3. Then hourglass, Lube collapse, the cut and the box on sand (brief 11.1, item 4).
