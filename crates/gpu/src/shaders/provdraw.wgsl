// Provenance fitted to the screen (ADR 0059): `draw.wgsl`'s map from a screen pixel to the frame, giving the word
// `prov.wgsl` describes rather than a colour. In the 3D look the word is the one `relief.wgsl`'s module left after the
// frame, in `deep` past the frame's own words; as cards or with one flat it is decided here, as the draw decides what
// shows: the first flat whose picture is not background there, the front's pixel by its flags.
@group(0) @binding(0) var<storage, read> ctl: Ctl;
@group(0) @binding(1) var<storage, read> img: array<u32>;
@group(0) @binding(2) var<storage, read> look: array<u32>;
@group(0) @binding(3) var<storage, read> deep: array<u32>;
@group(0) @binding(4) var<storage, read> flags: array<u32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

fn terrain_at(c: u32) -> u32 { return look[1u + ctl.nmat * (1u + ctl.nramp) + ctl.nmat * 256u + c]; }

// Picture pixel c of flat f, drawn at depth f from its column col.
fn picture(c: u32, f: u32, col: u32) -> u32 {
    if ((img[c] & 0xffffffu) == (look[0] & 0xffffffu)) { return prov_far(P_BACKGROUND, f, col); }
    let kind = select(P_CARD, prov_front(flags[c], terrain_at(c)), f == 0u);
    return prov_word(kind, f32(f), f, col);
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) u32 {
    let x = (pos.x - ctl.offx) / ctl.scale;
    let y = ctl.fh - (pos.y - ctl.offy) / ctl.scale;
    if (x < 0.0 || y < 0.0 || x >= f32(ctl.vw) || y >= ctl.fh) { return prov_far(P_BACKGROUND, 0u, 0u); }
    if (ctl.nflat <= 1u) {
        let px = min(u32(x), ctl.vw - 1u); let py = min(u32(y), ctl.vh - 1u);
        return picture(py * ctl.vw + px, 0u, px);
    }
    if (ctl.cam[0].w != 0.0) { return deep[ctl.vw * ctl.vh + u32(y) * ctl.vw + u32(x)]; }
    let cx = 0.5 * f32(ctl.vw);
    for (var f = 0u; f < 5u; f++) {
        if (f >= ctl.nflat) { break; }
        let q = ctl.fl[f];
        let lx = cx + (x - cx - q.y) / q.x;
        let ly = (y - q.z) / q.x;
        if (lx < 0.0 || ly < 0.0 || lx >= f32(ctl.vw) || ly >= ctl.fh) { continue; }
        let py = u32(ly + f32(f) * ctl.fstride);
        if (py >= ctl.vh) { continue; }
        let col = min(u32(lx), ctl.vw - 1u);
        let c = py * ctl.vw + col;
        if ((img[c] & 0xffffffu) == (look[0] & 0xffffffu)) { continue; }
        return picture(c, f, col);
    }
    return prov_far(P_BACKGROUND, 0u, 0u);
}
