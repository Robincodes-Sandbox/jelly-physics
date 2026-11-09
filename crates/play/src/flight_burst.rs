//! Terminal munition transfers: exact fragment mass and a closed chemical/fragment energy account.
use super::*;
use crate::blast::detonate;

/// Two component conversions plus their squared sum: reserve four f32 epsilons when imposing an energy ceiling.
const SPEED_ROUNDING_RESERVE: f32 = 4.0 * f32::EPSILON;

impl Flight {
    pub(super) fn burst_one(&mut self, m: &mut impl Matter, draws: &mut Draws, guns: &[Gun], charge: Charge<'_>, dt: f32, k: usize) -> Flown {
        let n = self.nades[k].clone();
        let gun = guns.get(n.gun).expect("live munition's registered gun");
        let at = n.object.as_ref().map_or([n.x, n.y], |p| p.charge_at(&n, gun, m.pixel_m()));
        let available = n.object.as_ref().map_or(n.initial_units, |p| p.remaining_units);
        if let Some(p) = &n.object {
            p.retire(m);
        }
        self.burst_units += available;
        let w_kg = if gun.charge_g > 0.0 { charge.g.unwrap_or(gun.charge_g) * 1e-3 } else { 0.0 };
        let mut blast = if w_kg > 0.0 {
            let (blast, mut heave) = detonate(m, charge.row, (at[0], at[1]), w_kg, dt);
            if !heave.step(m) {
                self.heaves.push(heave);
            }
            blast
        } else {
            Blast::default()
        };
        // The demo's fragment-only row has no ground blast: its registered fragment KE is its explicit source.
        let budget = if w_kg > 0.0 { blast.air_j.max(0.0) } else { f64::INFINITY };
        let (fragmented, kinetic_j) = self.emit_fragments(draws, gun, at, available, budget, n.v);
        self.burst_outflow_units += available - fragmented;
        blast.fragment_j = kinetic_j;
        if w_kg > 0.0 {
            blast.air_j -= kinetic_j;
            crate::blast::push(m, (at[0], at[1]), w_kg, blast.air_j, &mut blast);
        } else {
            blast.energy_j = kinetic_j;
        }
        self.bursts += 1;
        Flown::Blast { at, blast }
    }

    fn emit_fragments(&mut self, draws: &mut Draws, gun: &Gun, at: [f32; 2], available: u64, budget_j: f64, inherited: [f32; 2]) -> (u64, f64) {
        let each = units(gun.frag_mass_kg).min(available / u64::from(gun.frags.max(1)));
        let count = (gun.frags as usize).min(ROUNDS_MAX - self.rounds.len()) / 2 * 2;
        let mass_kg = each as f64 * jp_bodies::KG_PER_UNIT;
        let requested_j = 0.5 * count as f64 * mass_kg * f64::from(gun.frag_speed_m_s).powi(2);
        let scale = if requested_j > 0.0 { (budget_j / requested_j).min(1.0).sqrt() as f32 } else { 0.0 };
        let speed = gun.frag_speed_m_s * scale * (1.0 - SPEED_ROUNDING_RESERVE);
        let (mut transferred, mut kinetic) = (0u64, 0.0);
        // Opposite pairs cancel relative momentum. Both fragments and unfollowed casing inherit bulk translation.
        for f in (0..gun.frags).step_by(2) {
            if f + 1 >= gun.frags || self.rounds.len() + 2 > ROUNDS_MAX {
                self.refused_rounds += (gun.frags - f).min(2);
                continue;
            }
            if each == 0 {
                self.refused_rounds += (gun.frags - f).min(2);
                continue;
            }
            let a = f as f32 / gun.frags as f32 * std::f32::consts::PI + draws.unit() * FRAG_JITTER_RAD;
            let relative = [a.cos() * speed, a.sin() * speed];
            kinetic += mass_kg * (f64::from(relative[0]).powi(2) + f64::from(relative[1]).powi(2));
            transferred += 2 * each;
            for (offset, sign) in [(0, 1.0), (1, -1.0)] {
                self.rounds.push(Round {
                    mass_units: each,
                    id: -(self.bursts * PER_BURST + i64::from(f + offset) + 1),
                    x: at[0],
                    y: at[1],
                    v: [inherited[0] + sign * relative[0], inherited[1] + sign * relative[1]],
                    mass_kg: mass_kg as f32,
                    diameter_m: gun.frag_diameter_mm * 1e-3,
                    age_s: 0.0,
                    wet: Wet::default(),
                    host: None,
                    knocked: Vec::new(),
                });
            }
        }
        assert!(kinetic <= budget_j, "fragment packing must stay within its chemical budget");
        (transferred, kinetic)
    }
}
