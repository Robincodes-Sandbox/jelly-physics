// ADR 0165. After volume the section buffer is free. Store a stable
// picture for neighbourhood reads. A projected pixel can bound a gap
// but only a material sample can supply its colour.
const OTHER_EDGE: u32 = 250u;
const PROJECTED_EDGE: u32 = 251u;
const SOLID_EDGE: u32 = 252u;
@compute @workgroup_size(256)
fn contact_snapshot(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= npix() || ctl.mode != 0u) { return; }
    let col = img[c];
    let solid = terrain(c) != 0u;
    var word = 0u;
    if (solid || (col != 0u && (ctl.clear != 0u || (col & 0xffffffu) != (look[0] & 0xffffffu)))) {
        let projected = (atomicLoad(&dens[edge_at()+c]) & 0x80000u) != 0u;
        let m = medium(c);
        var edge = select(OTHER_EDGE, m, m != 0u && (col >> 24u) == 255u);
        if (projected) { edge = PROJECTED_EDGE; }
        if (solid) { edge = SOLID_EDGE + u32(projected); }
        word = (col & 0xffffffu) | (edge << 24u);
    }
    atomicStore(&tag[3u*npix()+c], word);
}

fn contact_side(c: u32, dir: i32) -> u32 {
    for (var j=1u; j<=36u; j++) {
        let q = u32(i32(c)+dir*i32(j));
        if (j>12u*cfg.b || q/ctl.vw != c/ctl.vw) { break; }
        if (section(q) != 0u) { return q; }
    }
    return c;
}

// The first bank pixel may already be shaded by the foreground.
// Sample just behind that edge without crossing air or a solid.
fn contact_source(start: u32, step: i32) -> u32 {
    var q = start;
    for (var i=0u; i<=9u; i++) {
        let k = section(q)>>24u;
        if (k < OTHER_EDGE || k >= SOLID_EDGE || i == 3u*cfg.b) { break; }
        q = u32(i32(q)+step);
        if (q >= npix() || (abs(step)==1 && q/ctl.vw != start/ctl.vw)) { return start; }
    }
    return q;
}

// A single roof pixel owns the clear run below it. Reject an open
// side or a long cavity even if the other three sides are covered.
@compute @workgroup_size(256)
fn contact_fill(@builtin(global_invocation_id) id: vec3<u32>) {
    let top = idx(id);
    let w = ctl.vw;
    if (top >= npix() || ctl.mode != 0u || top < w || section(top) == 0u || section(top-w) != 0u) { return; }
    var bottom = top-w;
    for (var j=1u; j<=12u; j++) {
        if (bottom < w || j>4u*cfg.b) { return; }
        bottom -= w;
        if (section(bottom) != 0u) { break; }
    }
    if (section(bottom) == 0u) { return; }
    for (var offset=1u; offset<=12u; offset++) {
        let c = top-offset*w;
        if (c <= bottom) { break; }
        let l = contact_side(c,-1);
        let r = contact_side(c,1);
        if (l == c || r == c || r-l > 12u*cfg.b+1u) { continue; }
        let edges = array<u32,4>(l,r,top,bottom);
        let steps = array<i32,4>(-1,1,i32(w),-i32(w));
        var nearest = 0xffffffffu;
        var src = c;
        var m = 0u;
        var contact = false;
        var projected = false;
        var sources = 0u;
        var conflict = false;
        for (var j=0u; j<4u; j++) {
            let edge = edges[j];
            let kind = section(edge)>>24u;
            contact = contact || kind >= PROJECTED_EDGE;
            projected = projected || kind == PROJECTED_EDGE || kind > SOLID_EDGE;
            let q = contact_source(edge,steps[j]);
            let k = section(q)>>24u;
            if (k == 0u || k >= OTHER_EDGE) { continue; }
            sources++;
            if (m != 0u && m != k) { conflict = true; }
            m = k;
            let dist = u32(abs(i32(q)-i32(c))) / u32(abs(steps[j]));
            if (dist < nearest) { nearest = dist; src = q; }
        }
        // One bank beside a dry actor is not a foreground.
        let floor = (terrain(bottom)>>24u) == 255u;
        if (!contact || conflict || m == 0u || (!projected && !floor && sources < 2u)) { continue; }
        front_layer(c,src,bytes_rgb(section(src)),1.0);
    }
}
