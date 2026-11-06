//! Pieces poured with a liquid and held as one (ADR 0086, `shaders/beans.wgsl`): beans in their sauce. A bean is a
//! few particles of a grain sharing a slot, made rigid again after each substep's gather by shape matching. Recorded
//! apart from the substep and encoded only once a bean is in the box, so everything else pays nothing.

use crate::kernels::{Cfg, Gpu, Op, groups};
use jp_materials::{MaterialId, Table};

/// Bean slots: ids go round this ring. Two live beans share a slot only past this many; `beans.wgsl` then finds
/// them torn and holds neither.
pub(crate) const SLOTS: u32 = 65536;
/// Words a slot (`W` in beans.wgsl).
const WORDS: u64 = 10;

/// The ops, where they go in the substep, and whether a bean has been poured.
pub(crate) struct Beans {
    pub ops: Vec<Op>,
    pub at: usize,
    pub on: bool,
    /// Beans poured so far, which draws each one's slot.
    pub n: u64,
    _acc: wgpu::Buffer,
    _soft: wgpu::Buffer,
}

impl Beans {
    /// After the gather at `at`, over `capacity` particle slots.
    pub(crate) fn new(gpu: &mut Gpu, params: &wgpu::Buffer, cfg: Cfg, bufs: [&wgpu::Buffer; 3], table: &Table, capacity: u32, at: usize) -> Beans {
        let [parts, solid_px, rest] = bufs;
        let acc = gpu.storage("bean sums", 4 * WORDS * u64::from(SLOTS));
        let soft = gpu.storage_init("soft pieces", bytemuck::cast_slice(&soft(table)));
        let m = gpu.module("beans", include_str!("shaders/beans.wgsl"), 5);
        let bind = gpu.bind(&m, cfg, params, &[parts, &acc, solid_px, rest, &soft]);
        let ops = ["clear", "sum", "fit", "hold"].iter().map(|e| Op { pipe: gpu.pipe(&m, e), bind, groups: groups(capacity) }).collect();
        Beans { ops, at, on: false, n: 0, _acc: acc, _soft: soft }
    }
}

/// Per material id below `taken::MATERIALS`, as `beans.wgsl` reads it (ADR 0100): a soft piece's shear wave speed
/// sqrt(G / rho) m/s, tear strain, one over its relaxation time 1/s, and 1; all zero for a rigid bean's material.
pub(crate) fn soft(table: &Table) -> Vec<[f32; 4]> {
    (0..crate::taken::MATERIALS as u16)
        .map(|id| match table.get(MaterialId(id)).and_then(|m| m.piece.map(|p| (m.density_kg_m3, p))) {
            Some((rho, p)) if rho > 0.0 => {
                let relax = if p.relax_s > 0.0 { 1.0 / p.relax_s } else { 0.0 };
                [jp_base::dmath::sqrt(p.shear_modulus_pa / rho), p.tear_strain, relax, 1.0]
            }
            _ => [0.0; 4],
        })
        .collect()
}

/// A bean's next id (its slot plus one) after `n` beans, and its two particles' places at rest, pixels, packed as
/// `beans.wgsl` unpacks them: two pixels side by side.
pub(crate) fn pair(n: u64) -> (u32, [u32; 2]) {
    let id = (n % u64::from(SLOTS)) as u32 + 1;
    (id, [pack(-0.5, 0.0), pack(0.5, 0.0)])
}

/// Two f32 as WGSL's `pack2x16float`: x in the low half. Exact for the halves used here.
pub(crate) fn pack(x: f32, y: f32) -> u32 {
    u32::from(half(x)) | (u32::from(half(y)) << 16)
}

/// An f32 of a few pixels to IEEE half: sign, exponent and the top ten bits of the mantissa. Truncated, so a rest
/// place a soft piece's particle is given (ADR 0100) is within a 1024th of its size of where it was.
fn half(v: f32) -> u16 {
    if v == 0.0 {
        return 0;
    }
    let b = v.to_bits();
    let sign = ((b >> 16) & 0x8000) as u16;
    let exp = ((b >> 23) & 0xff) as i32 - 127 + 15;
    let man = ((b >> 13) & 0x3ff) as u16;
    sign | ((exp.clamp(1, 30) as u16) << 10) | man
}

#[cfg(test)]
mod tests {
    #[test]
    fn halves() {
        assert_eq!(super::half(0.5), 0x3800);
        assert_eq!(super::half(-0.5), 0xb800);
        assert_eq!(super::half(1.0), 0x3c00);
        assert_eq!(super::pair(65536).0, 1);
    }
}
