//! The momentum ledger (ADR 0066): every place a projectile's momentum leaves the simulated matter, counted, so that
//! across any hit the round's loss is what the matter was handed plus what the ledger holds.

/// One tick's rows, or a running total of them. Momenta N s, energies J.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ledger {
    /// Handed to loose matter and liquid as impulses, to broken chips as their velocity, and to lifted fragments.
    pub applied: [f64; 2],
    /// Into ground that holds: static solids and packed ground that did not unjam; the world takes it.
    pub to_ground: [f64; 2],
    /// Taken by the air's drag.
    pub to_air: [f64; 2],
    /// What could not be placed: past the tick's impulse words, the lift limit, or the solver's bound.
    pub unplaced: [f64; 2],
    /// Carried out of the world, or by a body retired at the end of its life.
    pub departed: [f64; 2],
    /// Kinetic energy projectiles lost in matter this tick, and the share handed out as motion; the rest is
    /// dissipation (heat, crushing, compaction), which can feed heat later (ADR 0045).
    pub lost_j: f64,
    pub moving_j: f64,
    /// Pixels lifted out of the grid to fly in jp-play, and lifts refused at the limit.
    pub lifted: u32,
    pub lift_refused: u32,
    /// Cells broken, by stress or work, and by unjamming.
    pub broken: u32,
    pub unjammed: u32,
    /// Marches that met their step bound before their time was up.
    pub march_capped: u32,
    /// Pixels the hand-off had to cap at the solver's bound after growing the kernel and lifting.
    pub over_solver: u32,
}

impl Ledger {
    /// Energy dissipated: lost less handed out as motion, J.
    pub fn dissipated_j(&self) -> f64 {
        self.lost_j - self.moving_j
    }

    /// Adds another tick's rows into this one.
    pub fn add(&mut self, o: &Ledger) {
        let rows = [
            (&mut self.applied, o.applied),
            (&mut self.to_ground, o.to_ground),
            (&mut self.to_air, o.to_air),
            (&mut self.unplaced, o.unplaced),
            (&mut self.departed, o.departed),
        ];
        for (a, b) in rows {
            a[0] += b[0];
            a[1] += b[1];
        }
        self.lost_j += o.lost_j;
        self.moving_j += o.moving_j;
        self.lifted += o.lifted;
        self.lift_refused += o.lift_refused;
        self.broken += o.broken;
        self.unjammed += o.unjammed;
        self.march_capped += o.march_capped;
        self.over_solver += o.over_solver;
    }

    /// Everything the matter, the ground, the air, the unplaced and departed rows took, N s.
    pub fn total(&self) -> [f64; 2] {
        let mut t = [0.0; 2];
        for r in [self.applied, self.to_ground, self.to_air, self.unplaced, self.departed] {
            t[0] += r[0];
            t[1] += r[1];
        }
        t
    }
}

pub(crate) fn add(row: &mut [f64; 2], p: [f32; 2]) {
    row[0] += f64::from(p[0]);
    row[1] += f64::from(p[1]);
}
