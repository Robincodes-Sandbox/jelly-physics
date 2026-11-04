// Pool sources for the column model (#154): the 2D slice consumes its own fuel; identical fuel behind it supplies
// the rest of a round pool, min(D, scene depth) / pixel. The extra mass/heat have explicit external-source tallies.
// The width m of the run of cells in c's row with the effusivity e of c's matter (a pool of one liquid), at most 64 a
// side: the D of Babrauskas's burning rate.
fn pool_width(c: u32, e: f32) -> f32 {
    if (e <= 0.0) { return P.h; }
    let i = c % P.nx;
    var n = 1.0;
    for (var r = 1u; r <= 64u && i + r < P.nx; r++) {
        if (abs(effusivity(c + r) - e) > 0.03 * max(e, 1.0)) { break; }
        n += 1.0;
    }
    for (var r = 1u; r <= 64u && r <= i; r++) {
        if (abs(effusivity(c - r) - e) > 0.03 * max(e, 1.0)) { break; }
        n += 1.0;
    }
    return n * P.h;
}


fn pool_scale(c: u32, e: f32) -> f32 {
    return max(1.0, min(pool_width(c, e), mats[0]._p1) / P.s);
}

// Thermal input is separate from latent heat lost by matter. Words 11..13 reset in gas_move before conduct.
fn air_heat(ac: u32, slice_units: i32, scale: f32) {
    let column_units = i32(round(f32(slice_units) * scale));
    atomicAdd(&airq[inbox(0u, ac)], column_units);
    atomicAdd(&out[12], column_units - slice_units);
    atomicAdd(&out[13], column_units);
}

// A pool's gas/matter exchange is scaled in BOTH directions. Returning scaled blocked feedback after removing only
// one slice's heat from gas created a positive feedback loop. The gas capacity bound in conduct uses the same scale.
fn pool_exchange_scale(c: u32, e: f32) -> f32 {
    if (fire_px_kg() > 0.0 || atomicLoad(&cells[CS * c + 12u]) == 0) { return 1.0; }
    return pool_scale(c, e);
}
