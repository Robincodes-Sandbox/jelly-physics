// The air drawn over the picture (ADR 0052), last of the view's kernels: soot as smoke, dark when cool and glowing by
// its temperature when hot, which is the flame; steam as white fog once it is cool enough to condense. Each pixel
// samples the air bilinearly between cell centres.
@group(0) @binding(2) var<storage, read_write> img: array<u32>;
@group(0) @binding(3) var<storage, read_write> ctl: Ctl;
// air.wgsl's quantities and heat.wgsl's materials, whose slot 0 holds the air's sizes (heat.rs).
@group(0) @binding(4) var<storage, read_write> q: array<i32>;
@group(0) @binding(5) var<storage, read_write> heat: array<f32>;
// The view's density buffer, for the emission past the picture's white (emit.wgsl, pixel-game-4#195).
@group(0) @binding(6) var<storage, read_write> dens: array<u32>;
// Hot soot's light over white at full glow, the flame's body: a look number.
const SOOT_GAIN: f32 = 1.2;

const NQ: u32 = 6u;
// Soot's mass extinction coefficient, m2/kg: 8.6 m2/g for flame soot at 633 nm (Mulholland and Croarkin 2000).
const SOOT_EXT: f32 = 8600.0;
// Fog droplets of 10 um: 3 / (2 rho_w r), m2/kg.
const FOG_EXT: f32 = 150.0;
// Water vapour's saturation density, kg/m3, at t C: Magnus (Alduchov and Eskridge 1996) over R_v (T + 273.15).
// Only steam past it condenses into fog, so warm humid air over hot water clears as it mixes (ADR 0080).
fn saturation(t: f32) -> f32 {
    let c = clamp(t, -100.0, 200.0);
    return 610.94 * exp(17.625 * c / (c + 243.04)) / (461.5 * (c + 273.15));
}
// Cool smoke's colour: a look choice, grey enough to read on the dark background.
const SMOKE: vec3<f32> = vec3<f32>(0.3, 0.29, 0.28);

// Three copies, then fewer tally words than a copy (air.wgsl `TAIL`).
fn na() -> u32 { return arrayLength(&q) / (3u * NQ); }

// Quantity s of copy 0 at air coordinates g, bilinear, clamped to the grid.
fn sample(s: u32, g: vec2<f32>, nx: u32, ny: u32) -> f32 {
    let p = clamp(g, vec2<f32>(0.0), vec2<f32>(f32(nx) - 1.001, f32(ny) - 1.001));
    let b = vec2<u32>(floor(p));
    let f = p - vec2<f32>(b);
    let o = s * na();
    let v0 = mix(f32(q[o + b.y * nx + b.x]), f32(q[o + b.y * nx + b.x + 1u]), f.x);
    let v1 = mix(f32(q[o + (b.y + 1u) * nx + b.x]), f32(q[o + (b.y + 1u) * nx + b.x + 1u]), f.x);
    return mix(v0, v1, f.y);
}

// A hot body's colour by its temperature, C: dull red at 500 through orange to yellow.
fn glow(t: f32) -> vec3<f32> {
    let x = clamp((t - 500.0) / 1300.0, 0.0, 1.0);
    return vec3<f32>(clamp(0.35 + 2.0 * x, 0.0, 1.0), clamp(1.1 * x * x + 0.25 * x, 0.0, 0.82), clamp(0.6 * x * x * x, 0.0, 0.4));
}

@compute @workgroup_size(256)
fn air(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= ctl.vw * ctl.vh) { return; }
    let cell = heat[5];
    let nx = u32(heat[8]);
    if (cell < 1.0 || nx == 0u) { return; }
    let ny = na() / nx;
    let side = cell * P.h;
    let px = vec2<f32>(f32(ctl.vx0 + i32(c % ctl.vw)), f32(ctl.vy0 + i32(c / ctl.vw))) + 0.5;
    let g = (px * P.s - vec2<f32>(P.ox, P.oy)) / side - 0.5;
    let volume = side * side * P.s;
    // The gas units are a column's, `depth` slices deep (air.depth_m): the density is that much thinner, the light
    // goes through that much more of it.
    let depth = max(heat[15], 1.0);
    let per_m3 = heat[7] / volume / depth;
    let soot = max(sample(3u, g, nx, ny), 0.0) * per_m3;
    let steam = max(sample(4u, g, nx, ny), 0.0) * per_m3;
    // Seen through the box's own depth, one pixel, as the air's densities are reckoned (Robin, 2026-10-08: a tenth of a
    // metre drew the smoke and fog 6.7 times too thick at 1.5 cm).
    let a_soot = 1.0 - exp(-SOOT_EXT * soot * P.s * depth);
    // No visible soot and no steam cannot change this pixel: skip the caloric inverse in clear air.
    if (a_soot < 0.004 && steam <= 0.0) { return; }
    let t = heat[1] + air_temperature_rise(sample(0u, g, nx, ny) * bitcast<f32>(cfg.a) / heat[6], heat[27]) + 20.0;
    var a_fog = (1.0 - exp(-FOG_EXT * max(steam - saturation(t), 0.0) * P.s * depth)) * clamp((100.0 - t) / 20.0, 0.0, 1.0);
    // Look only (Robin, 6 Nov): steam at 100 C and above is clear in the physics, so a faint pale shimmer by its density
    // stands in for it, handing over to the fog as the air cools (the same 20 C span, so the two never double up). No
    // extinction law behind it; nothing reads it back.
    let a_hot = 0.3 * (1.0 - exp(-FOG_EXT * steam * P.s * depth)) * clamp((t - 80.0) / 20.0, 0.0, 1.0);
    a_fog = max(a_fog, a_hot);
    if (a_soot < 0.004 && a_fog < 0.004) { return; }
    let w = img[c];
    // Laid over premultiplied: the same mix over matter, and over clear air (`clear`, alpha under 0xfe) the fog and
    // smoke are what covers the page's backdrop.
    let see = ctl.clear != 0u && (w >> 24u) < 0xfeu;
    // Where `clear` tells matter from air, no fog over matter (ADR 0083): steam in an air cell a pool has closed over
    // drew as white squares in the water; the boil shows as bubbles instead (overlay.wgsl). Stills without `clear`
    // (air_look.rs `paint`) draw it everywhere, as before.
    if (ctl.clear != 0u && !see) { a_fog = 0.0; }
    if (a_soot < 0.004 && a_fog < 0.004) { return; }
    var a = select(1.0, f32(w >> 24u) / 255.0, see);
    var o = vec3<f32>(f32(w & 255u), f32((w >> 8u) & 255u), f32((w >> 16u) & 255u)) / 255.0;
    o = mix(o, vec3<f32>(0.88, 0.9, 0.92), a_fog);
    a = a * (1.0 - a_fog) + a_fog;
    let hot = clamp((t - 500.0) / 400.0, 0.0, 1.0);
    o = mix(o, mix(SMOKE, glow(t), hot), a_soot);
    if (ctl.hdr != 0u && hot > 0.0) {
        let e = emit_at() + c;
        dens[e] = pack9e5(unpack9e5(dens[e]) + to_linear(glow(t)) * hot * hot * a_soot * SOOT_GAIN);
    }
    a = a * (1.0 - a_soot) + a_soot;
    let b = vec3<u32>(round(clamp(o, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0));
    let alpha = select(w & 0xff000000u, min(u32(round(a * 255.0)), 0xfdu) << 24u, see);
    img[c] = alpha | b.x | (b.y << 8u) | (b.z << 16u);
}
