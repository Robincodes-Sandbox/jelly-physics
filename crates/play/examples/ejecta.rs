//! What the weapons throw, at each world scale (pixel-game-4#263, #264): every gun row, a charge and the laser fired
//! into sand, soil, packed soil, concrete, steel and water on a plain grid of the real materials, the browser's tick
//! order (fly, then place), at x1, the game's x2.5 and x10. Each launch is recorded by channel: what the solver was
//! given (placed debris, kicked loose pixels, pushes), and what the overlay draws (sparks, fragments, dust). Then the
//! puffs for the air and the crater.
//!
//! A launch's speed is compared three ways: m/s; over sqrt(k), the Froude speed, the same at every scale when the
//! scale holds (ADR 0107); and as the height it would rise in vacuum, in pixels, which is what the eye sees.
//!
//! usage: cargo run --release -p jp-play --example ejecta -- [out dir] [tag]
//!   writes <out>/<tag>-summary.csv, <out>/<tag>-series.csv, <out>/<tag>-puffs.csv and prints the summary.

#[path = "../tests/ejecta/scaled.rs"]
mod scaled;

use jp_materials::{Settings, Table};
use jp_play::Props;
use scaled::{SHOTS, TOP, W, run};
use std::fmt::Write as _;

/// The scales measured: the harness's, the game's, the drawn vehicles'.
const SCALES: [f32; 3] = [1.0, 2.5, 10.0];
const TARGETS: [&str; 6] = ["sand", "soil", "packed soil", "concrete", "steel", "water"];
const WEAPONS: [&str; 10] = ["rifle", "pistol", "shotgun", "coax", "grenade", "launcher", "rpg", "micromissile", "charge", "laser"];
/// Raw launches kept a case and channel, for the series.
const SERIES_MAX: usize = 100;
/// Air as public/viewer/motion.js flies the overlay's pieces: density kg/m3, viscosity Pa s, and the rough piece's
/// least drag coefficient.
const AIR_KG_M3: f32 = 1.1614;
const AIR_PA_S: f32 = 1.846e-5;
const CD_ROUGH: f32 = 1.0;

/// How high a piece of diameter `d` m and density `rho` launched at (vx, vy) m/s rises in px of `s` m, through
/// motion.js's drag (Schiller and Naumann, floored at the rough piece's); without drag when `d` is 0.
fn apex_px(vx: f32, vy: f32, d: f32, rho: f32, g: f32, s: f32) -> f32 {
    if vy <= 0.0 {
        return 0.0;
    }
    if d <= 0.0 || rho <= 0.0 {
        return vy * vy / (2.0 * g * s);
    }
    let (mut vx, mut vy, mut y) = (vx, vy, 0.0f32);
    let dt = 2.5e-4;
    for _ in 0..40_000 {
        let sp = vx.hypot(vy);
        let re = AIR_KG_M3 * sp * d / AIR_PA_S;
        let cd = if re > 0.0 { (24.0 / re * (1.0 + 0.15 * re.powf(0.687))).max(CD_ROUGH) } else { CD_ROUGH };
        let a = 3.0 * AIR_KG_M3 * cd * sp / (4.0 * d * rho);
        vx -= a * vx * dt;
        vy -= (a * vy + g) * dt;
        if vy <= 0.0 {
            break;
        }
        y += vy * dt;
    }
    y / s
}

/// A drawn piece's density, kg/m3, from its material; 0 for none.
fn density(table: &Table, material: u16) -> f32 {
    if material == 0 { 0.0 } else { Props::of(table, material).map_or(0.0, |p| p.density_kg_m3) }
}

fn pct(v: &mut [f32], p: f32) -> f32 {
    if v.is_empty() {
        return f32::NAN;
    }
    v.sort_by(f32::total_cmp);
    v[((v.len() - 1) as f32 * p).round() as usize]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = args.get(1).cloned().unwrap_or_else(|| "docs/plans/ejecta".into());
    let tag = args.get(2).cloned().unwrap_or_else(|| "before".into());
    let only: Option<&str> = args.get(3).map(String::as_str);
    let settings = Settings::builtin().unwrap();
    let table = Table::builtin().unwrap();
    let g = settings.gravity_m_s2;
    let mut sum = String::from(
        "weapon,target,scale,channel,n,v_med_m_s,v_p95_m_s,v_max_m_s,froude_med,froude_p95,froude_max,apex_med_px,apex_p95_px,apex_max_px,elev_p10_deg,elev_med_deg,elev_p90_deg,crater_r_px,vgr_med,vgr_p95,range_r_med,range_r_p95,range_r_max,crater_px,crater_halfwidth_px,crater_depth_px,apex_drag_med_px,apex_drag_p95_px,apex_drag_max_px\n",
    );
    let mut series = String::from("weapon,target,scale,channel,vx_m_s,vy_m_s\n");
    let mut puffs = String::from("weapon,target,scale,source,n,r_med_px,r_max_px,soot_kg,heat_j,soot_per_k3,heat_per_k3,heat_per_k4\n");
    for weapon in WEAPONS.iter().filter(|w| only.is_none_or(|o| o == **w)) {
        for target in TARGETS {
            for k in SCALES {
                let c = run(weapon, target, k, &settings);
                let s = 0.015 * k;
                let n = SHOTS.len() as f32;
                let (cx, cd) = crater(&c.dug);
                let cr = if c.radius.is_empty() { f32::NAN } else { c.radius.iter().sum::<f32>() / c.radius.len() as f32 };
                let mut channels: Vec<&str> = c.launches.iter().map(|l| l.0).collect();
                channels.sort();
                channels.dedup();
                for ch in channels {
                    let l: Vec<(f32, f32)> = c.launches.iter().filter(|l| l.0 == ch).map(|l| (l.1, l.2)).collect();
                    let mut drag: Vec<f32> = c.launches.iter().filter(|l| l.0 == ch).map(|l| apex_px(l.1, l.2, l.3, density(&table, l.4), g, s)).collect();
                    let mut v: Vec<f32> = l.iter().map(|&(x, y)| x.hypot(y)).collect();
                    let mut apex: Vec<f32> = l.iter().map(|&(_, y)| if y > 0.0 { y * y / (2.0 * g * s) } else { 0.0 }).collect();
                    let mut el: Vec<f32> = l.iter().map(|&(x, y)| y.atan2(x.abs()).to_degrees()).collect();
                    let r = k.sqrt();
                    let (m, p, x) = (pct(&mut v, 0.5), pct(&mut v, 0.95), pct(&mut v, 1.0));
                    // Against the crater (Housen and Holsapple 2011): speed over sqrt(g R), and the flat-ground range in R.
                    let gr = (g * cr * s).sqrt();
                    let mut range: Vec<f32> = l.iter().map(|&(x, y)| 2.0 * x.abs() * y.max(0.0) / g / (cr * s)).collect();
                    let _ = writeln!(
                        sum,
                        "{weapon},{target},{k},{ch},{},{m:.3},{p:.3},{x:.3},{:.3},{:.3},{:.3},{:.1},{:.1},{:.1},{:.0},{:.0},{:.0},{cr:.1},{:.2},{:.2},{:.2},{:.2},{:.2},{:.0},{cx:.1},{cd:.1},{:.1},{:.1},{:.1}",
                        l.len(),
                        m / r,
                        p / r,
                        x / r,
                        pct(&mut apex, 0.5),
                        pct(&mut apex, 0.95),
                        pct(&mut apex, 1.0),
                        pct(&mut el, 0.1),
                        pct(&mut el, 0.5),
                        pct(&mut el, 0.9),
                        m / gr,
                        p / gr,
                        pct(&mut range, 0.5),
                        pct(&mut range, 0.95),
                        pct(&mut range, 1.0),
                        c.dug.len() as f32 / n,
                        pct(&mut drag, 0.5),
                        pct(&mut drag, 0.95),
                        pct(&mut drag, 1.0),
                    );
                    for &(vx, vy) in l.iter().step_by(l.len().div_ceil(SERIES_MAX).max(1)) {
                        let _ = writeln!(series, "{weapon},{target},{k},{ch},{vx:.4},{vy:.4}");
                    }
                }
                if c.launches.is_empty() {
                    let _ = writeln!(sum, "{weapon},{target},{k},none,0,,,,,,,,,,,,,{cr:.1},,,,,,{:.0},{cx:.1},{cd:.1}", c.dug.len() as f32 / n);
                }
                let mut srcs: Vec<&str> = c.puffs.iter().map(|p| p.0).collect();
                srcs.sort();
                srcs.dedup();
                for src in srcs {
                    let p: Vec<_> = c.puffs.iter().filter(|p| p.0 == src).collect();
                    let mut r: Vec<f32> = p.iter().map(|p| p.1).collect();
                    let soot: f32 = p.iter().map(|p| p.2).sum::<f32>() / n;
                    let heat: f32 = p.iter().map(|p| p.3).sum::<f32>() / n;
                    let k3 = k * k * k;
                    let _ = writeln!(
                        puffs,
                        "{weapon},{target},{k},{src},{},{:.2},{:.2},{soot:.3e},{heat:.3e},{:.3e},{:.3e},{:.3e}",
                        p.len(),
                        pct(&mut r, 0.5),
                        pct(&mut r, 1.0),
                        soot / k3,
                        heat / k3,
                        heat / (k3 * k)
                    );
                }
            }
        }
        eprintln!("ejecta: {weapon} done");
    }
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(format!("{dir}/{tag}-summary.csv"), &sum).unwrap();
    std::fs::write(format!("{dir}/{tag}-series.csv"), &series).unwrap();
    std::fs::write(format!("{dir}/{tag}-puffs.csv"), &puffs).unwrap();
    print!("{sum}");
    print!("{puffs}");
}

/// A case's craters: the mean half width and the deepest, px, over the shots; each shot's pixels by the nearest aim.
fn crater(dug: &[(i32, i32)]) -> (f32, f32) {
    let mut half = 0.0;
    let mut deep = 0.0f32;
    for (i, &x0) in SHOTS.iter().enumerate() {
        let lo = if i == 0 { 0.0 } else { 0.5 * (SHOTS[i - 1] + x0) };
        let hi = SHOTS.get(i + 1).map_or(W as f32, |&n| 0.5 * (x0 + n));
        let mine: Vec<_> = dug.iter().filter(|&&(x, _)| (x as f32) >= lo && (x as f32) < hi).collect();
        if mine.is_empty() {
            continue;
        }
        let (a, b) = mine.iter().fold((i32::MAX, i32::MIN), |(a, b), &&(x, _)| (a.min(x), b.max(x)));
        half += 0.5 * (b - a + 1) as f32;
        deep = deep.max(mine.iter().map(|&&(_, y)| (TOP - y) as f32).fold(0.0, f32::max));
    }
    (half / SHOTS.len() as f32, deep)
}
