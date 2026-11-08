//! The sprayer (pixel-game-4#191, ADR 0115): a stream row (data/mounts.toml `row = "stream"`) held on at a set power
//! and width, and what it delivers. The x1 row taken to world scale k by ADR 0110's laws: the width k in metres, the
//! same pixels; the speed sqrt(k); a particle's mass k^3 (a slice one pixel deep); so the mass flow goes as k^2.5, the
//! jet's force (flow times speed) as k^3, and the reach as k in metres, the same pixels. The matter itself is the
//! solver's (jp-gpu `Live::stream`); this is the row's arithmetic, shared by the viewer's readout and the checks.
//
// POTENTIAL: the width could become a field of the controller's intent (#273) so a CPU player narrows the stream to
// reach further on less lava; the arithmetic here already gives it the trade.

use crate::mounts::{STREAM, Weapon, clamp_power};

/// What a stream delivers at a setting: its width in pixels and metres, the speed it leaves at, m/s, the mass flow,
/// kg/s, and the jet's force, N (the momentum it carries off a second, which its host's gun takes back).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spray {
    pub width_px: u32,
    pub width_m: f32,
    pub speed_m_s: f32,
    pub flow_kg_s: f64,
    pub force_n: f64,
}

/// The widths a stream row may be set to, pixels: 1 to its `width_max_px`, or its own `width_px` alone without one.
/// (0, 0) for anything but a stream.
pub fn widths(w: &Weapon) -> (u32, u32) {
    if w.row != STREAM {
        return (0, 0);
    }
    let own = w.width_px.unwrap_or(1).max(1);
    match w.width_max_px {
        Some(max) => (1, max.max(own)),
        None => (own, own),
    }
}

/// The width a stream row runs at when `asked` (None, its own `width_px`), held within `widths`.
pub fn width(w: &Weapon, asked: Option<u32>) -> u32 {
    let (lo, hi) = widths(w);
    asked.unwrap_or(w.width_px.unwrap_or(1)).clamp(lo.max(1), hi.max(1))
}

/// Stream row `w` at world scale `k`, `power` (a share of its speed, `clamp_power`) and `width_px` (held by `width`),
/// with `s` the pixel, m, `particle_kg` one particle of its material (rho (1 + d) s^3) and `vmax_m_s` the solver's
/// ceiling for the nozzle. Each tick the solver puts out speed / s rows a second of `width_px` particles each
/// (jp-gpu emit.rs `stream`), so the flow is `particle_kg` times that.
pub fn spray(w: &Weapon, k: f32, power: f32, width_px: u32, s: f32, particle_kg: f64, vmax_m_s: f32) -> Spray {
    let width_px = width(w, Some(width_px));
    let speed_m_s = (w.speed_at(k) * clamp_power(power)).min(vmax_m_s.max(0.0));
    let ok = s.is_finite() && s > 0.0 && particle_kg.is_finite() && particle_kg > 0.0;
    let flow_kg_s = if ok { particle_kg * f64::from(width_px) * f64::from(speed_m_s) / f64::from(s) } else { 0.0 };
    Spray { width_px, width_m: width_px as f32 * s, speed_m_s, flow_kg_s, force_n: flow_kg_s * f64::from(speed_m_s) }
}

/// Where a drag-free stream leaving at `speed_m_s`, `elev_rad` over the horizontal, comes down `drop_px` below the
/// muzzle, pixels out from it, with `s` the pixel, m, and gravity `g`: the law the reach goes by. The same pixels at
/// every scale, since speed^2 / g goes as k and so does the pixel.
pub fn reach_px(speed_m_s: f32, elev_rad: f32, drop_px: f32, s: f32, g: f32) -> f32 {
    let (vx, vy) = (speed_m_s * elev_rad.cos(), speed_m_s * elev_rad.sin());
    let h = drop_px.max(0.0) * s;
    let t = (vy + (vy * vy + 2.0 * g * h).sqrt()) / g;
    vx * t / s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guns;
    use crate::mounts::builtin;

    fn sprayer() -> Weapon {
        let h = builtin(&guns::builtin().unwrap()).unwrap();
        h[0].weapon.iter().find(|w| w.name == "lava sprayer").cloned().unwrap()
    }

    /// A stream's width is held to its row's range; a row without a range has its own width only; a gun row none.
    #[test]
    fn a_stream_width_is_held_to_its_rows_range() {
        let w = sprayer();
        let (lo, hi) = widths(&w);
        assert_eq!(lo, 1);
        assert!(hi >= w.width_px.unwrap());
        assert_eq!(width(&w, None), w.width_px.unwrap());
        assert_eq!(width(&w, Some(0)), 1);
        assert_eq!(width(&w, Some(hi + 50)), hi);
        let fixed = Weapon { width_max_px: None, ..w.clone() };
        assert_eq!(widths(&fixed), (w.width_px.unwrap(), w.width_px.unwrap()));
        assert_eq!(width(&fixed, Some(1)), w.width_px.unwrap());
        let gun = Weapon { row: "rifle".into(), ..w };
        assert_eq!(widths(&gun), (0, 0));
    }

    /// The sprayer at x1, x2.5 and x10 by ADR 0110's laws (lava's particle, rho (1 + d) s^3 with s = 1.5 cm k): the
    /// width the same pixels, the speed sqrt(k), the flow k^2.5, the force k^3, and the drag-free reach the same pixels,
    /// level and 30 degrees up, all to 1e-5. Power scales the speed and so the flow; the force goes as its square.
    #[test]
    fn the_sprayer_scales_by_the_laws() {
        let w = sprayer();
        let rho = 2700.0f64;
        let at = |k: f32, power: f32, px: u32| {
            let s = 0.015 * k;
            (spray(&w, k, power, px, s, rho * f64::from(s).powi(3), f32::INFINITY), s)
        };
        let (one, s1) = at(1.0, 1.0, 3);
        assert_eq!(one.width_px, 3);
        assert!((one.flow_kg_s - rho * 0.015 * 0.015 * 3.0 * 6.0).abs() < 1e-6 * one.flow_kg_s, "{one:?}");
        for k in [2.5f32, 10.0] {
            let (sp, s) = at(k, 1.0, 3);
            let r = |a: f64, b: f64| (a / b - 1.0).abs();
            assert_eq!(sp.width_px, one.width_px);
            assert!(r(f64::from(sp.width_m), f64::from(one.width_m) * f64::from(k)) < 1e-5);
            assert!(r(f64::from(sp.speed_m_s), f64::from(one.speed_m_s) * f64::from(k).sqrt()) < 1e-5, "{sp:?}");
            assert!(r(sp.flow_kg_s, one.flow_kg_s * f64::from(k).powf(2.5)) < 1e-5, "{sp:?}");
            assert!(r(sp.force_n, one.force_n * f64::from(k).powi(3)) < 1e-5, "{sp:?}");
            for (elev, drop) in [(0.0f32, 40.0f32), (std::f32::consts::FRAC_PI_6, 20.0)] {
                let a = reach_px(one.speed_m_s, elev, drop, s1, 9.81);
                let b = reach_px(sp.speed_m_s, elev, drop, s, 9.81);
                assert!(r(f64::from(b), f64::from(a)) < 1e-5, "x{k} elev {elev}: {a} px at x1, {b} px");
            }
        }
        let (half, _) = at(1.0, 0.5, 3);
        assert!((half.flow_kg_s / one.flow_kg_s - 0.5).abs() < 1e-9 && (half.force_n / one.force_n - 0.25).abs() < 1e-9);
        let (narrow, _) = at(1.0, 1.0, 1);
        assert!((narrow.flow_kg_s / one.flow_kg_s - 1.0 / 3.0).abs() < 1e-9);
    }

    /// The solver's ceiling holds the speed and with it the flow; a pixel or particle of nothing delivers nothing.
    #[test]
    fn the_ceiling_holds_the_speed_and_nothing_delivers_nothing() {
        let w = sprayer();
        let sp = spray(&w, 1.0, 1.0, 3, 0.015, 0.01, 2.0);
        assert_eq!(sp.speed_m_s, 2.0);
        assert!((sp.flow_kg_s - 0.01 * 3.0 * 2.0 / 0.015).abs() < 1e-6);
        assert_eq!(spray(&w, 1.0, 1.0, 3, 0.0, 0.01, 30.0).flow_kg_s, 0.0);
        assert_eq!(spray(&w, 1.0, 1.0, 3, 0.015, f64::NAN, 30.0).force_n, 0.0);
    }
}
