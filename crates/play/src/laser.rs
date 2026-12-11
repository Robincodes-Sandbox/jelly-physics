//! The laser cannon (pixel-game-4#111): a beam held on, `power_w` over a spot `diameter_m` across. The world is a slab
//! one pixel thick, so it takes the beam's share min(1, s/d) and the energy a square metre of surface gets is
//! P / (d v) at sweep speed v. The beam goes as parallel rays a pixel apart across it, each to the first pixel holding
//! matter.
//!
//! On ground, the ray's heat is absorbed by the emissivity (Kirchhoff: absorptance equals emissivity at the same
//! wavelength, taken grey), the rest reflected. Each solver cell keeps what it took, leaking it to the ground around
//! with the cell's own time constant s² ρ c / k. Once a cell holds the heat to take its pixels from 20 C to the melt's
//! temperature and melt them, it breaks and its pixels go as the melt material, pushed back along the beam; an organic
//! one (below `char_below_kg_m3`) gasifies instead, into the air as hot gas and soot with a flame lit. On loose matter
//! the ray's heat goes to the engine's heat pass, which puts it into that matter by its emissivity: water boils off as
//! steam, the melt runs, sand heats.
//!
//! A ray stops at the first body pixel too (pixel-game-4#248): the body absorbs by its material's emissivity and the
//! rest is reflected. Bodies carry no heat yet, so what they absorb is only booked (`Ledger::body_j`); it neither warms
//! nor cuts them. The beam's push, P/c, 3 mN at the row's megawatt, is not given.

use std::collections::HashMap;

use serde::Deserialize;

use crate::{Kind, Matter, cell};

/// The laser's row in `data/guns.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub power_w: f32,
    pub power_min_w: f32,
    pub power_max_w: f32,
    pub diameter_mm: f32,
    pub diameter_min_mm: f32,
    pub diameter_max_mm: f32,
    /// What melted ground becomes, by name; its spawn temperature is the melt's.
    pub melt: String,
    /// Heat of fusion of the ground, J/kg.
    pub fusion_j_kg: f32,
    /// The melt's speed back along the beam, m/s.
    pub eject_m_s: f32,
    /// Ground lighter than this chars and gasifies instead of melting, kg/m³.
    pub char_below_kg_m3: f32,
    pub gasify_j_kg: f32,
    /// The share of gasified mass that goes to the air as soot.
    pub soot_share: f32,
    pub source: String,
}

/// The most rays across the beam; a beam wider than this many pixels spreads them out.
pub const RAYS_MAX: usize = 16;
/// The most pixels a ray goes.
const REACH_PX: i32 = 4096;
/// A cell's heat is forgotten after this many of its time constants.
const FORGET_TAUS: f64 = 5.0;
const AMBIENT_C: f32 = 20.0;

/// Where the beam's energy went since the start, J; the melt and the char, kg.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ledger {
    /// The beam's power times the time held.
    pub emitted_j: f64,
    /// The slab's share of it; the rest passes in front of and behind the world.
    pub slab_j: f64,
    /// Reflected off ground.
    pub reflected_j: f64,
    /// Absorbed by ground.
    pub ground_j: f64,
    /// Spent melting or gasifying ground, of `ground_j`.
    pub spent_j: f64,
    /// Conducted away into the ground around, of `ground_j`.
    pub conducted_j: f64,
    /// Handed to the engine for loose matter; the engine reports what it took.
    pub loose_j: f64,
    /// Rays that left the world.
    pub out_j: f64,
    /// Absorbed by bodies, which hold no heat yet: booked, not kept.
    pub body_j: f64,
    pub melted_kg: f64,
    pub charred_kg: f64,
}

/// What one tick of the beam did.
#[derive(Clone, Debug, Default)]
pub struct Shot {
    /// Each ray from its start to its stop, world pixels: x0, y0, x1, y1.
    pub rays: Vec<[f32; 4]>,
    /// The loose matter stopped at: x, y world pixels, and the heat for the engine, J.
    pub spots: Vec<[f32; 3]>,
    /// Gas into the air: x, y world pixels, radius m, soot kg, heat J.
    pub puffs: Vec<[f32; 5]>,
    /// Cells lit: x, y world pixels.
    pub fires: Vec<[f32; 2]>,
    /// Hot cells, for the glow: x, y of the cell's lowest left pixel, and the share of its melting heat it holds.
    pub glow: Vec<[f32; 3]>,
    /// The direction, unit.
    pub u: [f32; 2],
    /// The centre ray's stop moved this fast, m/s, and the energy a square metre that gives, J/m².
    pub sweep_m_s: f32,
    pub e_area_j_m2: f32,
    /// Pixels of the beam's own melt blown out of its path this tick.
    pub blown: u32,
}

#[derive(Clone, Copy, Debug)]
struct Hot {
    j: f64,
    tau_s: f64,
    at_s: f64,
}

/// The beam's state: each cell's heat and the ledger.
#[derive(Clone, Debug)]
pub struct Laser {
    pub row: Row,
    hot: HashMap<(i32, i32), Hot>,
    pub ledger: Ledger,
    last_stop: Option<([f32; 2], f64)>,
}

impl Laser {
    pub fn new(row: Row) -> Laser {
        Laser { row, hot: HashMap::new(), ledger: Ledger::default(), last_stop: None }
    }

    /// A new world: the cells' heat forgotten; the ledger runs on.
    pub fn clear(&mut self) {
        self.hot.clear();
        self.last_stop = None;
    }

    /// The trigger let go: the next tick's sweep starts afresh.
    pub fn release(&mut self) {
        self.last_stop = None;
    }

    /// One tick `dt` s long at time `now_s` of the beam from (x, y) world pixels aimed `aim_rad` from +x, `power_w`
    /// over `diameter_m`; `melt` the melt material's id.
    #[allow(clippy::too_many_arguments)]
    pub fn fire(
        &mut self,
        m: &mut impl Matter,
        (x, y): (f32, f32),
        aim_rad: f32,
        power_w: f32,
        diameter_m: f32,
        melt: Option<u16>,
        now_s: f64,
        dt: f32,
    ) -> Shot {
        let s = m.pixel_m();
        let u = [aim_rad.cos(), aim_rad.sin()];
        let mut shot = Shot { u, ..Shot::default() };
        if !(power_w > 0.0 && diameter_m > 0.0 && dt > 0.0 && x.is_finite() && y.is_finite() && aim_rad.is_finite()) {
            return shot;
        }
        let slab = power_w * (s / diameter_m).min(1.0);
        let n = ((diameter_m / s).round() as usize).clamp(1, RAYS_MAX);
        let q = f64::from(slab) * f64::from(dt) / n as f64;
        self.ledger.emitted_j += f64::from(power_w) * f64::from(dt);
        self.ledger.slab_j += f64::from(slab) * f64::from(dt);
        self.forget(now_s);
        // The rays across the beam, spread over its width in pixels.
        let width_px = (diameter_m / s).max(1.0);
        let gap = if n > 1 { (width_px - 1.0) / (n - 1) as f32 } else { 0.0 };
        for k in 0..n {
            let off = (k as f32 - 0.5 * (n - 1) as f32) * gap;
            let from = [x - u[1] * off, y + u[0] * off];
            let stop = self.ray(m, from, u, q, melt, now_s, &mut shot);
            shot.rays.push([from[0], from[1], stop[0], stop[1]]);
        }
        // The sweep: how fast the centre ray's stop moved since the last tick.
        let c = shot.rays[n / 2];
        let here = [c[2], c[3]];
        if let Some((was, t)) = self.last_stop {
            let el = (now_s - t).max(f64::from(dt)) as f32;
            shot.sweep_m_s = ((here[0] - was[0]).hypot(here[1] - was[1])) * s / el;
        }
        self.last_stop = Some((here, now_s));
        shot.e_area_j_m2 = if shot.sweep_m_s > 0.0 { power_w / (diameter_m * shot.sweep_m_s) } else { 0.0 };
        shot.glow = self.glow(m);
        shot
    }

    /// One ray of `q` J from `from` along `u`: its stop, world pixels.
    #[allow(clippy::too_many_arguments)]
    fn ray(&mut self, m: &mut impl Matter, from: [f32; 2], u: [f32; 2], q: f64, melt: Option<u16>, now_s: f64, shot: &mut Shot) -> [f32; 2] {
        let (w, h) = m.size();
        let mut last = (i32::MIN, i32::MIN);
        // Half-pixel steps, so no pixel on the line is skipped.
        for i in 0..2 * REACH_PX {
            let p = [from[0] + u[0] * 0.5 * i as f32, from[1] + u[1] * 0.5 * i as f32];
            let (px, py) = (p[0].floor() as i32, p[1].floor() as i32);
            if (px, py) == last {
                continue;
            }
            last = (px, py);
            if px < 0 || py < 0 || px >= w || py >= h {
                self.ledger.out_j += q;
                return p;
            }
            // Once a world pixel, as for the matter: a ray clipping a body's corner inside one may pass it.
            if let Some(hit) = m.body_hit(p[0], p[1]) {
                let e = m.props(hit.material).map_or(1.0, |pr| f64::from(pr.emissivity).clamp(0.0, 1.0));
                self.ledger.body_j += q * e;
                self.ledger.reflected_j += q * (1.0 - e);
                return p;
            }
            let c = cell(m, px, py);
            match c.kind {
                Kind::Empty => continue,
                // The beam's own melt is blown out of the kerf (vapour recoil, the row's eject speed back along the
                // beam) and the beam goes on: left in place it would soak the beam at the heat pass's ceiling and the
                // cut would stall.
                Kind::Liquid if Some(c.material) == melt && m.room() && m.kick(px, py, [-u[0] * self.row.eject_m_s, -u[1] * self.row.eject_m_s]) => {
                    m.vacate(px, py);
                    shot.blown += 1;
                    continue;
                }
                Kind::Grains | Kind::Liquid => {
                    shot.spots.push([p[0], p[1], q as f32]);
                    self.ledger.loose_j += q;
                }
                Kind::Ground => self.ground(m, (px, py), c.material, u, q, melt, now_s, shot),
            }
            return p;
        }
        self.ledger.out_j += q;
        [from[0] + u[0] * REACH_PX as f32, from[1] + u[1] * REACH_PX as f32]
    }

    /// `q` J on ground pixel `px` of `material`.
    #[allow(clippy::too_many_arguments)]
    fn ground(&mut self, m: &mut impl Matter, px: (i32, i32), material: u16, u: [f32; 2], q: f64, melt: Option<u16>, now_s: f64, shot: &mut Shot) {
        if m.protected_ground(px.0, px.1) {
            self.ledger.reflected_j += q;
            return;
        }
        let Some(pr) = m.props(material) else { return };
        let eps = f64::from(pr.emissivity.clamp(0.0, 1.0));
        self.ledger.reflected_j += (1.0 - eps) * q;
        self.ledger.ground_j += eps * q;
        let key = m.cell_of(px.0, px.1);
        let s = f64::from(m.pixel_m());
        let tau_s =
            if pr.conductivity_w_m_k > 0.0 { s * s * f64::from(pr.density_kg_m3 * pr.specific_heat_j_kg_k / pr.conductivity_w_m_k) } else { f64::INFINITY };
        let e = self.hot.entry(key).or_insert(Hot { j: 0.0, tau_s, at_s: now_s });
        let keep = (-(now_s - e.at_s).max(0.0) / e.tau_s).exp();
        self.ledger.conducted_j += e.j * (1.0 - keep);
        e.j = e.j * keep + eps * q;
        e.at_s = now_s;
        let held = e.j;
        let pixels: Vec<(i32, i32)> = (0..4)
            .map(|k| (key.0 + k % 2, key.1 + k / 2))
            .filter(|&(x, y)| in_world(m, x, y) && cell(m, x, y).kind == Kind::Ground && !m.protected_ground(x, y))
            .collect();
        let kg = pixels.len() as f64 * f64::from(pr.density_kg_m3) * s * s * s;
        let chars = pr.density_kg_m3 < self.row.char_below_kg_m3;
        let melt_c = melt.and_then(|id| m.props(id)).map_or(1100.0, |p| p.temperature_c);
        let cost =
            if chars { kg * f64::from(self.row.gasify_j_kg) } else { kg * f64::from(pr.specific_heat_j_kg_k * (melt_c - AMBIENT_C) + self.row.fusion_j_kg) };
        if pixels.is_empty() || held < cost || (!chars && melt.is_none()) {
            return;
        }
        // The cell goes: its heat spent on it, what is left over carried on into the cell beyond along the beam, the
        // melt front's heat.
        self.hot.remove(&key);
        self.ledger.spent_j += cost;
        m.break_cell(key, &pixels);
        let next = m.cell_of(px.0 + (2.0 * u[0]).round() as i32, px.1 + (2.0 * u[1]).round() as i32);
        let e = self.hot.entry(next).or_insert(Hot { j: 0.0, tau_s, at_s: now_s });
        e.j += held - cost;
        let (cx, cy) = (key.0 as f32 + 1.0, key.1 as f32 + 1.0);
        if chars {
            self.ledger.charred_kg += kg;
            shot.puffs.push([cx, cy, 2.0 * s as f32, (kg * f64::from(self.row.soot_share)) as f32, cost as f32]);
            shot.fires.push([cx, cy]);
            return;
        }
        self.ledger.melted_kg += kg;
        if let Some(id) = melt {
            let v = [-u[0] * self.row.eject_m_s, -u[1] * self.row.eject_m_s];
            for &(x, y) in &pixels {
                m.place(x as f32 + 0.5, y as f32 + 0.5, v, id);
            }
        }
    }

    /// The cells' heat leaked away by now, and those cold enough dropped.
    fn forget(&mut self, now_s: f64) {
        let ledger = &mut self.ledger;
        self.hot.retain(|_, e| {
            let keep = (now_s - e.at_s) < FORGET_TAUS * e.tau_s;
            if !keep {
                ledger.conducted_j += e.j;
            }
            keep
        });
    }

    /// Each hot cell and the share of the heat to take it to 1100 C it held when last struck.
    fn glow(&self, m: &impl Matter) -> Vec<[f32; 3]> {
        let s = f64::from(m.pixel_m());
        self.hot
            .iter()
            .filter_map(|(&(x, y), e)| {
                let pr = m.props(cell(m, x, y).material)?;
                let full = 4.0 * f64::from(pr.density_kg_m3) * s * s * s * f64::from(pr.specific_heat_j_kg_k) * 1100.0;
                let f = (e.j / full.max(1e-9)).min(1.0) as f32;
                (f > 0.02).then_some([x as f32, y as f32, f])
            })
            .take(256)
            .collect()
    }
}

fn in_world(m: &impl Matter, x: i32, y: i32) -> bool {
    let (w, h) = m.size();
    x >= 0 && y >= 0 && x < w && y < h
}
