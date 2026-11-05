# 0091 Dry cornflour and measured subpixel grains

2026-11-04, branch flour, #163. GPU first (ADR0035).

A flour pixel is a parcel of native corn starch. Keep loose bulk density separate from grain density and diameter;
never make one particle per microscopic grain. Optional `grain_diameter_m` and `particle_density_kg_m3` go together,
finite, positive and bounded by the material contract. Unmeasured rows keep their current slip. Measured rows use
ADR0038's Ferguson/Church law (C1=18, C2=1), D capped by pixel size. One static material buffer, no new pass or loop.
The reference liquid's physical viscosity supplies thin-water drag even below the viscosity solver's threshold.
The cell's existing viscosity dominates for a thick liquid. This is a reference-liquid approximation in mixed liquids.

The 550 kg/m3 dry bulk value preserves dry parcel mass; 1500 kg/m3 and 13 um describe starch grains for settling.
The current projection still weighs dry bulk parcels. Pore water (#160) must address saturated density/displacement,
not overwrite density with solid density (which would create mass). Keep that limitation visible in the water case.

Internal friction 38 degrees and measured pile repose around 52 degrees are distinct quantities. Cohesion is measured
before selecting the shipped value; any solver compromise belongs in the row and hand-over, with #140.
Powder colour is a warm ivory with very low seed variance; lighting supplies shape shading. No extra particle noise.

No oil-like vaporisation to pretend solid starch burns. Conduction works, pyrolysis/char/dust combustion are absent.
#160 seam: pore fluid and packing are per-particle state, separate from immutable dry identity and grain size.

## CPU backport

The optional fields are shared. CPU slip.rs can take the same measured-grain law; it remains the frozen pixel-blob
oracle in this branch. No CPU solver changes. See docs/backport.md. Existing rows' GPU slip is unchanged.
