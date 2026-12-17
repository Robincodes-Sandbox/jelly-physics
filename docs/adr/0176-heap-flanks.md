# 0176 · Measure the outside faces of a poured heap

17 December 2026 · #501, #499, #500 · WebGPU settling lab

## Evidence before the change

At 37.5 mm per pixel, the 8 px sand tap at (80, 42) runs for 180
ticks. At tick 660 all 679 remaining grains sleep. The other 225 left
through the depth outlet. The measured slope is 22.3687°. The 15–85%
least-squares fit matches the existing harness, including the split at
the first highest column. Doubling and quadrupling only the pour time
gives 28.94° and 31.62°. A blanket increase in friction would also affect
the piles already inside the 28–38° reference band.

The peak of the short pour is at x 69, ten cells left of the centre of
the footprint. The left line fits the outer face at 31.93° (R² 0.92).
The right line includes holes within the irregular crown from x 65
through 95. That pulls its slope to 12.81° (R² 0.59). Moving the bin
origin in eighth-cell steps over the exact same particles gives mean
angles from 18.24° to 22.78°. This is a geometric measurement problem.
It cannot establish a material friction error.

## Decision before implementation

For the lab's single pile, measure the face reached from each toe.
Keep the same top resting particle in each column, 0.05 m/s rest cut,
minimum peak height, three observations per side, least-squares line,
15–85% height interval, two-side mean and pass band. Stop each traverse
at the first column above 85%. This excludes the interior of the crown
even when some of its columns fall back into the fitting band. Never
smooth, move or delete a grain. Keep the old peak-split angle alongside
the new measurement. Refuse a missing or unformed flank. The method is
for a single known heap. Separate heaps need segmentation first.

On the saved positions the outside fits give 31.93° and 33.74°
(R² 0.92 and 0.91). The resulting 32.83° varies from 29.88° to 32.93°
across the eight bin origins. The longer pours read 32.63° and 32.08°.
The low-rate direct spout control remains shallow at 24.67°. Report
that separately and keep the shelf collapse independent of the pour.

## Verification and scope

Test symmetric and asymmetric analytic piles, a pitted crown, a
genuinely shallow face and an incomplete pile. Compare old and new
fits on identical recorded samples, including longer runs, lower and
higher entry positions, another nozzle width, depth routing off, a
direct 30 rows/s feed and the undercut shelf. Check the original
particle signatures before accepting any refreshed lab readings.

Only the WebGPU lab's observation changes. No changes to the solver,
browser physics, settings, reference Rust harness or grading thresholds.
No CPU backport.
