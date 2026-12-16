
// ADR 0138. A single physical slice. Only the picture borrows light from the liquid on either side.
// Real liquid pixels are immutable sources. One left bank owns each open span, so writes never race.
// Diffuse skylight through the pool instead of projecting every surface
// irregularity onto the bed. Use immutable path bits, never neighbouring
// output colours. Air, walls and other liquids contribute no samples.
fn pool_colour(c: u32, fl: u32, mat: u32) -> u32 {
    var depth = fl >> PATH_AT;
    // A chamber protruding from a bath interrupts the vertical optical
    // path. Borrow the shallower bank only under its submerged base.
    let roof = c + (depth+3u*cfg.b)*ctl.vw;
    if (depth < 16u*cfg.b && roof < npix() && chamber_pixel(roof)) {
        var banks = vec2<u32>(0u);
        for (var side = 0u; side < 2u; side++) {
            let dir = select(-1,1,side == 1u);
            for (var i = 1u; i <= 100u; i++) {
                let q = u32(i32(c)+dir*i32(i*cfg.b));
                if (q/ctl.vw != c/ctl.vw) { break; }
                if (chamber_pixel(q)) { continue; }
                let flags_q = atomicLoad(&flags[q]);
                if (((flags_q >> LMAT_AT) & 63u) != mat) { break; }
                if (!chamber_pixel(q+roof-c)) {
                    // The curved lip may still have a short path.
                    let outside = u32(i32(q)+dir*i32(4u*cfg.b));
                    if (outside/ctl.vw == c/ctl.vw) {
                        let bank = atomicLoad(&flags[outside]);
                        if (((bank >> LMAT_AT) & 63u) == mat) { banks[side] = bank >> PATH_AT; }
                    }
                    break;
                }
            }
        }
        let bath = min(banks.x,banks.y);
        if (bath > depth) { return look[1u + ctl.nmat + slot(mat)*ctl.nramp + min(bath,ctl.nramp-1u)]; }
    }
    // A column first exposed below the boots can have zero path despite
    // being deep underwater. Use the flanking depth there from the first row.
    let under = ctl.runner_x != 0u && abs(i32(c % ctl.vw) - i32(ctl.runner_x-1u)) <= i32(14u*cfg.b);
    if (depth > 2u * cfg.b || under) {
        // Interpolate between shared samples. A pointwise moving average
        // otherwise carries a dark copy of every edge down the column.
        let x = c % ctl.vw;
        let pitch = 8u * cfg.b;
        let base = x - x % pitch;
        var paths = vec2<u32>(depth);
        for (var side = 0u; side < 2u; side++) {
            let centre = i32(base + side*pitch);
            var sum = 0u;
            var n = 0u;
            for (var k = -3; k <= 3; k++) {
                let u = centre + k * i32(4u * cfg.b);
                if (u < 0 || u >= i32(ctl.vw)) { continue; }
                let other = atomicLoad(&flags[c-x+u32(u)]);
                if (((other >> LMAT_AT) & 63u) != mat) { continue; }
                let path = other >> PATH_AT;
                let weight = 4u - u32(abs(k));
                sum += weight * path;
                n += weight;
            }
            if (n > 0u) { paths[side] = (sum+n/2u)/n; }
        }
        let filtered = mix(f32(paths.x), f32(paths.y), f32(x-base)/f32(pitch));
        let local = select(f32(depth), max(f32(depth), filtered), under);
        let f = smoothstep(2.0, 16.0, local/f32(cfg.b));
        depth = u32(round(mix(f32(depth), filtered, f)));
    }
    return look[1u + ctl.nmat + slot(mat)*ctl.nramp + min(depth,ctl.nramp-1u)];
}

fn liquid_at(c: u32) -> u32 {
    if ((atomicLoad(&dens[edge_at() + c]) & EDGE_LIQUID) == 0u) { return 0u; }
    return (atomicLoad(&flags[c]) >> LMAT_AT) & 63u;
}

fn extinction(m: u32) -> f32 {
    return bitcast<f32>(look[arrayLength(&look) - ctl.nmat + slot(m)]);
}

fn body_at(c: u32) -> bool {
    let t = terrain(c) >> 24u;
    return t > 0u && t < 255u;
}

// A high-contrast broken edge only where the foreground hides the controlled silhouette.
fn locator(c: u32) -> bool {
    let x = c % ctl.vw;
    let y = c / ctl.vw;
    if (((u32(i32(x) + ctl.vx0) / cfg.b + u32(i32(y) + ctl.vy0) / cfg.b) % 7u) >= 4u) { return false; }
    let dx = min(x, cfg.b);
    let dy = min(y, cfg.b) * ctl.vw;
    return (terrain(c - dx) >> 24u) != 253u || (terrain(c + min(ctl.vw - 1u - x, cfg.b)) >> 24u) != 253u ||
           (terrain(c - dy) >> 24u) != 253u || (terrain(c + min(ctl.vh - 1u - y, cfg.b) * ctl.vw) >> 24u) != 253u;
}

// The buried row owns the opaque foreground through relief (ADR 0160).
const BURIED_FRONT: u32 = 1u << 26u;
fn front_layer(c: u32, source: u32, tint: vec3<f32>, alpha: f32) {
    if ((atomicOr(&dens[edge_at()+c], 0x80000u) & BURIED_FRONT) != 0u) { return; }
    let body = terrain(c) >> 24u;
    if (body >= 96u && body < 224u) {
        // Gelatin is composited later in draw.wgsl. The glow pass has finished with this scratch word.
        atomicStore(&dens[c], pack4x8unorm(vec4<f32>(tint, alpha)));
        atomicOr(&dens[edge_at() + c], 0x20000u);
    } else {
        var colour = mix(bytes_rgb(img[c]), tint, alpha);
        if (body == 253u && alpha > 0.94 && locator(c)) {
            colour = select(vec3<f32>(0.93, 0.99, 1.0), vec3<f32>(0.15, 0.06, 0.09), dot(tint, vec3<f32>(0.3,0.6,0.1)) > 0.5);
        }
        img[c] = pack4x8unorm(vec4<f32>(colour, 1.0));
    }
    if (ctl.hdr != 0u) {
        let behind = unpack9e5(atomicLoad(&dens[emit_at()+c]));
        let light = unpack9e5(atomicLoad(&dens[emit_at()+source]));
        atomicStore(&dens[emit_at()+c], pack9e5(mix(behind, light, alpha)));
    }
}

// A submerged grain sees only a local fringe of its neighbouring pool.
// Sample from immutable liquid colours. A pore cannot tint a whole column.
const BED_COVER: u32 = 0x40000u;
fn grain_opacity(c: u32, opacity: f32) -> f32 {
    // Follow the particle seed to keep a continuous sample of the grains visible in opaque liquid.
    let g = atomicLoad(&tag[2u*npix()+c]);
    let seed = select(0u, (parts[max(g,1u)-1u].m >> 16u) & 255u, g != 0u);
    return select(opacity, 0.54, opacity > 0.94 && seed > 185u);
}

fn grain_at(c: u32) -> bool {
    return ((atomicLoad(&flags[c]) >> GRAIN_AT) & 63u) != 0u;
}

fn cover_bed(c: u32) {
    if (!grain_at(c) || terrain(c) != 0u) { return; }
    let x = c % ctl.vw;
    let spread = 2u * cfg.b;
    if (x < spread || x + spread >= ctl.vw) { return; }
    for (var j = 1u; j <= 36u; j++) {
        if (j > 12u * cfg.b) { break; }
        let q = c + j * ctl.vw;
        let above = q + 3u * cfg.b * ctl.vw;
        if (above >= npix() || terrain(q) != 0u) { break; }
        if (grain_at(q)) { continue; }
        let m = liquid_at(q);
        if (m == 0u || liquid_at(above) != m || liquid_at(above-spread) != m || liquid_at(above+spread) != m) { break; }
        // A shallow optical path attenuates into packed matter. Choose a
        // nearby sample along the interface, keeping the sky rays local.
        let fade = 1.0 - smoothstep(1.0, 12.0, f32(j-1u) / f32(cfg.b));
        let opacity = 1.0 - exp(-0.65 * extinction(m));
        let tint = (bytes_rgb(img[above-spread]) + 2.0*bytes_rgb(img[q]) + bytes_rgb(img[above+spread])) * 0.25;
        front_layer(c, q, tint, fade * grain_opacity(c, select(opacity, 1.0, opacity>0.94)));
        atomicOr(&dens[edge_at()+c], BED_COVER);
        break;
    }
}

// A ring or abutment can cut the horizontal sightline to both banks.
// Use the water on either side of a thin deck, never a distant free surface.
fn deck_bank(c: u32, step_y: i32) -> u32 {
    let stride = i32(ctl.vw) * step_y;
    for (var side = 0u; side < 3u; side++) {
        var x = c;
        // At a junction, sample along the same deck away from the wall.
        if (side != 0u) {
            let dx = select(-1,1,side==2u);
            for (var k = 0u; k < 8u*cfg.b; k++) {
                let next = u32(i32(x)+dx);
                if (next/ctl.vw != c/ctl.vw || (terrain(next)>>24u) != 254u) { break; }
                x = next;
            }
            if (x == c) { continue; }
        }
        var gap_px = 0u;
        for (var i = 1u; i <= 32u*cfg.b; i++) {
            let q = u32(i32(x) + i32(i)*stride);
            let next = u32(i32(q)+stride);
            if (q >= npix() || next >= npix()) { return c; }
            let t = terrain(q) >> 24u;
            if (t == 254u) { continue; }
            if (t == 255u) { break; }
            if (t != 0u || grain_at(q)) { return c; }
            let m = liquid_at(q);
            if (m == 0u && gap_px < 2u*cfg.b) { gap_px++; continue; }
            // A pressure margin at a curved wall may be only one pixel
            // deep. The far face must independently confirm this liquid.
            if (m != 0u) { return q; }
            break;
        }
    }
    return c;
}

fn wet_deck(c: u32) -> bool {
    let above = deck_bank(c, 1);
    if (above == c) { return false; }
    let below = deck_bank(c, -1);
    let m = liquid_at(above);
    if (below == c || liquid_at(below) != m) { return false; }
    let opacity = 1.0 - exp(-0.65 * extinction(m));
    let f = f32(c-below) / f32(above-below);
    let tint = mix(bytes_rgb(img[below]), bytes_rgb(img[above]), f);
    front_layer(c, select(below, above, f > 0.5), tint, select(opacity, 1.0, opacity > 0.94));
    atomicOr(&dens[edge_at()+c], BED_COVER);
    return true;
}

// Falling sheet over a body. Trace to an actual descending column, stopping at fixed ground,
// grains or a gap. A narrow stream leaves the rest of the body in front of the falling water.
@compute @workgroup_size(256)
fn curtain(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= npix() || ctl.mode != 0u) { return; }
    if (!body_at(c)) { volume_column(c); cover_bed(c); return; }
    if (chamber_pixel(c)) {
        let grain_index = atomicLoad(&tag[3u*npix()+c]);
        if (grain_index == 0u || grain_index > P.np) { close_water(c); return; }
        let m = parts[grain_index-1u].m;
        let colour = scorched(look[grains()+slot(m & 0xffffu)*256u+((m>>16u)&255u)],(m>>24u)&15u);
        front_layer(c,c,bytes_rgb(wetted(colour,state[grain_index-1u].w)),1.0);
        return;
    }
    if ((terrain(c) >> 24u) == 254u && wet_deck(c)) { return; }
    var gap_px = 0u;
    for (var k = 1u; k <= 120u; k++) {
        let q = c + k * ctl.vw;
        if (q >= npix() || k > 40u * cfg.b) { break; }
        if (body_at(q)) {
            let a = terrain(c) >> 24u;
            let b = terrain(q) >> 24u;
            if (a != b && (a >= 224u || (a >> 5u) != (b >> 5u))) { break; }
            gap_px = 0u; continue;
        }
        if (terrain(q) != 0u || ((atomicLoad(&flags[q]) >> GRAIN_AT) & 63u) != 0u) { break; }
        gap_px++;
        if (gap_px > 5u * cfg.b) { break; }
        let m = liquid_at(q);
        if (m == 0u) { continue; }
        let above = q + min(ctl.vh - 1u - q / ctl.vw, 5u * cfg.b) * ctl.vw;
        if ((atomicLoad(&flags[q]) & FALLING) != 0u || (liquid_at(above) == m && (atomicLoad(&flags[above]) & FALLING) != 0u)) {
            let ripple = sin(0.85 * f32(c / ctl.vw) / f32(cfg.b) + 14.0 * ctl.clock);
            let opacity = 1.0 - exp(-extinction(m) * (0.64 + 0.18 * ripple));
            front_layer(c, q, bytes_rgb(img[q]), opacity);
        }
        break;
    }
}

@compute @workgroup_size(256)
fn immerse(@builtin(global_invocation_id) id: vec3<u32>) {
    let a = idx(id);
    if (a >= npix() || ctl.mode != 0u) { return; }
    let m = liquid_at(a);
    let room = ctl.vw - 1u - a % ctl.vw;
    if (m == 0u || room < 2u || liquid_at(a+1u) != 0u) { return; }
    var span = 0u;
    var air_run = 0u;
    var longest = 0u;
    var moving_face = false;
    var solids = 0u;
    for (var j = 1u; j <= 768u; j++) {
        // A fully submerged bridge can be longer than the usual wake.
        if (j > min(room, 256u * cfg.b)) { break; }
        let c = a+j;
        let l = liquid_at(c);
        if (l != 0u) {
            if (l == m) { span = j; }
            break;
        }
        let kind = terrain(c) >> 24u;
        if (kind == 255u || kind == 252u) { return; }
        // A passing sprite can split a shallow trough. Do not draw
        // individual scanlines across the air behind a moving face.
        moving_face = moving_face || kind == 254u || kind == 253u;
        // A pressure face can leave a one-pixel slit. Count only pixels
        // directly between a moving mask and this same pool as supported.
        var support = terrain(c) != 0u || grain_at(c);
        if (!support && c >= ctl.vw && c + ctl.vw < npix()) {
            support = (body_at(c+ctl.vw) && liquid_at(c-ctl.vw) == m) ||
                      (body_at(c-ctl.vw) && liquid_at(c+ctl.vw) == m);
            if (support && ((terrain(c+ctl.vw)>>24u) == 253u || (terrain(c-ctl.vw)>>24u) == 253u)) { moving_face = true; }
        }
        if (support) {
            solids++;
            air_run = 0u;
        } else {
            air_run++;
            longest = max(longest, air_run);
            if (longest > 96u * cfg.b) { return; }
        }
    }
    if (span < 2u || (span > 128u * cfg.b && span - solids > 6u * cfg.b)) { return; }
    if (solids > 0u && longest > select(32u,2u,moving_face) * cfg.b) { return; }
    let b = a+span;
    let mid = a + span / 2u;
    let below = min(mid / ctl.vw, 8u * cfg.b) * ctl.vw;
    // Two splashes above a pool must not bridge a wide air gap. A wake
    // without a displacing object needs a nearby, continuous pool underneath.
    let shallow = min(mid / ctl.vw, 3u * cfg.b) * ctl.vw;
    let cavity = solids == 0u && (span > 12u * cfg.b || liquid_at(mid-shallow) != m || liquid_at(mid-below) != m);
    if (cavity) {
        for (var j = 1u; j <= 768u; j++) {
            if (j >= span) { break; }
            let c = a+j;
            if ((atomicLoad(&dens[edge_at()+c]) >> POCKET_AT) != m) { continue; }
            let tint = mix(bytes_rgb(img[a]), bytes_rgb(img[b]), f32(j)/f32(span));
            let bubble = bhash(i32(c%ctl.vw),i32(c/ctl.vw),0x825a1u);
            front_layer(c,a,tint*select(0.97,1.18,bubble<0.025),1.0);
        }
        return;
    }
    var wake = longest <= 32u * cfg.b && liquid_at(mid-below) == m;
    if (wake) {
        for (var j = 1u; j <= 24u; j++) {
            if (j * ctl.vw >= below) { break; }
            let q = mid - j * ctl.vw;
            if ((terrain(q) >> 24u) == 255u || grain_at(q)) { wake = false; break; }
        }
    }
    // A detached sheet cannot wet an island across a dry gap on either flank.
    let centre = terrain(mid) >> 24u;
    let chamber = centre >= 96u && centre < 224u;
    // A thin air slit or a few grains against a chamber should not remove
    // a whole row of foreground. Require a pool on both sides of the slit.
    let lift = 4u * cfg.b * ctl.vw;
    let submerged = chamber && b + lift < npix() && liquid_at(a+lift) == m && liquid_at(b+lift) == m;
    if (!wake && (solids == 0u || longest > select(2u,6u,submerged) * cfg.b)) { return; }
    // A held or newly painted pool can surround a dry silhouette before
    // any particle has entered its section. Only borrow colour at depth.
    let head = 16u * cfg.b * ctl.vw;
    let deep_bath = chamber && b+head < npix() && liquid_at(a+head) == m && liquid_at(b+head) == m;
    let left = bytes_rgb(img[a]);
    let right = bytes_rgb(img[b]);
    // Beer-Lambert opacity for a foreground path of 0.65 m. Treat optically thick pools as opaque.
    let opacity = 1.0 - exp(-0.65 * extinction(m));
    let opaque = opacity > 0.94;
    let margin = 2u * cfg.b;
    // Two water pockets surrounded by packed grains are not a pool.
    let bed = 4u*cfg.b*ctl.vw;
    let trapped = a >= bed && b+bed < npix() &&
        grain_at(a-bed) && grain_at(a+bed) && grain_at(b-bed) && grain_at(b+bed);
    let flanked = !trapped && a % ctl.vw >= margin && b % ctl.vw + margin < ctl.vw &&
        liquid_at(a-margin) == m && liquid_at(b+margin) == m;
    for (var j = 1u; j <= 768u; j++) {
        if (j >= span) { break; }
        let c = a+j;
        let f = f32(j) / f32(span);
        if ((terrain(c) >> 24u) == 254u && (atomicLoad(&dens[edge_at()+c]) & BED_COVER) != 0u) { continue; }
        // Preserve the moving contour. A deep bath can supply the missing
        // foreground only where the local sheet has no sample.
        if (chamber_pixel(c) && !opaque && (!deep_bath || (atomicLoad(&dens[edge_at()+c]) & 0x20000u) != 0u)) { continue; }
        let grain_here = grain_at(c);
        var alpha = select(opacity, 1.0, opaque);
        if (grain_here) {
            if (!flanked || (atomicLoad(&dens[edge_at()+c]) & BED_COVER) != 0u) { continue; }
            let reach = f32(min(j, span-j)) / f32(cfg.b);
            if (reach >= 18.0) { continue; }
            atomicOr(&dens[edge_at()+c], BED_COVER);
            alpha = grain_opacity(c, alpha) * (1.0 - smoothstep(10.0, 18.0, reach));
        } else if (terrain(c) == 0u) {
            // Preserve enclosed cavities. Round off small open dimples, leaving a dark, shallow wake.
            if (!opaque) {
                alpha = 0.98 - 0.19 * 4.0 * f * (1.0 - f);
            }
        }
        front_layer(c, select(a,b,f>0.5), mix(left, right, f), alpha);
    }
}

// ADR 0139. Look for a pile touching this row, never through a wall or another
// object. Up to six pairs of play pixels above the contact give local cover.
fn bank(c: u32, step_x: i32, reach: u32, gap_limit: u32) -> vec2<u32> {
    let x = c % ctl.vw;
    let room = select(x, ctl.vw - x - 1u, step_x > 0);
    var best = vec2<u32>(c, 0u);
    var gap_px = 0u;
    for (var j = 1u; j <= 168u; j++) {
        if (j > min(room, reach * cfg.b)) { break; }
        let q = u32(i32(c) + step_x * i32(j));
        let t = terrain(q) >> 24u;
        if (t != 0u) {
            let own = terrain(c) >> 24u;
            if (t >= 254u || (t == 253u) != (own == 253u) || (own < 224u && (t >> 5u) != (own >> 5u))) { break; }
            continue;
        }
        if (!grain_at(q)) {
            gap_px++;
            if (gap_px > gap_limit * cfg.b) { break; }
            continue;
        }
        // Sample across the bank rather than following a single column of
        // pores, or stopping under an overhanging arm. Ignore isolated grains.
        var src = q;
        var width = 0u;
        for (var i = 1u; i <= 7u; i++) {
            if (j+i*cfg.b > room) { break; }
            let k = u32(i32(q) + step_x * i32(i*cfg.b));
            if (terrain(k) != 0u) { break; }
            if (grain_at(k)) { src = k; width++; }
        }
        if (width < 2u) {
            gap_px++;
            if (gap_px > gap_limit * cfg.b) { break; }
            continue;
        }
        var depth = 0u;
        for (var i = 1u; i <= 6u; i++) {
            let above = src + i * 2u * cfg.b * ctl.vw;
            if (above >= npix() || terrain(above) != 0u) { break; }
            if (!grain_at(above) && !grain_at(above-cfg.b*ctl.vw) &&
                !grain_at(u32(i32(above) - step_x * i32(cfg.b)))) { break; }
            depth++;
        }
        // A loose grain at a boot can precede the supported bank. The
        // row pass needs the latter to cover a fully buried silhouette.
        if (gap_limit <= 6u || depth >= 5u) { return vec2<u32>(src, depth); }
        if (best.x == c || depth > best.y) { best = vec2<u32>(src, depth); }
    }
    return best;
}

// Only read lit, non-body grain pixels here. The preceding liquid passes have
// already coloured submerged grains. The stable seed keeps the crest granular.
@compute @workgroup_size(256)
fn bury(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= npix() || ctl.mode != 0u) { return; }
    let t = terrain(c) >> 24u;
    if (t == 0u) { bed_slit(c); return; }
    if (t != 253u && (t < 96u || t >= 224u)) { return; }
    let reach = select(56u, 26u, t == 253u);
    let l = bank(c, -1, reach, 6u);
    let r = bank(c, 1, reach, 6u);
    if (max(l.y, r.y) == 0u) { return; }
    let x = i32(c % ctl.vw) + ctl.vx0;
    let y = i32(c / ctl.vw) + ctl.vy0;
    let seed = bhash(x, y, 0x65d200ceu);
    let both = l.x != c && r.x != c;
    var src = select(r.x, l.x, l.y > r.y || (l.y == r.y && seed < 0.5));
    var level = f32(l.y+r.y) * 0.5;
    if (!both) {
        // A single bank tapers over the near flank, leaving the far side dry.
        let distance = f32(abs(i32(src)-i32(c))) / f32(cfg.b);
        level = f32(max(l.y,r.y)) - max(0.0, distance - 7.0) * 0.56;
    }
    if (level <= 0.0) { return; }
    let alpha = smoothstep(0.0, 5.0, level + seed - 0.5);
    let noise = bhash(x, y, 0x27d4eb2fu) - 0.5;
    let offset = min(u32(abs(i32(src) - i32(c))) - 1u, u32(seed * 6.0 * f32(cfg.b)));
    let sample_x = i32(src) + select(-1, 1, src < c) * i32(offset);
    if (grain_at(u32(sample_x))) { src = u32(sample_x); }
    let colour = clamp(bytes_rgb(img[src]) * (1.0 + 0.06 * noise), vec3<f32>(0.0), vec3<f32>(1.0));
    // Patches of sparse sediment settle in front of the wet chamber.
    // Keep the liquid underneath instead of replacing it with a weak tint.
    if (t != 253u && (atomicLoad(&dens[edge_at()+c]) & 0x20000u) != 0u) {
        let water = unpack4x8unorm(atomicLoad(&dens[c]));
        let opacity = alpha + (1.0-alpha)*water.a;
        let combined = mix(water.rgb, colour, alpha/max(0.001,opacity));
        front_layer(c, src, combined, opacity);
    } else {
        front_layer(c, src, colour, alpha);
    }
}

// A wet bed can lose both its continuous sand and liquid masks at the
// soles. Find loose matter under sediment on each flank of this sprite row.
fn wet_bank(edge: u32, dir: i32) -> u32 {
    let x = edge % ctl.vw;
    let room = select(x, ctl.vw - x - 1u, dir > 0);
    var source = edge;
    var grains = 0u;
    var filled = 0u;
    for (var i = 1u; i <= 26u; i++) {
        if (i * cfg.b > room) { break; }
        let q = u32(i32(edge) + dir * i32(i * cfg.b));
        if (terrain(q) != 0u) { break; }
        // The completed liquid curtain can cover a pore between samples.
        // Count its drawn pixels as well as the original particles.
        if ((img[q] >> 24u) >= 254u && (img[q] & 0xffffffu) != (look[0] & 0xffffffu)) {
            filled++;
            source = q;
        }
        let above = q + 14u * cfg.b * ctl.vw;
        if (above < npix() && grain_at(above)) { grains++; }
        if (filled >= 6u && grains >= 3u) { return source; }
    }
    return edge;
}

fn wet_gaps(left: u32, right: u32) {
    let a = wet_bank(left, -1);
    if (a == left) { return; }
    let b = wet_bank(right, 1);
    if (b == right) { return; }
    for (var i = 1u; i < 264u; i++) {
        if (a+i >= b) { break; }
        let t = terrain(a+i) >> 24u;
        if (t != 0u && t != 253u) { return; }
    }
    let ca = bytes_rgb(img[a]);
    let cb = bytes_rgb(img[b]);
    for (var i = 1u; i < 264u; i++) {
        let q = a + i;
        if (q >= b) { break; }
        if ((img[q] >> 24u) >= 254u && (img[q] & 0xffffffu) != (look[0] & 0xffffffu)) { continue; }
        let f = f32(i) / f32(b-a);
        front_layer(q, select(a,b,f>0.5), mix(ca,cb,f), 1.0);
    }
}

// Trapped liquid can split one horizontal row of an otherwise continuous
// bed. Require sand above and below on both flanks before closing the seam.
// Use immutable grain flags off-row and take the lit colour on this row.
fn sediment_bank(mid: u32, dir: i32) -> u32 {
    let x = mid % ctl.vw;
    let room = select(x, ctl.vw - x - 1u, dir > 0);
    let dy = 4u * cfg.b * ctl.vw;
    if (mid < dy || mid+dy >= npix()) { return mid; }
    var src = mid;
    var supported = 0u;
    for (var i = 14u; i <= 28u; i++) {
        if (i*cfg.b > room) { break; }
        let q = u32(i32(mid) + dir*i32(i*cfg.b));
        if (terrain(q) != 0u) { break; }
        if (grain_at(q-dy) && grain_at(q+dy)) { supported++; }
        if (grain_at(q) && (atomicLoad(&dens[edge_at()+q]) & BED_COVER) == 0u) { src = q; }
        if (supported >= 6u && src != mid) { return src; }
    }
    return mid;
}

// Resolve one row across the whole sprite, including the space between boots.
// Small liquid pockets between limbs have their own column depths and cannot
// supply the colour of an uninterrupted foreground pool. Read the outer banks
// before writing any pixel. Adjacent rows never sample one another's colours.
@compute @workgroup_size(64)
fn runner_row(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= ctl.vh || ctl.mode != 0u || ctl.runner_x == 0u) { return; }
    let row = id.x * ctl.vw;
    let mid = ctl.runner_x - 1u;
    wading_gaps(row+mid);
    let start = row + mid - min(mid, 18u * cfg.b);
    let stop = row + min(ctl.vw, mid + 18u * cfg.b + 1u);
    var left = stop;
    var right = start;
    for (var i = 0u; i < 109u; i++) {
        let c = start + i;
        if (c >= stop) { break; }
        if ((terrain(c) >> 24u) == 253u) {
            left = min(left, c);
            right = c;
        }
    }
    if (left > right) {
        // The soles can lift clear of the last broken row of water.
        let up = 4u * cfg.b * ctl.vw;
        if (row + up >= npix()) { return; }
        for (var i = 0u; i < 109u; i++) {
            let c = start + i;
            if (c >= stop) { break; }
            if ((terrain(c+up) >> 24u) == 253u) {
                left = min(left, c);
                right = c;
            }
        }
        if (left <= right) { wet_gaps(left, right); }
        return;
    }
    wet_gaps(left, right);
    let l = bank(left, -1, 20u, 11u);
    let r = bank(right, 1, 20u, 11u);
    var buried = min(l.y,r.y) >= 4u && l.y+r.y >= 10u;
    var a = l.x;
    var b = r.x;
    if (!buried) {
        let centre = row + mid;
        let lo = sediment_bank(centre, -1);
        let hi = sediment_bank(centre, 1);
        if (lo < left && hi > right) {
            buried = true;
            a = lo;
            b = hi;
        }
    }
    if (buried) {
        // Start outside the full shoulder width even on a narrow helmet row.
        // A pocket may have tinted the first few grains on either flank.
        for (var i = 0u; i <= 24u; i++) {
            if (i > 8u * cfg.b) { break; }
            let offset = 15u * cfg.b + i;
            let lo = row + mid - min(mid, offset);
            let hi = row + min(ctl.vw-1u, mid + offset);
            if (lo < a && grain_at(lo) && (atomicLoad(&dens[edge_at()+lo]) & BED_COVER) == 0u) { a = lo; }
            if (hi > b && grain_at(hi) && (atomicLoad(&dens[edge_at()+hi]) & BED_COVER) == 0u) { b = hi; }
        }
    } else {
        if (left == row || right+1u >= row+ctl.vw) { return; }
        a = left-1u;
        b = right+1u;
        let m = liquid_at(a);
        if (m == 0u || liquid_at(b) != m || extinction(m) * 0.65 <= 2.814) { return; }
        for (var i = 0u; i < 12u; i++) {
            if (i >= 4u * cfg.b) { break; }
            if (a > row && liquid_at(a-1u) == m) { a--; }
            if (b+1u < row+ctl.vw && liquid_at(b+1u) == m) { b++; }
        }
    }
    let ca = bytes_rgb(img[a]);
    let cb = bytes_rgb(img[b]);
    for (var i = 1u; i <= 270u; i++) {
        let q = a+i;
        if (q >= b) { break; }
        let t = terrain(q) >> 24u;
        if (t != 0u && t != 253u) { return; }
        if (!buried && grain_at(q)) { return; }
    }
    for (var i = 1u; i <= 270u; i++) {
        let q = a+i;
        if (q >= b) { break; }
        let f = f32(i) / f32(b-a);
        if (buried) {
            if (grain_at(q) && (atomicLoad(&dens[edge_at()+q]) & BED_COVER) == 0u) { continue; }
            let shade = 0.85 + 0.30 * bhash(i32(q % ctl.vw) + ctl.vx0, i32(id.x) + ctl.vy0, 0x27d4eb2fu);
            front_layer(q, select(a,b,f>0.5), mix(ca,cb,f) * shade, 1.0);
            atomicOr(&dens[edge_at()+q], BURIED_FRONT);
        } else {
            front_layer(q, select(a,b,f>0.5), mix(ca,cb,f), 1.0);
        }
    }
}
