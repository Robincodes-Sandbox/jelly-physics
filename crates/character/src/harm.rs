//! Harm (pixel-game-4#300, docs/plans/figure2.md): what a hit or a landing does to the figure, from the change of
//! speed it makes. Under `hurt_m_s` (a drop of about a metre at the adult's size) nothing; past it the harm grows in
//! proportion up to `lethal_m_s`, where it kills outright. Both are speeds, so at the toy factor they scale by √b with
//! the rest of the figure's speeds and a toy falling its own height is hurt as the adult falling his. A hurt figure
//! goes down whatever its capture point says; a dead one stays down.
//!
//! POTENTIAL: a tone table (ADR 0065's `dead` row) for a ragdoll that goes limp, and harm by the part hit.

use crate::figure::{Figure, State};

/// The share of the figure's health a change of speed `dv` takes, 0 to 1.
pub fn harm(dv_m_s: f32, hurt_m_s: f32, lethal_m_s: f32) -> f32 {
    if !(dv_m_s.is_finite() && lethal_m_s > hurt_m_s) {
        return 0.0;
    }
    ((dv_m_s - hurt_m_s) / (lethal_m_s - hurt_m_s)).clamp(0.0, 1.0)
}

impl Figure {
    /// Health left, 1 whole to 0 dead.
    pub fn health(&self) -> f32 {
        self.health
    }

    pub fn dead(&self) -> bool {
        self.health <= 0.0
    }

    /// Takes the tick's knock and its hardest stop against matter, each a change of speed, m/s; true when it hurt.
    /// The two in one tick are one blow, the harder of them: a knock into the ground is stopped by it at once.
    pub(crate) fn take_harm(&mut self, knock_m_s: f32, landed_m_s: f32) -> bool {
        let f = &self.ch.figure;
        self.hit_m_s = knock_m_s.max(landed_m_s);
        let lost = harm(self.hit_m_s, f.hurt_m_s, f.lethal_m_s);
        self.health = (self.health - lost).max(0.0);
        lost > 0.0
    }

    /// Starts a fall with the COM moving at `v_m_s` across, + toward +x; one too slow to tip it leans it a pixel
    /// that way (the facing way for none), the least lean the grid shows, and gravity does the rest.
    pub(crate) fn topple(&mut self, v_m_s: f32) {
        let v = if v_m_s.is_finite() { v_m_s } else { 0.0 };
        self.side = if v != 0.0 { v.signum() } else { self.facing };
        self.omega = v / self.com_m;
        self.theta = if self.omega.abs() * self.tick_s * self.com_m < self.pixel_m { self.side * self.pixel_m / self.com_m } else { 0.0 };
        self.state = State::Fall;
        self.falls = self.falls.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::harm;

    #[test]
    fn harm_is_nothing_under_hurt_in_proportion_past_it_and_all_at_lethal() {
        assert_eq!(harm(4.0, 4.5, 17.0), 0.0);
        assert!((harm(10.75, 4.5, 17.0) - 0.5).abs() < 1e-6);
        assert_eq!(harm(30.0, 4.5, 17.0), 1.0);
        assert_eq!(harm(f32::NAN, 4.5, 17.0), 0.0);
    }
}
