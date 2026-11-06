// ADR 0096: eight surface samples per object, 64 objects, stable serial order. One dispatch only for a new batch.
@group(0) @binding(2) var<storage, read_write> records: array<f32>;
@group(0) @binding(3) var<storage, read_write> cells: array<atomic<i32>>;
@group(0) @binding(4) var<storage, read_write> mats: array<f32>;
@group(0) @binding(5) var<storage, read_write> air: array<atomic<i32>>;
@group(0) @binding(6) var<storage, read_write> velocity: array<vec2<f32>>;
@group(0) @binding(7) var<storage, read_write> dtemp: array<f32>;
const OBJECTS: u32 = 64u;
const SAMPLES: u32 = 8u;
const WORDS: u32 = 16u;
const CS: u32 = 13u;
// A complete batch's worst signed additions fit inside the heat sums' existing 2^30 full scale.
const TRANSFER_UNITS: f32 = 1073741824.0 / f32(OBJECTS * SAMPLES);
const AMBIENT_K: f32 = 293.15;
const AIR_QUANTITIES: u32 = 6u;

fn cell_at(x: vec2<f32>) -> u32 {
    let q = clamp(floor((x - vec2<f32>(P.ox, P.oy)) / P.h), vec2<f32>(0.0), vec2<f32>(f32(P.nx - 1u), f32(P.ny - 1u)));
    return u32(q.y) * P.nx + u32(q.x);
}

fn air_at(c: u32) -> u32 {
    let side = max(u32(mats[5]), 1u);
    return ((c / P.nx) / side) * max(u32(mats[8]), 1u) + (c % P.nx) / side;
}

@compute @workgroup_size(256)
fn exchange(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x != 0u) { return; }
    let hu = bitcast<f32>(cfg.b);
    let cu = bitcast<f32>(cfg.a);
    for (var k = 0u; k < OBJECTS; k++) {
        let o = WORDS * k;
        if (records[o + 8u] <= 0.0) { continue; }
        let centre = vec2<f32>(records[o + 1u], records[o + 2u]);
        let axis = vec2<f32>(records[o + 3u], records[o + 4u]);
        let normal = vec2<f32>(-axis.y, axis.x);
        let body_cap = records[o + 8u] / f32(SAMPLES);
        var received = 0.0;
        var temperature = 0.0;
        var capacity = 0.0;
        var samples = 0.0;
        for (var j = 0u; j < SAMPLES; j++) {
            let a = 6.2831853 * f32(j) / f32(SAMPLES);
            let x = centre + cos(a) * records[o + 5u] * axis + sin(a) * records[o + 6u] * normal;
            let c = cell_at(x);
            var cap = f32(atomicLoad(&cells[CS * c])) * cu;
            // Word 10 is the existing hand-back's signed, integer heat inbox. Earlier objects' debits count here.
            var t = AMBIENT_K;
            var conductance_dt = records[o + 9u] / f32(SAMPLES);
            let in_air = cap <= 0.0;
            var inbox = 0u;
            if (in_air) {
                let n = arrayLength(&air) / (3u * AIR_QUANTITIES);
                let a = air_at(c);
                if (u32(mats[5]) == 0u || a >= n || mats[6] <= 0.0) { continue; }
                inbox = 2u * AIR_QUANTITIES * n + a;
                cap = mats[6];
                let heat = f32(atomicLoad(&air[a])) + f32(atomicLoad(&air[inbox]));
                t += clamp(mats[1] + air_temperature_rise(heat * hu / cap, mats[27]), mats[2], mats[3]);
                // The existing air table supplies h W/m2/K. This is convection, not a black-body gas approximation.
                conductance_dt = mats[0] * records[o + 10u] / f32(SAMPLES);
            } else {
                let heat = f32(atomicLoad(&cells[CS * c + 1u])) + f32(atomicLoad(&cells[CS * c + 10u]));
                t += clamp(heat * hu / cap + dtemp[c], mats[2], mats[3]);
            }
            let gdt = min(conductance_dt, cap * body_cap / (cap + body_cap));
            let raw = clamp((t - records[o + 7u]) * gdt / hu, -TRANSFER_UNITS, TRANSFER_UNITS);
            let units = i32(sign(raw) * floor(abs(raw)));
            if (in_air) { atomicAdd(&air[inbox], -units); }
            else { atomicAdd(&cells[CS * c + 10u], -units); }
            received += f32(units) * hu;
            temperature += t;
            capacity += cap;
            samples += 1.0;
        }
        let c = cell_at(centre);
        let an = air_at(c);
        var wind = vec2<f32>(0.0);
        if (u32(mats[5]) > 0u && an < arrayLength(&velocity)) { wind = velocity[an]; }
        records[o + 11u] = received;
        records[o + 12u] = temperature / max(samples, 1.0);
        records[o + 13u] = wind.x;
        records[o + 14u] = wind.y;
        records[o + 15u] = capacity / max(samples, 1.0);
    }
}
