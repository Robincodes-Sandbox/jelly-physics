// The fixed tree a tile's sum takes, put before reduce.wgsl, cg.wgsl and mg.wgsl (solve.rs): each thread of the
// tile's workgroup of 256 sets sh[l], then halves are added in place. One tree in every kernel that sums a tile, so a
// partial summed where it is made has the same bits as `dot1`'s.
var<workgroup> sh: array<f32, 256>;

fn tree(l: u32) {
    for (var st = 128u; st > 0u; st = st >> 1u) {
        if (l < st) { sh[l] += sh[l + st]; }
        workgroupBarrier();
    }
}
