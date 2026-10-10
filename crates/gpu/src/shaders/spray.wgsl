// Spray in depth (ADR 0050): what flies over a flat behind the front, its drops and any liquid above its surface,
// drawn as a cloud hanging in the depth around that flat rather than as one sheet at it. Follows `glass.wgsl` in the
// module. Each drop takes a depth of its own, up to SPREAD flats either side of its flat, from a hash of the particle
// drawn on it, so it keeps that depth as it flies: placed in perspective about the eye from there, it moves toward the
// vanishing point the further back it lies, and slides with the camera's drift by its own depth. It is splatted soft
// over a few frame pixels, weighted by a gaussian, fogged by its depth, and hidden where a surface nearer than it
// stands over it (`horizon`). The front flat's own drops stay as `relief` draws them, crisp; the cards' pass over a
// back flat leaves its drops to this (`drifting`).
//
// `relief`'s march keeps each column's nearest surface row before each of BINS bands of depth (`horizon`; BINS, as
// STEPS, comes before this file from `live/look.rs`). Then two kernels: `drops`, a thread a picture pixel, adding each
// drop's weight and colour to `mist`; `cloud`, blending the sums over the finished frame and clearing them.
//
// The particles' tags as `view.wgsl` left them: per pixel the last liquid particle splatted on it, then the last drop
// in it, each (index + 1) << 5 | material, then the last grain.
@group(0) @binding(9) var<storage, read_write> tag: array<u32>;
// Per frame pixel the nearest drop's colour under its nearness in the top byte (atomicMax); then per frame pixel the
// drops' summed weight in 1 / UNIT; then BINS rows a column, the horizon.
@group(0) @binding(10) var<storage, read_write> mist: array<atomic<u32>>;

// Flats of depth a drop may lie either side of its own, and frame pixels it may be moved across and up.
const SPREAD: f32 = 0.4;
const SCATTER: f32 = 1.0;
// The splat: a gaussian over 3 by 3 frame pixels, its width BLUR of the drop's size in the frame.
const BLUR: f32 = 0.55;
// A drop's opacity at its middle, and the most a crowd of them takes of what lies behind.
const OPACITY: f32 = 0.7;
const DENSE: f32 = 0.92;
// The share of drops turned to catch the light, and how far toward it they go.
const GLINTS: f32 = 0.3;
const GLINT: f32 = 0.45;
const SHINE = vec3<f32>(0.92, 0.97, 1.0);
// Fixed point of the summed weight.
const UNIT: f32 = 256.0;
// The eye's height in the frame as a share of a flat's, `live/flats.rs` EYE: the point drops recede toward.
const EYE_SHARE: f32 = 0.5;
// Nearness a flat of depth, for the nearest drop's colour to win a pixel.
const NEAR: f32 = 40.0;

fn frame_px() -> u32 { return ctl.vw * min(u32(ctl.fh), ctl.vh); }

// Whether picture pixel c is matter in flight: a drop, or a liquid that levels, not under the box's terrain.
fn aloft(c: u32) -> bool {
    let fl = flags[c];
    if (terrain(c) != 0u || ((fl >> GRAIN_AT) & 63u) != 0u) { return false; }
    return (fl & SPRAY) != 0u || ((fl & LIQUID) != 0u && stands(c) == 0.0);
}

// `view.wgsl`'s flag on a drop or liquid pixel whose particle moves faster than its FLY_M_S.
const FLYING: u32 = 0x100000u;
// Picture rows over a surface row that may be its loose top.
const TOUCH: u32 = 12u;

// Whether picture pixel c of flat j lies on the surface's loose top: within TOUCH rows over its column's surface row,
// its particle slow. At rest a sea's and a wet shore's top particles jostle up to a few pixels over the body the
// picture draws, with voids between, and are drawn as drops; scattered through the depth by the cloud they hung as
// light dots over the back seas with nothing moving (bug 34, look:sea spray). They are the surface, which the march
// draws: the cloud leaves them out, as the cards, which leave drops to the cloud, do. A splash's drops move fast.
fn on_top(j: u32, c: u32) -> bool {
    let base = u32(f32(j) * ctl.fstride);
    let py = c / ctl.vw;
    if (py < base || (flags[c] & FLYING) != 0u) { return false; }
    let ly = py - base;
    let h = surf[WORDS * (j * ctl.vw + c % ctl.vw)];
    return h != 0u && ly >= h && ly < h + TOUCH;
}

// Whether flat f's picture at frame point p, placed as the cards place it, is in flight: `relief` leaves it to this.
fn drifting(f: u32, p: vec2<f32>) -> bool {
    let q = ctl.fl[f];
    let cx = 0.5 * f32(ctl.vw);
    let lx = cx + (p.x - cx - q.y) / q.x;
    let ly = (p.y - q.z) / q.x;
    if (lx < 0.0 || ly < 0.0 || lx >= f32(ctl.vw) || ly >= ctl.fh) { return false; }
    let py = u32(ly + f32(f) * ctl.fstride);
    if (py >= ctl.vh) { return false; }
    return aloft(py * ctl.vw + u32(lx));
}

// An integer hash (PCG's output step), and its top bits as [0, 1).
fn scramble(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}

fn unit(v: u32) -> f32 { return f32(v >> 8u) / 16777216.0; }

// Called by `relief` at the top of each step k of column x's march, `top` the highest surface row of the steps before:
// at the first step of each band of depth, that is the band's horizon.
fn horizon(x: u32, k: u32, top: f32) {
    let per = STEPS / BINS;
    if (k == 0u || (k - 1u) % per != 0u || (k - 1u) / per >= BINS) { return; }
    atomicStore(&mist[2u * frame_px() + ((k - 1u) / per) * ctl.vw + x], bitcast<u32>(top));
}

// A thread a picture pixel: a back flat's drop over its surface, placed at its own depth and splatted into `mist`.
@compute @workgroup_size(256)
fn drops(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    let n = min(ctl.nflat, 5u);
    let np = ctl.vw * ctl.vh;
    if (n <= 1u || ctl.cam[0].w == 0.0 || c >= np || ctl.fstride <= 0.0) { return; }
    let py = c / ctl.vw;
    let j = min(u32(f32(py) / ctl.fstride), n - 1u);
    let ly = f32(py) - f32(j) * ctl.fstride;
    if (j == 0u || ly >= ctl.fh) { return; }
    let col = img[c];
    if (!shown(col) || !aloft(c) || on_top(j, c)) { return; }
    // Where the cards draw it, before the drift; only what stands over the flat's surface there is in flight.
    let q = ctl.fl[j];
    let cx = 0.5 * f32(ctl.vw);
    let p = vec2<f32>(cx + q.y + (f32(c % ctl.vw) + 0.5 - cx) * q.x, q.z + (ly + 0.5) * q.x);
    if (p.y <= height(f32(j), p.x)) { return; }
    // Its depth and its scatter from the particle drawn there, so they hold while it flies.
    let spray = (flags[c] & SPRAY) != 0u;
    var who = select(tag[c], tag[np + c], spray) >> 5u;
    // A liquid pixel no particle landed on exactly takes its own place.
    if (who == 0u) { who = c | 0x80000000u; }
    let h = scramble(who ^ (j * 0x9e3779b9u));
    var o = SPREAD * (2.0 * unit(h) - 1.0);
    // Nothing lies behind the last flat: its drops spread toward the eye only.
    if (j == n - 1u) { o = -abs(o); }
    let t = f32(j) + o;
    let k = pow(ctl.cam[1].w, o);
    let eye = vec2<f32>(cx + q.y, EYE_SHARE * ctl.fh);
    let h2 = scramble(h);
    let jit = SCATTER * (2.0 * vec2<f32>(unit(h2), unit(scramble(h2))) - 1.0);
    let s = eye + (p - eye) * k - ctl.cam[0].xy * t + jit;
    if (!(abs(s.x) < 1e6 && abs(s.y) < 1e6)) { return; }
    // Its colour, a glint on some, fogged by its depth, under its nearness.
    let near = u32(clamp(255.0 - NEAR * (t + FORE), 0.0, 255.0));
    let lit = select(0.0, GLINT, unit(scramble(h2 ^ 0x5bd1e995u)) < GLINTS);
    let key = (near << 24u) | (fogged(mix(rgbf(col), SHINE, lit), t) & 0xffffffu);
    // The band of depth whose horizon hides it.
    let span = f32(n - 1u) + FORE;
    let band = min(u32(clamp((t + FORE) / span, 0.0, 1.0) * f32(STEPS)) / (STEPS / BINS), BINS - 1u);
    let sigma = max(BLUR * q.x * k, 0.4);
    let fh = min(u32(ctl.fh), ctl.vh);
    let w = ctl.vw;
    let base = 2u * frame_px() + band * w;
    let ix = i32(floor(s.x));
    let iy = i32(floor(s.y));
    for (var dx = -1; dx <= 1; dx++) {
        let fx = ix + dx;
        if (fx < 0 || fx >= i32(w)) { continue; }
        let hz = bitcast<f32>(atomicLoad(&mist[base + u32(fx)]));
        for (var dy = -1; dy <= 1; dy++) {
            let fy = iy + dy;
            if (fy < 0 || fy >= i32(fh) || f32(fy) + 0.5 <= hz) { continue; }
            let d = vec2<f32>(f32(fx) + 0.5, f32(fy) + 0.5) - s;
            let a = u32(round(UNIT * exp(-dot(d, d) / (2.0 * sigma * sigma))));
            if (a == 0u) { continue; }
            let i = u32(fy) * w + u32(fx);
            atomicMax(&mist[i], key);
            atomicAdd(&mist[frame_px() + i], a);
        }
    }
}

// A thread a frame pixel, after `relief`: the drops splatted on it blended over the finished frame, unless the front's
// own matter stands there, nearer than any of them; and the sums cleared for the next frame.
@compute @workgroup_size(256)
fn cloud(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    let np = frame_px();
    if (min(ctl.nflat, 5u) <= 1u || ctl.cam[0].w == 0.0 || i >= np) { return; }
    let a = atomicLoad(&mist[np + i]);
    if (a == 0u) { return; }
    let key = atomicLoad(&mist[i]);
    atomicStore(&mist[i], 0u);
    atomicStore(&mist[np + i], 0u);
    if (shown(img[i])) { return; }
    let alpha = min(OPACITY * f32(a) / UNIT, DENSE);
    deep[i] = pack(mix(rgbf(deep[i]), rgbf(key), alpha));
    // Provenance where the drops make most of the colour: their depth back from the nearness, the flat nearest it.
    if (ctl.prov != 0u && alpha >= 0.5) {
        let t = f32(255u - (key >> 24u)) / NEAR - FORE;
        note(i, P_SPRAY, t, u32(clamp(round(t), 0.0, f32(min(ctl.nflat, 5u) - 1u))), i % ctl.vw);
    }
}
