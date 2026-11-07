//! How fast a crater's ejecta leave, against the crater's size (pixel-game-4#263, #264, docs/plans/ejecta.md): the
//! gravity-regime scaling of Housen and Holsapple 2011, "Ejecta from impact craters", Icarus 211, 856-875
//! (doi:10.1016/j.icarus.2010.09.017), their eq. 14 and table 3 as Hirata and Ikeya quote them (arXiv 2205.06607,
//! table B1). In cohesionless matter (sand, soil, water) the matter launched from distance x of the centre of a crater
//! of radius R leaves at
//!
//!   v = C1 (H1 (4 pi / 3)^(1/3))^(-(2 + mu) / (2 mu)) sqrt(g R) (x / R)^(-1 / mu) (1 - x / (n2 R))^p
//!
//! and the mass launched inside x goes as x³, so the fastest share f of the ejecta is the matter inside
//! x = n2 R f^(1/3). Every speed is a multiple of sqrt(g R): a world drawn ten times larger with a crater the same in
//! pixels throws its ejecta sqrt(10) times faster and they land in the same pixels (Froude similarity, the law the gun
//! rows follow, ADR 0107). Matter with strength (concrete, steel, rock) is in the strength regime instead, where the
//! speeds go with sqrt(Y / rho) and are the same in m/s at every scale; nothing here applies to it.

/// One material's row of the scaling's constants.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub mu: f32,
    pub c1: f32,
    pub h1: f32,
    pub n2: f32,
    pub p: f32,
}

/// Sand, Housen and Holsapple's case C4 (table B1).
pub const SAND: Row = Row { mu: 0.41, c1: 0.55, h1: 0.59, n2: 1.3, p: 0.3 };
/// Water, case C1.
pub const WATER: Row = Row { mu: 0.55, c1: 1.5, h1: 0.68, n2: 1.5, p: 0.5 };

impl Row {
    /// The speed of the fastest share `f` (0 to 1) of the ejecta's mass, over sqrt(g R): the speed the matter at the
    /// edge of that share leaves at. Half is the mass median.
    pub fn fastest(&self, f: f32) -> f32 {
        let a = self.c1 * (self.h1 * (4.0 * std::f32::consts::PI / 3.0).cbrt()).powf(-(2.0 + self.mu) / (2.0 * self.mu));
        let u = f.clamp(1e-6, 1.0).cbrt();
        a * (self.n2 * u).powf(-1.0 / self.mu) * (1.0 - u).max(0.0).powf(self.p)
    }

    /// The mass median speed, over sqrt(g R).
    pub fn median(&self) -> f32 {
        self.fastest(0.5)
    }

    /// The speed the fastest twentieth leaves at, over sqrt(g R): the curtain's fast edge, the matter that reads as a
    /// throw on screen.
    pub fn p95(&self) -> f32 {
        self.fastest(0.05)
    }
}

/// sqrt(g R), m/s: the speed every gravity-regime ejecta speed is a multiple of, for a crater of `r_m` metres.
pub fn froude_m_s(g_m_s2: f32, r_m: f32) -> f32 {
    (g_m_s2.max(0.0) * r_m.max(0.0)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The quantiles worked by hand from table B1 in docs/plans/ejecta.md.
    #[test]
    fn the_quantiles_are_the_papers() {
        let near = |a: f32, b: f32| (a - b).abs() < 0.01 * b;
        assert!(near(SAND.median(), 0.367), "{}", SAND.median());
        assert!(near(SAND.p95(), 3.34), "{}", SAND.p95());
        assert!(near(WATER.median(), 0.40), "{}", WATER.median());
        assert!(near(WATER.p95(), 2.83), "{}", WATER.p95());
    }

    #[test]
    fn faster_shares_leave_faster_and_the_slowest_does_not_leave() {
        for row in [SAND, WATER] {
            assert!(row.fastest(0.01) > row.p95() && row.p95() > row.median());
            assert!(row.fastest(1.0) == 0.0);
        }
    }

    /// Ten times the crater, sqrt(10) times the speed: the Froude law the ejecta follow.
    #[test]
    fn speeds_go_as_the_root_of_the_crater() {
        let r = froude_m_s(9.81, 1.5) / froude_m_s(9.81, 0.15);
        assert!((r - 10f32.sqrt()).abs() < 1e-4);
    }
}
