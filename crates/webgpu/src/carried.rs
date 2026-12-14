//! The sprite's flight belongs to the fixed step, independent of the optional vehicle controls.
use crate::{GpuView, explosives::Explosives, strike::World};
use jp_play::{Charge, Flight, Flown, Matter, carried::Grip, impact};
use wasm_bindgen::prelude::*;

// Retain the last few swept segments across a multi-tick presentation. Never queue game actions here.
const TRAIL_S: f32 = 0.065;
const MAX_PATHS: usize = 384;
const MAX_EVENTS: usize = 4096;
const FLASH: f32 = 7.;

#[derive(Default)]
pub(crate) struct Carried {
    pub flight: Flight,
    paths: std::collections::VecDeque<[f32; 8]>,
    events: Vec<f32>,
    slots: Vec<(i64, u8)>,
    clipped: u32,
    contacts: Vec<(u32, f32)>,
}

impl Carried {
    pub fn busy(&self) -> bool {
        !self.flight.rounds.is_empty() || !self.flight.nades.is_empty() || !self.flight.bubbles.rows.is_empty()
    }

    pub fn flash(&mut self, grip: Grip, slot: u8, count: u32) {
        if slot != 3 {
            self.slots.extend(self.flight.rounds.iter().rev().take(count as usize).map(|r| (r.id, slot)));
        }
        self.event([FLASH, grip.tip[0], grip.tip[1], grip.angle, slot as f32, count as f32]);
    }

    fn event(&mut self, e: [f32; 6]) {
        if self.events.len() < MAX_EVENTS * 6 {
            self.events.extend(e);
        } else {
            self.clipped += 1;
        }
    }
    fn path(&mut self, path: [f32; 8]) {
        if self.paths.len() >= MAX_PATHS {
            self.paths.pop_front();
            self.clipped += 1;
        }
        self.paths.push_back(path);
    }
}

impl GpuView {
    pub(crate) fn step_carried(&mut self) {
        let c = &mut self.carried;
        let dt = self.tick_s;
        for path in &mut c.paths {
            path[5] -= dt / TRAIL_S;
        }
        while c.paths.front().is_some_and(|path| path[5] <= 0.) {
            c.paths.pop_front();
        }
        if !c.busy() {
            return;
        }
        let w = &mut World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
        let s = w.pixel_m();
        let mark = w.sensed.cut.len();
        let play = &mut self.play;
        let row = Explosives::player_row();
        let charge = Charge { row: &row, g: None };
        w.sensed.carried_contacts = Some(std::mem::take(&mut c.contacts));
        let steps = c.flight.step(w, &mut play.impacts, &mut play.draws, &play.guns, charge, dt);
        c.contacts = w.sensed.carried_contacts.take().unwrap_or_default();
        for (id, impulse) in c.contacts.drain(..) {
            self.props.note_contact(id, impulse / dt);
            if let Some(e) = self.robots.iter_mut().find(|e| e.id == id) {
                e.hits = e.hits.saturating_add(1);
            }
        }
        self.explosives.heaves.append(&mut c.flight.heaves);
        let mut burst = false;
        for f in steps {
            let strike = match f {
                Flown::Blast { at, blast } => {
                    // The existing Flight has already divided energy between fragments and the world.
                    let kg = (blast.energy_j / f64::from(row.tnt_j_kg)) as f32;
                    self.explosives.player_blast(w, &mut self.vessels, at, kg, &blast);
                    burst = true;
                    continue;
                }
                Flown::Exhaust { puffs } => {
                    for [x, y, r, soot, heat] in puffs {
                        w.live.puff(x * s, y * s, r, soot, heat);
                    }
                    continue;
                }
                Flown::Round { id, from, strike, ricochet, done, .. } => {
                    if id != 0 {
                        let slot = c.slots.iter().find(|(i, _)| *i == id).map_or(0, |v| v.1);
                        let hit = ricochet || done && (strike.spent_j + strike.glanced_j > 0.);
                        c.path([from[0], from[1], strike.end[0], strike.end[1], slot as f32, 1., hit as u8 as f32, ricochet as u8 as f32]);
                    }
                    strike
                }
                Flown::Muzzle { strike, .. } => strike,
            };
            for &e in strike.events.as_chunks::<6>().0 {
                if e[0] == impact::PUFF {
                    w.live.puff(e[1] * s, e[2] * s, e[3] * s, e[4], e[5]);
                } else if e[0] != impact::WAKE {
                    c.event(e);
                }
            }
        }
        c.slots.retain(|(id, _)| c.flight.rounds.iter().any(|r| r.id == *id));
        if burst && !self.hold.on && w.sensed.cut.len() > mark {
            let mut cuts = std::mem::take(&mut w.sensed.cut);
            self.vessels.detach_after_blast(w, &cuts[mark..]);
            cuts.truncate(mark);
            w.sensed.cut = cuts;
        }
        if !w.sensed.environment.is_empty() {
            w.live.queue_environment(&w.sensed.environment);
            w.sensed.environment.clear();
        }
    }
}

#[wasm_bindgen]
impl GpuView {
    /// Recent endpoints for the workshop probe, including shots that finished inside the tick.
    pub fn runner_fx(&self) -> Vec<f32> {
        self.carried.paths.iter().flat_map(|p| [p[2], p[3], p[4], 0.]).chain(self.carried.flight.nades.iter().flat_map(|n| [n.x, n.y, 3., 0.])).collect()
    }
    /// v1: start xy, end xy, slot (zero for fragments), remaining brightness, hit, deflection.
    pub fn runner_paths_v1(&self) -> Vec<f32> {
        self.carried.paths.iter().flatten().copied().collect()
    }
    /// v1: id, slot, world px, kg, m/s, age s, rotation rad, contact countdown s.
    pub fn runner_objects_v1(&self) -> Vec<f32> {
        let c = &self.carried;
        let shots = c.flight.rounds.iter().map(|r| {
            let slot = c.slots.iter().find(|(id, _)| *id == r.id).map_or(0, |v| v.1);
            [r.id as f32, slot as f32, r.x, r.y, r.mass_kg, r.v[0], r.v[1], r.age_s, r.v[1].atan2(r.v[0]), -1.]
        });
        let objects = c.flight.nades.iter().map(|n| {
            let p = n.object.as_ref();
            let units = p.map_or(n.initial_units, |o| o.remaining_units);
            [
                (n.id & 0x0fff_ffff) as f32,
                3.,
                n.x,
                n.y,
                (units as f64 * jp_bodies::KG_PER_UNIT) as f32,
                n.v[0],
                n.v[1],
                n.age_s,
                p.map_or(0., |o| o.angle_rad),
                if n.armed { n.fuse_s } else { -1. },
            ]
        });
        shots.chain(objects).flatten().collect()
    }
    /// v1: live liquid wakes.
    pub fn runner_wakes_v1(&self) -> Vec<f32> {
        self.carried.flight.bubbles.rows.iter().flat_map(|b| [b.x, b.y, b.pop_s]).collect()
    }
    pub fn runner_events_ready(&self) -> bool {
        !self.carried.events.is_empty()
    }
    /// Six floats per impact as in GpuView::fly, plus code 7 for the held sprite flash.
    pub fn take_runner_events_v1(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.carried.events)
    }
    pub fn runner_ledger_v1(&self) -> Vec<f64> {
        let f = &self.carried.flight;
        vec![f.source_units as f64, f.owned_units() as f64, self.carried.clipped as f64, (f.refused_objects + f.refused_rounds) as f64]
    }
}
