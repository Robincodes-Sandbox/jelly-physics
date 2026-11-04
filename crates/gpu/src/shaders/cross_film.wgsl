// A viscous liquid's film across the flats (cross.wgsl): its depth and how thin its heat leaves it. Concatenated after
// cross.wgsl, whose bindings and words it uses.

// A viscous particle's thinness, its material's hot viscosity over its own, in fixed point, at most RMAX (past the hot
// point it thins on): 4095 particles a column before the sum overflows.
const RFX: f32 = 65536.0;
const RMAX: f32 = 16.0;
// The least mean thinness a column is taken at: a crust at the cold point, lava's 3e-4, still crawls.
const RMIN: f32 = 1e-5;

// A column's viscous film, rows: from its top liquid down to the top thin liquid under it, as lava sinking through
// the sea or crude floating on it; where it holds none, its viscous liquid, about a particle a pixel.
fn film_of(side: u32, x: u32) -> f32 {
    let top = atomicLoad(&col[cell(side, x, 2u)]) >> 8u;
    let thin = atomicLoad(&col[cell(side, x, 14u)]);
    if (thin == 0u || thin > top) { return f32(atomicLoad(&col[cell(side, x, 13u)])); }
    return f32(top - thin);
}

// How much thinner a viscous particle of material m at enthalpy h is than at its hot point, as viscosity_mu.wgsl's
// curve: under 1 as it cools, held at the cold point.
fn thinness(m: u32, h: f32) -> f32 {
    let c = xp.visc[min(m, 63u)];
    let r = exp(-c.w * (c.y - max(h, c.z)));
    return select(1.0, clamp(r, 0.0, RMAX), r == r && c.w != 0.0);
}

// The viscosity of the viscous liquid over n columns from x0 of `side`: its hot one over its particles' mean thinness.
fn viscosity(side: u32, x0: u32, n: u32, hot: f32) -> f32 {
    var count = 0.0;
    var sum = 0.0;
    for (var k = 0u; k < 4u; k++) {
        if (k >= n) { break; }
        count += f32(atomicLoad(&col[cell(side, x0 + k, 13u)]));
        sum += f32(atomicLoad(&col[cell(side, x0 + k, 15u)])) / RFX;
    }
    return hot / select(1.0, max(sum / count, RMIN), count > 0.0);
}
