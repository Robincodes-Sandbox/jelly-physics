// The live view's compute side: the picture by the CPU renderer's rules (`jp_render::render`) over a rectangle of
// world pixels, and the brush that drags particles toward the pointer's velocity. `draw.wgsl` scales the picture to
// the screen.
struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32>, m: u32, d: f32, b: u32, r: u32 }
// The control block, `Ctl`, is ctl.wgsl, put before this file.
@group(0) @binding(2) var<storage, read_write> parts: array<Part>;
@group(0) @binding(3) var<storage, read_write> dens: array<atomic<u32>>;
// Per pixel: LIQUID when the smoothed density passes the threshold. After them, a word per column: the front flat's
// solid top as `column` last drew it (`hidden`).
@group(0) @binding(4) var<storage, read_write> flags: array<atomic<u32>>;
@group(0) @binding(5) var<storage, read_write> img: array<u32>;
// The background, a drop per material, a ramp by depth per material (nramp each), a grain colour per material and
// seed (256 each), then the terrain over the view, zero where there is none, a slope per material, and a stain per
// pore slot (`stain_of`).
@group(0) @binding(6) var<storage, read_write> look: array<u32>;
@group(0) @binding(7) var<storage, read_write> ctl: Ctl;
// Per pixel, [the last liquid particle to splat on it | the last drop in it], as (index + 1) << 6 | material, then
// [the last grain in it] as index + 1: the CPU renderer goes through particles in order and the last one wins, which
// the highest index is.
@group(0) @binding(8) var<storage, read_write> tag: array<atomic<u32>>;
// The particles' enthalpy and heat.wgsl's materials, 16 words a row (`Mat`): for the temperature view.
struct State { h: f32, w: u32, s: u32, q: i32 }
@group(0) @binding(9) var<storage, read_write> state: array<State>;
@group(0) @binding(10) var<storage, read_write> heat: array<f32>;

// Set by `boxsum` where the smoothed density passes the threshold; `seal` makes LIQUID of it.
const DENSE: u32 = 1u;
const LIQUID: u32 = 2u;
// Set by `boxsum` on a pixel the screen does not show (`hidden`): the kernels after it leave the pixel as it was.
const HIDDEN: u32 = 4u;
// Set by `drops` on a pixel drawn as a drop: liquid to the 3D look's surfaces, not ground.
const SPRAY: u32 = 8u;
// Bits 8 to 13: a drawn grain's material plus one, for the 3D look's surfaces (`surface.wgsl`) to texture it in depth.
const GRAIN_AT: u32 = 8u;
// Bits 14 to 19: a liquid pixel's material (6 bits, 64 ids; taken.rs `MATERIAL_BITS`), for the 3D look to tell a liquid that levels from one that stands.
const LMAT_AT: u32 = 14u;
// Set on a pixel whose drawn grain (`drops`) or last liquid particle to splat (`column`) falls faster than FALL_M_S:
// in flight, so not a heap's surface to the 3D look where its matter stands. The pour leaves the nozzle at 0.3 m/s or
// more and gathers speed; grains sliding down a heap's face move a few tenths of that, mostly across.
const FALLING: u32 = 0x100000u;
// Bits 21..31 retain the optical path for a same-liquid filter in drops.
const PATH_AT: u32 = 21u;
const FALL_M_S: f32 = 0.5;

// A particle's material and colour seed (taken.rs `word`).
fn mat(p: Part) -> u32 { return p.m & 0xffffu; }
fn grain(m: u32) -> bool {
    if (m < 32u) { return ((ctl.gmask >> m) & 1u) != 0u; }
    return m < 64u && ((ctl.gmask_hi >> (m - 32u)) & 1u) != 0u;
}
// The tag a particle leaves on a pixel: its index plus one over the material's 6 bits. The index is under 2^26 (67 million
// particles; the largest world, ultra at density 3, holds a few million), so the word never reaches bit 32.
fn tagged(k: u32, m: u32) -> u32 { return ((k + 1u) << 6u) | min(m, 63u); }
fn slot(m: u32) -> u32 { return min(m, ctl.nmat - 1u); }
fn grains() -> u32 { return 1u + ctl.nmat * (1u + ctl.nramp); }
// A grain colour darkened by its scorch level (0 to 15, the material word's bits 24-27): soot, not paint, so the hue
// stays and 15 is near black.
fn scorched(c: u32, level: u32) -> u32 {
    if (level == 0u) { return c; }
    let k = 1.0 - 0.062 * f32(level);
    let r = u32(f32(c & 255u) * k);
    let g = u32(f32((c >> 8u) & 255u) * k);
    let b = u32(f32((c >> 16u) & 255u) * k);
    return (c & 0xff000000u) | r | (g << 8u) | (b << 16u);
}
// A grain colour darkened by the water in its pores (pixel-game-4#160, pore.wgsl): theta its units over a pixel's
// (the low 24 bits of `State.w` under any fluid byte, pixel-game-4#193 M1: every pore liquid darkens alike until M2's
// stain). Reflectance falls by about half when the pores fill (Lekner
// and Dorf 1988); most of it within the first few percent of water, exponential in theta (the form of Lobell and
// Asner 2002, check), WET_THETA a game choice. jp_render `wet` is the CPU's twin; its test reads these constants.
const WET_DARK: f32 = 0.5;
const WET_THETA: f32 = 0.05;
// A pore slot's stain (pixel-game-4#193 M2, pore.rs `stains`): the liquid's tint in the low bytes, its strength in
// 255ths in the top byte, 0 for none; STAINS words, slot bytes 0 to 8, after the slopes. The weight follows the
// darkening's curve in theta, rounded down to 1/STAIN_STEPS (a game choice), so water and diesel, strength 0, draw
// exactly as before. jp_render `stained` is the CPU's twin.
const STAINS: u32 = 9u;
const STAIN_STEPS: f32 = 32.0;
fn stain_of(s: u32) -> u32 { return look[grains() + ctl.nmat * 256u + npix() + ctl.nmat + min(s, STAINS - 1u)]; }
fn wetted(c: u32, w: u32) -> u32 {
    if ((w & 0xff000000u) == 0u) { return c; }
    let k = 1.0 - WET_DARK * (1.0 - exp(-f32(w & 0x00ffffffu) / 8388608.0 / WET_THETA));
    let t = stain_of(w >> 24u);
    let weight = floor(f32(t >> 24u) / 255.0 * (1.0 - exp(-f32(w & 0x00ffffffu) / 8388608.0 / WET_THETA)) * STAIN_STEPS) / STAIN_STEPS;
    if (weight > 0.0) {
        let r = u32((f32(c & 255u) * (1.0 - weight) + f32(t & 255u) * weight) * k);
        let g = u32((f32((c >> 8u) & 255u) * (1.0 - weight) + f32((t >> 8u) & 255u) * weight) * k);
        let b = u32((f32((c >> 16u) & 255u) * (1.0 - weight) + f32((t >> 16u) & 255u) * weight) * k);
        return (c & 0xff000000u) | r | (g << 8u) | (b << 16u);
    }
    let r = u32(f32(c & 255u) * k);
    let g = u32(f32((c >> 8u) & 255u) * k);
    let b = u32(f32((c >> 16u) & 255u) * k);
    return (c & 0xff000000u) | r | (g << 8u) | (b << 16u);
}
fn terrain(c: u32) -> u32 { return look[grains() + ctl.nmat * 256u + c]; }

fn npix() -> u32 { return ctl.vw * ctl.vh; }

// With flats (ADR 0050), whether row y is in the air between two flats, which the screen never shows.
fn gap(y: u32) -> bool {
    if (ctl.nflat <= 1u) { return false; }
    let f = floor(f32(y) / ctl.fstride);
    return f32(y) - f * ctl.fstride >= ctl.fh;
}

// With flats (ADR 0050), whether the picture can skip pixel c because the screen never shows it: a row between flats
// or above one, a back pixel drawn wholly off the frame, or one wholly under the front flat's solid top, with a pixel
// to spare each way. The top is last frame's, so a back pixel uncovered faster than that shows its last colour for a
// frame. The front is never hidden, and nothing changes in the matter. In the 3D look the march reads every back
// flat's surface, under the front and past the frame's edges as well, so only the rows between flats are skipped.
fn hidden(c: u32) -> bool {
    let y = c / ctl.vw;
    if (gap(y)) { return true; }
    if (ctl.nflat <= 1u || ctl.full != 0u) { return false; }
    let f = u32(f32(y) / ctl.fstride);
    let ly = f32(y) - f32(f) * ctl.fstride;
    if (f == 0u) { return false; }
    if (f >= min(ctl.nflat, 5u)) { return true; }
    if (ctl.cam[0].w != 0.0) { return false; }
    let q = ctl.fl[f];
    let cx = 0.5 * f32(ctl.vw);
    let lx = f32(c % ctl.vw);
    let x0 = cx + q.y + (lx - cx) * q.x - 1.0;
    let x1 = cx + q.y + (lx + 1.0 - cx) * q.x + 1.0;
    let y0 = q.z + ly * q.x;
    let y1 = q.z + (ly + 1.0) * q.x + 1.0;
    if (x1 <= 0.0 || x0 >= f32(ctl.vw) || y1 <= 0.0 || y0 >= ctl.fh) { return true; }
    // The front draws at scale 1 from its own floor, so its rows are the screen's. A footprint wider than 8 columns is
    // never hidden.
    let a = u32(max(x0, 0.0));
    let b = min(u32(x1), ctl.vw - 1u);
    if (b >= a + 8u) { return false; }
    for (var i = 0u; i < 8u; i++) {
        let x = a + i;
        if (x > b) { break; }
        if (f32(atomicLoad(&flags[npix() + x])) < y1) { return false; }
    }
    return true;
}

// A particle in view pixels, as the CPU computes it from its snapshot; water asleep raised by its lap (settle.wgsl).
fn at(p: Part) -> vec2<f32> {
    return vec2<f32>(p.x.x / P.s - f32(ctl.vx0), p.x.y / P.s - f32(ctl.vy0) + lap(p));
}

@compute @workgroup_size(256)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= npix()) { return; }
    atomicStore(&dens[c], 0u);
    atomicStore(&dens[edge_at() + c], 0u);
    if (ctl.hdr != 0u) { atomicStore(&dens[emit_at() + c], 0u); }
    atomicStore(&flags[c], 0u);
    atomicStore(&tag[c], 0u);
    atomicStore(&tag[npix() + c], 0u);
    atomicStore(&tag[2u * npix() + c], 0u);
}

@compute @workgroup_size(256)
fn splat(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let p = parts[k];
    if (grain(mat(p))) {
        // A grain is a pixel wherever terrain does not cover it, the last in the pixel drawn; tagged here so `seal`
        // sees the beds beside the liquid.
        let f = floor(at(p));
        if (f.x < 0.0 || f.y < 0.0 || f.x >= f32(ctl.vw) || f.y >= f32(ctl.vh)) { return; }
        let c = u32(f.y) * ctl.vw + u32(f.x);
        if (terrain(c) == 0u) { atomicMax(&tag[2u * npix() + c], k + 1u); }
        return;
    }
    let g = at(p) - 0.5;
    let b = floor(g);
    let f = g - b;
    for (var dy = 0; dy < 2; dy++) {
        for (var dx = 0; dx < 2; dx++) {
            let i = i32(b.x) + dx; let j = i32(b.y) + dy;
            if (i < 0 || j < 0 || i >= i32(ctl.vw) || j >= i32(ctl.vh)) { continue; }
            let w = select(1.0 - f.x, f.x, dx == 1) * select(1.0 - f.y, f.y, dy == 1);
            let c = u32(j) * ctl.vw + u32(i);
            let weight = u32(w * FX + 0.5);
            if (weight == 0u) { continue; }
            atomicAdd(&dens[c], weight);
            atomicMax(&tag[c], tagged(k, mat(p)));
        }
    }
}

// The 3 by 3 box sum over nine, against the threshold: DENSE, which `seal` makes the liquid's body.
@compute @workgroup_size(256)
fn boxsum(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= npix()) { return; }
    if (hidden(c)) { atomicOr(&flags[c], HIDDEN); return; }
    let x = i32(c % ctl.vw); let y = i32(c / ctl.vw);
    var s = 0u;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let a = x + dx; let b = y + dy;
            if (a < 0 || b < 0 || a >= i32(ctl.vw) || b >= i32(ctl.vh)) { continue; }
            s += atomicLoad(&dens[u32(b) * ctl.vw + u32(a)]);
        }
    }
    if (f32(s) >= ctl.thr * 9.0 * FX) { atomicOr(&flags[c], DENSE); }
    atomicStore(&dens[edge_at() + c], u32(min(f32(s) / (9.0 * FX), EDGE_MAX) * EDGE_ONE));
}

// The draw's edge field (pixel-game-4#157, draw.wgsl `contours`), a word a pixel past what `column` and the glow
// reuse the density buffer for: the box sum's density in particles a pixel, EDGE_ONE to one, in bits 0 to 15, and
// EDGE_LIQUID where `drops` left the pixel drawn as the liquid's body.
fn edge_at() -> u32 { return max(npix(), 7u * nseg() * ctl.vw); }
const EDGE_ONE: f32 = 4096.0;
const EDGE_MAX: f32 = 15.99;
const EDGE_LIQUID: u32 = 0x10000u;

// Enclosed, as `seal` and `filled` judge it (pixel-game-4#46): looking left, right, down and up from a pixel, each
// way meets matter within a few pixels. A pinhole, a crack or a dash between grains is enclosed; a pixel over a heap
// or beside a lone jet is not, so outlines do not grow. What each way met first, as bits: WALL for terrain, GRAIN for
// a grain's tag, WET for the liquid (`wet` the bit it reads), 0 for nothing within `r` or the view's edge.
const WALL: u32 = 1u;
const GRAIN: u32 = 2u;
const WET: u32 = 4u;
// How far each way looks: voids up to 7 pixels across close. Further (10, 16 tried) plugged a torn stream with
// rectangles of liquid; the big tears in a falling stream are the sim's (the rows separate), not the picture's.
const REACH_LIQUID: i32 = 4;
const REACH_GRAIN: i32 = 7;
fn meets(x: i32, y: i32, dx: i32, dy: i32, r: i32, wet: u32) -> u32 {
    for (var i = 1; i <= 8; i++) {
        if (i > r) { break; }
        let a = x + dx * i; let b = y + dy * i;
        if (a < 0 || b < 0 || a >= i32(ctl.vw) || b >= i32(ctl.vh)) { return 0u; }
        let d = u32(b) * ctl.vw + u32(a);
        let k = u32(i) << 8u;
        if (terrain(d) != 0u) { return WALL | k; }
        if ((atomicLoad(&flags[d]) & wet) != 0u) { return WET | k; }
        let g = atomicLoad(&tag[2u * npix() + d]);
        if (g != 0u) {
            // A grain in flight closes nothing: a stream poured through spray would otherwise fill with liquid.
            if (length(parts[min(g, P.np) - 1u].v) > FALL_M_S) { return 0u; }
            return GRAIN | k;
        }
    }
    return 0u;
}

// A seam: below and above both meet matter with at most SEAM pixels between, so a pixel-high gap along a sand bed's
// top under water, or between two rows of grains, closes however long it runs. `d` and `u` as `meets` returns them.
const SEAM: u32 = 3u;
fn seam(d: u32, u: u32) -> bool {
    return (d & 0xffu) != 0u && (u & 0xffu) != 0u && (d >> 8u) + (u >> 8u) <= SEAM + 1u;
}

// The liquid's body: every DENSE pixel, and one enclosed with the liquid among what it meets, so a pinhole in a sheet,
// a tear across a falling stream or the pixel between a pool and the sand under it is liquid, not background. It reads
// only boxsum's bits, the grains' tags and the terrain, so the order the pixels run in does not matter.
@compute @workgroup_size(256)
fn seal(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= npix()) { return; }
    let fl = atomicLoad(&flags[c]);
    if ((fl & HIDDEN) != 0u) { return; }
    if ((fl & DENSE) != 0u) { atomicOr(&flags[c], LIQUID); return; }
    if (terrain(c) != 0u || atomicLoad(&tag[2u * npix() + c]) != 0u) { return; }
    let x = i32(c % ctl.vw); let y = i32(c / ctl.vw);
    // Below and above first: with nothing met on either, neither rule fills, and most of the air stops here.
    let d = meets(x, y, 0, -1, REACH_LIQUID, DENSE);
    if ((d & 0xffu) == 0u) { return; }
    let u = meets(x, y, 0, 1, REACH_LIQUID, DENSE);
    if ((u & 0xffu) == 0u) { return; }
    // A body overhanging the surface can give immersion a false bank
    // one row above the waterline. Preserve the seal under fixed ceilings.
    if (cfg.c != 0u && (u & WALL) != 0u && (d & WET) != 0u && body_at(c + (u >> 8u) * ctl.vw)) { return; }
    if (seam(d, u) && ((d | u) & WET) != 0u) { atomicOr(&flags[c], LIQUID); return; }
    let l = meets(x, y, -1, 0, REACH_LIQUID, DENSE);
    let r = meets(x, y, 1, 0, REACH_LIQUID, DENSE);
    let all = (l & 0xffu) != 0u && (r & 0xffu) != 0u;
    if (all && ((l | r | d | u) & WET) != 0u) { atomicOr(&flags[c], LIQUID); }
}

// Search the nearest rings. A DENSE neighbour found by seal may be one more pixel from the 3x3 box's splat.
const SPLAT_REACH: i32 = REACH_LIQUID + 1;
fn splat_near(x: i32, y: i32) -> u32 {
    for (var r = 1; r <= SPLAT_REACH; r++) {
        for (var dy = -SPLAT_REACH; dy <= SPLAT_REACH; dy++) {
            if (dy < -r) { continue; }
            if (dy > r) { break; }
            // Visit the horizontal edges across, and only their two ends on the in-between rows.
            let stride = select(2 * r, 1, abs(dy) == r);
            for (var n = 0; n <= 2 * SPLAT_REACH; n++) {
                let dx = n * stride - r;
                if (dx > r) { break; }
                let a = x + dx; let b = y + dy;
                if (a < 0 || b < 0 || a >= i32(ctl.vw) || b >= i32(ctl.vh)) { continue; }
                let k = atomicLoad(&tag[u32(b) * ctl.vw + u32(a)]);
                if (k != 0u) { return k & 63u; }
            }
        }
    }
    return 0u;
}

// Each column from the top: depth counts liquid pixels from the surface and carries across a gap, and the material is
// the last splat's, carried down to pixels no particle reached; nothing is drawn above the column's first. A body's
// pixel (tags below 0xff, look.rs) counts as depth, so water under a floating body shades as deep as it lies; fixed ground
// restarts it, as the CPU renderer does. The terrain goes over the top. A hidden pixel keeps its colour; through the
// front flat the column notes its solid top, the row below which it drew no background, for `hidden` next frame.
//
// A walk down a whole column is a chain of 672 dependent steps on 1225 threads, too few to hide its latency (0.14 ms,
// over half the view). So the column is cut into segments of SEG rows walked in parallel: `column_sum` walks each
// segment twice, once coming in with no material and once with one (only whether there is one changes the depth), and
// keeps what it does to the depth and the material; `column_join` runs down each column's segments with those, giving
// each segment the state it starts in; `column` walks each segment again from that state and draws. Same pixels, same
// result. The box sum's density buffer, done with by then, holds the segments' words (`sum_at`, `in_at`).
const SEG: u32 = 32u;
// A segment's material when it came in with one and set none of its own.
const INHERIT: u32 = 0xffffu;
fn nseg() -> u32 { return (ctl.vh + SEG - 1u) / SEG; }
// In `dens`: per segment and column, four words of `column_sum` (depth then material, coming in without a material
// and then with one), then two of `column_join` (the depth and material it starts with), then one of `column_sum`'s:
// the segment's highest liquid row plus one, 0 for none.
fn sum_at(s: u32, x: u32) -> u32 { return 4u * (s * ctl.vw + x); }
fn in_at(s: u32, x: u32) -> u32 { return 4u * nseg() * ctl.vw + 2u * (s * ctl.vw + x); }
fn top_at(s: u32, x: u32) -> u32 { return 6u * nseg() * ctl.vw + s * ctl.vw + x; }
// A trough in the liquid's surface no wider than twice TROUGH_REACH (the reach that closes a grain bed's void) is
// lit as the lower of its two rims: daylight comes down through the whole surface round it, so the depth below a
// narrow dip starts at the rims' level, not the dip's floor. Without it the cavity a falling stream opens in a pool
// (5 to 12 px deep in sandflecks) drew a shaft of shallow water down to the bed, a stream's width, which read as the
// sand turning to water (pixel-game-4#216); the ripples' one-pixel bumps drew faint vertical stripes the same way. At
// most TROUGH_MAX deeper, so the pool between two jets falling a few pixels apart (both rims high) is shaded no
// deeper than that.
const TROUGH_REACH: u32 = 7u;
const TROUGH_MAX: u32 = 14u;
fn surface(x: u32) -> u32 {
    for (var s = 0u; s < 2048u; s++) {
        if (s >= nseg()) { break; }
        let v = atomicLoad(&dens[top_at(s, x)]);
        if (v != 0u) { return v; }
    }
    return 0u;
}
// The depth column x's walk starts with: how far its surface lies under the lower of the highest surfaces within
// TROUGH_REACH either side, at most TROUGH_MAX; 0 if either side has no liquid.
fn trough(x: u32) -> u32 {
    let own = surface(x);
    if (own == 0u) { return 0u; }
    var l = 0u; var r = 0u;
    for (var d = 1u; d <= TROUGH_REACH; d++) {
        if (x >= d) { l = max(l, surface(x - d)); }
        if (x + d < ctl.vw) { r = max(r, surface(x + d)); }
    }
    let rim = min(l, r);
    return select(0u, min(rim - own, TROUGH_MAX), rim > own);
}
// Bit 31 of a depth word: the segment restarted the depth, so the rest is the depth it leaves, not an addition.
const RESTART: u32 = 0x80000000u;

// Segment s of column x from depth d0 and material m0: (RESTART if it restarted, the depth it leaves, the material it
// leaves). With `draw`, writes the pixels as well.
fn col_walk(x: u32, s: u32, d0: u32, m0: u32, draw: bool) -> vec3<u32> {
    let bg = look[0];
    let clear = ctl.clear != 0u && ctl.nflat <= 1u;
    var depth = d0;
    var mat = m0;
    var restart = 0u;
    var top = select(0.0, ctl.fh, ctl.nflat > 1u);
    let y0 = i32(ctl.vh) - 1 - i32(s * SEG);
    for (var i = 0; i < i32(SEG); i++) {
        let y = y0 - i;
        if (y < 0) { break; }
        let c = u32(y) * ctl.vw + x;
        let fl = atomicLoad(&flags[c]);
        let k = atomicLoad(&tag[c]);
        if ((fl & HIDDEN) != 0u) {
            // Left as it was, the material still carried down; a row between flats starts the next flat afresh.
            if (k != 0u) { mat = k & 63u; }
            if (gap(u32(y))) { mat = 0u; }
            depth = 0u;
            restart = RESTART;
            continue;
        }
        var col = bg;
        let t = terrain(c);
        if (t != 0u && (t >> 24u) < 0xffu) {
            // An exposed body above the waterline contributes no optical path.
            if (cfg.c == 0u || mat != 0u) { depth += 1u; }
        } else if ((fl & LIQUID) == 0u) {
            // Air or gas in the liquid is a gap that depth carries across: the column under an underwater bubble is deep
            // water, not a fresh surface (pixel-game-4#188). Only fixed ground restarts it. A column with no liquid
            // above holds depth 0, so open air to the sky needs no rule of its own. A grain under the liquid's material
            // adds a pixel, one optical depth for every pixel of matter (jp_render light.rs): uncounted, the water
            // under a stream of sand falling through a pool drew a stream's width paler (pixel-game-4#216).
            if (t != 0u) {
                depth = 0u;
                restart = RESTART;
            } else if (mat != 0u && atomicLoad(&tag[2u * npix() + c]) != 0u) {
                depth += 1u;
            }
        } else {
            if (k != 0u) { mat = k & 63u; }
            // The top of a body no particle splatted on (a pixel `seal` closed, or the box sum's rim): the material of
            // the nearest splat, rather than the background (pixel-game-4#49).
            if (mat == 0u) { mat = splat_near(i32(x), y); }
            if (mat != 0u) {
                if (draw) {
                    let fall = select(0u, FALLING, k != 0u && parts[min((k >> 6u) - 1u, P.np - 1u)].v.y < -FALL_M_S);
                    col = look[1u + ctl.nmat + slot(mat) * ctl.nramp + min(depth, ctl.nramp - 1u)];
                    let path = select(0u, min(depth, 2047u) << PATH_AT, cfg.c != 0u);
                    atomicOr(&flags[c], (mat << LMAT_AT) | fall | path);
                }
                depth += 1u;
            }
        }
        if (draw) {
            // The downstream light and air passes still see a solid body. The final pass applies translucency.
            let solid = select(t, (t & 0xffffffu) | 0xfe000000u, (t >> 24u) < 0xfeu);
            var out = select(col, solid, t != 0u);
            // A page with its own backdrop (`clear`, the plain view only) gets the air as clear, premultiplied: zero.
            if (clear && t == 0u && col == bg) { out = 0u; }
            img[c] = out;
            if ((out & 0xffffffu) == (bg & 0xffffffu) && f32(y) < top) { top = f32(y); }
        }
    }
    if (draw && ctl.nflat > 1u) { atomicMin(&flags[npix() + x], u32(top)); }
    return vec3<u32>(restart, depth, mat);
}

@compute @workgroup_size(256)
fn column_sum(@builtin(global_invocation_id) id: vec3<u32>) {
    let t = idx(id);
    let x = t % ctl.vw; let s = t / ctl.vw;
    if (s >= nseg()) { return; }
    let a = col_walk(x, s, 0u, 0u, false);
    let b = col_walk(x, s, 0u, INHERIT, false);
    let at = sum_at(s, x);
    atomicStore(&dens[at], a.x | a.y);
    atomicStore(&dens[at + 1u], a.z);
    atomicStore(&dens[at + 2u], b.x | b.y);
    atomicStore(&dens[at + 3u], b.z);
    var top = 0u;
    let y0 = i32(ctl.vh) - 1 - i32(s * SEG);
    for (var i = 0; i < i32(SEG); i++) {
        let y = y0 - i;
        if (y < 0) { break; }
        let c = u32(y) * ctl.vw + x;
        if ((atomicLoad(&flags[c]) & LIQUID) == 0u) { continue; }
        // Spray far above the pool must not become the rim of a trough.
        if (cfg.c != 0u && y >= i32(4u*cfg.b) &&
             ((atomicLoad(&flags[c - 2u*cfg.b*ctl.vw]) & atomicLoad(&flags[c - 4u*cfg.b*ctl.vw]) & LIQUID) == 0u)) { continue; }
        top = u32(y) + 1u; break;
    }
    atomicStore(&dens[top_at(s, x)], top);
}

@compute @workgroup_size(64)
fn column_join(@builtin(global_invocation_id) id: vec3<u32>) {
    let x = idx(id);
    if (x >= ctl.vw) { return; }
    if (ctl.nflat > 1u) { atomicStore(&flags[npix() + x], u32(ctl.fh)); }
    var d = trough(x);
    var m = 0u;
    // A view is at most 65536 rows (look.rs), so 2048 segments.
    for (var s = 0u; s < 2048u; s++) {
        if (s >= nseg()) { break; }
        atomicStore(&dens[in_at(s, x)], d);
        atomicStore(&dens[in_at(s, x) + 1u], m);
        let at = sum_at(s, x) + select(2u, 0u, m == 0u);
        let dw = atomicLoad(&dens[at]);
        let mw = atomicLoad(&dens[at + 1u]);
        d = select(d + dw, dw & ~RESTART, (dw & RESTART) != 0u);
        m = select(mw, m, mw == INHERIT);
    }
}

@compute @workgroup_size(256)
fn column(@builtin(global_invocation_id) id: vec3<u32>) {
    let t = idx(id);
    let x = t % ctl.vw; let s = t / ctl.vw;
    if (s >= nseg()) { return; }
    _ = col_walk(x, s, atomicLoad(&dens[in_at(s, x)]), atomicLoad(&dens[in_at(s, x) + 1u]), true);
}

// A liquid particle in a pixel outside the surface is a drop, unless terrain covers it; the last in the pixel is drawn.
// Grains were tagged in `splat`.
@compute @workgroup_size(256)
fn spray(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let p = parts[k];
    let f = floor(at(p));
    if (f.x < 0.0 || f.y < 0.0 || f.x >= f32(ctl.vw) || f.y >= f32(ctl.vh)) { return; }
    let c = u32(f.y) * ctl.vw + u32(f.x);
    if (terrain(c) != 0u || grain(mat(p))) { return; }
    if ((atomicLoad(&flags[c]) & LIQUID) != 0u) { return; }
    atomicMax(&tag[npix() + c], tagged(k, mat(p)));
}

// One way from (x, y) as `filled` walks it: (what it met first as `meets` codes it, the grain's tag, the liquid's
// pixel or 0). The liquid is the body as `seal` left it, so a pixel beside a sealed pinhole sees the liquid.
fn fill_way(x: i32, y: i32, dx: i32, dy: i32) -> vec2<u32> {
    for (var k = 1; k <= REACH_GRAIN; k++) {
        let a = x + dx * k; let b = y + dy * k;
        if (a < 0 || b < 0 || a >= i32(ctl.vw) || b >= i32(ctl.vh)) { break; }
        let d = u32(b) * ctl.vw + u32(a);
        if (terrain(d) != 0u) { return vec2<u32>(WALL | (u32(k) << 8u), 0u); }
        let g = atomicLoad(&tag[2u * npix() + d]);
        if (g != 0u) { return vec2<u32>(GRAIN | (u32(k) << 8u), g); }
        if ((atomicLoad(&flags[d]) & LIQUID) != 0u) { return vec2<u32>(WET | (u32(k) << 8u), d); }
    }
    return vec2<u32>(0u, 0u);
}

// Liquid among wet grains (pixel-game-4#216). Sand poured into a pool settles with free water between its grains, a
// pixel or a few across, and keeps it: where grains are most of a cell's mass the liquid moves with them and only
// drains down at Darcy's speed (g2p.wgsl `slip`), so a pile under water holds about one water particle to four grains
// (`sandflecks`). That is water in the bed's pores, a loose packing, which at 1.5 cm a pixel no eye sees as water.
// A pixel of the liquid's body with no grain on it, where every way meets terrain or a grain at rest within
// REACH_GRAIN pixels, past the liquid and empty pixels (the reach that closes a grain bed's empty void: a pore of
// water is the same gap filled), at least one way a grain, is drawn as the nearest grain met (ties below, left, right, up) when that grain holds a
// liquid: wet sand. A pool over a bed, a pond in a hollow and the water round a falling stream meet nothing one way,
// and a free drop in dry sand stays water. Grain index plus one, or 0. jp_render `contiguous::pore` is the twin.
fn pore_way(x: i32, y: i32, dx: i32, dy: i32) -> vec2<u32> {
    for (var i = 1; i <= REACH_GRAIN; i++) {
        let a = x + dx * i; let b = y + dy * i;
        if (a < 0 || b < 0 || a >= i32(ctl.vw) || b >= i32(ctl.vh)) { return vec2<u32>(0u, 0u); }
        let d = u32(b) * ctl.vw + u32(a);
        if (terrain(d) != 0u) { return vec2<u32>(WALL | (u32(i) << 8u), 0u); }
        let g = atomicLoad(&tag[2u * npix() + d]);
        if (g != 0u) {
            if (length(parts[min(g, P.np) - 1u].v) > FALL_M_S) { return vec2<u32>(0u, 0u); }
            return vec2<u32>(GRAIN | (u32(i) << 8u), g);
        }
    }
    return vec2<u32>(0u, 0u);
}
fn pore(c: u32) -> u32 {
    if ((atomicLoad(&flags[c]) & LIQUID) == 0u || terrain(c) != 0u || atomicLoad(&tag[2u * npix() + c]) != 0u) { return 0u; }
    let x = i32(c % ctl.vw); let y = i32(c / ctl.vw);
    // Below and above first: a pool's pixel stops at the second.
    let dn = pore_way(x, y, 0, -1);
    if (dn.x == 0u) { return 0u; }
    let up = pore_way(x, y, 0, 1);
    if (up.x == 0u) { return 0u; }
    let lf = pore_way(x, y, -1, 0);
    if (lf.x == 0u) { return 0u; }
    let rt = pore_way(x, y, 1, 0);
    if (rt.x == 0u) { return 0u; }
    let hits = array<vec2<u32>, 4>(dn, lf, rt, up);
    var best = 0u; var near = 99u;
    for (var i = 0u; i < 4u; i++) {
        if ((hits[i].x & 0xffu) == GRAIN && (hits[i].x >> 8u) < near) { near = hits[i].x >> 8u; best = hits[i].y; }
    }
    if (best == 0u) { return 0u; }
    let w = state[min(best, P.np) - 1u].w;
    return select(0u, best, (w & 0xff000000u) != 0u && (w & 0x00ffffffu) != 0u);
}

// Grains rest about one to a pixel, so a pixel-per-grain bed leaves a quarter to a third of its pixels empty and the
// background shows through (pixel-game-4#46). An empty pixel that is not the liquid's body and is enclosed (`meets`:
// every way meets a grain, the liquid or terrain) or in a seam (below and above) takes the look of the nearest grain or
// liquid pixel it met, ties to the liquid, then below, left, right, up (ADR 0073, amended for pixel-game-4#49). The
// liquid counts as matter, so a pore beside a sealed pinhole in a wet bed is not left black, and a pixel under a pool
// or between a stream and its pool takes the liquid rather than lifting the bed. Not at a bed's edge, where a way meets
// nothing. Between a moving grain (> FALL_M_S) and one at rest only when enclosed, never by a seam alone, so a splash
// over a heap does not grow it; such a pixel, and one met by moving grains only, is in flight (FLY), so the 3D look
// never takes it for ground. Reads only the tags, the terrain and `seal`'s bits.
// (GRAIN, the grain index plus one with FLY), (WET, the liquid pixel whose colour it takes) or (0, 0).
fn filled(c: u32) -> vec2<u32> {
    let own = atomicLoad(&tag[2u * npix() + c]);
    if (own != 0u) { return vec2<u32>(GRAIN, own); }
    if (terrain(c) != 0u) { return vec2<u32>(0u, 0u); }
    if ((atomicLoad(&flags[c]) & LIQUID) != 0u) {
        let g = pore(c);
        return select(vec2<u32>(0u, 0u), vec2<u32>(GRAIN, g), g != 0u);
    }
    let x = i32(c % ctl.vw); let y = i32(c / ctl.vw);
    // Below and above first: with nothing met on either way, neither rule draws, and most of the air stops here.
    let dn = fill_way(x, y, 0, -1);
    if (dn.x == 0u) { return vec2<u32>(0u, 0u); }
    let up = fill_way(x, y, 0, 1);
    if (up.x == 0u) { return vec2<u32>(0u, 0u); }
    let lf = fill_way(x, y, -1, 0);
    let rt = fill_way(x, y, 1, 0);
    let all = lf.x != 0u && rt.x != 0u;
    if (!all && !seam(dn.x, up.x)) { return vec2<u32>(0u, 0u); }
    let hits = array<vec2<u32>, 4>(dn, lf, rt, up);
    var best = vec2<u32>(0u, 0u); var near = 99u; var moving = 0u;
    for (var i = 0u; i < 4u; i++) {
        let h = hits[i];
        let kind = h.x & 0xffu;
        if (kind == 0u || kind == WALL || (!all && i != 0u && i != 3u)) { continue; }
        let k = h.x >> 8u;
        if (kind == GRAIN) { moving |= select(1u, 2u, length(parts[min(h.y, P.np) - 1u].v) > FALL_M_S); }
        if (k < near || (k == near && kind == WET && best.x != WET)) { near = k; best = vec2<u32>(kind, h.y); }
    }
    if (moving == 3u && !all) { return vec2<u32>(0u, 0u); }
    if (best.x == GRAIN && (moving & 2u) != 0u) { best.y |= FLY; }
    // The liquid met is in a bed's pores: the empty pixel takes the grain that pixel is drawn as.
    if (best.x == WET) {
        let overhang = (up.x & WALL) != 0u && best.y / ctl.vw < u32(y) && body_at(c + (up.x >> 8u) * ctl.vw);
        let flank = ((lf.x & WALL) != 0u && body_at(c - (lf.x >> 8u))) || ((rt.x & WALL) != 0u && body_at(c + (rt.x >> 8u)));
        if (cfg.c != 0u && (overhang || (near > 2u * cfg.b && flank))) {
            return vec2<u32>(0u);
        }
        let g = pore(best.y);
        if (g != 0u) { best = vec2<u32>(GRAIN, g); }
    }
    return best;
}
const FLY: u32 = 0x80000000u;

@compute @workgroup_size(256)
fn drops(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= npix() || (atomicLoad(&flags[c]) & HIDDEN) != 0u) { return; }
    let t = atomicLoad(&tag[npix() + c]);
    if (t != 0u) {
        img[c] = look[1u + slot(t & 63u)];
        atomicOr(&flags[c], SPRAY);
    }
    // Grains after drops. Read the same optical path for a filled pore.
    let fd = filled(c);
    if (cfg.c != 0u && t == 0u && fd.x != GRAIN) {
        let q = select(c, fd.y, fd.x == WET);
        let fl = atomicLoad(&flags[q]);
        let m = (fl >> LMAT_AT) & 63u;
        if (m != 0u) { img[c] = pool_colour(q, fl, m); }
    } else if (fd.x == WET) { img[c] = img[fd.y]; }
    let gf = select(0u, fd.y, fd.x == GRAIN);
    let g = gf & ~FLY;
    if (g != 0u) {
        let q = parts[min(g, P.np) - 1u];
        let m = q.m;
        let lit = scorched(look[grains() + slot(m & 0xffffu) * 256u + ((m >> 16u) & 255u)], (m >> 24u) & 15u);
        img[c] = wetted(lit, state[min(g, P.np) - 1u].w);
        atomicAnd(&flags[c], ~SPRAY);
        let fall = (gf & FLY) != 0u || q.v.y < -FALL_M_S;
        atomicOr(&flags[c], ((min(m & 0xffffu, 62u) + 1u) << GRAIN_AT) | select(0u, FALLING, fall));
    }
    let bg = look[0] & 0xffffffu;
    if (t == 0u && g == 0u && fd.x == 0u && (atomicLoad(&flags[c]) & LIQUID) != 0u && terrain(c) == 0u && img[c] != 0u && (img[c] & 0xffffffu) != bg) {
        atomicOr(&dens[edge_at() + c], EDGE_LIQUID);
    }
}

// Within the radius, velocity moves toward the pointer's by bk times a smooth falloff: a hand in the water.
@compute @workgroup_size(256)
fn brush(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np || ctl.bk <= 0.0) { return; }
    let d = length(parts[k].x - vec2<f32>(ctl.bx, ctl.by)) / ctl.br;
    if (d >= 1.0) { return; }
    let w = ctl.bk * (1.0 - d * d) * (1.0 - d * d);
    parts[k].v = mix(parts[k].v, vec2<f32>(ctl.bvx, ctl.bvy), w);
}

// The particle drawn on pixel c, as the tags hold it: a grain, a drop, or the liquid under the surface; else none.
fn drawn(c: u32) -> u32 {
    let fd = filled(c);
    if (fd.x == GRAIN) { return fd.y & ~FLY; }
    if (fd.x == WET) { return atomicLoad(&tag[fd.y]) >> 6u; }
    let d = atomicLoad(&tag[npix() + c]);
    if (d != 0u) { return d >> 6u; }
    if ((atomicLoad(&flags[c]) & LIQUID) == 0u) { return 0u; }
    return atomicLoad(&tag[c]) >> 6u;
}
