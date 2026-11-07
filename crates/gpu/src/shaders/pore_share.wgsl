// The pore pass's share-out (ADR 0109 and its even share-out addendum, pixel-game-4#287), appended to pore.wgsl: one
// module. A cell's DRAIN goes out over its grains in `spread`, then its GAIN in `apply`, each evenly: every grain takes
// the same level L, or its cap if that is less, and the units the level leaves over go one each to the grains with room
// past L, first in `before` order. L is the most each grain may take with the cell's grains taking no more than the
// budget between them: the largest L with sum(min(cap, L)) <= budget, found by halving. Greedy, in a fixed order, a
// part-filled cell had full grains next to dry ones and the soaked band drew striped.
//
// Every grain works out its share from its cell's list alone, never reading another grain's state, which `apply` writes.
// A grain's gain cap is its room plus its drain, so `spread` writes each grain's drain into its list entry first and
// `apply`, a dispatch later, reads them there.

// The most halvings a level search takes: a cap is under 2^31.
const MAX_HALVE: u32 = 32u;
// The cap a share goes out under: what a grain may drain (`spread`), or its room plus the drain it was given (`apply`).
const BY_DRAIN: u32 = 0u;
const BY_GAIN: u32 = 1u;

fn cap_at(n: u32, by: u32) -> i32 {
    if (by == BY_DRAIN) { return i32(atomicLoad(&links[n + 2u])); }
    return sat(i32(atomicLoad(&links[n + 3u])), i32(atomicLoad(&links[n + 4u])));
}

// What list `h`'s grains take between them at level `l`.
fn at_level(h: u32, by: u32, l: i32) -> i32 {
    var sum = 0;
    var j = atomicLoad(&links[h]);
    for (var t = 0u; t < MAX_WALK && j != 0u; t++) {
        let n = node(j - 1u);
        sum = sat(sum, min(cap_at(n, by), l));
        j = atomicLoad(&links[n]);
    }
    return sum;
}

// Grain k's even share of `budget` over its cell's list `h`. Exact: the shares sum to min(budget, the caps' sum), none
// over its grain's cap. Past the walk's end a grain cannot know the others' caps and takes nothing (no cell comes near).
fn share(k: u32, h: u32, by: u32, budget: i32) -> i32 {
    let mine = cap_at(node(k), by);
    if (budget <= 0 || mine <= 0) { return 0; }
    var total = 0;
    var top = 0;
    var j = atomicLoad(&links[h]);
    for (var t = 0u; t < MAX_WALK && j != 0u; t++) {
        let n = node(j - 1u);
        let c = cap_at(n, by);
        total = sat(total, c);
        top = max(top, c);
        j = atomicLoad(&links[n]);
    }
    if (j != 0u) { return 0; }
    if (budget >= total) { return mine; }
    // at_level(lo) <= budget < at_level(hi) throughout: at 0 nothing, at the largest cap the whole of every cap.
    var lo = 0;
    var hi = top;
    for (var t = 0u; t < MAX_HALVE && hi - lo > 1; t++) {
        let mid = lo + (hi - lo) / 2;
        if (at_level(h, by, mid) <= budget) { lo = mid; } else { hi = mid; }
    }
    if (mine <= lo) { return mine; }
    // The rest is fewer units than the grains with room past the level (one more each would pass the budget): one each
    // to the first of them in `before` order.
    let rest = budget - at_level(h, by, lo);
    let key = atomicLoad(&links[node(k) + 1u]);
    var ahead = 0;
    j = atomicLoad(&links[h]);
    for (var t = 0u; t < MAX_WALK && j != 0u && ahead < rest; t++) {
        let n = node(j - 1u);
        if (j - 1u != k && cap_at(n, by) > lo && before(j - 1u, atomicLoad(&links[n + 1u]), k, key)) { ahead += 1; }
        j = atomicLoad(&links[n]);
    }
    return lo + select(0, 1, ahead < rest);
}

// The grain this thread is, its cell, or NONE: a particle in a cell, a grain this pass may fill or drain.
fn grain_cell(k: u32) -> u32 {
    let c = cell_of(parts[k]);
    if (c == NONE || role(k) != 1u || !mine(k)) { return NONE; }
    return c;
}

// Each grain's drain, its even share of its cell's DRAIN, into its list entry for `apply`.
@compute @workgroup_size(256)
fn spread(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let c = grain_cell(k);
    if (c == NONE) { return; }
    let d = share(k, c * 2u, BY_DRAIN, atomicLoad(&cells[c * NW + DRAIN]));
    atomicStore(&links[node(k) + 4u], u32(d));
}

// The first TICK liquid particles in `before` order leave; each grain gives its drain and takes its even share of the
// cell's GAIN, up to its room plus its drain.
@compute @workgroup_size(256)
fn apply(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let p = parts[k];
    let c = cell_of(p);
    let r = role(k);
    if (c == NONE || r == 0u) { return; }
    let o = c * NW;
    if (r == 2u) {
        let tick = atomicLoad(&cells[o + TICK]);
        if (tick <= 0) { return; }
        let me = atomicLoad(&links[node(k) + 1u]);
        var ahead = 0;
        var j = atomicLoad(&links[c * 2u + 1u]);
        for (var t = 0u; t < MAX_WALK && j != 0u && ahead < tick; t++) {
            let n = node(j - 1u);
            if (j - 1u != k && before(j - 1u, atomicLoad(&links[n + 1u]), k, me)) { ahead += 1; }
            j = atomicLoad(&links[n]);
        }
        if (ahead < tick && j == 0u) { parts[k].x.y = -1.0; }
        return;
    }
    if (!mine(k)) { return; }
    let drain = i32(atomicLoad(&links[node(k) + 4u]));
    let gain = share(k, c * 2u, BY_GAIN, atomicLoad(&cells[o + GAIN]));
    if (gain != drain) {
        let mid = p.m & 0xffffu;
        let u = units(k) - drain + gain;
        state[k].w = select(0u, fluid() | u32(u), u > 0);
        parts[k].d = row(mid, 8u) + f32(u) / U * row(mid, 9u);
    }
}
