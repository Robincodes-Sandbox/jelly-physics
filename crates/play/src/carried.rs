//! Sprite attachment and launch. Flight, impact and burst rules live in the same modules as the other hosts.
use crate::{
    Flight, Kind, Matter, Play,
    runner::{MAX_SPEED, Runner},
};

// The three names select existing game rows. Drawing lengths are in authored sprite pixels.
const SLOTS: [(&str, f32); 3] = [("pistol", 18.), ("shotgun", 25.), ("launcher", 24.)];
// Game animation scale for the small sandbox. Preserve gravity and the seeded spread.
// Several ticks of visible travel for a bullet, a readable arc for the heavier sprite.
const TRAVEL_SCALE: [f32; 3] = [0.36, 0.30, 0.13];
const MAX_ACTIVE: usize = 36;
const PLAYER_OBJECT: u64 = 1 << 28; // Separate thermal replies from those for mounted objects.

#[derive(Clone, Copy, Default)]
pub struct Grip {
    pub shoulder: [f32; 2],
    pub tip: [f32; 2],
    pub angle: f32,
    pub clear: bool,
}

impl Grip {
    /// Sweep all the way from the shoulder. A wall between the face and the tip must not be skipped.
    pub fn pose(m: &impl Matter, id: u32, r: &Runner, slot: u8, aim: [f32; 2]) -> Self {
        let d = r.shape().w as f32 / 26.;
        let facing = if r.frame >= 6 { -1. } else { 1. };
        let height = [17., 16., 17., 16., 15., 11.][r.frame % 6];
        let shoulder = [r.at[0] + 3. * d * facing, r.at[1] + height * d];
        let angle = (aim[1] - shoulder[1]).atan2((aim[0] - shoulder[0]).abs().max(0.1) * facing);
        let (sin, cos) = angle.sin_cos();
        let len = match slot {
            4 => 25.,
            5 => 24.,
            _ => SLOTS[slot.clamp(1, 3) as usize - 1].1,
        };
        let mut tip = shoulder;
        let mut clear = false;
        let (w, h) = m.size();
        // Two samples per cell, at most 150 for the longest sprite at 3x.
        for k in 1..=(len * d * 2.) as i32 {
            let t = k as f32 * 0.5;
            let [x, y] = [shoulder[0] + cos * t, shoulder[1] + sin * t];
            if x < 0. || y < 0. || x >= w as f32 || y >= h as f32 {
                break;
            }
            let (u, v) = (x as i32, y as i32);
            let kind = m.at(u, v).kind;
            // A flexible hose can brush past spray and flying grains. Close
            // its valve at a bank or wall so the nozzle cannot pour through it.
            if kind.solid() && (slot != 5 || kind == Kind::Ground || (-1..=1).filter(|dx| m.at(u + dx, v - 1).kind.solid()).count() >= 2) {
                if slot == 5 {
                    clear = false;
                }
                break;
            }
            let body = m.body_at_px(x, y);
            if body.is_some_and(|b| b != id) {
                if slot == 5 {
                    clear = false;
                }
                break;
            }
            tip = [x, y];
            clear = body.is_none();
        }
        Self { shoulder, tip, angle, clear }
    }
}

pub struct Launch {
    pub cooldown_s: f32,
    pub recoil_ns: [f32; 2],
    pub count: u32,
}

pub fn launch(play: &mut Play, f: &mut Flight, r: &mut Runner, slot: u8, grip: Grip, s: f32) -> Option<Launch> {
    let auto = slot == 4;
    let slot = if auto { 1 } else { slot };
    let key = SLOTS.get(slot.checked_sub(1)? as usize)?.0;
    let (i, g) = play.guns.iter().enumerate().find(|(_, g)| g.name == key)?;
    if !grip.clear || r.trapped || r.health <= 0. || f.rounds.len() + f.nades.len() + g.pellets as usize > MAX_ACTIVE {
        return None;
    }
    let [x, y] = grip.tip;
    let first = (f.rounds.len(), f.nades.len());
    let mut scaled = g.clone();
    scaled.speed_m_s *= TRAVEL_SCALE[slot as usize - 1];
    f.fire(i, &scaled, (x, y), grip.angle, &mut play.draws);
    let mut recoil_ns = [0.; 2];
    let mut inherit = |v: &mut [f32; 2], kg: f32| {
        for i in 0..2 {
            recoil_ns[i] -= v[i] * kg;
            v[i] += r.v[i];
        }
    };
    for b in &mut f.rounds[first.0..] {
        inherit(&mut b.v, b.mass_kg);
    }
    for n in &mut f.nades[first.1..] {
        n.id |= PLAYER_OBJECT;
        inherit(&mut n.v, (n.initial_units as f64 * jp_bodies::KG_PER_UNIT) as f32);
    }
    let kg = r.mass(s);
    for (v, j) in r.v.iter_mut().zip(recoil_ns) {
        *v = (*v + j / kg).clamp(-MAX_SPEED, MAX_SPEED);
    }
    Some(Launch { cooldown_s: if auto { 0.09 } else { g.rate_hz.recip() }, recoil_ns, count: g.pellets })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_active_object_has_mass_and_shares_the_sprites_motion() {
        for slot in 1..=4 {
            let mut p = Play::new(7).expect("rows");
            let mut f = Flight::default();
            let mut r = Runner::new([0.; 2], 1);
            let old = [0.8, 0.3];
            r.v = old;
            let grip = Grip { tip: [41., 22.], clear: true, ..Grip::default() };
            let fire = launch(&mut p, &mut f, &mut r, slot, grip, 0.0375).expect("open");
            assert_eq!(fire.count as usize, f.rounds.len() + f.nades.len());
            assert_eq!(f.owned_units(), f.source_units);
            assert!(f.source_units > 0 && r.v[0] < old[0]);
            for (i, prior) in old.into_iter().enumerate() {
                let rounds = f.rounds.iter().map(|b| b.mass_kg * (b.v[i] - prior));
                let objects = f.nades.iter().map(|n| (n.initial_units as f64 * jp_bodies::KG_PER_UNIT) as f32 * (n.v[i] - prior));
                assert!((rounds.chain(objects).sum::<f32>() + fire.recoil_ns[i]).abs() < 0.0001);
            }
        }
    }
    #[test]
    fn blocked_tip_spends_no_mass_and_applies_no_kick() {
        let mut p = Play::new(7).expect("rows");
        let mut f = Flight::default();
        let mut r = Runner::new([0.; 2], 1);
        assert!(launch(&mut p, &mut f, &mut r, 1, Grip::default(), 0.015).is_none());
        assert_eq!((f.source_units, r.v), (0, [0.; 2]));
    }
}
