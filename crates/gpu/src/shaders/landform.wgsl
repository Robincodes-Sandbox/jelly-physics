// The ground and the water a flat across (ADR 0050), after `surface.wgsl` in its module and from its words: a flat's
// surfaces carried out to its walls (`edges`), the bed's median across (`median`), its opening (`low`, then `shape`,
// which also levels the water and takes its colour), the opening softened (`soften`) and the heaps in depth (`heaps`).
// Split from `surface.wgsl` for its length; the words are that file's.

const SMOOTH: u32 = 24u;
const OPEN: u32 = 40u;
// A liquid top within this of the window's mean colour, summed over the channels in 0..255, counts towards the water's
// colour; foam at a pour's foot is some 150 off.
const TOL: f32 = 48.0;
// The widest gap in a sea's liquid tops that is still sea: a grain or a dip under the surface for a column or three.
const REACH: u32 = 2u * RUN;
// The ground's shape is averaged over this many columns either side of its opening.
const SOFT: u32 = 12u;

fn top_rgb(c: u32) -> vec3<f32> { return vec3<f32>(f32(c & 255u), f32((c >> 8u) & 255u), f32((c >> 16u) & 255u)); }

fn top_pack(c: vec3<f32>) -> u32 {
    let v = vec3<u32>(round(clamp(c, vec3<f32>(0.0), vec3<f32>(255.0))));
    return v.x | (v.y << 8u) | (v.z << 16u);
}

// The box's walls hold no surface: each flat's columns out to its walls take the nearest one that has one, so the
// 3D look's ground runs on under them to the frame's edges. One thread a flat, after `surface`.
@compute @workgroup_size(256)
fn edges(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    let n = min(ctl.nflat, 5u);
    if (n <= 1u || ctl.cam[0].w == 0.0 || f >= n) { return; }
    let w = min(ctl.vw, MAX_ROWS);
    let o = f * ctl.vw;
    var a = 0u;
    for (var x = 0u; x < MAX_ROWS; x++) {
        if (x >= w || surf[WORDS * (o + x)] != 0u) { break; }
        a = x + 1u;
    }
    if (a >= w) { return; }
    var b = w;
    for (var k = 0u; k < MAX_ROWS; k++) {
        if (b == 0u || surf[WORDS * (o + b - 1u)] != 0u) { break; }
        b -= 1u;
    }
    for (var x = 0u; x < MAX_ROWS; x++) {
        if (x >= a) { break; }
        for (var k = 0u; k < WORDS; k++) { surf[WORDS * (o + x) + k] = surf[WORDS * (o + a) + k]; }
    }
    for (var x = 0u; x < MAX_ROWS; x++) {
        if (b + x >= w) { break; }
        for (var k = 0u; k < WORDS; k++) { surf[WORDS * (o + b + x) + k] = surf[WORDS * (o + b - 1u) + k]; }
    }
}

// Each column's bed as the ground takes it, after `edges`: the median of five columns, so a column the scan found low
// through a gap in the soil's grains, or high on one standing grain, is neither a hollow nor a heap.
@compute @workgroup_size(256)
fn median(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    let n = min(ctl.nflat, 5u);
    if (n <= 1u || ctl.cam[0].w == 0.0 || i >= ctl.vw * n) { return; }
    let o = (i / ctl.vw) * ctl.vw;
    let x = i % ctl.vw;
    var v = array<f32, 5>();
    for (var d = 0u; d < 5u; d++) {
        let xd = u32(clamp(i32(x) + i32(d) - 2, 0, i32(ctl.vw) - 1));
        v[d] = f32(surf[WORDS * (o + xd) + 3u]);
    }
    for (var a = 0u; a < 5u; a++) {
        for (var b = a + 1u; b < 5u; b++) {
            let lo = min(v[a], v[b]);
            v[b] = max(v[a], v[b]);
            v[a] = lo;
        }
    }
    surf[WORDS * i + 8u] = bitcast<u32>(select(v[2], 0.0, surf[WORDS * i] == 0u));
}

// Each column's lowest bed over the columns OPEN either side that have a surface, after `edges`: the first half of an
// opening.
@compute @workgroup_size(256)
fn low(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    let n = min(ctl.nflat, 5u);
    if (n <= 1u || ctl.cam[0].w == 0.0 || i >= ctl.vw * n) { return; }
    let o = (i / ctl.vw) * ctl.vw;
    let x = i % ctl.vw;
    var m = 1e9;
    for (var d = 0u; d <= 2u * OPEN; d++) {
        let xd = i32(x) + i32(d) - i32(OPEN);
        if (xd < 0 || xd >= i32(ctl.vw)) { continue; }
        let j = WORDS * (o + u32(xd));
        if (surf[j] != 0u) { m = min(m, bitcast<f32>(surf[j + 8u])); }
    }
    surf[WORDS * i + 7u] = bitcast<u32>(m);
}

// Each column's ground and water, after `low`. The ground's shape is the opening of its bed, the highest of the lows
// OPEN either side: the ground with every heap narrower than the window lifted off it, slopes and hollows kept as they
// are. The water's level is the average of the liquid surfaces SMOOTH either side, under what the tops within REACH
// hold up, DRY without one; its colour their tops' mean, one colour where the picture shades its top row by the flow.
@compute @workgroup_size(256)
fn shape(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    let n = min(ctl.nflat, 5u);
    if (n <= 1u || ctl.cam[0].w == 0.0 || i >= ctl.vw * n) { return; }
    let o = (i / ctl.vw) * ctl.vw;
    let x = i % ctl.vw;
    var sum = 0.0;
    var k = 0.0;
    // The water's colour: the mean of the open water's tops over the window, a shallow edge's only where there is
    // none, then again over the tops within TOL of that, so a few columns of foam at a pour's foot are left out.
    var cap = 0.0;
    var held = false;
    var mean = vec4<f32>(0.0);
    var edge = vec4<f32>(0.0);
    for (var d = 0u; d <= 2u * SMOOTH; d++) {
        let xd = i32(x) + i32(d) - i32(SMOOTH);
        if (xd < 0 || xd >= i32(ctl.vw)) { continue; }
        let j = WORDS * (o + u32(xd));
        if (surf[j] == 0u || (surf[j + 1u] & LIQUID_TOP) == 0u) { continue; }
        sum += f32(surf[j]);
        k += 1.0;
        let r = u32(abs(i32(d) - i32(SMOOTH)));
        if (r <= REACH) { cap = max(cap, f32(surf[j]) - f32(r)); held = true; }
        let c = vec4<f32>(top_rgb(surf[j + 1u]), 1.0);
        if (surf[j] < surf[j + 3u] + 2u * RUN) { edge += c; } else { mean += c; }
    }
    let open = mean.w > 0.0;
    let m0 = select(edge.xyz / max(edge.w, 1.0), mean.xyz / max(mean.w, 1.0), open);
    var near = vec4<f32>(0.0);
    for (var d = 0u; d <= 2u * SMOOTH; d++) {
        let xd = i32(x) + i32(d) - i32(SMOOTH);
        if (xd < 0 || xd >= i32(ctl.vw)) { continue; }
        let j = WORDS * (o + u32(xd));
        if (surf[j] == 0u || (surf[j + 1u] & LIQUID_TOP) == 0u || (surf[j] < surf[j + 3u] + 2u * RUN) == open) { continue; }
        let c = top_rgb(surf[j + 1u]);
        let e = abs(c - m0);
        if (e.x + e.y + e.z < TOL) { near += vec4<f32>(c, 1.0); }
    }
    let rgb = select(m0, near.xyz / max(near.w, 1.0), near.w > 0.0);
    let wcol = select(0u, top_pack(rgb) | LIQUID_TOP, k > 0.0);
    var m = 0.0;
    for (var d = 0u; d <= 2u * OPEN; d++) {
        let xd = i32(x) + i32(d) - i32(OPEN);
        if (xd < 0 || xd >= i32(ctl.vw)) { continue; }
        let j = WORDS * (o + u32(xd));
        if (surf[j] != 0u) { m = max(m, bitcast<f32>(surf[j + 7u])); }
    }
    // Water stands only where it is: no higher than a liquid top within REACH holds it, falling a pixel a column away
    // from it, and dry further than that, however high the water in the window stands. Without the cap a film running
    // down from a raised pool takes the pool's level and the sea ends past it in a wall.
    surf[WORDS * i + 2u] = bitcast<u32>(select(DRY, min(sum / k, cap), held));
    surf[WORDS * i + 5u] = bitcast<u32>(min(m, bitcast<f32>(surf[WORDS * i + 8u])));
    surf[WORDS * i + 6u] = wcol;
}

// Each column's ground, after `shape`: its opening averaged over SOFT columns either side and kept under its bed, so
// the opening's plateaus meet in slopes rather than steps. In the low word, which `shape` has done with.
@compute @workgroup_size(256)
fn soften(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    let n = min(ctl.nflat, 5u);
    if (n <= 1u || ctl.cam[0].w == 0.0 || i >= ctl.vw * n) { return; }
    let o = (i / ctl.vw) * ctl.vw;
    let x = i % ctl.vw;
    var sum = 0.0;
    var k = 0.0;
    for (var d = 0u; d <= 2u * SOFT; d++) {
        let xd = i32(x) + i32(d) - i32(SOFT);
        if (xd < 0 || xd >= i32(ctl.vw)) { continue; }
        let j = WORDS * (o + u32(xd));
        if (surf[j] != 0u) { sum += bitcast<f32>(surf[j + 5u]); k += 1.0; }
    }
    let own = bitcast<f32>(surf[WORDS * i + 5u]);
    surf[WORDS * i + 7u] = bitcast<u32>(min(select(own, sum / k, k > 0.0), bitcast<f32>(surf[WORDS * i + 8u])));
}

// Each column's heaps in depth, after `soften`: what the ground holds over its opening spreads as a cone at its matter's
// slope in depth, and across at that or REPOSE, the steeper, so a pile poured on a flat is a mound that falls away round it rather than its column drawn out
// through the depth. Slice s is s / (SLICES - 1) of a flat of depth away: the highest any cone within OPEN columns
// stands there over this column, in the flat's rows, and the column whose cone it is, for its colour.
@compute @workgroup_size(256)
fn heaps(@builtin(global_invocation_id) id: vec3<u32>) {
    let g = idx(id);
    let n = min(ctl.nflat, 5u);
    if (n <= 1u || ctl.cam[0].w == 0.0 || g >= ctl.vw * n * SLICES) { return; }
    let s = g / (ctl.vw * n);
    let i = g % (ctl.vw * n);
    let f = i / ctl.vw;
    let o = f * ctl.vw;
    let x = i % ctl.vw;
    // A flat of depth in this flat's pixels.
    let dz = ctl.cam[1].z * pow(ctl.cam[1].w, f32(f)) / ctl.fl[f].x;
    let d = dz * f32(s) / f32(SLICES - 1u);
    var best = 0.0;
    var src = i;
    for (var k = 0u; k <= 2u * OPEN; k++) {
        let xd = i32(x) + i32(k) - i32(OPEN);
        if (xd < 0 || xd >= i32(ctl.vw)) { continue; }
        let j = o + u32(xd);
        if (surf[WORDS * j] == 0u) { continue; }
        let e = bitcast<f32>(surf[WORDS * j + 8u]) - bitcast<f32>(surf[WORDS * j + 7u]);
        let k = bitcast<f32>(surf[WORDS * j + 9u]);
        let dx = (f32(xd) - f32(x)) * max(k, REPOSE);
        let c = e - sqrt(dx * dx + k * k * d * d);
        if (c > best) { best = c; src = j; }
    }
    surf[WORDS * i + HEAPS + 2u * s] = bitcast<u32>(best);
    surf[WORDS * i + HEAPS + 2u * s + 1u] = src;
}
