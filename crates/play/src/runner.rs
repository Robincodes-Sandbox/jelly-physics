//! A single playable sprite. The same sampled cells supply the contact queries and the matter mask (ADR 0134).
mod footing;
pub use footing::FOOT_CONTACT_PX;
mod motion;

const ATLAS: &[u8; 6 * 26 * 36 * 4] = include_bytes!("../../../data/runner/cells.rgba");
const STRIDE: [usize; 4] = [1, 2, 3, 0];
const SUFFOCATE_S: f32 = 2.;
pub const MAX_SPEED: f32 = 8.;

#[derive(Clone, Copy, Default)]
pub struct Input {
    pub axis: f32,
    pub jump: bool,
    pub swim_held: bool,
    pub duck: bool,
    pub face: f32,
    pub pouring: bool,
}

#[derive(Clone, Copy, Default)]
pub struct Cell {
    pub hard: bool,
    pub body: u32,
    pub velocity: [f32; 2],
    pub grain: bool,
    pub cohesion_pa: f32,
    pub wet: bool,
    pub hot: bool,
}

pub struct Frame {
    pub w: i32,
    pub h: i32,
    pub colours: Vec<Option<[u8; 3]>>,
    pub pixels: Vec<[i32; 2]>,
    soles: Vec<[i32; 2]>,
    edges: Vec<[i32; 2]>,
}

impl Frame {
    fn new(n: usize, d: i32) -> Self {
        let (w, h) = (26 * d, 36 * d);
        let mut f = Self { w, h, colours: Vec::with_capacity((w * h) as usize), pixels: vec![], soles: vec![], edges: vec![] };
        for y in 0..h {
            for x in 0..w {
                let u = if n >= 6 { 25 - x / d } else { x / d };
                let i = 4 * ((n % 6) * 936 + (y / d * 26 + u) as usize);
                let colour = (ATLAS[i + 3] > 0).then(|| [ATLAS[i], ATLAS[i + 1], ATLAS[i + 2]]);
                f.colours.push(colour);
                if colour.is_some() {
                    f.pixels.push([x - w / 2, y]);
                }
            }
        }
        for x in 0..w {
            if let Some(y) = (0..h).find(|&y| f.colours[(y * w + x) as usize].is_some())
                && y < 5 * d
            {
                f.soles.push([x - w / 2, y]);
            }
        }
        // Sample the exterior at a constant play-pixel spacing, including gaps between limbs.
        for &[x, y] in &f.pixels {
            for [a, b] in [[-1, 0], [1, 0], [0, 1], [0, -1]] {
                let (u, v) = (x + w / 2 + a, y + b);
                if (if a == 0 { x } else { y }) % d == 0 && (u < 0 || u >= w || v < 0 || v >= h || f.colours[(v * w + u) as usize].is_none()) {
                    f.edges.push([x + a * 2 * d, y + b * 2 * d]);
                }
            }
        }
        f
    }
    pub fn hit(&self, at: [f32; 2], get: &impl Fn(i32, i32) -> Cell) -> Option<Cell> {
        let [x, y] = at.map(|p| p.round() as i32);
        self.pixels.iter().find_map(|&[u, v]| {
            let c = get(x + u, y + v);
            c.hard.then_some(c)
        })
    }
}

pub struct Runner {
    pub at: [f32; 2],
    pub v: [f32; 2],
    pub frame: usize,
    pub health: f32,
    pub contact_grace_s: f32,
    pub burning: f32,
    pub trapped: bool,
    pub air_s: f32,
    pub grounded: bool,
    pub wet: f32,
    pub temp_k: f32,
    pub input: Input,
    jump: motion::Jump,
    fall_peak: f32,
    leaving_bank: bool,
    breached: bool,
    kick_s: f32,
    phase: f32,
    d: i32,
    frames: [Frame; 12],
}

/// Use the fluid component of the measured impulse, never aim or distance.
pub fn spray_damage(delta_mps: f32) -> f32 {
    let t = motion::tuning();
    ((delta_mps - t.spray_threshold_mps) * t.spray_hp_per_mps).clamp(0., t.spray_max_hp)
}

impl Runner {
    // A support reaction can return the motion we just drove into the contact.
    // Only the excess over the planted stride is an external blow.
    pub fn stride_speed(&self) -> f32 {
        if self.grounded && self.input.axis * self.v[0] > 0. { self.v[0].abs() } else { 0. }
    }

    pub fn robot_contact(&mut self, dir: f32) {
        if self.contact_grace_s > 0. || self.health <= 0. {
            return;
        }
        self.contact_grace_s = motion::tuning().contact_grace_s;
        self.health = (self.health - 4.).max(0.);
        self.v[0] = (self.v[0] + dir * 0.7).clamp(-MAX_SPEED, MAX_SPEED);
    }

    pub fn new(at: [f32; 2], density: i32) -> Self {
        let d = density.clamp(1, 3);
        Self {
            at,
            v: [0.; 2],
            frame: 0,
            health: 100.,
            contact_grace_s: 0.,
            burning: 0.,
            trapped: false,
            air_s: 0.,
            grounded: false,
            wet: 0.,
            temp_k: 293.,
            input: Input::default(),
            jump: motion::Jump::default(),
            fall_peak: at[1],
            leaving_bank: false,
            breached: false,
            kick_s: 0.,
            phase: 0.,
            d,
            frames: std::array::from_fn(|i| Frame::new(i, d)),
        }
    }
    pub fn shape(&self) -> &Frame {
        &self.frames[self.frame]
    }
    pub fn origin(&self) -> [f32; 2] {
        [self.at[0].round() - self.shape().w as f32 * 0.5, self.at[1].round()]
    }
    pub fn mass(&self, s: f32) -> f32 {
        // The same mass in every pose, one simulation pixel deep.
        self.frames[0].pixels.len() as f32 * 1060. * s.powi(3)
    }
    pub fn ignite(&mut self, at: [f32; 2], r: f32) {
        if self.wet < 0.45 && self.shape().pixels.iter().any(|&[u, v]| (self.at[0] + u as f32 - at[0]).hypot(self.at[1] + v as f32 - at[1]) <= r) {
            self.burning = 2.;
        }
    }
    pub fn step(&mut self, dt: f32, s: f32, g: f32, impulse: [f32; 2], get: impl Fn(i32, i32) -> Cell, mut contact: impl FnMut(Cell, [f32; 2], [f32; 2])) {
        self.contact_grace_s = (self.contact_grace_s - dt).max(0.);
        // A moving mask can enter this frame between sweeps. Follow its local
        // velocity at most one tick. A blocked escape is a crush, never a search
        // for a free point on the other side of the body.
        let mut embedded = false;
        if let Some(c) = self.shape().hit(self.at, &get) {
            let speed = c.velocity[0].hypot(c.velocity[1]);
            embedded = true;
            if c.body != 0 && speed.is_finite() && speed > 0.01 {
                let n = c.velocity.map(|a| a / speed);
                let closing = (speed - self.v[0] * n[0] - self.v[1] * n[1]).clamp(0., MAX_SPEED);
                let limit = ((speed * dt / s).ceil() as i32 + 1).min(6);
                for i in 1..=limit {
                    let next = [self.at[0] + i as f32 * n[0], self.at[1] + i as f32 * n[1]];
                    if let Some(w) = self.shape().hit(next, &get) {
                        if w.body != c.body {
                            break;
                        }
                    } else {
                        self.at = next;
                        embedded = false;
                        break;
                    }
                }
                contact(c, self.at, n.map(|a| -a * closing * self.mass(s)));
                let excess = closing - self.stride_speed();
                self.v = [self.v[0] + closing * n[0], self.v[1] + closing * n[1]];
                self.health = (self.health - 5. * (excess - 3.5).max(0.) - if embedded { 40. * dt } else { 0. }).max(0.);
            }
        }
        let [x, y] = self.at.map(|p| p.round() as i32);
        let d = self.d;
        let scale = d as f32 * s;
        let kg = self.mass(s);
        let mut wet = 0;
        let mut packed = 0;
        let mut cohesive_load = false;
        let mut covered = 0;
        let mut hot = false;
        for &[u, v] in &self.shape().edges {
            let c = get(x + u, y + v);
            wet += usize::from(c.wet);
            packed += usize::from(c.grain);
            cohesive_load |= c.grain && c.cohesion_pa > 0.;
            hot |= c.hot;
        }
        self.wet = wet as f32 / self.shape().edges.len().max(1) as f32;
        let drag = packed as f32 / self.shape().edges.len().max(1) as f32;
        let height = if self.frame % 6 == 5 { 29 } else { 36 };
        // Water pulled away from the mask leaves intermittent dry edge cells.
        // Probe both banks at play scale. A stray drop cannot make a stroke.
        let wet_row = |v: i32| {
            let row = y + v * d;
            [-1, 1].into_iter().all(|side| (10..=16).any(|u| get(x + side * u * d, row).wet))
        };
        let head_wet = wet_row(height - 3);
        let rows = [3, 9, 15, 21, 27].map(wet_row);
        let immersed = rows.iter().filter(|&&wet| wet).count();
        let swimming = immersed >= 2 && self.wet > 0.08;
        let near_surface = swimming && rows[0] && !rows[3] && !rows[4] && !head_wet;
        for i in -4..=4 {
            if (0..4).any(|j| get(x + 2 * i * d, y + (height + 1 + 2 * j) * d).grain) {
                covered += 1;
            }
        }
        self.trapped = embedded || (covered >= 5 && drag > 0.18) || drag > 0.65;
        self.air_s = if self.trapped || self.wet > 0.83 || (swimming && head_wet) { self.air_s + dt } else { (self.air_s - 3. * dt).max(0.) };
        if self.wet > 0.38 {
            self.burning = 0.;
        } else if hot || self.temp_k > 345. {
            self.burning = 2.;
        }
        self.burning = (self.burning - dt).max(0.);
        let harm = if hot {
            65.
        } else if self.burning > 0. {
            22.
        } else {
            0.
        };
        self.health = (self.health - dt * (harm + if self.air_s > SUFFOCATE_S { 14. } else { 0. })).max(0.);
        if embedded {
            self.jump = motion::Jump::default();
            self.v = [0., 0.];
            self.input.jump = false;
            return;
        }
        let mut support = None;
        let mut grains = 0;
        let mut seated = 0;
        let mut bearing_n = 0.;
        for &[u, v] in &self.shape().soles {
            for i in 1..=2 * d {
                let c = get(x + u, y + v - i);
                if c.hard {
                    support = Some(c);
                    break;
                }
                if c.grain
                    && (1..=2 * d).all(|j| {
                        let below = get(x + u, y + v - i - j);
                        below.grain || below.hard
                    })
                {
                    grains += 1;
                    seated += usize::from(i <= d);
                    // The cohesive term of the bearing capacity, with the frictionless lower bound Nc = pi + 2.
                    if c.cohesion_pa > 0. {
                        bearing_n += (std::f32::consts::PI + 2.) * c.cohesion_pa * s * s;
                    }
                    break;
                }
            }
        }
        let on_sand = grains * 5 >= self.shape().soles.len().max(1);
        let bed = if !self.trapped && !swimming && self.v[1] <= 0.25 { self.bed(&get) } else { footing::Bed::default() };
        let reach = if self.grounded { 4. } else { 2. };
        let contact_height = bed.height.filter(|&h| h >= self.at[1] - reach * d as f32);
        self.grounded = (support.is_some() || on_sand || contact_height.is_some()) && self.v[1] <= 0.25;
        let alive = self.health > 0.;
        let controls = if alive && !self.trapped { self.input } else { Input::default() };
        let under = support.unwrap_or_default();
        let tuning = motion::tuning();
        let swim_speed = (g * scale * 9.).sqrt();
        let walk = swim_speed.max(scale * tuning.speed_px_s * (scale / tuning.stride_m).sqrt().min(1.)).min(MAX_SPEED);
        let launch = scale * tuning.launch_px_s;
        let planted = self.grounded && self.v[1] <= 0.;
        let in_water = swimming || self.breached || self.wet > 0.25;
        // While walking off a loose bank, fine-grid sprites descend with
        // the same scale factor as their shorter stride. Jumps keep the dry arc.
        if self.v[1] > 0. || in_water || self.trapped {
            self.leaving_bank = false;
        } else if self.grounded {
            self.leaving_bank = on_sand || contact_height.is_some();
        }
        let gravity_mps2 = if in_water || self.trapped {
            g
        } else {
            let dry = scale * tuning.gravity_px_s2 * (g / 9.81);
            if self.leaving_bank { dry * (scale / tuning.stride_m).sqrt().min(1.) } else { dry }
        };
        let can_jump = alive && !self.trapped && !swimming;
        if can_jump && !self.grounded && !in_water {
            self.vault(scale, &get);
        }
        if can_jump {
            self.jump.begin(self.grounded, self.v[1], controls.jump);
            if !controls.swim_held {
                self.jump.release(self.at[1] / d as f32, scale, gravity_mps2, dt, &mut self.v[1]);
            }
        } else {
            self.jump = motion::Jump::default();
        }
        // A solid floor under loose fill gives the foot purchase. Limit
        // the desired pace, while retaining the actual load in the impulse.
        let wading = support.is_some() && !cohesive_load && drag >= tuning.wade_load && !in_water;
        let traction = if wading { tuning.wade_stride } else { (1. - drag).max(0.08) };
        let accel = dt
            * if self.grounded {
                walk / if !wading && (on_sand || contact_height.is_some()) { tuning.bed_s } else { tuning.ground_s }
            } else if self.wet > 0.25 {
                tuning.water_g * g
            } else if controls.axis != 0. {
                walk / tuning.steer_s
            } else {
                walk / tuning.coast_s
            };
        let speed =
            walk * if controls.duck {
                0.42
            } else if controls.pouring && self.grounded {
                tuning.pour_stride
            } else {
                1.
            } * traction;
        let target = controls.axis * speed + under.velocity[0];
        // A planted stride can push against this tick's grain load. When
        // idle, preserve the response to incoming material and moving floors.
        let striding = self.grounded && controls.axis != 0. && !swimming;
        if !striding {
            self.v[0] += (target - self.v[0]).clamp(-accel, accel);
        }
        self.v[1] -= gravity_mps2 * dt;
        for (v, j) in self.v.iter_mut().zip(impulse) {
            *v = (*v + (j / kg).clamp(-2., 2.)) / (1. + dt * (drag * 16. + self.wet * 2.));
        }
        if striding {
            self.v[0] += (target - self.v[0]).clamp(-accel, accel);
        }
        let yield_share = (1. - bearing_n / (kg * g).max(f32::EPSILON)).max(0.);
        let bed_y = bed.height.map(|h| {
            let target = h - 0.55 * d as f32 * yield_share;
            // The top row of a loose bed flickers by a fraction of a cell.
            // Keep the planted sole still until it has a full tread to follow.
            if striding && bed.level && (target - self.at[1]).abs() < d as f32 { self.at[1] } else { target }
        });
        if (on_sand || contact_height.is_some()) && self.grounded {
            // Stop the slow yield once a stationary foot is seated on a
            // backed layer. Loss of support still starts a fall immediately.
            let settling = match bed_y {
                _ if !striding && seated * 5 >= self.shape().soles.len().max(1) => 0.,
                Some(h) if self.at[1] <= h => 0.,
                Some(h) if self.at[1] - h > 2. * d as f32 => walk,
                _ => 0.04 * walk * yield_share,
            };
            self.v[1] = self.v[1].max(-settling);
        }
        if !self.input.swim_held || (self.grounded && !swimming) {
            self.breached = false;
        }
        if swimming && !self.trapped {
            self.v[1] += g * dt * 0.72 * immersed as f32 / 5.;
            if controls.duck {
                self.v[1] -= tuning.dive_g * g * dt;
            } else if (controls.swim_held || controls.jump) && !self.breached {
                if near_surface {
                    self.v[1] = self.v[1].max((2. * g * scale * 46.).sqrt());
                    self.breached = true;
                    self.kick_s = 0.085;
                } else {
                    self.v[1] += (1.55 * swim_speed - self.v[1]).clamp(0., g * dt * 2.4);
                }
                self.grounded = false;
            }
        } else if can_jump && self.jump.launch(self.grounded, d, self.at[1] / d as f32) {
            self.v[1] = launch;
            self.grounded = false;
        }
        // Finish the last kick while the feet still drag through water.
        // Fine grids have a lower sweep limit, so spread the impulse over time.
        if self.kick_s > 0. && controls.swim_held && !controls.duck && self.wet > 0.04 && self.v[1] > 0. {
            self.v[1] += (2.7 - self.v[1]).clamp(0., g * dt * 1.4);
            self.kick_s -= dt;
        } else {
            self.kick_s = 0.;
        }
        self.input.jump = false;
        if self.trapped {
            self.v[0] *= 0.14;
            self.v[1] = self.v[1].min(0.) * 0.14;
        }
        let limit = (tuning.cap_px_s * scale).min(6. * scale / dt);
        self.v[0] = self.v[0].clamp(-MAX_SPEED.min(limit), MAX_SPEED.min(limit));
        self.v[1] = self.v[1].clamp(-limit, limit);
        if striding && self.grounded && controls.axis * self.v[0] > 0. && bed.blocked[usize::from(self.v[0] > 0.)] {
            // A submerged toe can push through a yielding bank, but a
            // standing face above the waist must still stop the stride.
            let dir = controls.axis.signum() as i32;
            let front = x + dir * footing::TOE_PX * d;
            let cohesive = (-1..=1).any(|i| {
                let toe = get(front + i * d, y + 8 * d - 1);
                toe.grain && toe.cohesion_pa > 0.
            });
            let tall = (0..=4).any(|i| get(front + dir * i * d, y + tuning.wade_px * d).grain);
            if cohesive || tall {
                self.v[0] = 0.;
            } else {
                self.v[0] = self.v[0].clamp(-walk * tuning.wade_stride, walk * tuning.wade_stride);
            }
        }
        let steps = ((self.v[0].abs().max(self.v[1].abs()) * dt / s).ceil() as usize).clamp(1, 6 * d as usize);
        let before = self.at;
        for _ in 0..steps {
            for axis in 0..2 {
                if self.v[axis] == 0. {
                    continue;
                }
                let mut next = self.at;
                next[axis] += self.v[axis] * dt / (s * steps as f32);
                if let Some(c) = self.shape().hit(next, &get) {
                    if axis == 0
                        && self.grounded
                        && !self.trapped
                        && let Some(rise) = (1..=d * tuning.step_px)
                            .take_while(|&i| self.shape().hit([self.at[0], self.at[1] + i as f32], &get).is_none())
                            .find(|&i| self.shape().hit([next[0], next[1] + i as f32], &get).is_none())
                    {
                        self.at = [next[0], next[1] + rise as f32];
                        continue;
                    }
                    if axis == 1 && self.v[1] > 0. {
                        if c.body == 0 && self.clear_lip(next, &get) {
                            continue;
                        }
                        self.jump.bonk();
                    }
                    let dv = self.v[axis] - c.velocity[axis];
                    if axis == 1 && dv < 0. {
                        self.grounded = true;
                    }
                    if axis == 0 && dv.abs() > 5.5 {
                        self.health = (self.health - 6. * (dv.abs() - 5.5)).max(0.);
                    }
                    if c.body != 0 {
                        let mut j = [0.; 2];
                        j[axis] = kg * dv;
                        contact(c, self.at, j);
                    }
                    self.v[axis] = c.velocity[axis].clamp(-limit, limit);
                } else {
                    self.at = next;
                }
            }
        }
        // Follow descending ground only from a planted stride. Never pull a jumping
        // player down, or snap across empty space on the far side of a ledge.
        if planted && striding && support.is_some() && self.grounded && self.v[1] <= 0. && self.at[0] != before[0] {
            for i in 1..=tuning.snap_px * d {
                if self.shape().hit([self.at[0], self.at[1] - i as f32], &get).is_some() {
                    self.at[1] -= (i - 1) as f32;
                    self.v[1] = 0.;
                    break;
                }
            }
        }
        self.fall_peak = self.fall_peak.max(self.at[1]);
        if self.grounded || swimming || self.trapped {
            let drop = ((self.fall_peak - self.at[1]) / d as f32).round();
            if self.grounded && !in_water {
                self.health = (self.health - (drop - tuning.safe_drop_px).max(0.) * tuning.drop_hp_px).max(0.);
            }
            self.fall_peak = self.at[1];
        }
        // A sweep may reach the floor after the sole probe. Consume a waiting
        // press here so it need not survive an additional tick.
        if can_jump && self.grounded && self.jump.launch(true, d, self.at[1] / d as f32) {
            self.v[1] = launch.min(limit);
            self.grounded = false;
        }
        self.jump.finish();
        if striding
            && self.grounded
            && self.v[1] <= 0.25
            && let Some(h) = bed_y
        {
            self.follow_bed(h, self.at[0] - before[0], &get);
        }
        self.phase = (self.phase + (self.at[0] - before[0]).abs() / (4.5 * d as f32)) % 4.;
        let pose = if controls.duck || !alive {
            5
        } else if !self.grounded {
            4
        } else if controls.axis != 0. {
            STRIDE[self.phase as usize]
        } else {
            0
        };
        let facing = if controls.face == 0. { self.frame >= 6 } else { controls.face < 0. };
        let next = pose + usize::from(facing) * 6;
        // Do not animate the supporting heel out from under a descending stride.
        let planted_pose =
            || self.frames[next].soles.iter().any(|&[u, v]| (1..=2 * d).any(|j| get(self.at[0].round() as i32 + u, self.at[1].round() as i32 + v - j).hard));
        if next != self.frame && self.frames[next].hit(self.at, &get).is_none() && (!striding || !self.grounded || support.is_none() || planted_pose()) {
            self.frame = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_second_robot_cannot_stack_damage_or_knockback() {
        let mut r = Runner::new([0., 0.], 1);
        r.robot_contact(1.);
        for _ in 0..29 {
            let previous = r.v;
            r.robot_contact(-1.);
            assert_eq!(r.v, previous);
            assert_eq!(r.health, 96.);
            r.step(1. / 60., 0.0375, 9.81, [0.; 2], |_, y| Cell { hard: y < 0, ..Cell::default() }, |_, _, _| {});
        }
        for _ in 0..2 {
            r.step(1. / 60., 0.0375, 9.81, [0.; 2], |_, y| Cell { hard: y < 0, ..Cell::default() }, |_, _, _| {});
        }
        r.robot_contact(-1.);
        assert_eq!(r.health, 92.);
        assert_eq!(spray_damage(0.01), 0.);
        assert!(spray_damage(1.) > spray_damage(0.3));
    }
    #[test]
    fn loose_row_cannot_support_a_runner_but_a_pile_can() {
        for d in [1, 2, 3] {
            for backed in [false, true] {
                let mut r = Runner::new([0., 0.], d);
                r.step(1. / 60., 0.015 / d as f32, 9.81, [0.; 2], |_, y| Cell { grain: y == -1 || (backed && y < 0), ..Cell::default() }, |_, _, _| {});
                assert_eq!(r.grounded, backed);
            }
        }
    }
    #[test]
    fn swim_honours_a_roof_and_dive_reverses_the_stroke() {
        let water = |_: i32, y: i32| Cell { wet: y < 50, hard: y >= 50, ..Cell::default() };
        let mut r = Runner::new([0., 0.], 1);
        r.input.swim_held = true;
        let step = |r: &mut Runner| r.step(1. / 60., 0.015, 9.81, [0.; 2], water, |_, _, _| {});
        for _ in 0..30 {
            step(&mut r);
        }
        let crown = r.shape().pixels.iter().map(|v| v[1]).max().expect("sprite");
        assert_eq!(r.at[1].round() as i32 + crown, 49);
        assert!(!r.grounded);
        r.input.duck = true;
        for _ in 0..15 {
            step(&mut r);
        }
        assert!(r.v[1] < 0. && r.at[1] < 0.);
    }
    #[test]
    fn rising_mask_lifts_the_soles_but_a_low_ceiling_blocks_them() {
        for roof in [35, 50] {
            let mut a = Runner::new([20., 0.], 1);
            let mut reaction = 0.;
            a.step(
                1. / 60.,
                0.03,
                9.81,
                [0.; 2],
                |_, y| {
                    if y < 1 { Cell { hard: true, body: 1, velocity: [0., 1.], ..Cell::default() } } else { Cell { hard: y >= roof, ..Cell::default() } }
                },
                |_, _, j| reaction += j[1],
            );
            assert!(reaction < 0.);
            assert_eq!(a.trapped, roof == 35);
            if a.trapped {
                assert!(a.health < 100.);
                assert_eq!(a.at[1], 0.);
            } else {
                assert!((1.0..=2.).contains(&a.at[1]));
            }
        }
    }
    #[test]
    fn alpha_drives_contact_and_a_low_roof_blocks_standing() {
        let mut a = Runner::new([20., 0.], 1);
        let f = a.shape();
        let test = |u, v| f.hit(a.at, &|x, y| Cell { hard: x == 20 + u && y == v, ..Cell::default() }).is_some();
        assert!(test(0, 22));
        assert!(!test(-12, 35));
        assert!(!test(-1, 1));
        a.input.duck = true;
        a.step(1. / 60., 0.03, 9.81, [0.; 2], |_, y| Cell { hard: y < 0, ..Cell::default() }, |_, _, _| {});
        assert_eq!(a.frame, 5);
        a.input.duck = false;
        a.step(1. / 60., 0.03, 9.81, [0.; 2], |_, y| Cell { hard: !(0..30).contains(&y), ..Cell::default() }, |_, _, _| {});
        assert_eq!(a.frame, 5);
    }
}
