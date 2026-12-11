//! A contact-aligned, area-preserving skin over the continuous outline.

use super::{BlobSpec, Entity, Skin, SkinSpec, Space, World, surface};
use jp_base::dmath;
use jp_bodies::{KG_PER_UNIT, Mask};

#[derive(PartialEq)]
pub(super) struct DrawPose {
    centre_px: [f32; 2],
    squash: f32,
    normal: [f32; 2],
    angle_rad: f32,
    charred: f32,
    burning: bool,
    colour: Option<[u8; 3]>,
}

type Stamp = (Mask, Vec<Option<[u8; 3]>>, [f32; 2]);

impl DrawPose {
    pub(super) fn new(e: &Entity, skin: &Skin, spec: SkinSpec, colour: Option<[u8; 3]>) -> Self {
        let squash = (e.squash * 64.0).round() / 64.0;
        Self {
            centre_px: e.centre_px.map(|v| (v * 8.0).round() / 8.0),
            squash,
            normal: if squash == 0.0 { [0.0, 1.0] } else { e.squash_normal },
            angle_rad: (e.angle_rad * 32.0).round() / 32.0,
            charred: (skin.fuel_used(spec) * 16.0).round() / 16.0,
            burning: skin.burning,
            colour,
        }
    }

    pub(super) fn raster(&self, spec: BlobSpec, space: Space, material: u16, world: &World<'_>) -> Stamp {
        let r = spec.radius_px(space);
        let [nx, ny] = self.normal;
        let x = self.centre_px[0] - nx * r * self.squash;
        let y = self.centre_px[1] - ny * r * self.squash;
        let height = 1.0 - self.squash;
        let width = 1.0 / height;
        let ex = (ny * width).hypot(nx * height) * r;
        let ey = (nx * width).hypot(ny * height) * r;
        let x0 = (x - ex).floor() as i32;
        let y0 = (y - ey).floor() as i32;
        let w = (x + ex).ceil() as i32 - x0;
        let h = (y + ey).ceil() as i32 - y0;
        let n = (w * h) as usize;
        let (sin, cos) = dmath::sin_cos(self.angle_rad);
        let outline = spec.shape().outline(1.0, self.angle_rad);
        let mut materials = vec![0; n];
        let mut colours = vec![None; n];
        let mut count = 0;
        for row in 0..h {
            for col in 0..w {
                let (wx, wy) = (x0 + col, y0 + row);
                let dx = (wx as f32 + 0.5 - x) / r;
                let dy = (wy as f32 + 0.5 - y) / r;
                let u = (dx * ny - dy * nx) / width;
                let v = (dx * nx + dy * ny) / height;
                let world_uv = [u * ny + v * nx, v * ny - u * nx];
                if !outline.contains(world_uv) || surface(world, wx, wy).is_some_and(|s| !s.support_only) {
                    continue;
                }
                let i = (row * w + col) as usize;
                materials[i] = material;
                let colour = blob_colour(world_uv[0], world_uv[1], sin, cos, self.colour);
                colours[i] =
                    Some(if self.burning { tint(colour, [150, 62, 24], 0.43 + self.charred * 0.4) } else { tint(colour, [54, 51, 36], self.charred * 0.62) });
                count += 1;
            }
        }
        let mut units = vec![0; n];
        let total = (f64::from(spec.mass_kg(space)) / KG_PER_UNIT).round() as u64;
        if let Some(each) = total.checked_div(count) {
            let mut extra = total % count;
            for (units, &m) in units.iter_mut().zip(&materials) {
                if m != 0 {
                    *units = each + u64::from(extra > 0);
                    extra = extra.saturating_sub(1);
                }
            }
        }
        (Mask { w, h, material: materials, seed: vec![0; n], units: Some(units) }, colours, [x0 as f32 * space.pixel_m, y0 as f32 * space.pixel_m])
    }
}

// A green gel dome with one eye on its skin. The dome's highlight stays in world light as the eye rolls with it.
fn blob_colour(u: f32, v: f32, sin: f32, cos: f32, colour: Option<[u8; 3]>) -> [u8; 3] {
    let (ex, ey) = (u * cos + v * sin - 0.2, v * cos - u * sin - 0.05);
    if (ex - 0.06).powi(2) + ey.powi(2) < 0.15_f32.powi(2) {
        if (ex - 0.02).powi(2) + (ey - 0.06).powi(2) < 0.055_f32.powi(2) {
            return [247, 255, 235];
        }
        return [13, 33, 26];
    }
    if (ex / 0.34).powi(2) + (ey / 0.29).powi(2) < 1.0 {
        return [227, 248, 175];
    }
    let shade = (0.45 + 0.55 * dmath::sqrt((1.0 - u * u - v * v).max(0.0)) + 0.24 * (v - u)).clamp(0.0, 1.0);
    let gleam = (1.0 - ((u + 0.35) / 0.31).powi(2) - ((v - 0.58) / 0.15).powi(2)).max(0.0);
    if let Some(colour) = colour {
        return colour.map(|channel| ((0.40 + 0.6 * shade) * f32::from(channel) + 60.0 * gleam).min(255.0) as u8);
    }
    [(25.0 + 98.0 * shade + 125.0 * gleam) as u8, (72.0 + 145.0 * shade + 38.0 * gleam) as u8, (40.0 + 48.0 * shade + 112.0 * gleam) as u8]
}

fn tint(rgb: [u8; 3], target: [u8; 3], amount: f32) -> [u8; 3] {
    std::array::from_fn(|i| (f32::from(rgb[i]) * (1.0 - amount) + f32::from(target[i]) * amount) as u8)
}
