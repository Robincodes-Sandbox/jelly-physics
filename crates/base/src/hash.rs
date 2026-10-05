//! State hashing over the raw bits of every field, in a fixed order: one multiply-xorshift round per value (64-bit
//! words), so a tick's hash costs a fraction of the tick. Not cryptographic; it compares runs.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateHasher(u64);

impl Default for StateHasher {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl StateHasher {
    #[inline]
    fn word(&mut self, w: u64) {
        let h = (self.0 ^ w).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.0 = h ^ (h >> 29);
    }
    pub fn bytes(&mut self, bytes: &[u8]) {
        let mut chunks = bytes.chunks_exact(8);
        for c in &mut chunks {
            let mut b = [0u8; 8];
            b.copy_from_slice(c);
            self.word(u64::from_le_bytes(b));
        }
        let rest = chunks.remainder();
        let mut b = [0u8; 8];
        b[..rest.len()].copy_from_slice(rest);
        self.word(u64::from_le_bytes(b) ^ ((rest.len() as u64) << 56));
    }
    pub fn u8s(&mut self, v: &[u8]) {
        self.bytes(v);
    }
    pub fn u16s(&mut self, v: &[u16]) {
        for x in v {
            self.word(u64::from(*x));
        }
    }
    pub fn u32s(&mut self, v: &[u32]) {
        for x in v {
            self.word(u64::from(*x));
        }
    }
    pub fn f32s(&mut self, v: &[f32]) {
        for x in v {
            // Signed zero is canonical: f32::max and min may return either zero on wasm, with no effect on the physics.
            let c = if *x == 0.0 { 0.0 } else { *x };
            self.word(u64::from(c.to_bits()));
        }
    }
    pub fn u64(&mut self, x: u64) {
        self.word(x);
    }
    pub fn finish(&self) -> u64 {
        self.0
    }
}
