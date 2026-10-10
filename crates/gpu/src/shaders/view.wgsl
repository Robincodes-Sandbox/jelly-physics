// The live view's compute side: the picture by the CPU renderer's rules (`jp_render::render`) over a rectangle of
// world pixels, and the brush that drags particles toward the pointer's velocity. `draw.wgsl` scales the picture to
// the screen.
struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32>, m: u32, d: f32 }
// The control block, `Ctl`, is ctl.wgsl, put before this file.
@group(0) @binding(2) var<storage, read_write> parts: array<Part>;
@group(0) @binding(3) var<storage, read_write> dens: array<atomic<u32>>;
// Per pixel: LIQUID when the smoothed density passes the threshold. After them, a word per column: the front flat's
// solid top as `column` last drew it (`hidden`).
@group(0) @binding(4) var<storage, read_write> flags: array<atomic<u32>>;
@group(0) @binding(5) var<storage, read_write> img: array<u32>;
// The background, a drop per material, a ramp by depth per material (nramp each), a grain colour per material and
// seed (256 each), then the terrain over the view, zero where there is none.
@group(0) @binding(6) var<storage, read_write> look: array<u32>;
@group(0) @binding(7) var<storage, read_write> ctl: Ctl;
// Per pixel, [the last liquid particle to splat on it | the last drop in it], as (index + 1) << 5 | material, then
// [the last grain in it] as index + 1: the CPU renderer goes through particles in order and the last one wins, which
// the highest index is.
@group(0) @binding(8) var<storage, read_write> tag: array<atomic<u32>>;
// The particles' enthalpy and heat.wgsl's materials, 16 words a row (`Mat`): for the temperature view.
struct State { h: f32, w: u32, s: u32, q: i32 }
@group(0) @binding(9) var<storage, read_write> state: array<State>;
@group(0) @binding(10) var<storage, read_write> heat: array<f32>;

const LIQUID: u32 = 2u;
// Set by `boxsum` on a pixel the screen does not show (`hidden`): the kernels after it leave the pixel as it was.
const HIDDEN: u32 = 4u;
// Set by `drops` on a pixel drawn as a drop: liquid to the 3D look's surfaces, not ground.
const SPRAY: u32 = 8u;
// Bits 8 to 13: a drawn grain's material plus one, for the 3D look's surfaces (`surface.wgsl`) to texture it in depth.
const GRAIN_AT: u32 = 8u;
// Bits 14 to 18: a liquid pixel's material, for the 3D look to tell a liquid that levels from one that stands.
const LMAT_AT: u32 = 14u;
// Set on a pixel whose drawn grain (`drops`) or last liquid particle to splat (`column`) falls faster than FALL_M_S:
// in flight, so not a heap's surface to the 3D look where its matter stands. The pour leaves the nozzle at 0.3 m/s or
// more and gathers speed; grains sliding down a heap's face move a few tenths of that, mostly across.
const FALLING: u32 = 0x80000u;
const FALL_M_S: f32 = 0.5;
// Set on a pixel whose drawn drop (`drops`) or last liquid particle to splat (`column`) moves faster than FLY_M_S, any
// way: in flight, to the 3D look's spray. A sea's top particles jostle slower at rest (bug 34, look:sea spray).
const FLYING: u32 = 0x100000u;
const FLY_M_S: f32 = 0.5;
fn flying(v: vec2<f32>) -> u32 { return select(0u, FLYING, dot(v, v) > FLY_M_S * FLY_M_S); }

// A particle's material and colour seed (taken.rs `word`).
fn mat(p: Part) -> u32 { return p.m & 0xffffu; }
fn grain(m: u32) -> bool { return m < 32u && ((ctl.gmask >> m) & 1u) != 0u; }
fn tagged(k: u32, m: u32) -> u32 { return ((k + 1u) << 5u) | min(m, 31u); }
fn slot(m: u32) -> u32 { return min(m, ctl.nmat - 1u); }
fn grains() -> u32 { return 1u + ctl.nmat * (1u + ctl.nramp); }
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

// A particle in view pixels, as the CPU computes it from its snapshot.
fn at(p: Part) -> vec2<f32> {
    return vec2<f32>(p.x.x / P.s - f32(ctl.vx0), p.x.y / P.s - f32(ctl.vy0));
}

@compute @workgroup_size(256)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= npix()) { return; }
    atomicStore(&dens[c], 0u);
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
    if (grain(mat(p))) { return; }
    let g = at(p) - 0.5;
    let b = floor(g);
    let f = g - b;
    for (var dy = 0; dy < 2; dy++) {
        for (var dx = 0; dx < 2; dx++) {
            let i = i32(b.x) + dx; let j = i32(b.y) + dy;
            if (i < 0 || j < 0 || i >= i32(ctl.vw) || j >= i32(ctl.vh)) { continue; }
            let w = select(1.0 - f.x, f.x, dx == 1) * select(1.0 - f.y, f.y, dy == 1);
            let c = u32(j) * ctl.vw + u32(i);
            atomicAdd(&dens[c], u32(w * FX + 0.5));
            atomicMax(&tag[c], tagged(k, mat(p)));
        }
    }
}

// The 3 by 3 box sum over nine, against the threshold.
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
    if (f32(s) >= ctl.thr * 9.0 * FX) { atomicOr(&flags[c], LIQUID); }
}

// Each column from the top: depth counts liquid pixels from the surface and restarts at a gap, and the material is
// the last splat's, carried down to pixels no particle reached; nothing is drawn above the column's first. A body's
// pixel (alpha 0xfe, look.rs) counts as depth, so water under a floating body shades as deep as it lies; fixed ground
// restarts it, as the CPU renderer does. The terrain goes over the top. A hidden pixel keeps its colour; through the
// front flat the column notes its solid top, the row below which it drew no background, for `hidden` next frame.
@compute @workgroup_size(256)
fn column(@builtin(global_invocation_id) id: vec3<u32>) {
    let x = idx(id);
    if (x >= ctl.vw) { return; }
    let bg = look[0];
    var depth = 0u;
    var mat = 0u;
    var top = select(0.0, ctl.fh, ctl.nflat > 1u);
    for (var y = i32(ctl.vh) - 1; y >= 0; y--) {
        let c = u32(y) * ctl.vw + x;
        let fl = atomicLoad(&flags[c]);
        if ((fl & HIDDEN) != 0u) {
            // Left as it was, the material still carried down; a row between flats starts the next flat afresh.
            let k = atomicLoad(&tag[c]);
            if (k != 0u) { mat = k & 31u; }
            if (gap(u32(y))) { mat = 0u; }
            depth = 0u;
            continue;
        }
        var col = bg;
        let t = terrain(c);
        if ((t >> 24u) == 0xfeu) {
            depth += 1u;
        } else if ((fl & LIQUID) == 0u) {
            depth = 0u;
        } else {
            let k = atomicLoad(&tag[c]);
            if (k != 0u) { mat = k & 31u; }
            var fall = 0u;
            if (k != 0u) {
                let v = parts[min((k >> 5u) - 1u, P.np - 1u)].v;
                fall = select(0u, FALLING, v.y < -FALL_M_S) | flying(v);
            }
            if (mat != 0u) {
                col = look[1u + ctl.nmat + slot(mat) * ctl.nramp + min(depth, ctl.nramp - 1u)];
                depth += 1u;
                atomicOr(&flags[c], (mat << LMAT_AT) | fall);
            }
        }
        img[c] = select(col, t, t != 0u);
        if ((img[c] & 0xffffffu) == (bg & 0xffffffu) && f32(y) < top) { top = f32(y); }
    }
    if (ctl.nflat > 1u) { atomicStore(&flags[npix() + x], u32(top)); }
}

// A liquid particle in a pixel outside the surface is a drop, unless terrain covers it; a grain is a pixel wherever
// terrain does not cover it. The last of each in the pixel is drawn.
@compute @workgroup_size(256)
fn spray(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let p = parts[k];
    let f = floor(at(p));
    if (f.x < 0.0 || f.y < 0.0 || f.x >= f32(ctl.vw) || f.y >= f32(ctl.vh)) { return; }
    let c = u32(f.y) * ctl.vw + u32(f.x);
    if (terrain(c) != 0u) { return; }
    if (grain(mat(p))) {
        atomicMax(&tag[2u * npix() + c], k + 1u);
        return;
    }
    if ((atomicLoad(&flags[c]) & LIQUID) != 0u) { return; }
    atomicMax(&tag[npix() + c], tagged(k, mat(p)));
}

@compute @workgroup_size(256)
fn drops(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= npix() || (atomicLoad(&flags[c]) & HIDDEN) != 0u) { return; }
    let t = atomicLoad(&tag[npix() + c]);
    if (t != 0u) {
        img[c] = look[1u + slot(t & 31u)];
        atomicOr(&flags[c], SPRAY | flying(parts[min((t >> 5u) - 1u, P.np - 1u)].v));
    }
    // Grains after drops, as the CPU draws them.
    let g = atomicLoad(&tag[2u * npix() + c]);
    if (g != 0u) {
        let q = parts[g - 1u];
        let m = q.m;
        img[c] = look[grains() + slot(m & 0xffffu) * 256u + ((m >> 16u) & 255u)];
        atomicAnd(&flags[c], ~SPRAY);
        atomicOr(&flags[c], ((min(m & 0xffffu, 62u) + 1u) << GRAIN_AT) | select(0u, FALLING, q.v.y < -FALL_M_S));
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

// The temperature view, from 20 C: cold blue, ambient grey, then yellow, orange, red and white hot at 1200 C. Hot
// steps are on the square root so a warm bath and lava both read.
fn thermal_colour(t: f32) -> vec3<f32> {
    if (t < 0.0) {
        let a = clamp(-t / 70.0, 0.0, 1.0);
        return mix(vec3<f32>(0.45, 0.47, 0.5), vec3<f32>(0.1, 0.25, 0.95), sqrt(a));
    }
    let a = sqrt(clamp(t / 1180.0, 0.0, 1.0));
    let stops = array<vec3<f32>, 5>(
        vec3<f32>(0.45, 0.47, 0.5), vec3<f32>(0.9, 0.8, 0.2), vec3<f32>(0.95, 0.45, 0.1), vec3<f32>(0.85, 0.1, 0.05),
        vec3<f32>(1.0, 0.95, 0.85));
    let x = a * 4.0;
    let i = min(u32(x), 3u);
    return mix(stops[i], stops[i + 1u], x - f32(i));
}

// The particle drawn on pixel c, as the tags hold it: a grain, a drop, or the liquid under the surface; else none.
fn drawn(c: u32) -> u32 {
    let g = atomicLoad(&tag[2u * npix() + c]);
    if (g != 0u) { return g; }
    let d = atomicLoad(&tag[npix() + c]);
    if (d != 0u) { return d >> 5u; }
    if ((atomicLoad(&flags[c]) & LIQUID) == 0u) { return 0u; }
    return atomicLoad(&tag[c]) >> 5u;
}

// In the temperature view, matter takes its temperature's colour over a fifth of its own; terrain stays as it is.
@compute @workgroup_size(256)
fn thermal(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= npix() || ctl.mode != 1u || terrain(c) != 0u) { return; }
    let k = drawn(c);
    if (k == 0u || k > P.np) { return; }
    let m = 24u * clamp(parts[k - 1u].m & 0xffffu, 1u, arrayLength(&heat) / 24u - 1u);
    // heat.wgsl's `temp`: c, then the melting point and the plateau's ends.
    let h = state[k - 1u].h;
    let t = heat[m + 5u] + (h - clamp(h, heat[m + 6u], heat[m + 7u])) / heat[m + 1u];
    let own = vec3<f32>(f32(img[c] & 255u), f32((img[c] >> 8u) & 255u), f32((img[c] >> 16u) & 255u)) / 255.0;
    let o = mix(own, thermal_colour(t), 0.8);
    let b = vec3<u32>(round(clamp(o, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0));
    img[c] = (img[c] & 0xff000000u) | b.x | (b.y << 8u) | (b.z << 16u);
}
