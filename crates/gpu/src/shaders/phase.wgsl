// ADR 0174. Same module as heat.wgsl. The phase ledger in out has 64 material slots
// (taken::MATERIALS), then 64 source ids, 64 * 256 bucket heads, and a link per capacity slot.
const PHASE_IDS: u32 = 16u + 64u;
const HEADS: u32 = PHASE_IDS + 64u;
// Bound even a corrupt list. If a bucket exceeds this ceiling in a single tick,
// leave that entire bucket on its original phase curve to retry without losing mass.
const MAX_PHASE_BUCKET: u32 = 8192u;
const LINKS: u32 = HEADS + 64u * 256u;

fn change_phase(k: u32, m: Mat, h: f32, to: u32, d_to: f32) {
    let mass = m.cap / m.c;
    atomicAdd(&out[14], i32(round(mass * (1.0 - 1.0 / m.ratio) * h / heat_unit())));
    parts[k].m = (parts[k].m & 0x00ff0000u) | to;
    parts[k].d = d_to;
    // A pore grain becoming a liquid that boils (snow melting into water, pixel-game-4#193 M2) clears the pore word,
    // which the liquid reads as its boiling state: the liquid it held is gone with it, as a grain changing into
    // anything else loses its (pore.wgsl, LOST), until M4 releases it.
    if (m._p0 > 0.0 && mats[min(to, arrayLength(&mats) - 1u)].lv > 0.0) { state[k].w = 0u; }
}

// List entries use one-based particle indices, zero for the end. Bucket by physical
// position before sorting so that a fixed fraction of a phase front leaves no stripes.
fn queue_phase(k: u32, source: u32) {
    let pos = bitcast<vec2<u32>>(parts[k].x);
    let bucket = pcg(pos.x ^ pcg(pos.y)) & 255u;
    let old = atomicExchange(&out[HEADS + source * 256u + bucket], i32(k + 1u));
    atomicStore(&out[LINKS + k], old);
}

fn successor(node: u32) -> u32 {
    return u32(atomicLoad(&out[LINKS + node - 1u]));
}

fn precedes(a: u32, b: u32) -> bool {
    let l = parts[a - 1u];
    let r = parts[b - 1u];
    if (l.x.x != r.x.x) { return l.x.x < r.x.x; }
    if (l.x.y != r.x.y) { return l.x.y < r.x.y; }
    if (l.v.x != r.v.x) { return l.v.x < r.v.x; }
    if (l.v.y != r.v.y) { return l.v.y < r.v.y; }
    if (state[a - 1u].h != state[b - 1u].h) { return state[a - 1u].h < state[b - 1u].h; }
    return l.m < r.m;
}

// Bottom-up linked merge. No extra allocation even if the entire tank changes together.
fn order_bucket(first: u32, count: u32) -> u32 {
    var head = first;
    for (var width = 1u; width < count && width < MAX_PHASE_BUCKET; width *= 2u) {
        var a = head;
        var tail = 0u;
        for (var start = 0u; start < count && start < MAX_PHASE_BUCKET; start += 2u * width) {
            var na = min(width, count - start);
            var nb = min(width, count - start - na);
            var b = a;
            for (var t = 0u; t < na && t < MAX_PHASE_BUCKET; t++) { b = successor(b); }
            let n = na + nb;
            for (var t = 0u; t < n && t < MAX_PHASE_BUCKET; t++) {
                var pick = a;
                if (na == 0u || (nb > 0u && precedes(b, a))) {
                    pick = b;
                    b = successor(b);
                    nb--;
                } else {
                    a = successor(a);
                    na--;
                }
                if (tail == 0u) { head = pick; }
                else { atomicStore(&out[LINKS + tail - 1u], i32(pick)); }
                tail = pick;
            }
            a = b;
        }
        atomicStore(&out[LINKS + tail - 1u], 0);
    }
    return head;
}

var<workgroup> lengths: array<u32, 256>;
var<workgroup> initial_balance: u32;

@compute @workgroup_size(256)
fn retire(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    let source = u32(atomicLoad(&out[PHASE_IDS + group.x]));
    let m = mats[source];
    let head = u32(atomicExchange(&out[HEADS + source * 256u + lane], 0));
    var p = head;
    var n = 0u;
    for (var j = 0u; j < MAX_PHASE_BUCKET && p != 0u; j++) {
        p = successor(p);
        n++;
    }
    if (p != 0u) { n = 0u; }
    lengths[lane] = n;
    if (lane == 255u) { initial_balance = u32(atomicLoad(&out[16u + source])); }
    workgroupBarrier();
    if (n == 0u && lane != 255u) { return; }
    let owed = u32(round((1.0 - m.ratio) * 65536.0));
    var balance = initial_balance;
    for (var i = 0u; i < lane && i < 256u; i++) { balance += owed * lengths[i]; }
    if (lane == 255u) { atomicStore(&out[16u + source], i32((balance + owed * n) & 65535u)); }
    let melt = m.hi_to != 0u;
    var node = order_bucket(head, n);
    for (var i = 0u; i < n && i < MAX_PHASE_BUCKET; i++) {
        let k = node - 1u;
        let h = state[k].h;
        balance = (balance & 65535u) + owed;
        if (balance >= 65536u) {
            atomicAdd(&out[14], i32(round(m.cap / m.c * h / heat_unit())));
            state[k].h = 0.0;
            parts[k].x.y = -1.0;
        } else {
            change_phase(k, m, h, select(m.lo_to, m.hi_to, melt), select(m.d_lo, m.d_hi, melt));
        }
        node = successor(node);
    }
}
