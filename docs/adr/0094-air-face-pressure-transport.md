# 0094 One discrete pressure operator for air transport

2026-11-04, #154, steam-detail. No new parameter, pass, iteration or ceiling.

The Poisson matrix uses nearest-neighbour pressure differences, but transport averaged already-projected cell
velocities. That applies a two-cell pressure gradient, not the gradient in the solved Laplacian. Near blocked cells,
the divergence also averaged zero wall-cell velocities while transport set the wall face exactly tozero.
This mismatch compresses passive heat and oxygen deficit even without combustion.

Use one tentative face velocity U*: the adjacent unprojected cell velocities averaged at an open face, zero at a
wall. Form the pressure RHS from the sum of these outward faces divided by h. Use the same face in transport,
U=U*-(p_neighbour-p_cell)/h. Then D(U)=D(U*)-L(p), exactly the nearest-neighbour Laplacian Jacobi solves. Open
boundary pressure iszero and walls use the same Neumann condition asbefore. The existing Courant cap remains.
Cell velocities retained for buoyancy and tracing use their existing bounded projection. The fixed pressure solve
is still approximate; air/pilot-inert records its temperature maximum and guards against compression heating.

This is a consistency repair, not a new fluid solver or a gas-depth state. It does not solve #167's missing column
heat capacity / oxygen or enclosed front/back exchange. CPU oracle unchanged (no CPU air step).
