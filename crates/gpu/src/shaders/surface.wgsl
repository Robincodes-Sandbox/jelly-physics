// The 3D look's height field (ADR 0050, `live/flats.rs`): each flat's surface per column, read by `draw.wgsl`. From
// the flat's top down, the first pixel with RUN drawn pixels from it down is the surface: a lone drop or grain in the
// air is not, and the box's terrain is not matter. Per flat and column three words: the surface's row above the flat's
// floor (0 for none); its colour, with LIQUID_TOP set when it is a liquid's: a liquid's from the run's last pixel,
// below the bright surface row, as water seen from above is its body's colour; and the row smoothed over the columns
// SMOOTH either side (`shape`, an f32's bits), the shape the look carries between flats while the rest stays near.
@group(0) @binding(2) var<storage, read_write> img: array<u32>;
@group(0) @binding(3) var<storage, read_write> ctl: Ctl;
@group(0) @binding(4) var<storage, read_write> look: array<u32>;
@group(0) @binding(5) var<storage, read_write> flags: array<u32>;
@group(0) @binding(6) var<storage, read_write> surf: array<u32>;

const RUN: u32 = 3u;
const SMOOTH: u32 = 10u;
const LIQUID: u32 = 2u;
const LIQUID_TOP: u32 = 0x1000000u;
// The tallest flat a column is searched through, and the widest a flat's row is: the loops' ceiling.
const MAX_ROWS: u32 = 4096u;

fn terrain(c: u32) -> u32 { return look[1u + ctl.nmat * (1u + ctl.nramp) + ctl.nmat * 256u + c]; }

@compute @workgroup_size(256)
fn surface(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    let n = min(ctl.nflat, 5u);
    if (n <= 1u || ctl.cam[0].w == 0.0 || i >= ctl.vw * n) { return; }
    let f = i / ctl.vw;
    let x = i % ctl.vw;
    let base = u32(f32(f) * ctl.fstride);
    let fh = u32(ctl.fh);
    let bg = look[0] & 0xffffffu;
    var run = 0u;
    var h = 0u;
    var col = 0u;
    for (var r = 0u; r < MAX_ROWS; r++) {
        if (r >= fh || run >= RUN) { break; }
        let ly = fh - 1u - r;
        let c = (base + ly) * ctl.vw + x;
        if (base + ly >= ctl.vh) { continue; }
        let t = terrain(c);
        let p = img[c];
        if (p == 0u || (p & 0xffffffu) == bg || (t != 0u && (t >> 24u) != 0xfeu)) { run = 0u; continue; }
        let wet = (flags[c] & LIQUID) != 0u;
        if (run == 0u) {
            h = ly + 1u;
            col = (p & 0xffffffu) | select(0u, LIQUID_TOP, wet);
        } else if (run == RUN - 1u && (col & LIQUID_TOP) != 0u && wet) {
            col = (p & 0xffffffu) | LIQUID_TOP;
        }
        run += 1u;
    }
    if (run < RUN) { h = 0u; }
    surf[3u * i] = h;
    surf[3u * i + 1u] = col;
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
        if (x >= w || surf[3u * (o + x)] != 0u) { break; }
        a = x + 1u;
    }
    if (a >= w) { return; }
    var b = w;
    for (var k = 0u; k < MAX_ROWS; k++) {
        if (b == 0u || surf[3u * (o + b - 1u)] != 0u) { break; }
        b -= 1u;
    }
    for (var x = 0u; x < MAX_ROWS; x++) {
        if (x >= a) { break; }
        surf[3u * (o + x)] = surf[3u * (o + a)];
        surf[3u * (o + x) + 1u] = surf[3u * (o + a) + 1u];
    }
    for (var x = 0u; x < MAX_ROWS; x++) {
        if (b + x >= w) { break; }
        surf[3u * (o + b + x)] = surf[3u * (o + b - 1u)];
        surf[3u * (o + b + x) + 1u] = surf[3u * (o + b - 1u) + 1u];
    }
}

// Each column's row averaged over the columns SMOOTH either side that have a surface, after `edges`.
@compute @workgroup_size(256)
fn shape(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    let n = min(ctl.nflat, 5u);
    if (n <= 1u || ctl.cam[0].w == 0.0 || i >= ctl.vw * n) { return; }
    let o = (i / ctl.vw) * ctl.vw;
    let x = i % ctl.vw;
    var sum = 0.0;
    var k = 0.0;
    for (var d = 0u; d <= 2u * SMOOTH; d++) {
        let xd = i32(x) + i32(d) - i32(SMOOTH);
        if (xd < 0 || xd >= i32(ctl.vw)) { continue; }
        let h = surf[3u * (o + u32(xd))];
        if (h != 0u) { sum += f32(h); k += 1.0; }
    }
    surf[3u * i + 2u] = bitcast<u32>(select(0.0, sum / k, k > 0.0));
}
