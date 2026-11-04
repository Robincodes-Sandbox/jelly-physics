// Grains across the flats (cross.wgsl): the beds a unit compares and the avalanche it owes. Concatenated after
// cross.wgsl, whose bindings and words it uses.

fn tan_phi(m: u32) -> f32 { let k = min(m, 63u); return xp.tanphi[k / 4u][k % 4u]; }
// Units either side whose beds a grain level takes the median of: a stray grain is no heap, a heap is wider.
const GSPAN: u32 = 1u;

// The median bed over n columns from x0 and GSPAN units of them either side, rows.
fn bed_level(side: u32, x0: i32, n: u32) -> f32 {
    var beds = array<f32, 12>();
    var m = 0u;
    for (var k = 0u; k < 4u * (2u * GSPAN + 1u); k++) {
        if (k >= n * (2u * GSPAN + 1u)) { break; }
        let x = x0 + i32(k) - i32(n * GSPAN);
        if (x < 0 || x >= i32(xp.w)) { continue; }
        let b = f32(atomicLoad(&col[cell(side, u32(x), 18u)]));
        var j = m;
        for (var t = 0u; t < 12u; t++) {
            if (j == 0u || beds[j - 1u] <= b) { break; }
            beds[j] = beds[j - 1u];
            j -= 1u;
        }
        beds[j] = b;
        m += 1u;
    }
    if (m == 0u) { return 0.0; }
    return 0.5 * (beds[(m - 1u) / 2u] + beds[m / 2u]);
}

// A unit's grains: the avalanche across dz where one bed stands over the other past repose, owed in b particles, and
// traded on a tick the liquid is not.
fn grains(i: u32, x0: i32, u: u32, want: i32, quantum: f32, qmax: f32) {
    let un = &units[i];
    var ga = 0u;
    for (var k = 0u; k < 4u; k++) {
        if (k >= xp.ka) { break; }
        ga = max(ga, atomicLoad(&col[cell(0u, u32(x0) + k, 16u)]));
    }
    let gb = atomicLoad(&col[cell(1u, u, 16u)]);
    // Each bed over its flat's sea, metres: the level the flats are lined up on.
    let d = (bed_level(0u, x0, xp.ka) - xp.la) * xp.sa * P.s - (bed_level(1u, i32(u), 1u) - xp.lb) * xp.sb * P.s;
    let top = select(gb, ga, d > 0.0);
    let m = top & 255u;
    // A difference under one pixel of the coarser flat is below what the beds resolve.
    let e = abs(d) - xp.dz * tan_phi(m) - max(xp.sa, xp.sb) * P.s;
    var gq = 0.0;
    if (top != 0u && tan_phi(m) > 0.0 && e > 0.0) { gq = clamp(sign(d) * 0.5 * e * sqrt(P.g * e), -qmax, qmax); }
    let gacc = select(0.0, clamp((*un).gacc + gq * xp.dt / quantum, -f32(QMAX + 1), f32(QMAX + 1)), gq != 0.0);
    (*un).gacc = gacc;
    (*un).gq = gq;
    (*un).gex = max(e, 0.0);
    (*un).grain = 0u;
    let gwant = clamp(i32(trunc(gacc)), -QMAX, QMAX);
    if (want != 0 || gwant == 0) { return; }
    (*un).want = gwant;
    (*un).mat = m;
    (*un).grain = 1u;
}
