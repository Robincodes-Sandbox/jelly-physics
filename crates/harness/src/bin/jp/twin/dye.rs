//! Dye pictures: every particle as its pixel, coloured by where it started, on both paths, and the separation of each pair.

use super::Series;
use super::sample::Sample;
use super::setups::Geo;
use super::tracer::separations;
use jp_harness::media;
use jp_render::Image;
use std::path::Path;

const BLOCK_PX: i32 = 16;
const GAP_PX: usize = 4;
pub const SEP_MAX_PX: f32 = 8.0;
const DYES: [[u8; 3]; 4] = [[220, 80, 70], [90, 170, 225], [235, 200, 70], [110, 200, 120]];
const RAMP: [[f32; 3]; 4] = [[20.0, 24.0, 60.0], [30.0, 150.0, 170.0], [235.0, 215.0, 70.0], [255.0, 255.0, 255.0]];

fn ramp(d: f32) -> [u8; 3] {
    let f = (d / SEP_MAX_PX).clamp(0.0, 1.0) * 3.0;
    let (i, u) = ((f as usize).min(2), f - (f as usize).min(2) as f32);
    [0, 1, 2].map(|c| (RAMP[i][c] + (RAMP[i + 1][c] - RAMP[i][c]) * u) as u8)
}

fn put(img: &mut Image, x0: usize, x: f32, y: f32, c: [u8; 3]) {
    let (ix, iy) = (x.floor() as i64, y.floor() as i64);
    if ix < 0 || iy < 0 || ix as usize + x0 >= img.w || iy as usize >= img.h {
        return;
    }
    let row = img.h - 1 - iy as usize;
    let i = (row * img.w + ix as usize + x0) * 4;
    img.rgba[i..i + 3].copy_from_slice(&c);
}

/// The four sample indices shown: start, a quarter, a half and the end.
pub fn picks(n: usize) -> Vec<usize> {
    let mut v = vec![0, (n - 1) / 4, (n - 1) / 2, n - 1];
    v.dedup();
    v
}

/// Writes one strip a picked sample: cpu, gpu, separation at the cpu position. Returns (t, file) for each.
pub fn write(dir: &Path, geo: &Geo, cpu: &Series, gpu: &Series, paired: bool) -> Result<Vec<(f64, String)>, String> {
    let first = &cpu.samples[0];
    let dye: Vec<[u8; 3]> = (0..first.xp.len())
        .map(|k| {
            let (bx, by) = ((first.xp[k].floor() as i32).div_euclid(BLOCK_PX), (first.yp[k].floor() as i32).div_euclid(BLOCK_PX));
            DYES[((bx & 1) + 2 * (by & 1)) as usize]
        })
        .collect();
    let mut out = Vec::new();
    for i in picks(cpu.samples.len()) {
        let (a, b): (&Sample, &Sample) = (&cpu.samples[i], &gpu.samples[i]);
        let mut img = Image::new(geo.cols * 3 + 2 * GAP_PX, geo.rows);
        for (p, s) in [(0, a), (1, b)] {
            let x0 = p * (geo.cols + GAP_PX);
            for (k, &c) in dye.iter().enumerate().take(s.xp.len()) {
                put(&mut img, x0, s.xp[k], s.yp[k], c);
            }
        }
        if paired {
            let d = separations(a, b);
            let x0 = 2 * (geo.cols + GAP_PX);
            for (k, &dk) in d.iter().enumerate() {
                put(&mut img, x0, a.xp[k], a.yp[k], ramp(dk));
            }
        }
        let file = format!("dye_{i}.png");
        media::png(&dir.join(&file), &img, 1)?;
        out.push((a.t_s, file));
    }
    Ok(out)
}

pub fn legend() -> String {
    let stops: String = (0..=8)
        .map(|i| {
            let c = ramp(i as f32);
            format!(r##"<stop offset="{}" stop-color="rgb({},{},{})"/>"##, f64::from(i) / 8.0, c[0], c[1], c[2])
        })
        .collect();
    let keys: String = DYES
        .iter()
        .enumerate()
        .map(|(i, c)| format!(r##"<rect x="{}" y="4" width="10" height="10" fill="rgb({},{},{})"/>"##, 340 + i * 14, c[0], c[1], c[2]))
        .collect();
    format!(
        r##"<svg viewBox="0 0 410 30" width="410" height="30" xmlns="http://www.w3.org/2000/svg" font-family="ui-monospace,Menlo,monospace" font-size="10"><defs><linearGradient id="s">{stops}</linearGradient></defs><rect x="40" y="4" width="200" height="8" fill="url(#s)"/><text x="38" y="12" fill="#6c6f77" text-anchor="end">0</text><text x="244" y="12" fill="#6c6f77">8 px</text><text x="140" y="24" fill="#6c6f77" text-anchor="middle">separation, panel 3</text>{keys}<text x="370" y="26" fill="#6c6f77" text-anchor="middle">dye: 16 px blocks</text></svg>"##
    )
}
