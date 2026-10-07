# 0046 Thick liquids: viscosity after the projection, the wall's pull at its face, a film's at its thickness

Status: accepted, 2026-10-07. Amends ADR 0039 (implicit viscosity) on the GPU path. GPU first (ADR 0035).

## Context

Robin, 2026-10-07: honey and tar "way too fluid", honey "spreading MUCH faster than you'd expect". Measured with
`thick/honey-slump` (`data/cases/12-thick.toml`): a 10 by 10 px block of honey against a wall, its front at 10 s
against lubrication theory, h_t = (rho g / 3 mu)(h^3 h_x)_x, solved at 5 mm from the same block. At 7.4 Pa s the
front was at 100 px against 55. Three errors, each a principle now.

## Decision

1. **Viscosity after the pressure projection.** It ran first, before gravity, so every substep's pressure kick,
   dt g times the surface slope, reached the particles with nothing resisting it. In steady creep the split gives
   U = G / (nu lambda) + dt G: the right velocity plus a slip of a few px/s whatever the viscosity, which is why
   tar flowed. After the projection the steady state is exact, U = G / (nu lambda). A pool at rest projects to zero
   and diffuses to zero, so the shear the old order guarded against does not arise.
2. **No slip is at the terrain's face.** The ghost neighbour along a wall sits a cell inside the terrain while the
   wall is half a cell away: the ghost holds -u, twice the pull of a neighbour holding zero.
3. **A film shears across its own thickness.** A u face on the floor with no solved face above is a film thinner
   than a cell. Its wall stress is lubrication's 3 mu u / H^2, H the fill of the two cells beside it at four
   particles a full cell, held to a quarter cell at least.
4. **Curves extrapolate hot.** A temperature curve (ADR 0045) is held at its cold point and runs on past its spawn
   point, floored at 1 mPa s: hot honey and tar thin, as they do.

**Values.**
- Honey: 7.4 Pa s at 20 C, 73 at 0 C, about 0.24 at 50 C.
- Tar: 1e5 Pa s at 20 C, stiff enough to fold and trap; 9.2e5 at 0 C; about 1.5 Pa s at 120 C, where it is
  poured. Road tar and bitumen at room temperature sit between 1e5 and 1e8. These are from memory and marked so.

## As built

`thick/honey-slump`, front at 10 s:

| viscosity | before | wall at face | plus film drag | plus order | theory |
|---|---|---|---|---|---|
| 7.4 Pa s | 100 | 82 | 56 | 54.0 | 55 |
| 740 Pa s | | | 34 | 23.5 | 22 |

Every other GPU case keeps its verdict. At 740 Pa s, 128 sweeps gave the same front as the default, so the solve
is converged.

## Next

- **Yield stress**, for tar: it holds a fold and plugs a hole.
- **Adhesion**, for honey and tar: grains caught and carried, a goopy ball.
- **Tar solidifying in water**: heat stiffens tar along its curve. Past a threshold it hands over to the solid
  family (ADR 0030 stage 3).

## CPU backport

The CPU's viscous step (jp-matter `viscosity.rs`) runs before gravity, as this one did, and puts the wall a cell
away. All four changes port as they are: move the step after the projection, double the along-wall pull, use the
film term at a floor face, and use `Material::viscosity_at`, which is shared. Row in `docs/backport.md`.
