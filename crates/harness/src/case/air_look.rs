//! The air as the viewer draws it (ADR 0052, `airview.wgsl`), for the cases: what a look measure sees, and the same
//! smoke, flame and fog painted over a case's picture. The drawing's constants mirror the shader's; a test holds them
//! together.

use jp_render::{Image, View};

/// Soot's mass extinction m2/kg, fog's m2/kg, cool smoke's colour: as in `airview.wgsl`.
const SOOT_EXT: f32 = 8600.0;
const FOG_EXT: f32 = 150.0;
const SMOKE: [f32; 3] = [0.3, 0.29, 0.28];
/// What counts as seen: flame where the glow drawn is a quarter opaque, smoke and fog a tenth (look thresholds).
const FLAME_SEEN: f32 = 0.25;
const HAZE_SEEN: f32 = 0.1;
/// Air this warm, C, counts as heated: 40 K over the ambient, a plume a hand would feel.
const WARM_C: f32 = 60.0;
/// Air this hot burns its fuel (`air.ignite_c`).
const IGNITE_C: f32 = 260.0;

/// The air cell by cell, row 0 at the bottom: temperature C, soot and steam kg/m3; the grid's corner in world m.
#[derive(Clone, Debug, Default)]
pub struct Field {
    pub nx: usize,
    pub ny: usize,
    pub side_m: f32,
    pub origin_m: (f32, f32),
    pub pixel_m: f32,
    pub t_c: Vec<f32>,
    pub soot: Vec<f32>,
    pub steam: Vec<f32>,
    /// The oxygen used as a share of the ambient's, per cell.
    pub o2_deficit: Vec<f32>,
    /// The air's column depth in slices: the light goes through that much more of the (thinner) gas.
    pub depth: f32,
}

/// What the eye gets from the air: flame area m2, its height, width and top m from the box's floor; the share of the
/// box drawn as smoke and as fog; the area of heated air m2 and its top m.
#[derive(Clone, Copy, Debug, Default)]
pub struct Look {
    pub flame_m2: f64,
    pub flame_height_m: f64,
    pub flame_width_m: f64,
    pub flame_top_m: f64,
    pub smoke_share: f64,
    pub fog_share: f64,
    pub warm_m2: f64,
    pub warm_top_m: f64,
    /// The oxygen used in the burning air (above the ignition point), as a share of the ambient's: the middle third of
    /// the flame's width, and the outermost cells each side. NaN with no flame.
    pub o2_core: f64,
    pub o2_edge: f64,
    /// The air's mean temperature C in the continuous flame: the middle third of the flame's width, its lowest 40 % (the
    /// continuous zone ends at z / Q^0.4 = 0.08 m/kW^0.4, the mean tip at about 0.2; McCaffrey 1979). NaN with no flame.
    pub core_c: f64,
}

/// Water vapour's saturation density kg/m3 at `t` C, as `saturation` in the shader (ADR 0080).
fn saturation(t: f32) -> f32 {
    let c = t.clamp(-100.0, 200.0);
    610.94 * (17.625 * c / (c + 243.04)).exp() / (461.5 * (c + 273.15))
}

/// Soot's and fog's opacity through the box's pixel depth, and how far the soot glows (0 dark smoke, 1 flame).
fn alphas(t: f32, soot: f32, steam: f32, pixel_m: f32) -> (f32, f32, f32) {
    let a_soot = 1.0 - (-SOOT_EXT * soot * pixel_m).exp();
    let a_fog = (1.0 - (-FOG_EXT * (steam - saturation(t)).max(0.0) * pixel_m).exp()) * ((100.0 - t) / 20.0).clamp(0.0, 1.0);
    (a_soot, a_fog, ((t - 500.0) / 400.0).clamp(0.0, 1.0))
}

/// A hot body's colour, as `glow` in the shader.
fn glow(t: f32) -> [f32; 3] {
    let x = ((t - 500.0) / 1300.0).clamp(0.0, 1.0);
    [(0.35 + 2.0 * x).clamp(0.0, 1.0), (1.1 * x * x + 0.25 * x).clamp(0.0, 0.82), (0.6 * x * x * x).clamp(0.0, 0.4)]
}

impl Field {
    pub fn look(&self) -> Look {
        let (mut flame, mut smoke, mut fog, mut warm) = (0usize, 0usize, 0usize, 0usize);
        let (mut i0, mut i1, mut j0, mut j1, mut wj) = (usize::MAX, 0, usize::MAX, 0, 0);
        for j in 0..self.ny {
            for i in 0..self.nx {
                let c = j * self.nx + i;
                let (a, f, hot) = alphas(self.t_c[c], self.soot[c], self.steam[c], self.pixel_m * self.depth);
                if a * hot >= FLAME_SEEN {
                    flame += 1;
                    (i0, i1, j0, j1) = (i0.min(i), i1.max(i), j0.min(j), j1.max(j));
                }
                smoke += usize::from(a * (1.0 - hot) >= HAZE_SEEN);
                fog += usize::from(f >= HAZE_SEEN);
                if self.t_c[c] >= WARM_C {
                    warm += 1;
                    wj = wj.max(j + 1);
                }
            }
        }
        // The oxygen where it burns (#154): air past the ignition point, the middle third of the flame's width against
        // its outer two columns each side.
        let (mut core, mut nc, mut edge, mut ne) = (0.0f64, 0usize, 0.0f64, 0usize);
        let (mut tc, mut ntc) = (0.0f64, 0usize);
        if flame > 0 {
            let w = i1 - i0 + 1;
            let (c0, c1) = (i0 + w / 3, i1 + 1 - w / 3);
            let jc = j0 + ((j1 - j0 + 1) * 2).div_ceil(5);
            for j in j0..jc {
                for i in c0..c1.max(c0 + 1) {
                    tc += f64::from(self.t_c[j * self.nx + i]);
                    ntc += 1;
                }
            }
            for j in 0..self.ny {
                for i in i0..=i1 {
                    let c = j * self.nx + i;
                    if self.t_c[c] < IGNITE_C {
                        continue;
                    }
                    let d = f64::from(self.o2_deficit[c]);
                    if i >= c0 && i < c1 {
                        core += d;
                        nc += 1;
                    } else if i < i0 + 2 || i + 2 > i1 {
                        edge += d;
                        ne += 1;
                    }
                }
            }
        }
        let mean = |s: f64, n: usize| if n > 0 { s / n as f64 } else { f64::NAN };
        let s = f64::from(self.side_m);
        let n = (self.nx * self.ny).max(1) as f64;
        let span = |a: usize, b: usize| if flame > 0 { (b - a + 1) as f64 * s } else { 0.0 };
        Look {
            flame_m2: flame as f64 * s * s,
            flame_height_m: span(j0, j1),
            flame_width_m: span(i0, i1),
            flame_top_m: if flame > 0 { (j1 + 1) as f64 * s } else { 0.0 },
            smoke_share: smoke as f64 / n,
            fog_share: fog as f64 / n,
            warm_m2: warm as f64 * s * s,
            warm_top_m: wj as f64 * s,
            o2_core: mean(core, nc),
            o2_edge: mean(edge, ne),
            core_c: mean(tc, ntc),
        }
    }

    /// Quantity `v` at grid coordinates (x, y), bilinear between cell centres, clamped to the grid.
    fn sample(&self, v: &[f32], x: f32, y: f32) -> f32 {
        let x = x.clamp(0.0, self.nx as f32 - 1.001);
        let y = y.clamp(0.0, self.ny as f32 - 1.001);
        let (bx, by) = (x.floor() as usize, y.floor() as usize);
        let (fx, fy) = (x - bx as f32, y - by as f32);
        let at = |i: usize, j: usize| v[j * self.nx + i];
        let lerp = |a: f32, b: f32, f: f32| a + (b - a) * f;
        lerp(lerp(at(bx, by), at(bx + 1, by), fx), lerp(at(bx, by + 1), at(bx + 1, by + 1), fx), fy)
    }

    /// The air drawn over a case's picture as the viewer draws it.
    pub fn paint(&self, img: &mut Image, view: View) {
        if self.nx < 2 || self.ny < 2 {
            return;
        }
        for y in 0..img.h {
            for x in 0..img.w {
                let wx = (view.x0 + x as i32) as f32 + 0.5;
                let wy = (view.y0 + (view.h - 1 - y) as i32) as f32 + 0.5;
                let gx = (wx * self.pixel_m - self.origin_m.0) / self.side_m - 0.5;
                let gy = (wy * self.pixel_m - self.origin_m.1) / self.side_m - 0.5;
                let t = self.sample(&self.t_c, gx, gy);
                let (a, f, hot) = alphas(t, self.sample(&self.soot, gx, gy).max(0.0), self.sample(&self.steam, gx, gy).max(0.0), self.pixel_m * self.depth);
                if a < 0.004 && f < 0.004 {
                    continue;
                }
                let k = (y * img.w + x) * 4;
                let g = glow(t);
                for ch in 0..3 {
                    let o = f32::from(img.rgba[k + ch]) / 255.0;
                    let o = o + ([0.88, 0.9, 0.92][ch] - o) * f;
                    let smoke = SMOKE[ch] + (g[ch] - SMOKE[ch]) * hot;
                    img.rgba[k + ch] = ((o + (smoke - o) * a).clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn mirrors_the_shader() {
        let wgsl = include_str!("../../../gpu/src/shaders/airview.wgsl");
        for line in [
            "const SOOT_EXT: f32 = 8600.0;",
            "const FOG_EXT: f32 = 150.0;",
            "vec3<f32>(0.3, 0.29, 0.28)",
            "(t - 500.0) / 1300.0",
            "(t - 500.0) / 400.0",
            "(100.0 - t) / 20.0",
            "610.94 * exp(17.625 * c / (c + 243.04)) / (461.5 * (c + 273.15))",
            "max(steam - saturation(t), 0.0)",
        ] {
            assert!(wgsl.contains(line), "airview.wgsl no longer has `{line}`: update air_look.rs to match");
        }
    }
}
