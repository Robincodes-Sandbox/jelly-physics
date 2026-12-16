// FIX-W1. Half-depth sections share the pool's particles and its optical ramp.
// Only read immutable box sums and tags. The output words are also HDR scratch.
fn chamber_pixel(c: u32) -> bool {
    let t = terrain(c) >> 24u;
    return t >= 96u && t < 224u;
}

fn section_fill(c: u32) -> f32 {
    let raw = atomicLoad(&dens[edge_at()+c]) & 65535u;
    return min(1.0, f32(raw) * select(1.0, 2.0, chamber_pixel(c)) / EDGE_ONE);
}

// Smooth in play pixels so a sparse half-volume has a continuous surface
// at every resolution. Weight across the bank as well as along the skin.
fn across(c: u32) -> f32 {
    let x = c % ctl.vw;
    let r = ctl.vw - x - 1u;
    var sum = section_fill(c) * 4.0;
    for (var j = 1u; j <= 3u; j++) {
        let dx = j * cfg.b;
        sum += (section_fill(c-min(x,dx)) + section_fill(c+min(r,dx))) * f32(4u-j);
    }
    return sum / 16.0;
}

fn close_water(c: u32) {
    let x = c % ctl.vw; let y = c / ctl.vw;
    let dy = cfg.b * ctl.vw;
    let hi = c + min(ctl.vh-y-1u,cfg.b)*ctl.vw;
    let lo = c - min(y,cfg.b)*ctl.vw;
    let here = across(c);
    let above = across(hi);
    let fill = (2.0*here + above + across(lo))*0.25;
    if (fill < 0.03) { return; }
    let k = atomicLoad(&tag[c]);
    var m = k & 63u;
    if (m == 0u) { m = splat_near(i32(x),i32(y)); }
    if (m == 0u) { return; }
    // A real falling strand can be thinner than the pool threshold. Give
    // it a soft trailing edge, without projecting a stream down a dry wall.
    // Tags on half-full cells can alternate between a droplet and empty
    // space. Use a local velocity estimate for the whole strand.
    var down = 0.0;
    var weight = 0.0;
    for (var j = -2; j <= 2; j++) {
        let v = i32(y)+j;
        if (v < 0 || v >= i32(ctl.vh)) { continue; }
        for (var i = -2; i <= 2; i++) {
            let u = i32(x)+i;
            if (u < 0 || u >= i32(ctl.vw)) { continue; }
            let tag_word = atomicLoad(&tag[u32(v)*ctl.vw + u32(u)]);
            if ((tag_word & 63u) != m) { continue; }
            let w = f32((3-abs(j))*(3-abs(i)));
            down -= parts[(tag_word >> 6u)-1u].v.y*w;
            weight += w;
        }
    }
    let fall = smoothstep(FALL_M_S, 3.0, down/max(1.0,weight));
    let pool = smoothstep(ctl.thr-0.04, ctl.thr+0.16, fill);
    let stream = fall * smoothstep(0.04,0.38,fill);
    let cover = max(pool,stream);
    if (cover == 0.0) { return; }
    var depth = 0u;
    for (var j = 1u; j <= 36u; j++) {
        let q = c + j*dy;
        if (q >= npix() || across(q) < ctl.thr) { break; }
        depth += cfg.b;
    }
    let path = min(u32(f32(depth)*(1.0-0.85*fall)),ctl.nramp-1u);
    let tint = bytes_rgb(look[1u + ctl.nmat + slot(m)*ctl.nramp + path]);
    let opacity = 1.0 - exp(-0.65 * extinction(m));
    let rim = (1.0-smoothstep(0.24,0.66,above))*pool;
    let colour = mix(tint, vec3<f32>(1.0), 0.36*rim*(1.0-opacity));
    front_layer(c,c,colour,cover*min(1.0,opacity+0.42*rim+0.14*stream));
}

// The lower bank owns one vertical gap. Mark its supported interior once
// per column. The horizontal sweep in immerse can then check a single word.
// No writer overlaps another span or changes liquid_at's bits.
const POCKET_AT: u32 = 20u;
fn pocket_column(c: u32) {
    let m = liquid_at(c);
    if (m == 0u || c+ctl.vw >= npix() || liquid_at(c+ctl.vw) != 0u) { return; }
    let limit = 64u * cfg.b;
    var roof = 0u;
    for (var j = 1u; j <= 384u; j++) {
        let q = c + j*ctl.vw;
        if (j > 2u*limit || q >= npix() || terrain(q) != 0u || grain_at(q)) { return; }
        let l = liquid_at(q);
        if (l == 0u) { continue; }
        if (l != m) { return; }
        roof = j;
        break;
    }
    if (roof == 0u) { return; }
    for (var j = 1u; j <= 192u; j++) {
        if (j >= roof || j > limit) { break; }
        if (roof-j <= limit) { atomicOr(&dens[edge_at()+c+j*ctl.vw], m << POCKET_AT); }
    }
}

// A sheared bed can leave a tall slit with no particle directly above or
// below. Use the completed grain mask, including the pores filled by drops.
// Only lit grain pixels supply colour. Never extend the mask from this pass.
fn bed_slit(c: u32) {
    let x = c % ctl.vw;
    if (x < 4u || x + 4u >= ctl.vw || c < ctl.vw || c + ctl.vw >= npix()) { return; }
    if (grain_at(c)) { return; }
    if (img[c] != 0u && (img[c] & 0xffffffu) != (look[0] & 0xffffffu)) { return; }
    // A subpixel drop can mark a pore without ever drawing a liquid pixel.
    // Only bridge it with support on both sides and above and below.
    if ((grain_at(c-ctl.vw) || liquid_at(c-ctl.vw) != 0u) && (grain_at(c+ctl.vw) || liquid_at(c+ctl.vw) != 0u) &&
        (grain_at(c-1u) || liquid_at(c-1u) != 0u) && (grain_at(c+1u) || liquid_at(c+1u) != 0u)) {
        front_layer(c, c+ctl.vw, bytes_rgb(img[c+ctl.vw]), 1.0);
        return;
    }
    if ((atomicLoad(&flags[c]) & (SPRAY | LIQUID)) != 0u) { return; }
    if (!grain_at(c-1u) && !grain_at(c+1u) && !grain_at(c-2u) && !grain_at(c+2u)) { return; }
    var src = c;
    var distance = 5;
    for (var side = -1; side <= 1; side += 2) {
        var near = false;
        var support = 0u;
        for (var i = 1; i <= 4; i++) {
            let q = u32(i32(c) + side * i);
            if (terrain(q) != 0u || liquid_at(q) != 0u) { break; }
            if (grain_at(q)) {
                near = true;
                if (i < distance) { src = q; distance = i; }
            }
            if (grain_at(q-ctl.vw)) { support |= 1u; }
            if (grain_at(q+ctl.vw)) { support |= 2u; }
            if (near && support == 3u) { break; }
        }
        if (!near || support != 3u) { return; }
    }
    front_layer(c, src, bytes_rgb(img[src]), 1.0);
}
