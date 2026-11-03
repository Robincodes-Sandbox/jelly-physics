//! The measures read off the two series: the summary rows with their theory and verdicts, and the charts that go with them.

use super::Series;
use super::plot::{CPU, Chart, GPU, Line, THEORY};
use super::sample::Sample;
use super::setups::{self, Geo, Kind};
use jp_harness::scenes;

pub enum Rule {
    None,
    /// Within this fraction of the theory.
    Rel(f64),
    /// Within this much of the theory, in the row's unit.
    Abs(f64),
    /// Below the theory value.
    Below,
}

pub struct Row {
    pub name: String,
    pub unit: &'static str,
    pub cpu: f64,
    pub gpu: f64,
    pub theory: Option<f64>,
    pub rule: Rule,
}

impl Row {
    /// None when the row has no rule, otherwise whether the value passes and what to print.
    pub fn verdict(&self, v: f64) -> Option<(bool, String)> {
        let th = self.theory?;
        if matches!(self.rule, Rule::None) {
            return None;
        }
        if !v.is_finite() {
            return Some((false, "no fit".into()));
        }
        Some(match self.rule {
            Rule::Rel(tol) => {
                let e = (v - th) / th;
                (e.abs() <= tol, format!("{:+.1}%", e * 100.0))
            }
            Rule::Abs(tol) => ((v - th).abs() <= tol, format!("{:+.2} {}", v - th, self.unit)),
            Rule::Below => (v < th, format!("{:.3}", v)),
            Rule::None => return None,
        })
    }
}

pub struct Analysis {
    pub rows: Vec<Row>,
    pub charts: Vec<Chart>,
}

fn row(name: &str, unit: &'static str, cpu: f64, gpu: f64, theory: Option<f64>, rule: Rule) -> Row {
    Row { name: name.to_string(), unit, cpu, gpu, theory, rule }
}

fn last(s: &Series) -> &Sample {
    s.samples.last().unwrap_or_else(|| unreachable!("a series always has its first sample"))
}

fn series_of(s: &Series, f: impl Fn(&Sample) -> f64) -> Vec<(f64, f64)> {
    s.samples.iter().map(|x| (x.t_s, f(x))).collect()
}

fn max_of(v: &[(f64, f64)]) -> f64 {
    v.iter().map(|p| p.1).fold(f64::MIN, f64::max)
}

/// Mean eta over the outer `n` columns on one side.
fn wall_eta(x: &Sample, geo: &Geo, left: bool, n: usize) -> f64 {
    let cols: Vec<usize> = if left { (0..n).collect() } else { (geo.cols - n..geo.cols).collect() };
    cols.iter().map(|&c| f64::from(x.h_top[c] - geo.ref_level_px[c])).sum::<f64>() / n as f64
}

pub fn linfit(p: &[(f64, f64)]) -> Option<(f64, f64)> {
    let n = p.len() as f64;
    if p.len() < 3 {
        return None;
    }
    let (sx, sy) = (p.iter().map(|q| q.0).sum::<f64>(), p.iter().map(|q| q.1).sum::<f64>());
    let (sxx, sxy) = (p.iter().map(|q| q.0 * q.0).sum::<f64>(), p.iter().map(|q| q.0 * q.1).sum::<f64>());
    let d = n * sxx - sx * sx;
    if d.abs() < 1e-12 {
        return None;
    }
    let slope = (n * sxy - sx * sy) / d;
    Some((slope, (sy - slope * sx) / n))
}

/// Period from the zero crossings of a wave, interpolated between samples; the mean gap is half a period.
fn period(w: &[(f64, f64)]) -> f64 {
    let mut zs = Vec::new();
    for p in w.windows(2) {
        if p[0].1 * p[1].1 < 0.0 {
            zs.push(p[0].0 + (p[1].0 - p[0].0) * p[0].1 / (p[0].1 - p[1].1));
        }
    }
    if zs.len() < 2 {
        return f64::NAN;
    }
    2.0 * (zs[zs.len() - 1] - zs[0]) / (zs.len() - 1) as f64
}

/// Amplitude kept per period, from the biggest excursion in each quarter-period window around every half period.
fn decay_per_period(w: &[(f64, f64)], t_s: f64) -> f64 {
    let mut peaks = Vec::new();
    let mut k = 0.0;
    while k * t_s / 2.0 - t_s / 4.0 <= w.last().map_or(0.0, |p| p.0) {
        let c = k * t_s / 2.0;
        let best = w.iter().filter(|p| (p.0 - c).abs() <= t_s / 4.0 && (k > 0.0 || p.0 <= t_s / 4.0)).max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()));
        if let Some(b) = best {
            peaks.push(*b);
        }
        k += 1.0;
    }
    match (peaks.first(), peaks.last()) {
        (Some(a), Some(z)) if z.0 > a.0 + t_s => (z.1.abs() / a.1.abs()).powf(t_s / (z.0 - a.0)),
        _ => f64::NAN,
    }
}

/// Distance in px of the farthest column more than 2 px off the median level change (the whole pool rises at once, being incompressible) from the middle, per sample, on one side; beyond `skip` px.
fn drop_front(s: &Series, geo: &Geo, left: bool, skip: usize) -> Vec<(f64, f64)> {
    let mid = geo.cols / 2;
    series_of(s, |x| {
        let cols: Vec<usize> = if left { (0..mid - skip).collect() } else { (mid + skip..geo.cols).rev().collect() };
        let mut all: Vec<f32> = (0..geo.cols).map(|c| x.h_top[c] - geo.ref_level_px[c]).collect();
        all.sort_by(f32::total_cmp);
        let base = all[all.len() / 2];
        let hit = cols.iter().find(|&&c| x.h_mass[c] >= 8.0 && (x.h_top[c] - geo.ref_level_px[c] - base).abs() > 2.0);
        hit.map_or(f64::NAN, |&c| (c as f64 + 0.5 - mid as f64).abs())
    })
}

/// Slope in px/s of the points from `t0` up to the first one at or beyond `d_max`.
fn front_speed(f: &[(f64, f64)], t0: f64, d_max: f64) -> f64 {
    let mut w = Vec::new();
    for p in f.iter().filter(|p| p.0 >= t0) {
        if !p.1.is_finite() {
            continue;
        }
        w.push(*p);
        if p.1 >= d_max {
            break;
        }
    }
    linfit(&w).map_or(f64::NAN, |l| l.0)
}

fn dam_front(s: &Series, geo: &Geo) -> Vec<(f64, f64)> {
    let gate = f64::from(scenes::DAM.column_w);
    series_of(s, |x| (0..geo.cols).rev().find(|&c| x.h_mass[c] >= 8.0).map_or(f64::NAN, |c| c as f64 + 1.0 - gate))
}

/// Mean over samples of the rms gpu minus cpu surface difference in px, over columns either path wets; and at the end.
fn surface_rms(cpu: &Series, gpu: &Series) -> (f64, f64) {
    let one = |a: &Sample, b: &Sample| {
        let (mut sum, mut n) = (0.0f64, 0usize);
        for c in 0..a.h_top.len() {
            if a.h_mass[c] >= 2.0 || b.h_mass[c] >= 2.0 {
                sum += f64::from(a.h_top[c] - b.h_top[c]).powi(2);
                n += 1;
            }
        }
        if n == 0 { 0.0 } else { (sum / n as f64).sqrt() }
    };
    let all: Vec<f64> = cpu.samples.iter().zip(&gpu.samples).map(|(a, b)| one(a, b)).collect();
    (all.iter().sum::<f64>() / all.len().max(1) as f64, all.last().copied().unwrap_or(0.0))
}

pub fn analyse(kind: Kind, geo: &Geo, cpu: &Series, gpu: &Series, g: f64) -> Analysis {
    let s = f64::from(geo.pixel_m);
    let mut rows = Vec::new();
    let mut charts = Vec::new();
    let both = |f: &dyn Fn(&Series) -> f64| (f(cpu), f(gpu));
    let level_err = |x: &Series| f64::from(last(x).level_px as f32 - geo.ref_level_px[0]);
    let calm = |x: &Series| {
        let late: Vec<&Sample> = x.samples.iter().filter(|a| a.t_s >= 2.0).collect();
        if late.is_empty() { last(x).v99_m_s } else { late.iter().map(|a| a.v99_m_s).fold(0.0, f64::max) }
    };
    match kind {
        Kind::Still | Kind::Packed => {
            let (c, g_) = both(&level_err);
            rows.push(row("level at end minus start", "px", c, g_, Some(0.0), Rule::Abs(1.0)));
            let (c, g_) = both(&calm);
            rows.push(row("99th pct speed after 2 s (worst sample)", "m/s", c, g_, Some(0.05), Rule::Below));
        }
        Kind::Slosh => {
            let h_m = f64::from(setups::SLOSH_ROWS) * s;
            let l_m = geo.cols as f64 * s;
            let k = std::f64::consts::PI / l_m;
            let t_th = 2.0 * std::f64::consts::PI / (g * k * (k * h_m).tanh()).sqrt();
            let wall = |x: &Series, left: bool| series_of(x, |a| wall_eta(a, geo, left, 10));
            let (c, g_) = both(&|x| period(&wall(x, true)));
            rows.push(row("period of the first mode", "s", c, g_, Some(t_th), Rule::Rel(0.05)));
            let (c, g_) = both(&|x| decay_per_period(&wall(x, true), t_th));
            rows.push(row("amplitude kept per period", "", c, g_, None, Rule::None));
            let om = 2.0 * std::f64::consts::PI / t_th;
            let a = f64::from(setups::SLOSH_AMPLITUDE_PX);
            let t_end = cpu.samples.last().map_or(1.0, |x| x.t_s);
            let theory: Vec<(f64, f64)> = (0..=200).map(|i| t_end * f64::from(i) / 200.0).map(|t| (t, a * (om * t).cos())).collect();
            for (left, name) in [(true, "left"), (false, "right")] {
                charts.push(Chart {
                    title: format!("eta at the {name} wall, mean of the outer 10 columns"),
                    xlabel: "t (s)",
                    ylabel: "px",
                    logy: false,
                    lines: vec![
                        Line::new("cpu", CPU, "", wall(cpu, left)),
                        Line::new("gpu", GPU, "", wall(gpu, left)),
                        Line::new(
                            &format!("theory T {t_th:.2} s, undamped"),
                            THEORY,
                            "4 3",
                            theory.iter().map(|p| (p.0, if left { p.1 } else { -p.1 })).collect(),
                        ),
                    ],
                });
            }
        }
        Kind::Drop => {
            let h_m = f64::from(setups::DROP_POOL_ROWS) * s;
            let c_px = (g * h_m).sqrt() / s;
            let t_imp = (2.0 * f64::from(setups::DROP_GAP_PX) * s / g).sqrt();
            let half = geo.cols as f64 / 2.0;
            let edge = f64::from(setups::DROP_BLOCK_PX) / 2.0;
            let skip = (edge as usize) + 5;
            for (left, name) in [(true, "left"), (false, "right")] {
                let (fc, fg) = (drop_front(cpu, geo, left, skip), drop_front(gpu, geo, left, skip));
                let sp = |f: &[(f64, f64)]| front_speed(f, t_imp, half - 15.0) * s;
                rows.push(row(&format!("front speed, {name} side, from impact"), "m/s", sp(&fc), sp(&fg), Some(c_px * s), Rule::Rel(0.15)));
                let t_end = cpu.samples.last().map_or(1.0, |x| x.t_s);
                let t_hit = t_imp + (half - 15.0 - edge) / c_px;
                charts.push(Chart {
                    title: format!("front distance from the middle, {name} side"),
                    xlabel: "t (s)",
                    ylabel: "px",
                    logy: false,
                    lines: vec![
                        Line::new("cpu", CPU, "", fc),
                        Line::new("gpu", GPU, "", fg),
                        Line::new(
                            &format!("theory sqrt(g h) = {:.2} m/s", c_px * s),
                            THEORY,
                            "4 3",
                            vec![(t_imp, edge), (t_hit.min(t_end), edge + c_px * (t_hit.min(t_end) - t_imp))],
                        ),
                    ],
                });
            }
        }
        Kind::Dam => {
            let h0 = f64::from(scenes::DAM.column_h) * s;
            let c_px = 2.0 * (g * h0).sqrt() / s;
            let (fc, fg) = (dam_front(cpu, geo), dam_front(gpu, geo));
            let reach = geo.cols as f64 - f64::from(scenes::DAM.column_w) - 15.0;
            let sp = |f: &[(f64, f64)]| front_speed(f, 0.1, reach) * s;
            rows.push(row("front speed from the gate", "m/s", sp(&fc), sp(&fg), Some(c_px * s), Rule::Rel(0.15)));
            let t_hit = reach / c_px;
            charts.push(Chart {
                title: "front distance from the gate".into(),
                xlabel: "t (s)",
                ylabel: "px",
                logy: false,
                lines: vec![
                    Line::new("cpu", CPU, "", fc),
                    Line::new("gpu", GPU, "", fg),
                    Line::new(&format!("theory Ritter 2 sqrt(g h0) = {:.1} m/s", c_px * s), THEORY, "4 3", vec![(0.0, 0.0), (t_hit, reach)]),
                ],
            });
        }
    }
    let (c, g_) = both(&|x| max_of(&series_of(x, |a| a.ke_j)));
    rows.push(row("kinetic energy, peak", "J", c, g_, None, Rule::None));
    let (c, g_) = both(&|x| last(x).ke_j);
    rows.push(row("kinetic energy, end", "J", c, g_, None, Rule::None));
    let (c, g_) = both(&|x| {
        let tot = |a: &Sample| a.ke_j + a.pe_j;
        tot(last(x)) - x.samples.first().map_or(0.0, tot)
    });
    rows.push(row("total energy, end minus start", "J", c, g_, None, Rule::None));
    // Nothing poured or pushed: viscosity, friction and the transfer take energy away, nothing gives it. The rise
    // above the start, at its highest, is held under 2 percent of the larger peak kinetic energy of the two paths
    // (half a percent of the start's potential energy for still water, where nothing moves). Not for packed: its doubled
    // particles start compressed, energy this sum does not count, and rising to twice the depth is that energy freed.
    let (c, g_) = both(&|x| {
        let tot = |a: &Sample| a.ke_j + a.pe_j;
        let start = x.samples.first().map_or(0.0, tot);
        x.samples.iter().map(|a| tot(a) - start).fold(0.0, f64::max)
    });
    let (kc, kg) = both(&|x| max_of(&series_of(x, |a| a.ke_j)));
    let pe0 = cpu.samples.first().map_or(0.0, |a| a.pe_j.abs());
    let allowed = (0.02 * kc.max(kg)).max(0.005 * pe0 * f64::from(kc.max(kg) < 1e-3 * pe0));
    let judged = (kind != Kind::Packed).then_some(allowed);
    rows.push(row("total energy, highest rise above the start", "J", c, g_, judged, Rule::Below));
    let (c, g_) = both(&|x| max_of(&series_of(x, |a| a.vmax_m_s)));
    rows.push(row("max speed, peak", "m/s", c, g_, None, Rule::None));
    let (c, g_) = both(&|x| last(x).v99_m_s);
    rows.push(row("99th pct speed, end", "m/s", c, g_, None, Rule::None));
    let (c, g_) = both(&|x| last(x).density_px);
    rows.push(row("particles per occupied pixel, end", "", c, g_, None, Rule::None));
    let (c, g_) = both(&|x| last(x).compression);
    rows.push(row("compression, end (1 is rest)", "", c, g_, None, Rule::None));
    let (m, e) = surface_rms(cpu, gpu);
    rows.push(row("surface rms gpu vs cpu, mean over time", "px", f64::NAN, m, None, Rule::None));
    rows.push(row("surface rms gpu vs cpu, end", "px", f64::NAN, e, None, Rule::None));
    charts.extend(common_charts(cpu, gpu));
    Analysis { rows, charts }
}

fn common_charts(cpu: &Series, gpu: &Series) -> Vec<Chart> {
    let pe0 = |x: &Series| x.samples.first().map_or(0.0, |a| a.pe_j);
    let energy = |x: &Series, c: &'static str, p: &str| {
        let e0 = pe0(x);
        vec![
            Line::new(&format!("{p} ke"), c, "", series_of(x, |a| a.ke_j)),
            Line::new(&format!("{p} pe"), c, "5 3", series_of(x, |a| a.pe_j - e0)),
            Line::new(&format!("{p} total"), c, "1 3", series_of(x, |a| a.ke_j + a.pe_j - e0)),
        ]
    };
    let mut lines = energy(cpu, CPU, "cpu");
    lines.extend(energy(gpu, GPU, "gpu"));
    let kes = |x: &Series| series_of(x, |a| a.ke_j.max(1e-9));
    let dens = |x: &Series| series_of(x, |a| a.density_px);
    let comp = |x: &Series| series_of(x, |a| a.compression);
    vec![
        Chart { title: "energy per metre of depth, pe from the start".into(), xlabel: "t (s)", ylabel: "J", logy: false, lines },
        Chart {
            title: "kinetic energy, log".into(),
            xlabel: "t (s)",
            ylabel: "J",
            logy: true,
            lines: vec![Line::new("cpu", CPU, "", kes(cpu)), Line::new("gpu", GPU, "", kes(gpu))],
        },
        Chart {
            title: "particles per occupied pixel".into(),
            xlabel: "t (s)",
            ylabel: "",
            logy: false,
            lines: vec![Line::new("cpu", CPU, "", dens(cpu)), Line::new("gpu", GPU, "", dens(gpu))],
        },
        Chart {
            title: "compression: particles over column height, 1 is rest".into(),
            xlabel: "t (s)",
            ylabel: "",
            logy: false,
            lines: vec![Line::new("cpu", CPU, "", comp(cpu)), Line::new("gpu", GPU, "", comp(gpu))],
        },
    ]
}
