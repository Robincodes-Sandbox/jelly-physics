// The emission beside the picture (pixel-game-4#195): light past white that the sRGB bytes in `img` cannot hold, linear
// and in the picture's own units (1 the brightest the bytes hold), a word a pixel in the view's density buffer past the
// draw's edge field (view.wgsl `edge_at`). Packed rgb9e5, the shared-exponent format of GL_EXT_texture_shared_exponent:
// nine bits of mantissa a channel, five of exponent biased by 15, so 0 to 65408 at four bytes a pixel.
fn emit_at() -> u32 {
    let n = ctl.vw * ctl.vh;
    return max(n, 7u * ((ctl.vh + 31u) / 32u) * ctl.vw) + n;
}
fn pack9e5(c: vec3<f32>) -> u32 {
    let m = clamp(c, vec3<f32>(0.0), vec3<f32>(65408.0));
    let top = max(m.x, max(m.y, m.z));
    if (!(top >= 1.0 / 16384.0)) { return 0u; }
    var e = clamp(i32(floor(log2(top))) + 1, -15, 16);
    var q = vec3<u32>(round(m * exp2(f32(9 - e))));
    if (max(q.x, max(q.y, q.z)) >= 512u && e < 16) {
        e += 1;
        q = vec3<u32>(round(m * exp2(f32(9 - e))));
    }
    q = min(q, vec3<u32>(511u));
    return q.x | (q.y << 9u) | (q.z << 18u) | (u32(e + 15) << 27u);
}
fn unpack9e5(w: u32) -> vec3<f32> {
    let s = exp2(f32(i32(w >> 27u) - 24));
    return vec3<f32>(f32(w & 511u), f32((w >> 9u) & 511u), f32((w >> 18u) & 511u)) * s;
}
// The sRGB transfer both ways (IEC 61966-2-1), the encoding carried on past 1.
fn to_linear(c: vec3<f32>) -> vec3<f32> {
    let v = max(c, vec3<f32>(0.0));
    return select(pow((v + 0.055) / 1.055, vec3<f32>(2.4)), v / 12.92, v <= vec3<f32>(0.04045));
}
fn to_srgb(c: vec3<f32>) -> vec3<f32> {
    let v = max(c, vec3<f32>(0.0));
    return select(1.055 * pow(v, vec3<f32>(1.0 / 2.4)) - 0.055, v * 12.92, v <= vec3<f32>(0.0031308));
}
// The byte colour of a packed pixel, 0 to 1.
fn bytes_rgb(w: u32) -> vec3<f32> {
    return vec3<f32>(f32(w & 255u), f32((w >> 8u) & 255u), f32((w >> 16u) & 255u)) / 255.0;
}
