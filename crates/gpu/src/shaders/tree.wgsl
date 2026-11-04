// The fixed tree a tile's sum takes, put before reduce.wgsl, cg.wgsl and mg.wgsl (solve.rs): each thread of the
// tile's workgroup of 256 sets sh[l], then halves are added in place. One tree in every kernel that sums a tile, so a
// partial summed where it is made has the same bits as `dot1`'s.
var<workgroup> sh: array<f32, 256>;

// The dots' per-tile partials sit in the solver's scalars from here on, after its eight scalars: a buffer of their
// own would be an eleventh storage binding in `cg` and `mg`, and WebGPU allows ten in a stage (ADR 0035).
const PART: u32 = 8u;

fn tree(l: u32) {
    for (var st = 128u; st > 0u; st = st >> 1u) {
        if (l < st) { sh[l] += sh[l + st]; }
        workgroupBarrier();
    }
}
