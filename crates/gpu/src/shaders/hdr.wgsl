// The exposure meter (pixel-game-4#195), after the view's kernels while `ctl.hdr` is on: one workgroup samples a GRID
// by GRID lattice over the picture, each sample the pixel's colour decoded to linear with the emission beside it added
// (emit.wgsl), and meters its luminance (Rec. 709 weights). Air, off the terrain and within AIR_LIFT of the background
// or see-through over a page's backdrop, is left out: the sandbox's dark air is the night around the scene, not part
// of what the eye adapts to.
// The level mixes the mean log2 luminance, the scene's key (Reinhard et al. 2002), with the log2 of the mean, which a
// small bright patch moves; with little matter in view it leans to REF. The adapted level follows it in the log domain
// with the time constant of the way it is going, BRIGHTEN_S when the scene brightens and DARKEN_S when it darkens, the
// eye adapting faster to light than to dark. The exposure is KEY of the way from the adapted level to REF, clamped:
// partial, so a dark cave still reads darker than a lit field.
struct Expo {
    // The adapted level, log2 luminance; the exposure as a factor and in stops; seconds since the last meter (the
    // CPU's); 0 until the first meter, which snaps; this meter's level; the brightest and the mean emission sampled.
    lum: f32, mul: f32, ev: f32, dt: f32,
    seen: u32, level: f32, emit_max: f32, emit_mean: f32,
}
@group(0) @binding(2) var<storage, read_write> img: array<u32>;
@group(0) @binding(3) var<storage, read_write> look: array<u32>;
@group(0) @binding(4) var<storage, read_write> ctl: Ctl;
@group(0) @binding(5) var<storage, read_write> dens: array<u32>;
@group(0) @binding(6) var<storage, read_write> expo: Expo;

const GRID: u32 = 64u;
const LUMA: vec3<f32> = vec3<f32>(0.2126, 0.7152, 0.0722);
// The darkest a sample counts as, so black matter does not run the level down without end.
const LUM_FLOOR: f32 = 1.0 / 1024.0;
const BRIGHTEN_S: f32 = 0.4;
const DARKEN_S: f32 = 1.2;
// REF and KEY: look numbers, set by hdrstrip `calibrate` (docs/plans/hdr.md).
const REF: f32 = -2.0;
const KEY: f32 = 0.6;
const EV_MIN: f32 = -3.0;
const EV_MAX: f32 = 1.5;
// The share of the metered level that is the log of the mean rather than the mean of the logs.
const MEAN_SHARE: f32 = 0.5;
// A sample off the terrain no brighter than this many times the background is air: the background itself, and the
// faint glow, haze and shimmer laid over it, which would otherwise count as dark matter and drag the level down.
const AIR_LIFT: f32 = 4.0;
// Under this share of the samples being matter, the level leans to REF.
const FEW: f32 = 0.1;

var<workgroup> logs: array<f32, 256>;
var<workgroup> sums: array<f32, 256>;
var<workgroup> counts: array<f32, 256>;
var<workgroup> emits: array<f32, 256>;
var<workgroup> tops: array<f32, 256>;

@compute @workgroup_size(256)
fn meter(@builtin(local_invocation_index) li: u32) {
    let emitting = ctl.nflat <= 1u;
    let clear = ctl.clear != 0u && ctl.nflat <= 1u;
    let bg = max(dot(to_linear(bytes_rgb(look[0])), LUMA), LUM_FLOOR);
    var sl = 0.0;
    var sy = 0.0;
    var sn = 0.0;
    var se = 0.0;
    var top = 0.0;
    for (var k = 0u; k < GRID * GRID / 256u; k++) {
        let i = li + k * 256u;
        let x = min(u32((f32(i % GRID) + 0.5) * f32(ctl.vw) / f32(GRID)), ctl.vw - 1u);
        let y = min(u32((f32(i / GRID) + 0.5) * f32(ctl.vh) / f32(GRID)), ctl.vh - 1u);
        let c = y * ctl.vw + x;
        let w = img[c];
        var ye = 0.0;
        if (emitting) { ye = dot(unpack9e5(dens[emit_at() + c]), LUMA); }
        se += ye;
        top = max(top, ye);
        let l = max(dot(to_linear(bytes_rgb(w)), LUMA) + ye, LUM_FLOOR);
        let open = look[1u + ctl.nmat * (1u + ctl.nramp) + ctl.nmat * 256u + c] == 0u;
        let air = (clear && (w >> 24u) < 0xfeu && ye <= 0.0) || (open && l < AIR_LIFT * bg);
        if (air) { continue; }
        sl += log2(l);
        sy += l;
        sn += 1.0;
    }
    logs[li] = sl;
    sums[li] = sy;
    counts[li] = sn;
    emits[li] = se;
    tops[li] = top;
    workgroupBarrier();
    for (var r = 0u; r < 8u; r++) {
        let step = 128u >> r;
        if (li < step) {
            logs[li] += logs[li + step];
            sums[li] += sums[li + step];
            counts[li] += counts[li + step];
            emits[li] += emits[li + step];
            tops[li] = max(tops[li], tops[li + step]);
        }
        workgroupBarrier();
    }
    if (li != 0u) { return; }
    let n = f32(GRID * GRID);
    let m = max(counts[0], 1.0);
    let own = mix(logs[0] / m, log2(max(sums[0] / m, LUM_FLOOR)), MEAN_SHARE);
    let level = mix(REF, own, min(counts[0] / (FEW * n), 1.0));
    var lum = expo.lum;
    if (expo.seen == 0u || !(abs(lum) < 64.0)) {
        lum = level;
    } else {
        let dt = clamp(expo.dt, 0.0, 0.5);
        let tau = select(DARKEN_S, BRIGHTEN_S, level > lum);
        lum += (level - lum) * (1.0 - exp(-dt / tau));
    }
    let ev = clamp(KEY * (REF - lum), EV_MIN, EV_MAX);
    expo.lum = lum;
    expo.ev = ev;
    expo.mul = exp2(ev);
    expo.seen = 1u;
    expo.level = level;
    expo.emit_max = tops[0];
    expo.emit_mean = emits[0] / n;
}
