@group(0) @binding(2) var<storage, read_write> data: array<u32>;

@compute @workgroup_size(256)
fn zero(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    if (i < cfg.n) { data[i] = 0u; }
}
