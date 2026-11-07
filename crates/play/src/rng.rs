//! The game's one stream of draws (pixel-game-4#17, engine-design 3.3): jp_base's counter-based random numbers
//! under a seed the page gives, counted, so a seeded run draws the same numbers in the same order.

use jp_base::rng::random_u64;

/// The purpose word the game's draws are taken under, apart from any the engine uses.
const PURPOSE: u32 = 64;

/// Cloned, the copy draws what the game's next draws will be (the preview, `preview.rs`).
#[derive(Clone)]
pub struct Draws {
    seed: u64,
    n: u64,
}

impl Draws {
    pub fn new(seed: u64) -> Draws {
        Draws { seed, n: 0 }
    }

    /// The next draw, uniform on [0, 1) with 24 bits.
    pub fn unit(&mut self) -> f32 {
        self.n += 1;
        (random_u64(self.seed, self.n, 0, PURPOSE) >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Draws taken so far.
    pub fn count(&self) -> u64 {
        self.n
    }
}
