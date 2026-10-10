// Light on the 3D look (ADR 0050), for `relief.wgsl`: the landscape between the flats lit as one height field. Its
// normal from the field's slope across and in depth; a key light from the upper left and a little behind, so a heap's
// left flank is lit, its right in shade and its shadow falls forward and to the right; a soft shadow, a march toward
// the key over the field that keeps the closest it came to the surface as a penumbra; and ambient light from the sky
// over the hemisphere the normal faces, darkened by occlusion where the field rises round the point (the foot of a
// heap, a valley, a step in the seabed). Light multiplies the material's colour and never adds white to it, so a lit
// surface stays in its colour family. `field` finds a step's light once; the march mixes it down a face.
//
// Axes: x across, y up, z into the depth. Lengths in frame pixels; a flat of depth is `cam[1].z` of them at the front,
// fewer behind by the flats' ratio.

// The key light, toward it; the eye, in front and a little above.
const LIGHT = vec3<f32>(-0.62, 0.72, 0.30);
const EYE = vec3<f32>(0.0, 0.34, -0.94);
// The key's colour and strength, a little warm; the sky's over the upper hemisphere and the ground's bounce under it,
// a little cool and a little warm. A level surface in the open takes about 0.8 of its colour, a flank to the key
// about 0.95, a flank from it 0.6, a full shadow 0.45; the front's cut face, drawn as it is, stands apart from them.
const SUN = vec3<f32>(0.76, 0.72, 0.65);
const SKY = vec3<f32>(0.26, 0.28, 0.32);
const BOUNCE = vec3<f32>(0.20, 0.18, 0.15);
// A weak cool fill from the front and the right, so a face turned to the eye and away from the key, the cliff from
// one flat up to the next, keeps its form rather than going flat dark.
const FILL_DIR = vec3<f32>(0.45, 0.35, -0.82);
const FILL = vec3<f32>(0.15, 0.16, 0.19);
// The key wraps this far round past the terminator, so a face turned from it toward the eye still shows its form.
const WRAP: f32 = 0.25;
// Shadow: steps toward the key, the first step's length in frame pixels and each next one's growth, how far the
// field must stand over the ray to block it (rough grains do not shade themselves), the penumbra's width as a share
// of the distance to what casts it, and the key a full shadow still lets through (the sky's light scattered in).
const SHADOW_STEPS: u32 = 24u;
const SHADOW_STEP: f32 = 2.0;
const SHADOW_GROW: f32 = 0.35;
const SHADOW_BIAS: f32 = 3.0;
const PENUMBRA: f32 = 0.35;
const UMBRA: f32 = 0.28;
// Occlusion: pairs of samples either side, across and in depth, at AO_RADII radii from AO_NEAR frame pixels, doubling;
// how much a hollow as deep as it is wide at every radius darkens the sky's light, and the least it leaves.
const AO_RADII: u32 = 3u;
const AO_NEAR: f32 = 4.0;
const AO_STRENGTH: f32 = 1.5;
const AO_FLOOR: f32 = 0.3;
// Grains: with the key behind, each grain's shaded side faces the eye, more of it the more the surface turns away;
// what a rough surface keeps of the key seen edge on, and the cosines to the eye over which it comes back to all of
// it. A heap's far slope over the front's cut reads as a darker top; liquid is smooth and keeps all.
const ROUGH: f32 = 0.5;
const ROUGH_EDGE: f32 = -0.1;
const ROUGH_FULL: f32 = 0.7;

// What a step's surface looks like: its normal, how much of the key reaches it, how much of the sky.
struct Lit { n: vec3<f32>, lit: f32, ao: f32 }

// Frame pixels a flat of depth spans at depth t: the front's, smaller behind.
fn depth_px(t: f32) -> f32 {
    return ctl.cam[1].z * pow(ctl.cam[1].w, max(t, 0.0));
}

// Word wd of the field at depth t under frame x as `rise` left it, a row: mixed from the steps and columns either side,
// so the light and the shadow read the field rather than the landscape again. SURFACE is the surface, CAST the ground
// under any liquid, which is what casts a shadow and closes in the sky: a splash's crest or a wave standing over the
// ground is water the light passes through, and over a heap's foot beside a landing block it drew the cone's face at
// 0.13 of its colour, in full shadow and at the occlusion's floor (bug 33).
const SURFACE: u32 = 0u;
const CAST: u32 = 3u;

fn sampled(t: f32, x: f32, wd: u32) -> f32 {
    let w = ctl.vw;
    let span = f32(min(ctl.nflat, 5u) - 1u) + FORE;
    let kf = clamp((t + FORE) / span * f32(STEPS), 0.0, f32(STEPS));
    let k0 = min(u32(kf), STEPS - 1u);
    let u = kf - f32(k0);
    let xf = clamp(x - 0.5 - ctl.cam[0].x * t, 0.0, f32(w - 1u));
    let x0 = min(u32(xf), w - 2u);
    let v = xf - f32(x0);
    let e = FW * (k0 * w + x0) + wd;
    let a = mix(bitcast<f32>(steps[e]), bitcast<f32>(steps[e + FW]), v);
    let b = mix(bitcast<f32>(steps[e + FW * w]), bitcast<f32>(steps[e + FW * (w + 1u)]), v);
    return mix(a, b, u) + ctl.cam[0].y * t;
}


// How far the field stands over row y at depth t + dt under frame x + dx, less the rise in the frame a level surface
// takes from t to there behind the front (none over the slab before it).
fn over(t: f32, x: f32, y: f32, dt: f32, dx: f32, wd: u32) -> f32 {
    let last = f32(min(ctl.nflat, 5u) - 1u);
    let tk = clamp(t + dt, -FORE, last);
    return sampled(tk, x + dx, wd) - y - ctl.cam[1].x * (max(tk, 0.0) - max(t, 0.0));
}

// How much of the key reaches the surface at depth t, frame x, row y: a march toward it over the field, 1 in the open,
// falling through the penumbra to 0 where the field stands over the ray.
fn sunlit(t: f32, x: f32, y: f32) -> f32 {
    let l = normalize(LIGHT);
    let last = f32(min(ctl.nflat, 5u) - 1u);
    let px = depth_px(t);
    var v = 1.0;
    var d = 0.0;
    for (var k = 0u; k < SHADOW_STEPS; k++) {
        d += SHADOW_STEP * (1.0 + SHADOW_GROW * f32(k));
        let dt = l.z * d / px;
        if (t + dt > last) { break; }
        let h = l.y * d - over(t, x, y, dt, l.x * d, CAST) + SHADOW_BIAS;
        v = min(v, clamp(h / (PENUMBRA * d), 0.0, 1.0));
        if (v <= 0.0) { break; }
    }
    return v * v * (3.0 - 2.0 * v);
}

// The sky's share at depth t, frame x, row y: 1 in the open, less in a hollow. Each pair's mean over the point, so a
// plane slope occludes nothing, a ridge less than nothing (none), and the foot of a heap or a valley floor some.
fn occlusion(t: f32, x: f32, y: f32) -> f32 {
    let px = depth_px(t);
    var occ = 0.0;
    var r = AO_NEAR;
    for (var i = 0u; i < AO_RADII; i++) {
        let dt = r / px;
        occ += clamp(0.5 * (over(t, x, y, 0.0, r, CAST) + over(t, x, y, 0.0, -r, CAST)) / r, 0.0, 1.0);
        occ += clamp(0.5 * (over(t, x, y, dt, 0.0, CAST) + over(t, x, y, -dt, 0.0, CAST)) / r, 0.0, 1.0);
        r *= 2.0;
    }
    return max(1.0 - AO_STRENGTH * occ / f32(2u * AO_RADII), AO_FLOOR);
}

// The light at depth t under frame x, row y: the field's slope over SLOPE frame pixels across (a liquid's wider, as
// its surface is level but for a row's step here and there) and a twenty-fifth of a flat in depth.
fn lighting(t: f32, x: f32, y: f32, wet: bool) -> Lit {
    let last = f32(min(ctl.nflat, 5u) - 1u);
    let sx = select(SLOPE, SLOPE_WET, wet);
    let hx = (sampled(t, x + sx, SURFACE) - sampled(t, x - sx, SURFACE)) / (2.0 * sx);
    let ta = max(t - 0.04, -FORE);
    let tb = min(t + 0.04, last);
    let ht = (over(t, x, 0.0, tb - t, 0.0, SURFACE) - over(t, x, 0.0, ta - t, 0.0, SURFACE)) / (tb - ta);
    let n = normalize(vec3<f32>(-clamp(hx, -8.0, 8.0), 1.0, -clamp(ht / depth_px(t), -8.0, 8.0)));
    return Lit(n, sunlit(t, x, y), occlusion(t, x, y));
}

// A step's light into `steps` at entry e, words 1 and 2.
fn keep(e: u32, s: Lit) {
    steps[e + 1u] = pack2x16snorm(s.n.xz);
    steps[e + 2u] = pack2x16unorm(vec2<f32>(s.lit, s.ao));
}

// The light `field` left at entry e.
fn lit(e: u32) -> Lit {
    let nxz = unpack2x16snorm(steps[e + 1u]);
    let k = unpack2x16unorm(steps[e + 2u]);
    return Lit(vec3<f32>(nxz.x, sqrt(max(1.0 - dot(nxz, nxz), 0.0)), nxz.y), k.x, k.y);
}

// The light u of the way from a to b, down a face that rises several rows in one step.
fn blend(a: Lit, b: Lit, u: f32) -> Lit {
    return Lit(normalize(mix(a.n, b.n, u)), mix(a.lit, b.lit, u), mix(a.ao, b.ao, u));
}

// Colour c lit with normal n: the key where it reaches, less a rough surface's grain shade, the sky and the ground's
// bounce where they are not occluded.
fn shine(c: vec3<f32>, n: vec3<f32>, s: Lit, rough: bool) -> vec3<f32> {
    let grain = select(1.0, mix(ROUGH, 1.0, smoothstep(ROUGH_EDGE, ROUGH_FULL, dot(n, EYE))), rough);
    let key = max((dot(n, normalize(LIGHT)) + WRAP) / (1.0 + WRAP), 0.0) * mix(UMBRA, 1.0, s.lit) * grain;
    let amb = (mix(BOUNCE, SKY, 0.5 + 0.5 * n.y) + FILL * max(dot(n, normalize(FILL_DIR)), 0.0)) * s.ao;
    return c * (amb + SUN * key);
}
