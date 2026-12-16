// One optical section, after the solver. Keep the liquid and grain ids
// separate even when their table indices coincide.
const POCKET_AT: u32 = 20u;
const ROOF: u32 = 65536u;
fn medium(c: u32) -> u32 {
    if (terrain(c) != 0u) { return 0u; }
    let grain_id = (atomicLoad(&flags[c]) >> GRAIN_AT) & 63u;
    if (grain_id != 0u) { return grain_id + 64u; }
    return liquid_at(c);
}

fn section(c: u32) -> u32 { return atomicLoad(&tag[3u*npix()+c]); }

// During curtain save the source colour before any foreground. Each
// exposed floor owns the air cells above it up to the next material.
fn volume_column(c: u32) {
    var m = medium(c);
    let rock = m == 0u;
    if (rock) {
        if ((terrain(c) >> 24u) != 255u) { return; }
    } else {
        atomicOr(&tag[3u*npix()+c], img[c] & 0xffffffu);
        if (c+ctl.vw < npix() && medium(c+ctl.vw) == m) { return; }
        // Signed relief at a fixed height. Only the top of a contiguous run
        // writes its depth byte, so a hollow can sample shoulders in O(1).
        for (var j = 0u; j < 192u; j++) {
            if (j >= 64u*cfg.b || j*ctl.vw > c || medium(c-j*ctl.vw) != m) { break; }
            atomicOr(&tag[3u*npix()+c-j*ctl.vw], (j+1u)<<24u);
        }
    }
    if (c+ctl.vw >= npix() || terrain(c+ctl.vw) != 0u || medium(c+ctl.vw) != 0u) { return; }
    let limit = 64u*cfg.b;
    var stop = 1u;
    var roof = false;
    for (var j = 1u; j <= 384u; j++) {
        let q = c+j*ctl.vw;
        if (j > select(2u*limit,limit,rock) || q >= npix() || terrain(q) != 0u) { break; }
        let other = medium(q);
        if (other != 0u) {
            // A cut to rock borrows the id of a packed grain roof.
            // Look past sparse grains of that material only, stopping
            // the writable span at the first occupied cell.
            if (rock) {
                if (other <= 64u || (m != 0u && m != other)) { return; }
                m = other;
            }
            // An isolated grain or spray above the bed is not a roof.
            let top = q + 2u*cfg.b*ctl.vw;
            roof = other == m && top < npix() && medium(top) == m &&
                q%ctl.vw >= cfg.b && q%ctl.vw+cfg.b < ctl.vw &&
                medium(q-cfg.b) == m && medium(q+cfg.b) == m;
            if (!rock || roof) { break; }
        } else if (!rock || m == 0u) {
            stop = j+1u;
        }
    }
    if (rock && !roof) { return; }
    // A jet passing above the lake is not the roof of a bubble.
    // For a tall pocket require water on both sides of the air.
    if (roof && m < 64u && stop > 7u*cfg.b) {
        let mid = c+(stop/2u)*ctl.vw;
        let reach = 12u*cfg.b;
        let x = mid%ctl.vw;
        roof = x >= reach && x+reach < ctl.vw &&
            medium(mid-reach) == m && medium(mid+reach) == m;
    }
    for (var j = 1u; j <= 192u; j++) {
        if (j >= stop || j > limit) { break; }
        let enclosed = roof && stop-j <= limit;
        let q = c+j*ctl.vw;
        atomicStore(&tag[3u*npix()+q], m | (j << 8u) | select(0u, ROOF, enclosed));
        if (m < 64u && enclosed) { atomicOr(&dens[edge_at()+q], m << POCKET_AT); }
    }
}

fn fleck(c: u32) -> f32 {
    return bhash(i32(c%ctl.vw)+ctl.vx0, i32(c/ctl.vw)+ctl.vy0, 0x825a1u);
}

// A weighted cross blurs occupancy without carrying colour or opacity
// between materials. Preserve the centre of thin strands and loose drops.
fn thickness(c: u32, m: u32) {
    let d = cfg.b;
    let x = c%ctl.vw;
    if (x < 4u*d || x+4u*d >= ctl.vw || c < 4u*d*ctl.vw || c+4u*d*ctl.vw >= npix()) { return; }
    let v = d*ctl.vw;
    // A sealed ceiling has no exposed meniscus. Keep the borrowed ramp.
    if (m < 64u && terrain(c+ctl.vw) != 0u) { return; }
    let l = medium(c-d) == m;
    let r = medium(c+d) == m;
    let b = medium(c-v) == m;
    let t = medium(c+v) == m;
    let wide = medium(c-4u*d) == m && medium(c+4u*d) == m;
    let tall = medium(c-4u*v) == m && medium(c+4u*v) == m;
    let occupancy = f32(u32(l)+u32(r)+u32(b)+u32(t)+u32(wide)+u32(tall))/6.0;
    let fall = (atomicLoad(&flags[c]) & FALLING) != 0u;
    if (occupancy == 1.0 && !fall) { return; }
    var colour = bytes_rgb(img[c]);
    let thin = 1.0-occupancy;
    var alpha = 1.0;
    if (m > 64u) {
        colour *= 1.0 - thin*select(0.15,-0.09,!t);
    } else {
        let transmission = exp(-0.65*extinction(m));
        colour = mix(colour,vec3<f32>(0.82,0.95,1.0),0.18*thin*transmission);
        let exposed = (!l && terrain(c-d) == 0u) || (!r && terrain(c+d) == 0u);
        let beside = body_at(c-d) || body_at(c+d) || body_at(c-v) || body_at(c+v);
        if (fall && exposed && !beside && !wide && ctl.clear != 0u) {
            // Splash opacity applies to free spray. In a pool a falling
            // particle still has the bank behind it, including at a boot.
            let margin = 16u*d;
            let mid = c-x+ctl.runner_x-1u;
            let submerged = ctl.runner_x > margin && ctl.runner_x+margin < ctl.vw &&
                abs(i32(c)-i32(mid)) < i32(margin) &&
                medium(mid-margin+2u*v) == m && medium(mid+margin+2u*v) == m;
            if (!submerged) { alpha -= 0.48*thin*thin*transmission; }
        }
        // A descending sheet meeting a broad, supported pool. Break
        // the bright lip into bubbles below the impact.
        if (fall && b && medium(c-4u*v-4u*d) == m && medium(c-4u*v+4u*d) == m) {
            let foam = select(0.0,0.52, fleck(c) < select(0.019,0.67,!wide || !t));
            colour = mix(colour,vec3<f32>(0.92,0.98,1.0),foam*transmission);
            alpha = 1.0;
        }
    }
    img[c] = pack4x8unorm(vec4<f32>(colour*alpha, alpha));
}

fn rise_at(c: u32, m: u32) -> f32 {
    if (medium(c) != m) { return 0.0; }
    return f32(section(c)>>24u);
}

fn powder_tint(m: u32, c: u32) -> vec3<f32> {
    return bytes_rgb(look[grains()+slot(m-65u)*256u+u32(255.0*fleck(c))]);
}

// A bank can be a few rows below this scanline. Only use that extension
// to interpolate a crest across an actual silhouette.
fn bank_source(c: u32) -> u32 {
    if (medium(c) != 0u) { return c; }
    let dist = (section(c)>>8u)&255u;
    if (dist == 0u || dist > 10u*cfg.b) { return c; }
    let q = c-dist*ctl.vw;
    let k = medium(q);
    if (suspension(k)) { return c; }
    let r = 3u*cfg.b;
    if (c%ctl.vw < r || c%ctl.vw+r >= ctl.vw) { return c; }
    // A ledge needs backing. Ignore the exposed lip along a curved wall.
    if ((medium(q-r) != k || medium(q-r+ctl.vw) == k) &&
        (medium(q+r) != k || medium(q+r+ctl.vw) == k)) { return c; }
    return q;
}

fn rooted(c: u32, m: u32) -> bool {
    if (medium(c) != m) { return false; }
    for (var j = 1u; j <= 72u; j++) {
        if (j > 24u*cfg.b || c < j*ctl.vw) { break; }
        let q = c-j*ctl.vw;
        if (terrain(q) != 0u) { return true; }
        if (medium(q) == 0u) { return false; }
    }
    return true;
}

// A pore painted by filled() has a colour but no grain of its own.
// It must not divide one span into two unsupported half-spans.
fn contact_id(c: u32) -> u32 {
    let m = medium(c);
    if (suspension(m)) {
        let base = select(0u,2u*npix(),m > 64u);
        if (atomicLoad(&tag[base+c]) == 0u) { return 0u; }
    }
    return m;
}

fn suspension(m: u32) -> bool {
    let id = select(m,m-65u,m > 64u);
    return id != 0u && look[arrayLength(&look)-2u*ctl.nmat+slot(id)] != 0u;
}

fn piece_in(k: u32, liquid: u32) -> bool {
    return k > 65u && liquid > 0u && liquid < 64u &&
        look[arrayLength(&look)-2u*ctl.nmat+slot(liquid)] == k-65u;
}

fn bridge(a: u32, source: u32, id: u32) {
    var src = source;
    var m = id;
    let room = ctl.vw-1u-a%ctl.vw;
    var span = 0u;
    var object = false;
    var vessel = false;
    var board = false;
    var air = 0u;
    var longest = 0u;
    var chamber = false;
    var end = 0u;
    for (var j = 1u; j <= 768u; j++) {
        if (j > min(room,256u*cfg.b)) { return; }
        let c = a+j;
        let kind = terrain(c)>>24u;
        if (kind == 255u) { return; }
        if (kind != 0u) {
            // A vessel cannot supply a foreground bank across clear air.
            // Only check the outside lips. A vessel can be hollow.
            if (!object && kind == 252u && air > 4u*cfg.b) { return; }
            object = true;
            vessel = vessel || kind == 252u;
            board = board || kind == 254u;
            air = 0u;
            chamber = chamber || chamber_pixel(c);
            continue;
        }
        let other = bank_source(c);
        let k = contact_id(other);
        if (k != 0u && vessel && air > 4u*cfg.b) { return; }
        if (medium(c) == 0u) { air++; longest = max(longest,air); }
        else { air = 0u; }
        if (k == 0u) { continue; }
        end = other;
        if (k != m) {
            if (!object || src != a || end != c) { return; }
            // A filtered contact can inherit the id from the row above.
            // Require agreement *across* the span at this exact height.
            let pad = 4u*cfg.b;
            let lo = a-min(a%ctl.vw,pad);
            let hi = c+min(room-j,pad);
            let l = medium(lo);
            let r = medium(hi);
            if (l == r && l != 0u && (l == m || l == k)) {
                src = lo; end = hi; m = l;
            } else if (!piece_in(k,m) && !piece_in(m,k)) { return; }
        }
        span = j; break;
    }
    let b = a+span;
    let lifted = source != a || end < b;
    if (span < 2u || !object || (source != a && end < b)) { return; }
    let pad = 4u*cfg.b;
    // The wake pass owns a wide depression beside a moving crate.
    if (board && !vessel && m < 64u && !chamber && longest > 2u*cfg.b) { return; }
    // Thick banks against a suspended platform can be held above ground.
    let paired = m > 64u && src == a && end == b && (terrain(a+1u)>>24u) == 254u &&
        (terrain(b-1u)>>24u) == 254u && src%ctl.vw >= pad && end%ctl.vw+pad < ctl.vw &&
        medium(src-pad) == m && medium(end+pad) == m;
    if (!paired && src%ctl.vw >= pad && end%ctl.vw+pad < ctl.vw) {
        let left_bank = rooted(src-pad,m) || rooted(src,m);
        let right_bank = rooted(end+pad,m) || rooted(end,m);
        if ((!left_bank && !right_bank) || ((board || vessel) && m > 64u && !suspension(m) && left_bank != right_bank)) { return; }
    }
    let powder = m > 64u;
    if (chamber && !powder) { return; }
    let left = max(1.0,rise_at(src,m)) - 0.5 - f32(a/ctl.vw-src/ctl.vw);
    let right = max(1.0,rise_at(end,m)) - 0.5 - f32(b/ctl.vw-end/ctl.vw);
    var alpha = 1.0;
    if (!powder) { alpha = 1.0-exp(-0.65*extinction(m)); }
    // The first column next to a curved wall often restarts its depth
    // ramp. Sample outside that lip to avoid a bright stripe at each step.
    let margin = 10u*cfg.b;
    let lo = src-min(src%ctl.vw,margin);
    let hi = end+min(ctl.vw-1u-end%ctl.vw,margin);
    let l = select(src,lo,rise_at(lo,m) > rise_at(src,m));
    let r = select(end,hi,rise_at(hi,m) > rise_at(end,m));
    if (powder && !suspension(m) && (medium(lo) != m || medium(hi) != m) &&
        (medium(src-min(src%ctl.vw,pad)) != m || medium(end+min(ctl.vw-1u-end%ctl.vw,pad)) != m)) { return; }
    for (var j = 1u; j <= 768u; j++) {
        if (j >= span) { break; }
        let f = f32(j)/f32(span);
        let head = mix(left,right,f);
        if (head < 0.0) { continue; }
        // At direct contact the two grain banks already supply the
        // feathered crest (ADR 0139). Keep that short optical path.
        if (powder && head < f32(10u*cfg.b) && (terrain(a+1u)>>24u) == 253u &&
            (terrain(b-1u)>>24u) == 253u && (terrain(a+j)>>24u) == 253u) { continue; }
        let c = a+j;
        if (!powder && body_at(c) && (atomicLoad(&dens[edge_at()+c]) & 0x80000u) != 0u) { continue; }
        var tint = mix(bytes_rgb(section(l)), bytes_rgb(section(r)), f);
        if (!powder && lifted) {
            let path = min(u32(head),ctl.nramp-1u);
            tint = bytes_rgb(look[1u+ctl.nmat+slot(m)*ctl.nramp+path]);
        }
        if (powder) { tint = powder_tint(m,c); }
        front_layer(c,src,tint,select(1.0,alpha,body_at(c)));
    }
}

// Compute the tapered profile once per exposed floor. The fixed taps
// read height bytes, never another column's projected foreground.
@compute @workgroup_size(256)
fn relief_column(@builtin(global_invocation_id) id: vec3<u32>) {
    let bottom = idx(id);
    if (bottom >= npix() || ctl.mode != 0u) { return; }
    let m = medium(bottom);
    if (m == 0u) { return; }
    thickness(bottom,m);
    if (bottom+ctl.vw >= npix() || terrain(bottom+ctl.vw) != 0u || medium(bottom+ctl.vw) != 0u) { return; }
    let d = cfg.b;
    let powder = m > 64u;
    if (powder && bottom+2u*ctl.vw < npix() && medium(bottom+2u*ctl.vw) == m) {
        front_layer(bottom+ctl.vw,bottom,powder_tint(m,bottom+ctl.vw),1.0);
        return;
    }
    let lx = bottom%ctl.vw;
    let rx = ctl.vw-1u-lx;
    let h = min(bottom/ctl.vw,select(3u*d,0u,powder));
    let row = bottom-h*ctl.vw;
    if (medium(row) != m) { return; }
    var lo = 10000.0;
    var hi = 0.0;
    var sides = vec2<f32>(0.0);
    var sum = vec2<f32>(0.0);
    var peak = sum;
    var open = vec2<bool>(true);
    for (var k = 1u; k <= 96u; k++) {
        let step = k*d;
        let a = row-min(lx,step);
        let b = row+min(rx,step);
        if (terrain(a) != 0u || (medium(a) != m && medium(a) != 0u)) { open.x = false; }
        if (terrain(b) != 0u || (medium(b) != m && medium(b) != 0u)) { open.y = false; }
        let head = vec2<f32>(rise_at(a,m),rise_at(b,m));
        let depth = max(vec2<f32>(0.0),(head-f32(h))/f32(d)-1.0);
        let tap = select(vec2<f32>(0.0),depth,open);
        sum = mix(sum,tap,0.32);
        peak = max(peak,sum);
        if (tap.x>2.0) { lo=min(lo,tap.x); hi=max(hi,tap.x); }
        if (tap.y>2.0) { lo=min(lo,tap.y); hi=max(hi,tap.y); }
        sides = max(sides,sum-select(0.22,0.18,powder)*f32(k));
    }
    if (!powder && hi-lo < 2.0) { return; }
    let cap = min(peak.x,peak.y);
    let larger = max(sides.x,sides.y);
    // Retain part of the real indentation. Using the full mean of
    // two sloping shoulders cancels their slopes into a flat lid.
    let liquid_lift = min(0.68*cap, 0.62*larger);
    // Project a cut only where both grain banks reach this floor.
    // One high bank across a flat bed would stencil its full height
    // into the Cartesian product of occupied rows and columns.
    // Avoid switching a tall projection on for a single column as
    // the weaker side reaches the floor. Both support 2/3 of the lift.
    let grain_lift = min(min(larger,cap),1.5*min(sides.x,sides.y));
    let depth = select(liquid_lift,grain_lift,powder);
    let fill = u32(depth*f32(d) + select(0.0,0.5,powder));
    if (!powder && fill >= 2u*d && (atomicLoad(&dens[edge_at()+bottom]) & (BED_COVER | BURIED_FRONT)) == 0u) {
        // Below the new crest the physical floor is an internal surface.
        // Remove its bright air interface, keeping the depth ramp.
        let path = min(fill+2u*d,ctl.nramp-1u);
        img[bottom] = look[1u+ctl.nmat+slot(m)*ctl.nramp+path];
    }
    for (var j = 1u; j <= 192u; j++) {
        let c = bottom+j*ctl.vw;
        if (j > fill || c >= npix() || terrain(c) != 0u || medium(c) != 0u) { break; }
        atomicOr(&tag[3u*npix()+c],fill<<17u);
    }
}

// A body rising out of a shallow pool can uncover the entire bed.
// Without a local fluid column the ordinary relief filter has no source.
// Require a moving solid roof and a continuous pool on both shoulders.
fn covered_wake(a: u32, b: u32, m: u32) -> bool {
    let mid = (a+b)/2u;
    let pad = 3u*cfg.b;
    if (m >= 64u || b-a > 32u*cfg.b || a%ctl.vw < pad || b%ctl.vw+pad >= ctl.vw ||
        medium(a-pad) != m || medium(b+pad) != m || !rooted(a-pad,m) || !rooted(b+pad,m)) { return false; }
    let level = min(rise_at(a-pad,m),rise_at(b+pad,m));
    // Measure clearance from the shoulders, so moving the roof up
    // cannot uncover the bottom rows before the rows above them.
    for (var j=1u; j<=144u; j++) {
        let q = mid+j*ctl.vw;
        if (q >= npix() || j>48u*cfg.b) { break; }
        let t = terrain(q)>>24u;
        if (t != 0u) { return t == 254u && f32(j) <= level + f32(10u*cfg.b); }
        if (medium(q) != 0u && medium(q) != m) { break; }
    }
    return false;
}

// One owner per empty run, with a matching bank on either side.
fn hollow(a: u32, m: u32) {
    let x = a%ctl.vw;
    let room = ctl.vw-1u-x;
    var span = 0u;
    for (var j = 1u; j <= 384u; j++) {
        if (j > min(room,128u*cfg.b)) { return; }
        let c = a+j;
        if (terrain(c) != 0u) { return; }
        let k = medium(c);
        if (k == 0u) { continue; }
        if (k != m) { return; }
        span = j; break;
    }
    if (span < 2u) { return; }
    let b = a+span;
    let d = cfg.b;
    let powder = m > 64u;
    // The local waterline can dip at a moving foot or a departing
    // object. Seal a pinhole only with two deep, matching shoulders.
    let head = 2u*d*ctl.vw;
    let wake = covered_wake(a,b,m);
    let backed = span <= 4u*d && !powder && b+head < npix() &&
        medium(a+head) == m && medium(b+head) == m &&
        rooted(a,m) && rooted(b,m);
    for (var j = 1u; j <= 384u; j++) {
        if (j >= span) { break; }
        let c = a+j;
        let floor_word = section(c);
        if (wake && ((floor_word & 255u) == 0u || (floor_word & 255u) == m)) {
            let f = f32(j)/f32(span);
            let q = 4.0*f*(1.0-f);
            // Leave a curved indentation at the free surface.
            let pad = 3u*d;
            let level = mix(rise_at(a-pad,m),rise_at(b+pad,m),f);
            if (level > 1.5*q*f32(d)) {
                let colour = mix(bytes_rgb(section(a-pad)),bytes_rgb(section(b+pad)),f);
                front_layer(c,a,colour*(1.0-0.08*q),1.0);
                continue;
            }
        }
        if ((floor_word & 255u) != m || (span <= 8u*d && (floor_word & ROOF) == 0u && (floor_word>>17u) == 0u)) {
            if (backed && c >= ctl.vw && (medium(c-ctl.vw) == m || terrain(c-ctl.vw) != 0u ||
                (floor_word & 255u) == m)) {
                front_layer(c,a,mix(bytes_rgb(section(a)),bytes_rgb(section(b)),f32(j)/f32(span)),1.0);
                continue;
            }
            // Short breaks between the edge of a sprite and the bank can
            // have no floor in this column. Keep dry slots elsewhere open.
            if (powder && span <= 8u*d && ctl.runner_x != 0u &&
                abs(i32(c%ctl.vw)-i32(ctl.runner_x-1u)) < i32(16u*d)) {
                front_layer(c,a,powder_tint(m,c),1.0);
            }
            continue;
        }
        let f = f32(j)/f32(span);
        let dish = 4.0*f*(1.0-f);
        let enclosed = (floor_word & ROOF) != 0u;
        let dist = (floor_word>>8u)&255u;
        let depth = f32(dist)/f32(d);
        var fill = depth;
        if (!enclosed) {
            fill = f32(floor_word>>17u)/f32(d);
            if (depth > fill) { continue; }
        }
        var tint = vec3<f32>(0.0);
        var shade = 1.0 - dish*0.16;
        if (powder) {
            tint = powder_tint(m,c);
        } else {
            let path = min(u32((fill-depth+2.0)*f32(d)),ctl.nramp-1u);
            tint = bytes_rgb(look[1u+ctl.nmat+slot(m)*ctl.nramp+path]);
            let noise = fleck(c);
            if (noise < 0.018) { shade = 1.24; }
            if (!enclosed && fill > 3.0 && fill-depth < 2.0) {
                let air = exp(-0.65*extinction(m));
                let lip = 1.0-smoothstep(0.0,2.0,fill-depth);
                let foam = lip*select(0.16,0.80,noise < 0.46);
                tint = mix(tint,vec3<f32>(0.88,0.97,1.0),foam*air);
            }
        }
        front_layer(c,a,tint*shade,1.0);
    }
}

// One outside bank terminates a contiguous rigid face at a wall.
// Never sample across a cavity, an open end or a second object type.
fn wall_contact(a: u32, m: u32, dir: i32) {
    let x = a%ctl.vw;
    let pad = 4u*cfg.b;
    let room = select(x,ctl.vw-1u-x,dir > 0);
    if (ctl.vw-1u-room < pad || medium(u32(i32(a)-dir*i32(pad))) != m || !rooted(a,m)) { return; }
    var span = 0u;
    for (var j=1u; j<=97u; j++) {
        if (j>room || j>32u*cfg.b+1u) { return; }
        let k = terrain(u32(i32(a)+dir*i32(j)))>>24u;
        if (k == 255u) { span = j; break; }
        if (k != 254u) { return; }
    }
    if (span < 2u) { return; }
    var alpha = 1.0;
    if (m < 64u) { alpha = 1.0-exp(-0.65*extinction(m)); }
    for (var j=1u; j<=96u; j++) {
        if (j>=span) { break; }
        let c = u32(i32(a)+dir*i32(j));
        var tint = bytes_rgb(section(a));
        if (m > 64u) { tint = powder_tint(m,c); }
        front_layer(c,a,tint,alpha);
    }
}

@compute @workgroup_size(256)
fn volume(@builtin(global_invocation_id) id: vec3<u32>) {
    let a = idx(id);
    if (a >= npix() || ctl.mode != 0u || terrain(a) != 0u) { return; }
    let m = medium(a);
    if (m != 0u && a%ctl.vw > 0u && a%ctl.vw+1u < ctl.vw) {
        if ((terrain(a-1u)>>24u) == 254u) { wall_contact(a,m,-1); }
        if ((terrain(a+1u)>>24u) == 254u) { wall_contact(a,m,1); }
    }
    if (a%ctl.vw+2u >= ctl.vw || contact_id(a+1u) != 0u) { return; }
    if (m != 0u && terrain(a+1u) == 0u && medium(a+1u) == 0u) { hollow(a,m); }
    let src = bank_source(a);
    let k = contact_id(src);
    if (k != 0u && contact_id(bank_source(a+1u)) == 0u) { bridge(a,src,k); }
}


// A stride splits the pool around each boot. Bridge short air runs
// between supported liquid flanks below the local moving waterline.
fn wading_gaps(mid: u32) {
    let width = 16u*cfg.b;
    if (mid%ctl.vw < width || mid%ctl.vw+width >= ctl.vw) { return; }
    let a = mid-width;
    let b = mid+width;
    let m = medium(a);
    if (m == 0u || medium(b) != m) { return; }
    let pad = 2u*cfg.b;
    let left = rooted(a,m) || (a%ctl.vw >= pad && rooted(a-pad,m));
    let right = rooted(b,m) || (b%ctl.vw+pad < ctl.vw && rooted(b+pad,m));
    if (!left || !right) { return; }
    let powder = m > 64u;
    if (powder && (rise_at(a,m) <= 2.0*f32(cfg.b) || rise_at(b,m) <= 2.0*f32(cfg.b))) { return; }
    var player = false;
    for (var j = 1u; j < 96u; j++) {
        if (j >= 2u*width) { break; }
        let c = a+j;
        let t = terrain(c)>>24u;
        if ((t != 0u && t != 253u) || (medium(c) != 0u && medium(c) != m)) { return; }
        if (t == 253u || (c+4u*cfg.b*ctl.vw < npix() && (terrain(c+4u*cfg.b*ctl.vw)>>24u) == 253u)) { player = true; }
    }
    if (!player) { return; }
    for (var j = 1u; j < 96u; j++) {
        if (j >= 2u*width) { break; }
        let c = a+j;
        if (medium(c) != 0u || (terrain(c) != 0u && (!powder || (terrain(a+1u) != 0u && terrain(b-1u) != 0u))) || (atomicLoad(&dens[edge_at()+c]) & 0x80000u) != 0u) { continue; }
        if (powder) { front_layer(c,a,powder_tint(m,c),1.0); continue; }
        let tint = mix(bytes_rgb(section(a)),bytes_rgb(section(b)),f32(j)/f32(2u*width));
        front_layer(c,a,tint,1.0);
    }
}
