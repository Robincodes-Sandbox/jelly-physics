//! Beans poured with their sauce (ADR 0086): a row of a carrying liquid, as the pour, hose or pen spawns it, has
//! pairs of neighbouring particles turned into beans, the carried grain sharing a bean slot (`beans.wgsl`).

use super::Live;
use crate::Part;

/// The draw deciding where a bean starts (`jp_base::rng`'s purpose; the colour seed is 1).
const PURPOSE_BEAN: u32 = 86;

impl Live {
    /// Turns pairs of neighbours in `row`, spawned in order across, of `material` into beans, at the material's
    /// share of the pixels; nothing for a material that carries none.
    pub(super) fn beans_in(&mut self, row: &mut [Part], material: u16) {
        let Some((bean, d, share)) = self.matter.taken.carried(material) else { return };
        // Starting a bean at each free place with chance q fills 2q / (1 + q) of a long row.
        let q = share / (2.0 - share);
        let s = self.matter.p.s;
        let mut i = 0;
        while i + 1 < row.len() {
            let (a, b) = (row[i].x, row[i + 1].x);
            let near = (a[0] - b[0]).hypot(a[1] - b[1]) < 1.2 * s;
            let n = self.matter.beans.n;
            // Keyed on the particles spawned so far, which every row advances: keyed on the beans alone, a row whose
            // draws all missed would repeat them for good, and the narrow hose stopped making beans after 87.
            let draw = (jp_base::rng::random_u64(0, self.spawned, i as u64, PURPOSE_BEAN) >> 40) as f32 / (1u64 << 24) as f32;
            if !near || draw >= q {
                i += 1;
                continue;
            }
            let (id, rest) = crate::beans::pair(n);
            self.matter.beans.n += 1;
            self.matter.beans.on = true;
            self.matter.grains = true;
            for (j, r) in rest.into_iter().enumerate() {
                let p = &mut row[i + j];
                p.m = bean | (p.m & 0x00ff_0000);
                p.d = d;
                p.b = id;
                p.r = r;
            }
            i += 2;
        }
    }
}
