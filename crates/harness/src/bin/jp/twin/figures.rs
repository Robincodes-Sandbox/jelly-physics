//! The pictures: space-time diagrams of the surface as PNGs in an SVG frame, and the velocity field as arrows.

use super::Series;
use super::plot::{CPU, GPU, num, ticks};
use super::sample::{BIN_PX, Sample};
use super::setups::Geo;
use jp_harness::media;
use jp_render::Image;
use std::fmt::Write as _;
use std::path::Path;

const BG: [f32; 3] = [23.0, 24.0, 28.0];
const NEG: [f32; 3] = [60.0, 140.0, 215.0];
const POS: [f32; 3] = [225.0, 90.0, 60.0];

fn colour(eta: f32, lim: f32) -> [u8; 3] {
    let u = (eta / lim).clamp(-1.0, 1.0);
    let end = if u < 0.0 { NEG } else { POS };
    let a = u.abs();
    [0, 1, 2].map(|i| (BG[i] + (end[i] - BG[i]) * a) as u8)
}

fn eta(x: &Sample, geo: &Geo, c: usize) -> f32 {
    x.h_top[c] - geo.ref_level_px[c]
}

/// The limit shared by every panel: the 99.5th percentile of |eta| over both paths, at least 1 px.
pub fn eta_limit(geo: &Geo, cpu: &Series, gpu: &Series) -> f32 {
    let mut v: Vec<f32> = [cpu, gpu].iter().flat_map(|s| s.samples.iter()).flat_map(|x| (0..geo.cols).map(move |c| eta(x, geo, c).abs())).collect();
    v.sort_by(f32::total_cmp);
    v.get((v.len().saturating_sub(1)) * 995 / 1000).copied().unwrap_or(1.0).max(1.0)
}

/// Writes the png of eta (or gpu minus cpu when `other` is given) and returns the svg panel around it.
pub fn spacetime(dir: &Path, file: &str, title: &str, geo: &Geo, a: &Series, other: Option<&Series>, lim: f32) -> Result<String, String> {
    let n = a.samples.len();
    let mut img = Image::new(geo.cols, n);
    for (r, x) in a.samples.iter().enumerate() {
        for c in 0..geo.cols {
            let e = match other {
                Some(o) => eta(x, geo, c) - eta(&o.samples[r], geo, c),
                None => eta(x, geo, c),
            };
            let i = (r * geo.cols + c) * 4;
            img.rgba[i..i + 3].copy_from_slice(&colour(e, lim));
        }
    }
    media::png(&dir.join(file), &img, 1)?;
    let (w, h, l, t) = (geo.cols as f64 * 1.05, 360.0, 40.0, 24.0);
    let t_end = a.samples.last().map_or(1.0, |x| x.t_s).max(1e-6);
    let mut s = format!(
        r##"<svg viewBox="0 0 {} {}" width="{}" height="{}" xmlns="http://www.w3.org/2000/svg" font-family="ui-monospace,Menlo,monospace" font-size="10">"##,
        w + l + 8.0,
        h + t + 22.0,
        w + l + 8.0,
        h + t + 22.0
    );
    let _ = write!(
        s,
        r##"<text x="{l}" y="14" fill="#e6e7ea" font-size="11">{title}</text><image href="{file}" x="{l}" y="{t}" width="{w}" height="{h}" preserveAspectRatio="none" style="image-rendering:pixelated"/><rect x="{l}" y="{t}" width="{w}" height="{h}" fill="none" stroke="#2a2c31"/>"##
    );
    for v in ticks(0.0, geo.cols as f64, 4) {
        let x = l + v / geo.cols as f64 * w;
        let _ = write!(s, r##"<text x="{x:.1}" y="{}" fill="#6c6f77" text-anchor="middle">{}</text>"##, t + h + 12.0, num(v));
    }
    for v in ticks(0.0, t_end, 6) {
        let y = t + v / t_end * h;
        let _ = write!(
            s,
            r##"<text x="{}" y="{:.1}" fill="#6c6f77" text-anchor="end">{}</text><line x1="{l}" x2="{}" y1="{y:.1}" y2="{y:.1}" stroke="#ffffff" stroke-opacity="0.08"/>"##,
            l - 4.0,
            y + 3.0,
            num(v),
            l + w
        );
    }
    let _ = write!(s, r##"<text x="{}" y="{}" fill="#6c6f77" text-anchor="end">x (px), t down (s)</text></svg>"##, l + w, t + h + 22.0);
    Ok(s)
}

pub fn colourbar(lim: f32) -> String {
    let rgb = |c: [f32; 3]| format!("rgb({},{},{})", c[0] as u8, c[1] as u8, c[2] as u8);
    format!(
        r##"<svg viewBox="0 0 360 30" width="360" height="30" xmlns="http://www.w3.org/2000/svg" font-family="ui-monospace,Menlo,monospace" font-size="10"><defs><linearGradient id="d"><stop offset="0" stop-color="{}"/><stop offset="0.5" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient></defs><rect x="40" y="4" width="280" height="8" fill="url(#d)"/><text x="38" y="22" fill="#6c6f77" text-anchor="end">-{}</text><text x="180" y="24" fill="#6c6f77" text-anchor="middle">eta, px (surface minus its starting level)</text><text x="322" y="22" fill="#6c6f77">+{}</text></svg>"##,
        rgb(NEG),
        rgb(BG),
        rgb(POS),
        num(f64::from(lim)),
        num(f64::from(lim))
    )
}

/// Sample indices to show: six, evenly spread after the first.
pub fn quiver_times(n: usize) -> Vec<usize> {
    let mut v: Vec<usize> = (1..=6).map(|i| (i * (n.saturating_sub(1)) + 3) / 6).collect();
    v.dedup();
    v
}

/// Speed that gets an arrow of 1.5 bins: the 99.5th percentile of bin speeds in the shown samples of both paths, at least 2 cm/s.
pub fn arrow_ref(picks: &[usize], cpu: &Series, gpu: &Series) -> f64 {
    let mut v: Vec<f32> = Vec::new();
    for &i in picks {
        for s in [cpu, gpu] {
            let x = &s.samples[i];
            v.extend(x.vx.iter().zip(&x.vy).filter(|p| p.0.is_finite()).map(|p| p.0.hypot(*p.1)));
        }
    }
    v.sort_by(f32::total_cmp);
    f64::from(v.get(v.len().saturating_sub(1) * 995 / 1000).copied().unwrap_or(0.0)).max(0.02)
}

pub fn quiver(x: &Sample, geo: &Geo, colour: &str, label: &str, v_ref: f64) -> String {
    let z = 1.4;
    let (w, h) = (geo.cols as f64 * z, geo.rows as f64 * z);
    let k = 1.5 * BIN_PX as f64 / v_ref;
    let mut s = format!(
        r##"<svg viewBox="0 0 {w} {}" width="{w}" height="{}" xmlns="http://www.w3.org/2000/svg" font-family="ui-monospace,Menlo,monospace" font-size="10"><text x="0" y="12" fill="#e6e7ea" font-size="11">{label}</text><g transform="translate(0 18)"><rect width="{w}" height="{h}" fill="#16171a" stroke="#2a2c31"/>"##,
        h + 20.0,
        h + 20.0
    );
    let mut d = String::from("M0 0");
    d.clear();
    for c in 0..geo.cols {
        if x.h_top[c] > 0.0 {
            let _ = write!(d, "{}{:.1} {:.1}", if d.is_empty() { "M" } else { " L" }, (c as f64 + 0.5) * z, h - f64::from(x.h_top[c]) * z);
        }
    }
    let _ = write!(s, r##"<path d="{d}" fill="none" stroke="#ffffff" stroke-opacity="0.35"/>"##);
    let mut a = String::new();
    let (bw, bh) = x.bins;
    for by in 0..bh {
        for bx in 0..bw {
            let (vx, vy) = (f64::from(x.vx[by * bw + bx]), f64::from(x.vy[by * bw + bx]));
            if !vx.is_finite() {
                continue;
            }
            let (dx, dy) = (vx * k * z, -vy * k * z);
            let len = dx.hypot(dy);
            if len < 0.4 {
                continue;
            }
            let (cx, cy) = ((bx as f64 + 0.5) * BIN_PX as f64 * z, h - (by as f64 + 0.5) * BIN_PX as f64 * z);
            let (tx, ty) = (cx + dx, cy + dy);
            let hl = (len * 0.3).min(4.0);
            let ang = dy.atan2(dx);
            let _ = write!(
                a,
                "M{cx:.1} {cy:.1}L{tx:.1} {ty:.1}M{:.1} {:.1}L{tx:.1} {ty:.1}L{:.1} {:.1}",
                tx - hl * (ang - 0.5).cos(),
                ty - hl * (ang - 0.5).sin(),
                tx - hl * (ang + 0.5).cos(),
                ty - hl * (ang + 0.5).sin()
            );
        }
    }
    let _ = write!(s, r##"<path d="{a}" fill="none" stroke="{colour}" stroke-width="1"/></g></svg>"##);
    s
}

pub fn path_colour(gpu: bool) -> &'static str {
    if gpu { GPU } else { CPU }
}
