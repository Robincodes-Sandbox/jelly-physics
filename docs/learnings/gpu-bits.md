# GPU bits: what keeps a hash and what does not

## A shader edit that is exact in arithmetic can still move the bits (2026-10-07, ADR 0037)

The density-weighted gradient `vel -= w * (phi_b - phi_a)` with `w` exactly 1 on every face (checked by setting any
face with `w != 1.0` to 50 m/s: the run was unchanged) gives different bits from the old `vel -= phi_b - phi_a`. Metal
compiles with fast math, which may reassociate `vel - (b - a)` into `(vel + a) - b`; the multiply stops it. A branch
`if (w == 1.0) { vel -= dphi }` does not help: the compiler merges the branches. Every other weighted kernel (scatter,
face velocities, coefficients, CG's Laplacian) kept the old bits.

So "bit for bit as before" holds per compile, not per formula. To prove an edit leaves a path unchanged, bisect by
reverting one kernel at a time against a recorded series (`jp series 0 0.1 30 2 --gpu`, `diff`), and prove the
values themselves with a blow-up probe like the one above. The physics is then the same and the bits are the new
compile's; the dam break bands moved in the third decimal (front 1.605 to 1.592 sqrt(gH)).
