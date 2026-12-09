//! The sandbox's accelerated growth stages, body silhouettes and root reinforcement.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Plant {
    Tree,
    Grass,
}

pub const MATURE: u8 = 4;
/// Seconds between visible growth stages in the sandbox.
pub const STAGE_S: f32 = 0.6;

impl Plant {
    /// Half-width and height in play pixels for a stage. The origin is at ground level.
    pub fn size(self, stage: u8) -> (i32, i32) {
        let n = i32::from(stage.min(MATURE));
        match self {
            Self::Tree => (3 + 3 * n, 6 + 9 * n),
            Self::Grass => (3 + n, 3 + 2 * n),
        }
    }

    /// Sprouting laterally from the collar. Coarse roots reach further with each stage.
    pub fn root_size(self, stage: u8) -> (i32, i32) {
        let n = i32::from(stage.min(MATURE));
        match self {
            Self::Tree => (4 + 3 * n, 3 + 3 * n),
            Self::Grass => (3 + n, 2 + n),
        }
    }

    /// Marks wood (1) and foliage (2) in the stage's silhouette, using play-pixel coordinates.
    pub fn pixel(self, x: i32, y: i32, stage: u8, variant: u8) -> u8 {
        let (half, h) = self.size(stage);
        if y < 0 || y >= h || x.abs() > half {
            return 0;
        }
        match self {
            Self::Tree => {
                let trunk = 1 + i32::from(stage) / 2;
                if (x.abs() < trunk && y * 4 < 3 * h) || (y * 3 > h && y * 4 < 3 * h && (x.abs() - (y - h / 3) / 2).abs() < trunk) {
                    return 1;
                }
                let cy = h * 2 / 3;
                let ry = (h / 3).max(1);
                let swayed = x + (i32::from(variant % 3) - 1) * (y - cy) / 4;
                let rough = (x * 13 + y * 5 + i32::from(variant)).rem_euclid(5);
                let field = swayed * swayed * ry * ry + (y - cy) * (y - cy) * half * half;
                if field * 20 <= half * half * ry * ry * (19 + rough) { 2 } else { 0 }
            }
            Self::Grass => {
                let spread = (y + 1) / 2;
                if (x.abs() <= 1 && y + 1 < h) || (x.abs() - spread).abs() < 2 && 2 * y < h + half { 2 } else { 0 }
            }
        }
    }

    /// Apparent cohesion in Pa. The profile tapers toward the tips; overlapping plants take the maximum.
    pub fn cohesion_pa(self, (x, depth): (f32, f32), stage: u8) -> f32 {
        let (half, h) = self.root_size(stage);
        if depth < 0.0 {
            return 0.0;
        }
        let strength_pa = match self {
            Self::Tree => 6000.0,
            Self::Grass => 3000.0,
        };
        let taper = (1.0 - (x.abs() / half as f32).hypot(depth / h as f32)).max(0.0);
        strength_pa * (1.0 + f32::from(stage)) / (1.0 + f32::from(MATURE)) * taper
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn growth_is_bounded_and_roots_gain_strength() {
        for kind in [Plant::Tree, Plant::Grass] {
            for stage in 1..=MATURE {
                assert!(kind.cohesion_pa((0.0, 1.0), stage) > kind.cohesion_pa((0.0, 1.0), stage - 1));
                let (w, h) = kind.root_size(stage);
                assert_eq!(kind.cohesion_pa((w as f32, 0.0), stage), 0.0);
                assert_eq!(kind.cohesion_pa((0.0, h as f32), stage), 0.0);
                assert_eq!(kind.pixel(0, kind.size(stage).1, stage, 0), 0);
                assert_ne!(kind.pixel(0, 0, stage, 0), 0);
            }
            assert_eq!(kind.cohesion_pa((0.0, -1.0), MATURE), 0.0);
        }
    }
}
