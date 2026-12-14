//! Arcade effects in play pixels. Sweep each dot against the matter copy and body masks.
use crate::{GpuView, strike::World};
use jp_play::{Kind, Matter};
use wasm_bindgen::prelude::*;

#[derive(Default)]
pub(crate) struct Pulses(Vec<Dot>);
struct Dot {
    at: [f32; 2],
    v: [f32; 2],
    kind: u8,
    left: f32,
    flash: f32,
}

impl Pulses {
    pub fn emit(&mut self, at: [f32; 2], aim: f32, slot: u8, d: f32) -> f32 {
        let n = if slot == 2 { 5 } else { 1 };
        let speed = if slot == 3 { 160. } else { 420. } * d;
        for i in 0..n {
            if self.0.len() >= 36 {
                break;
            }
            let a = aim + (i as f32 - 0.5 * (n - 1) as f32) * 0.083;
            self.0.push(Dot { at, v: [speed * a.cos(), speed * a.sin()], kind: slot, left: if slot == 3 { 1.25 } else { 0.95 }, flash: 0. });
        }
        [0., 0.22, 0.62, 0.9][slot as usize]
    }
}

impl GpuView {
    pub(crate) fn step_pulses(&mut self) {
        if self.pulses.0.is_empty() {
            return;
        }
        let d = self.play_density() as f32;
        let dt = self.tick_s;
        let me = self.player.as_ref().map(|p| p.id);
        let w = &mut World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
        let s = w.pixel_m();
        self.pulses.0.retain_mut(|p| {
            if p.flash > 0. {
                p.flash -= dt;
                return p.flash > 0.;
            }
            p.left -= dt;
            p.v[1] -= w.gravity_m_s2() * dt / s;
            let n = ((p.v[0].abs().max(p.v[1].abs()) * dt * 1.5).ceil() as i32).clamp(1, 64);
            let mut hit = None;
            for _ in 0..n {
                p.at[0] += p.v[0] * dt / n as f32;
                p.at[1] += p.v[1] * dt / n as f32;
                let [x, y] = p.at;
                if x < 0. || y < 0. || x >= w.sensed.w as f32 || y > w.sensed.h as f32 + 80. * d {
                    return false;
                }
                let c = w.at(x as i32, y as i32);
                hit = w.sim.bodies.body_at(x * s, y * s, s).map(|q| q.0).filter(|id| Some(*id) != me);
                if hit.is_some() || c.kind.solid() || p.left <= 0. {
                    break;
                }
                if c.kind == Kind::Liquid {
                    p.v = p.v.map(|v| v * 0.97);
                    if p.kind != 3 && p.v[0].hypot(p.v[1]) < 130. * d {
                        break;
                    }
                }
            }
            let [x, y] = p.at;
            let cell = w.at(x as i32, y as i32);
            if hit.is_none() && !cell.kind.solid() && p.left > 0. && !(cell.kind == Kind::Liquid && p.kind != 3 && p.v[0].hypot(p.v[1]) < 130. * d) {
                return true;
            }
            let radius = if p.kind == 3 { 17. } else { 4. } * d;
            let mag = p.v[0].hypot(p.v[1]).max(1.);
            let direction = p.v.map(|v| v / mag);
            // Sectors of the pressure pulse, each a bounded matter edit.
            for j in -2..=2 {
                for i in -2..=2 {
                    if i * i + j * j > 5 {
                        continue;
                    }
                    let step = radius / 2.5;
                    let a = |t: f32, k: i32| (t + (k as f32 - 0.5) * step).round() as i32;
                    let radial = [i as f32, j as f32];
                    let v = if p.kind == 3 { radial.map(|v| v * 2.3) } else { direction.map(|v| v * 3.) };
                    w.live.impulse(a(x, i), a(y, j), a(x, i + 1), a(y, j + 1), v[0], v[1], 0);
                }
            }
            let targets: Vec<_> = w
                .sim
                .bodies
                .iter()
                .filter_map(|(b, pose)| {
                    let [u, v] = b.mass.com_m.map(|q| q as f32);
                    let delta = [(pose.x_m + u * pose.cos - v * pose.sin) / s - x, (pose.y_m + u * pose.sin + v * pose.cos) / s - y];
                    let dist = delta[0].hypot(delta[1]);
                    if hit != Some(b.id) && !(p.kind == 3 && dist < radius * 1.8) {
                        return None;
                    }
                    let change = if p.kind == 3 { delta.map(|q| 3. * q / dist.max(1.)) } else { direction.map(|q| q * 0.85) };
                    Some((b.id, change.map(|q| q * b.mass.mass_kg as f32)))
                })
                .collect();
            for (id, j) in targets {
                let taken = w.sim.bodies.impulse_at_bounded(id, [x * s, y * s], j, s, 8.);
                self.props.note_contact(id, taken * j[0].hypot(j[1]) / dt);
            }
            p.flash = 0.14;
            true
        });
    }
}
#[wasm_bindgen]
impl GpuView {
    pub fn runner_fx(&self) -> Vec<f32> {
        self.pulses.0.iter().flat_map(|p| [p.at[0], p.at[1], p.kind as f32, p.flash]).collect()
    }
}
