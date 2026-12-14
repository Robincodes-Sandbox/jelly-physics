// The sun (ADR 0076): light from the top right at 45 degrees, blocked by what it passes through, into the plain view
// after `column`, `spray` and `drops` have drawn it and before the overlay tints it. Each pixel's light is the sun's
// transmittance to it, exp(-tau), tau summed along its ray from where the ray enters the view; a little reaches into a
// body, so its lit side shades into it, and a solid casts a shadow down and to the left. Bounce light is the lit matter
// nearby, from blocks of BLOCK pixels; the ambient floor SKY keeps the inside of anything from going black; inside
// a liquid the sun's shimmer runs along the rays. Off (`ctl.light` 0) every kernel returns at once and the picture is
// the CPU renderer's.
@group(0) @binding(2) var<storage, read_write> img: array<u32>;
@group(0) @binding(3) var<storage, read_write> ctl: Ctl;
@group(0) @binding(4) var<storage, read_write> look: array<u32>;
@group(0) @binding(5) var<storage, read_write> flags: array<atomic<u32>>;
// Per ray and segment: tau and the liquid pixels it crosses (`sun_sum`), then what comes before it (`sun_join`).
@group(0) @binding(6) var<storage, read_write> segs: array<f32>;
// Per pixel: the transmittance, then the liquid pixels the light crossed to get there; then per block the bounce.
@group(0) @binding(7) var<storage, read_write> lit: array<f32>;
// The view's density buffer, for the emission past the picture's white (emit.wgsl, pixel-game-4#195).
@group(0) @binding(8) var<storage, read_write> dens: array<u32>;

const LIQUID: u32 = 2u;
const SPRAY: u32 = 8u;
const LMAT_AT: u32 = 14u;
// Optical depth a pixel: terrain and bodies, grains, a liquid, spray. Look choices, tuned from stills: light reaches
// about 8 pixels into a solid and 18 into soil before it is down to a third; 80 pixels of water take it to a third.
const K_SOLID: f32 = 0.13;
const K_GRAIN: f32 = 0.06;
const K_LIQUID: f32 = 0.014;
const K_SPRAY: f32 = 0.03;
// How far a pixel's sunlight (0 to 1) must move before it is redrawn.
const HOLD: f32 = 0.05;
// The view's own walls: terrain a ray meets on entering, up to this many pixels, does not shadow what is inside.
const WALL: u32 = 12u;
const SEG: u32 = 32u;
const BLOCK: u32 = 8u;
// The darkest anything gets, and how much of the nearby lit matter fills in the shadow.
const SKY = vec3<f32>(0.37, 0.42, 0.54);
const SUN = vec3<f32>(0.66, 0.59, 0.44);
const BOUNCE: f32 = 0.42;
// The lit edge facing the sun, and the shimmer's strength and the liquid depth it fades over.
const RIM: f32 = 0.18;
const SHIMMER: f32 = 0.55;
const SHIMMER_FADE: f32 = 28.0;

fn on() -> bool { return ctl.light != 0u && ctl.nflat <= 1u; }
fn npix() -> u32 { return ctl.vw * ctl.vh; }
fn terrain(c: u32) -> u32 { return look[1u + ctl.nmat * (1u + ctl.nramp) + ctl.nmat * 256u + c]; }
fn air(px: u32) -> bool { return (px >> 24u) == 0u || (px & 0xffffffu) == (look[0] & 0xffffffu); }
fn nray() -> u32 { return ctl.vw + ctl.vh - 1u; }
fn nseg() -> u32 { return (min(ctl.vw, ctl.vh) + SEG - 1u) / SEG; }

// Ray r's first pixel (on the top row, then down the right column) and its length.
fn ray(r: u32) -> vec3<u32> {
    if (r < ctl.vw) { return vec3<u32>(r, ctl.vh - 1u, min(r + 1u, ctl.vh)); }
    let y = ctl.vh - 1u - (r - ctl.vw + 1u);
    return vec3<u32>(ctl.vw - 1u, y, min(ctl.vw, y + 1u));
}

// Pixel c's optical depth and whether it is liquid; `lead` while the ray is still in the wall it entered through.
fn depth(c: u32, i: u32, lead: ptr<function, bool>) -> vec2<f32> {
    let px = img[c];
    let t = terrain(c);
    if (*lead && t != 0u && i < WALL) { return vec2<f32>(0.0); }
    *lead = false;
    if (air(px)) { return vec2<f32>(0.0); }
    if (t != 0u) { return vec2<f32>(K_SOLID, 0.0); }
    let fl = atomicLoad(&flags[c]);
    if ((fl & LIQUID) != 0u && ((fl >> LMAT_AT) & 63u) != 0u) { return vec2<f32>(K_LIQUID, 1.0); }
    if ((fl & SPRAY) != 0u) { return vec2<f32>(K_SPRAY, 0.0); }
    return vec2<f32>(K_GRAIN, 0.0);
}

// Segment s of ray r from (tau, liquid) `start`, writing each pixel's light with `draw`; what it adds.
fn walk(r: u32, s: u32, start: vec2<f32>, draw: bool) -> vec2<f32> {
    let a = ray(r);
    var sum = vec2<f32>(0.0);
    var lead = s == 0u;
    for (var k = 0u; k < SEG; k++) {
        let i = s * SEG + k;
        if (i >= a.z) { break; }
        let c = (a.y - i) * ctl.vw + (a.x - i);
        let d = depth(c, i, &lead);
        if (draw) {
            let at = start + sum;
            // Hysteresis (pixel-game-4#140): a pixel's sunlight is held until the ray's value is more than HOLD away, so
            // a grain flipping in or out of a pixel far up the ray does not recolour settled matter. A dug hole moves
            // it by far more than HOLD and shows at once.
            let n = exp(-(at.x + 0.5 * d.x));
            let o = lit[2u * c];
            lit[2u * c] = select(o, n, abs(n - o) > HOLD);
            lit[2u * c + 1u] = at.y;
        }
        sum += d;
    }
    return sum;
}

@compute @workgroup_size(256)
fn sun_sum(@builtin(global_invocation_id) id: vec3<u32>) {
    let t = id.x + id.y * 65535u * 256u;
    let r = t % nray(); let s = t / nray();
    if (!on() || s >= nseg()) { return; }
    let d = walk(r, s, vec2<f32>(0.0), false);
    segs[2u * t] = d.x;
    segs[2u * t + 1u] = d.y;
}

@compute @workgroup_size(64)
fn sun_join(@builtin(global_invocation_id) id: vec3<u32>) {
    let r = id.x + id.y * 65535u * 64u;
    if (!on() || r >= nray()) { return; }
    let o = 2u * nray() * nseg();
    var at = vec2<f32>(0.0);
    // At most 65536 / SEG segments a ray.
    for (var s = 0u; s < 2048u; s++) {
        if (s >= nseg()) { break; }
        let k = s * nray() + r;
        segs[o + 2u * k] = at.x;
        segs[o + 2u * k + 1u] = at.y;
        at += vec2<f32>(segs[2u * k], segs[2u * k + 1u]);
    }
}

@compute @workgroup_size(256)
fn sun_walk(@builtin(global_invocation_id) id: vec3<u32>) {
    let t = id.x + id.y * 65535u * 256u;
    let r = t % nray(); let s = t / nray();
    if (!on() || s >= nseg()) { return; }
    let o = 2u * nray() * nseg();
    _ = walk(r, s, vec2<f32>(segs[o + 2u * t], segs[o + 2u * t + 1u]), true);
}

fn bw() -> u32 { return (ctl.vw + BLOCK - 1u) / BLOCK; }
fn bh() -> u32 { return (ctl.vh + BLOCK - 1u) / BLOCK; }
fn lum(px: u32) -> f32 {
    return (0.3 * f32(px & 255u) + 0.59 * f32((px >> 8u) & 255u) + 0.11 * f32((px >> 16u) & 255u)) / 255.0;
}

// A block's bounce: the sunlight its matter sends back, by how bright the matter is.
@compute @workgroup_size(64)
fn sun_bounce(@builtin(global_invocation_id) id: vec3<u32>) {
    let b = id.x + id.y * 65535u * 64u;
    if (!on() || b >= bw() * bh()) { return; }
    let x0 = (b % bw()) * BLOCK; let y0 = (b / bw()) * BLOCK;
    var sum = vec3<f32>(0.0);
    for (var j = 0u; j < BLOCK * BLOCK; j++) {
        let x = x0 + j % BLOCK; let y = y0 + j / BLOCK;
        if (x >= ctl.vw || y >= ctl.vh) { continue; }
        let c = y * ctl.vw + x;
        let px = img[c];
        if (!air(px)) { sum += lit[2u * c] * (0.22 + mix(vec3<f32>(lum(px)), bytes_rgb(px), 0.83)); }
    }
    let o = 2u * npix() + 3u * b;
    let bounced = sum / f32(BLOCK * BLOCK);
    lit[o] = bounced.r;
    lit[o + 1u] = bounced.g;
    lit[o + 2u] = bounced.b;
}

// Block (a, b), clamped to the grid.
fn block(a: i32, b: i32) -> vec3<f32> {
    let i = u32(clamp(b, 0, i32(bh()) - 1)) * bw() + u32(clamp(a, 0, i32(bw()) - 1));
    let o = 2u * npix() + 3u * i;
    return vec3<f32>(lit[o], lit[o + 1u], lit[o + 2u]);
}

// The blocks bilinear between their centres at (x, y) in block units.
fn blocks_at(p: vec2<f32>) -> vec3<f32> {
    let q = p - 0.5;
    let i = vec2<i32>(floor(q));
    let f = q - floor(q);
    return mix(mix(block(i.x, i.y), block(i.x + 1, i.y), f.x), mix(block(i.x, i.y + 1), block(i.x + 1, i.y + 1), f.x), f.y);
}

// The bounce at a pixel: the blocks around it, five bilinear taps a block and a half apart, so no block edge shows.
fn bounce_at(x: u32, y: u32) -> vec3<f32> {
    let p = (vec2<f32>(f32(x), f32(y)) + 0.5) / f32(BLOCK);
    let d = 1.5;
    return (2.0 * blocks_at(p) + blocks_at(p + vec2<f32>(d, d)) + blocks_at(p + vec2<f32>(-d, d)) + blocks_at(p + vec2<f32>(d, -d))
        + blocks_at(p + vec2<f32>(-d, -d))) / 6.0;
}

// The light falling in a liquid, in bands along the rays that drift and bend with the clock.
fn shimmer(x: u32, y: u32) -> f32 {
    let u = f32(i32(x) + ctl.vx0) - f32(i32(y) + ctl.vy0);
    let v = f32(i32(x) + ctl.vx0) + f32(i32(y) + ctl.vy0);
    let t = ctl.clock;
    let a = sin(0.37 * u + 1.3 * t + 1.6 * sin(0.045 * v - 0.7 * t));
    let b = sin(0.23 * u - 0.9 * t + 1.2 * sin(0.061 * v + 0.5 * t));
    let p = max(0.0, 0.5 * (a + b));
    return p * p * p;
}

@compute @workgroup_size(256)
fn sun_shade(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = id.x + id.y * 65535u * 256u;
    if (!on() || c >= npix()) { return; }
    let px = img[c];
    if (air(px)) { return; }
    let x = c % ctl.vw; let y = c / ctl.vw;
    // Average neighbouring parallel rays across the shadow boundary.
    let a = min(x, 3u);
    let b = min(ctl.vw - x - 1u, 3u);
    let sun = lit[2u * c] * 0.5 + 0.18 * (lit[2u * (c - min(a, 1u))] + lit[2u * (c + min(b, 1u))])
        + 0.07 * (lit[2u * (c - a)] + lit[2u * (c + b)]);
    var f = SKY + SUN * sun + BOUNCE * bounce_at(x, y) * (1.0 - 0.86 * sun);
    // The edge the sun meets: its neighbour towards the sun is air.
    if (x + 1u < ctl.vw && y + 1u < ctl.vh && air(img[c + ctl.vw + 1u])) { f += RIM * sun; }
    let fl = atomicLoad(&flags[c]);
    if ((fl & LIQUID) != 0u && ((fl >> LMAT_AT) & 63u) != 0u) {
        f += SHIMMER * sun * exp(-lit[2u * c + 1u] / SHIMMER_FADE) * shimmer(x, y);
    }
    let rgb = min(vec3<f32>(f32(px & 255u), f32((px >> 8u) & 255u), f32((px >> 16u) & 255u)) * f + 0.5, vec3<f32>(255.0));
    if (ctl.hdr != 0u) { glint(c, x, y, bytes_rgb(px), dot(f, vec3<f32>(0.3, 0.6, 0.1)), sun); }
    var out = (px & 0xff000000u) | u32(rgb.x) | (u32(rgb.y) << 8u) | (u32(rgb.z) << 16u);
    // Never the background's colour, which would read as a hole (ADR 0073).
    if ((out & 0xffffffu) == (look[0] & 0xffffffu)) { out += 1u; }
    img[c] = out;
}

// With HDR on (pixel-game-4#195), what the sun lifts past white goes into the emission instead of being clipped, and a
// sunlit edge of something near white (snow, ice, salt, foam) catches a glint: one pixel in GLINT_SHARE, picked by a
// hash of its place that changes GLINT_RATE times a second of the clock. Look numbers.
const GLINT_WHITE: f32 = 0.78;
const GLINT_SHARE: f32 = 0.12;
const GLINT_RATE: f32 = 3.0;
const GLINT: f32 = 2.5;
fn glint(c: u32, x: u32, y: u32, own: vec3<f32>, f: f32, sun: f32) {
    let raw = own * f;
    var e = to_linear(raw) - to_linear(min(raw, vec3<f32>(1.0)));
    let edge = x + 1u < ctl.vw && y + 1u < ctl.vh && air(img[c + ctl.vw + 1u]);
    if (edge && sun > 0.5 && min(own.x, min(own.y, own.z)) > GLINT_WHITE) {
        var v = (bitcast<u32>(i32(x) + ctl.vx0) * 0x8da6b343u) ^ (bitcast<u32>(i32(y) + ctl.vy0) * 0xd8163841u)
            ^ (u32(floor(ctl.clock * GLINT_RATE)) * 0x9e3779b9u);
        v = (v ^ (v >> 16u)) * 0x7feb352du;
        v = (v ^ (v >> 15u)) * 0x846ca68bu;
        if (f32((v ^ (v >> 16u)) >> 8u) / 16777216.0 < GLINT_SHARE) { e += vec3<f32>(GLINT * sun); }
    }
    if (max(e.x, max(e.y, e.z)) > 0.0) { dens[emit_at() + c] = pack9e5(unpack9e5(dens[emit_at() + c]) + e); }
}
