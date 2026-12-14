//! Workshop patrols. The colour raster supplies the terrain sweep and the visible body.
use crate::runner::Cell;

pub const LIMIT: usize = 12;
const WALKER: [&[u8]; 18] = [
    b"...........#......",
    b"..........#r#.....",
    b"....#########.....",
    b"...#hwwwwwwww#....",
    b"..#wsssssssssw#...",
    b"..#s#########s#...",
    b"..#g#rrrrryy#g#...",
    b".##g#########g##..",
    b"#sw#ggsssggg#ws#..",
    b"#sg#orooooyy#gs#..",
    b".##sooooyoosg##...",
    b"...#gggggggg#.....",
    b"....########......",
    b"....#sg##sg#......",
    b"....#gg##gg#......",
    b"...#gs#..#sg#.....",
    b"..#sww#..#wws#....",
    b"..#####..#####....",
];
const DRONE: [&[u8]; 13] = [
    b"...##............##...",
    b"..#ss#..........#ss#..",
    b"########......########",
    b"..#gg#..######..#gg#..",
    b".#ohwo##hwwwww##owho#.",
    b".#oog#swwsssswws#goo#.",
    b"..####sg######gs####..",
    b"...yc#gg#ryyr#gg#cy...",
    b"...c..#g######g#..c...",
    b".......#ssggss#.......",
    b"........######........",
    b".........#cc#.........",
    b"..........cc..........",
];

#[derive(Clone)]
pub struct Robot {
    pub flying: bool,
    /// Bottom centre of the sprite in world pixels.
    pub at: [f32; 2],
    pub v: [f32; 2],
    pub hp: f32,
    pub age: f32,
    pub retreat: f32,
    pub flash: f32,
    pub left: bool,
    pub phase: f32,
}

impl Robot {
    pub fn new(flying: bool, at: [f32; 2]) -> Self {
        Self { flying, at, v: [0.; 2], hp: 100., age: 0., retreat: 0., flash: 0., left: true, phase: 0. }
    }
    pub fn size(&self) -> [i32; 2] {
        if self.flying { [22, 13] } else { [18, 18] }
    }
    pub fn origin(&self, d: i32) -> [f32; 2] {
        [self.at[0].round() - (self.size()[0] * d / 2) as f32, self.at[1].round()]
    }
    pub fn pose(&self) -> (bool, bool, bool, bool) {
        (self.left, self.phase >= 1., self.flash > 0., self.hp < 40.)
    }
    pub fn pixel(&self, x: i32, y: i32) -> Option<[u8; 3]> {
        let [w, h] = self.size();
        if !(0..w).contains(&x) || !(0..h).contains(&y) {
            return None;
        }
        let mut x = if self.left { w - 1 - x } else { x };
        let row = (h - 1 - y) as usize;
        let mut code = if self.flying {
            DRONE[row][x as usize]
        } else {
            if self.phase >= 1. && y < 4 {
                x += if x < 8 { -1 } else { 1 };
            }
            if !(0..w).contains(&x) {
                return None;
            }
            WALKER[row][x as usize]
        };
        if self.flying && row == 2 && self.phase >= 1. && !(2..6).contains(&x) && !(16..20).contains(&x) {
            code = b'.';
        }
        let colour = match code {
            b'#' => [17, 19, 33],
            b'g' => [50, 55, 79],
            b's' => [89, 111, 147],
            b'w' => [177, 209, 223],
            b'h' => [228, 251, 255],
            b'o' => {
                if self.flying {
                    [158, 93, 233]
                } else {
                    [238, 99, 39]
                }
            }
            b'r' => [255, 36, 72],
            b'y' => [255, 229, 114],
            b'c' => [64, 224, 255],
            _ => return None,
        };
        Some(if self.flash > 0. && code != b'#' {
            [255, 238, 203]
        } else if self.hp < 40. && (code == b'w' || code == b's') {
            [147, 59, 64]
        } else {
            colour
        })
    }
    pub fn mass(&self, d: i32, s: f32) -> f32 {
        let cells = if self.flying { 110. } else { 205. };
        cells * 1100. * (s * d as f32).powi(2) * s
    }
    pub fn hurt(&mut self, amount: f32) {
        if amount > 0. {
            self.hp = (self.hp - amount).max(0.);
            if amount > 1. {
                self.flash = 0.075;
            }
        }
    }
    pub fn blocked(&self, at: [f32; 2], d: i32, get: &impl Fn(i32, i32) -> Cell) -> Option<Cell> {
        let [w, h] = self.size();
        let (x0, y0) = (at[0].round() as i32 - w * d / 2, at[1].round() as i32);
        for y in 0..h * d {
            for x in 0..w * d {
                if self.pixel(x / d, y / d).is_none() {
                    continue;
                }
                let c = get(x0 + x, y0 + y);
                if c.hard {
                    return Some(c);
                }
            }
        }
        None
    }
}

pub struct Environment {
    pub d: i32,
    pub s: f32,
    pub dt: f32,
    pub gravity: f32,
    pub player: Option<(u32, [f32; 2])>,
    pub bounds: [i32; 2],
}

impl Robot {
    /// A charge only connects on actual mask contact. Return a direction for the player's recoil.
    pub fn step(&mut self, env: &Environment, impulse: [f32; 2], get: impl Fn(i32, i32) -> Cell) -> Option<f32> {
        let Environment { d, s, dt, gravity: g, player, bounds } = *env;
        let scale = d as f32;
        let [w, h] = self.size();
        let [x, y] = self.at.map(|v| v.round() as i32);
        let mut wet = 0;
        let mut packed = 0;
        let mut heat = false;
        for side in [-1, 1] {
            for v in [1, h / 2, h - 2] {
                let c = get(x + side * (w / 2 + 1) * d, y + v * d);
                wet += usize::from(c.wet);
                packed += usize::from(c.grain);
                heat |= c.hot;
            }
        }
        let mut bed = 0;
        for u in [-5, 0, 5] {
            let c = get(x + u * d, y - 1);
            let below = get(x + u * d, y - 1 - d);
            bed += usize::from(c.grain && (below.grain || below.hard));
            heat |= c.hot;
        }
        self.age += dt;
        self.retreat = (self.retreat - dt).max(0.);
        self.flash = (self.flash - dt).max(0.);
        if heat {
            self.hurt(142. * dt);
        }
        let kg = self.mass(d, s);
        let kick = impulse.map(|j| (j / kg).clamp(-6., 6.));
        let speed = (g * s * scale).sqrt();
        let target = player.map_or(self.at, |(_, p)| p);
        let dx = (target[0] - self.at[0]) / scale;
        if dx.abs() > 2. && self.left != (dx < 0.) {
            self.left = dx < 0.;
            if self.blocked(self.at, d, &get).is_some() {
                self.left = !self.left;
            }
        }
        let dir = if self.left { -1. } else { 1. };
        let active = player.is_some() && self.age > 1.5 && self.hp > 0.;
        let backed = bed >= 2 || self.blocked([self.at[0], self.at[1] - 1.], d, &get).is_some();
        let flight = self.flying && wet < 4 && packed < 3;
        let mut goal = 0.;
        if active && packed < 4 {
            goal = if self.retreat > 0. {
                -dir * 1.4
            } else if self.flying {
                dir * 2.2
            } else {
                dir * 1.6
            };
        }
        let drive = if flight || backed { 1. } else { 0.08 };
        let dv = g * dt * drive;
        self.v[0] += (speed * goal - self.v[0]).clamp(-dv, dv);
        self.v[1] -= g * dt;
        if flight {
            let offset = if self.retreat > 0. || dx.abs() > 90. { 56. } else { 11. };
            let desired = if active { target[1] + offset * scale } else { self.at[1] };
            let height = desired.min((bounds[1] - (h + 3) * d) as f32);
            let vertical = ((height - self.at[1]) * s * 4.).clamp(-2.7 * speed, 2.7 * speed);
            self.v[1] += (vertical - self.v[1]).clamp(0., 2.6 * g * dt);
        } else if bed >= 2 && self.v[1] < 0. {
            self.v[1] = 0.;
        }
        let cap = (5. * s / dt).min(7.);
        for (v, j) in self.v.iter_mut().zip(kick) {
            *v = ((*v + j) / (1. + dt * (wet as f32 * 1.3 + packed as f32 * 4.))).clamp(-cap, cap);
        }
        let n = (self.v[0].abs().max(self.v[1].abs()) * dt / s).ceil().clamp(1., 5.) as i32;
        let mut hit = None;
        for _ in 0..n {
            for a in 0..2 {
                if self.v[a] == 0. {
                    continue;
                }
                let mut next = self.at;
                next[a] += self.v[a] * dt / (n as f32 * s);
                if next[a].round() == self.at[a].round() {
                    self.at = next;
                    continue;
                }
                if let Some(c) = self.blocked(next, d, &get) {
                    if active && self.retreat == 0. && player.is_some_and(|(id, _)| c.body == id + 1) {
                        hit = Some(dir);
                        self.retreat = 1.3;
                    } else if a == 0 && backed && !self.flying && c.body == 0 {
                        let lifted = [next[0], next[1] + scale];
                        if self.blocked(lifted, d, &get).is_none() {
                            self.at = lifted;
                            continue;
                        }
                    }
                    let impact = (self.v[a] - c.velocity[a]).abs();
                    if impact > 4. {
                        self.hurt(12. * (impact - 4.));
                    }
                    self.v[a] = 0.;
                } else {
                    self.at = next;
                }
            }
        }
        if hit.is_some() {
            self.v[0] = -dir * speed * 3.;
        }
        let cadence = if self.flying { 18. } else { self.v[0].abs() / (s * scale * 4.) };
        let old = self.phase;
        self.phase = (self.phase + cadence * dt) % 2.;
        // Feet and rotors cannot animate into another solid.
        if (old >= 1.) != (self.phase >= 1.) && self.blocked(self.at, d, &get).is_some() {
            self.phase = old;
        }
        hit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> Environment {
        Environment { d: 1, s: 0.015, dt: 1. / 60., gravity: 9.81, player: Some((5, [150., 20.])), bounds: [200, 160] }
    }
    #[test]
    fn mask_solid_only_on_painted_pixels() {
        for flying in [false, true] {
            let mut r = Robot::new(flying, [70., 20.]);
            let [w, h] = r.size();
            for phase in [0., 1.] {
                r.phase = phase;
                let [x, y] = r.origin(1).map(|v| v as i32);
                let mut painted = 0;
                for u in 0..w {
                    for v in 0..h {
                        let expected = r.pixel(u, v).is_some();
                        let c = r.blocked(r.at, 1, &|a, b| Cell { hard: (a, b) == (x + u, y + v), ..Cell::default() });
                        assert_eq!(expected, c.is_some());
                        painted += usize::from(expected);
                    }
                }
                assert!(painted > 80 && painted < (w * h) as usize);
            }
        }
    }
    #[test]
    fn impulse_cannot_cross_a_one_pixel_wall() {
        let mut r = Robot::new(false, [70., 20.]);
        for _ in 0..50 {
            r.step(&env(), [30., 0.], |x, y| Cell { hard: x == 83 || y < 20, ..Cell::default() });
            assert!(r.at[0] < 80. && r.at[1].round() == 20.);
        }
    }
    #[test]
    fn flooded_rotors_lose_lift_and_lava_damages_the_hull() {
        let mut r = Robot::new(true, [70., 90.]);
        for _ in 0..15 {
            r.step(&env(), [0.; 2], |_, _| Cell { wet: true, ..Cell::default() });
        }
        assert!(r.at[1] < 85. && r.hp == 100.);
        r.step(&env(), [0.; 2], |_, _| Cell { hot: true, ..Cell::default() });
        assert!(r.hp < 100.);
    }
}
