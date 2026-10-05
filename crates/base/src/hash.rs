//! State hashing: FNV-1a 64 over the raw bits of every field, in a fixed order.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateHasher(u64);

impl Default for StateHasher {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl StateHasher {
    pub fn bytes(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 ^= u64::from(*b);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }
    pub fn u8s(&mut self, v: &[u8]) {
        self.bytes(v);
    }
    pub fn u16s(&mut self, v: &[u16]) {
        for x in v {
            self.bytes(&x.to_le_bytes());
        }
    }
    pub fn u32s(&mut self, v: &[u32]) {
        for x in v {
            self.bytes(&x.to_le_bytes());
        }
    }
    pub fn f32s(&mut self, v: &[f32]) {
        for x in v {
            // Signed zero is canonical: f32::max and min may return either zero on wasm, with no effect on the physics.
            let c = if *x == 0.0 { 0.0 } else { *x };
            self.bytes(&c.to_bits().to_le_bytes());
        }
    }
    pub fn u64(&mut self, x: u64) {
        self.bytes(&x.to_le_bytes());
    }
    pub fn finish(&self) -> u64 {
        self.0
    }
}
