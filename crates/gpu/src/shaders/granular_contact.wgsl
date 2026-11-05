// #179: conservative, energy-bounded parcel splash in a contact cell. One incident per cell/substep; extra
// incidents wait for the next substep. Not a density-based DEM switch. Scratch shares g2p's stat binding.
const SPRAY_CELL_MAX: u32 = 32u;
const SPRAY_BIN_WORDS: u32 = 33u;
const SPRAY_JET: u32 = 1u;
const SPRAY_FINE: u32 = 2u;
const SPRAY_IMPACT: u32 = 4u;
const SPRAY_SOLVED: u32 = 8u;
// MODEL closures: Beladjine2007 motivates Froude scaling, Ammi2009 the near60deg ejection direction.
// Coefficients and parcel restitution are declared model choices, not claimed measured pressure-hose data.
const SPRAY_FROUDE_MIN: f32 = 20.0;
const SPRAY_YIELD: f32 = 0.03;
const SPRAY_EJECT_SPEED: f32 = 0.2;
const SPRAY_STOP_KE: f32 = 0.5;
const SPRAY_ANGLE_RAD: f32 = 1.04719755;
const SPRAY_ANGLE_SPREAD_RAD: f32 = 0.34906585;

fn spray_bin(c: u32) -> u32 { return 4u + SPRAY_BIN_WORDS * c; }
fn spray_uniform(r: u32) -> f32 { return (f32((r >> 8u) & 255u) + 0.5) / 256.0; }
fn spray_grid(p: Part) -> vec2<f32> {
    let g = grid_xy(p.x);
    var f = load(0u, P.nx + 1u, g.x, g.y - 0.5, 0u);
    let u = gather(&f, g.x, g.y - 0.5).x;
    f = load(nu(), P.nx, g.x - 0.5, g.y, 0u);
    return vec2<f32>(u, gather(&f, g.x - 0.5, g.y).x);
}

@compute @workgroup_size(256)
fn spray_clear(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c < P.ncell) { atomicStore(&stat[spray_bin(c)], 0u); }
}
@compute @workgroup_size(256)
fn spray_bins(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let p = parts[k];
    if (p.x.y < 0.0 || in_band(p.x) || settling[p.m & 0xffffu].impact.x <= 0.0) { return; }
    let g = grid_xy(p.x);
    let c = u32(g.y) * P.nx + u32(g.x);
    let n = atomicAdd(&stat[spray_bin(c)], 1u);
    if (n < SPRAY_CELL_MAX) { atomicStore(&stat[spray_bin(c) + 1u + n], k); }
}

// Largest common scaling about the centre-of-mass velocity satisfying |v|<=calm. Never changes total momentum.
fn spray_calm_scale(com: vec2<f32>, relative: vec2<f32>, calm: f32) -> f32 {
    let a = dot(relative, relative);
    if (a == 0.0) { return 1.0; }
    let b = dot(com, relative);
    let c = dot(com, com) - calm * calm;
    return clamp((-b + sqrt(max(b * b - a * c, 0.0))) / a, 0.0, 1.0);
}

@compute @workgroup_size(256)
fn spray_resolve(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= P.ncell) { return; }
    let n = atomicLoad(&stat[spray_bin(c)]);
    if (n < 2u) { return; }
    if (n > SPRAY_CELL_MAX) { atomicAdd(&stat[1], 1u); return; }
    var ids: array<u32,32>;
    var has_incident = false;
    for (var a = 0u; a < SPRAY_CELL_MAX && a < n; a++) {
        ids[a] = atomicLoad(&stat[spray_bin(c) + 1u + a]);
        let p = parts[ids[a]];
        let profile = settling[p.m & 0xffffu].impact;
        has_incident = has_incident || ((p.r & SPRAY_JET) != 0u && p.v.y < 0.0 && dot(p.v,p.v) > SPRAY_FROUDE_MIN * SPRAY_FROUDE_MIN * P.g * profile.x);
    }
    if (!has_incident) { return; }
    // Stable particle order, independent of the append order. No partial neighbourhood is ever used.
    for (var a = 0u; a < SPRAY_CELL_MAX && a < n; a++) {
        for (var b = a + 1u; b < SPRAY_CELL_MAX && b < n; b++) {
            if (ids[b] < ids[a]) { let t = ids[a]; ids[a] = ids[b]; ids[b] = t; }
        }
    }
    var incident = NONE; var peak = 0.0;
    var v: array<vec2<f32>,32>; var mass: array<f32,32>;
    var momentum = vec2<f32>(0.0); var total = 0.0; var energy = 0.0;
    for (var a = 0u; a < SPRAY_CELL_MAX && a < n; a++) {
        let p = parts[ids[a]];
        v[a] = p.v + vec2<f32>(0.0, -grav(c / P.nx) * P.dt);
        mass[a] = 1.0 + p.d;
        total += mass[a]; momentum += mass[a] * v[a]; energy += mass[a] * dot(v[a],v[a]);
        let profile = settling[p.m & 0xffffu].impact;
        if ((p.r & SPRAY_JET) == 0u || v[a].y >= 0.0) { continue; }
        let speed2 = dot(v[a],v[a]);
        if (speed2 > SPRAY_FROUDE_MIN * SPRAY_FROUDE_MIN * P.g * profile.x && speed2 > peak) {
            let grid = spray_grid(p);
            if (dot(grid,grid) < SPRAY_STOP_KE * speed2) { incident = a; peak = speed2; }
        }
    }
    if (incident == NONE) { return; }
    let p = parts[ids[incident]];
    let profile = settling[p.m & 0xffffu].impact;
    let com = momentum / total;
    if (length(com) >= profile.z) { atomicAdd(&stat[1], 1u); return; }
    let bed_mass = total - mass[incident];
    let bed = (momentum - mass[incident] * v[incident]) / bed_mass;
    let relative = v[incident] - bed;
    let speed = length(relative);
    if (speed <= 0.0) { return; }
    let delta = spray_grid(p) - v[incident];
    let normal = normalize(delta);
    if (dot(relative, normal) >= 0.0) { return; }
    let tangent = vec2<f32>(normal.y, -normal.x);
    let eject_count = SPRAY_YIELD * speed / sqrt(P.g * profile.x);
    // Always retain bed mass to receive the opposite impulse; no parcel is created or deleted by splash.
    let ejected = min(n - 2u, u32(floor(eject_count + spray_uniform(p.r))));
    v[incident] = bed + profile.y * (relative - 2.0 * dot(relative,normal) * normal);
    var outgoing = mass[incident] * v[incident]; var moving_mass = mass[incident];
    var selected: array<bool,32>; selected[incident] = true;
    var taken = 0u;
    for (var a = 0u; a < SPRAY_CELL_MAX && a < n; a++) {
        if (a == incident || taken >= ejected) { continue; }
        let seed = spray_uniform(parts[ids[a]].r);
        let angle = SPRAY_ANGLE_RAD + (2.0 * seed - 1.0) * SPRAY_ANGLE_SPREAD_RAD;
        let side = select(-1.0, 1.0, (taken & 1u) == 0u);
        v[a] = bed + SPRAY_EJECT_SPEED * speed * (sin(angle) * normal + side * cos(angle) * tangent);
        outgoing += mass[a] * v[a]; moving_mass += mass[a]; selected[a] = true; taken++;
    }
    let receiving = (momentum - outgoing) / (total - moving_mass);
    var proposed = 0.0;
    for (var a = 0u; a < SPRAY_CELL_MAX && a < n; a++) {
        if (!selected[a]) { v[a] = receiving; }
        proposed += mass[a] * dot(v[a] - com, v[a] - com);
    }
    let available = max(energy - total * dot(com,com), 0.0);
    var scale = select(1.0, sqrt(available / proposed), proposed > available && proposed > 0.0);
    for (var a = 0u; a < SPRAY_CELL_MAX && a < n; a++) {
        scale = min(scale, spray_calm_scale(com, v[a] - com, profile.z));
    }
    for (var a = 0u; a < SPRAY_CELL_MAX && a < n; a++) {
        var q = parts[ids[a]];
        q.cu = com + scale * (v[a] - com);
        q.r |= SPRAY_SOLVED;
        if (selected[a]) { q.r = (q.r & ~SPRAY_JET) | SPRAY_IMPACT; }
        q.m &= 0x7fffffffu;
        parts[ids[a]] = q;
    }
    atomicAdd(&stat[2], 1u); atomicAdd(&stat[3], ejected);
}
