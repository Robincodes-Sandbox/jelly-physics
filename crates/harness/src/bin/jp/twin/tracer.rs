//! Particle k is the same particle on both paths: the separation of each pair, as series, summary rows and charts.

use super::Series;
use super::analysis::{Row, Rule, linfit};
use super::plot::{CPU, Chart, GPU, Line, THEORY};
use super::sample::Sample;
use super::setups::{Geo, Kind};

/// Columns this near a side wall count as the wall band.
const WALL_BAND_PX: f32 = 16.0;

pub struct Point {
    pub t_s: f64,
    pub mean: f64,
    pub median: f64,
    pub p90: f64,
    pub p99: f64,
    pub max: f64,
    pub within1: f64,
    pub within2: f64,
    /// Mean separation by third of the initial column height, then near the side walls.
    pub top: f64,
    pub mid: f64,
    pub bottom: f64,
    pub wall: f64,
}

pub struct Tracer {
    pub points: Vec<Point>,
}

/// Separation in px of each pair, cpu position against gpu position.
pub fn separations(a: &Sample, b: &Sample) -> Vec<f32> {
    (0..a.xp.len()).map(|k| (a.xp[k] - b.xp[k]).hypot(a.yp[k] - b.yp[k])).collect()
}

/// None, with the reason, when the paths do not hold the same particles and pairing by index would mean nothing.
pub fn compute(cpu: &Series, gpu: &Series, geo: &Geo) -> Result<Tracer, String> {
    let n = cpu.samples[0].xp.len();
    for (a, b) in cpu.samples.iter().zip(&gpu.samples) {
        if a.xp.len() != n || b.xp.len() != n {
            return Err(format!("particle counts differ at t = {:.2} s (cpu {}, gpu {}, start {n}): no pairing by index", a.t_s, a.xp.len(), b.xp.len()));
        }
    }
    let first = &cpu.samples[0];
    let band: Vec<u8> = (0..n)
        .map(|k| {
            let c = (first.xp[k].max(0.0) as usize).min(geo.cols - 1);
            let h = first.h_top[c].max(1.0);
            let f = first.yp[k] / h;
            if f < 1.0 / 3.0 {
                0
            } else if f < 2.0 / 3.0 {
                1
            } else {
                2
            }
        })
        .collect();
    let wall: Vec<bool> = (0..n).map(|k| first.xp[k] < WALL_BAND_PX || first.xp[k] >= geo.cols as f32 - WALL_BAND_PX).collect();
    let mean_of = |sum: f64, c: usize| if c == 0 { f64::NAN } else { sum / c as f64 };
    let points = cpu
        .samples
        .iter()
        .zip(&gpu.samples)
        .map(|(a, b)| {
            let d = separations(a, b);
            let (mut sb, mut cb) = ([0f64; 3], [0usize; 3]);
            let (mut sw, mut cw) = (0f64, 0usize);
            for k in 0..n {
                sb[band[k] as usize] += f64::from(d[k]);
                cb[band[k] as usize] += 1;
                if wall[k] {
                    sw += f64::from(d[k]);
                    cw += 1;
                }
            }
            let mut v = d;
            v.sort_by(f32::total_cmp);
            let q = |f: f64| f64::from(v.get(((v.len().max(1) - 1) as f64 * f) as usize).copied().unwrap_or(0.0));
            let frac = |lim: f32| v.partition_point(|&x| x <= lim) as f64 / v.len().max(1) as f64;
            Point {
                t_s: a.t_s,
                mean: v.iter().map(|&x| f64::from(x)).sum::<f64>() / v.len().max(1) as f64,
                median: q(0.5),
                p90: q(0.9),
                p99: q(0.99),
                max: q(1.0),
                within1: frac(1.0),
                within2: frac(2.0),
                top: mean_of(sb[2], cb[2]),
                mid: mean_of(sb[1], cb[1]),
                bottom: mean_of(sb[0], cb[0]),
                wall: mean_of(sw, cw),
            }
        })
        .collect();
    Ok(Tracer { points })
}

pub fn csv(t: &Tracer) -> String {
    let mut s = String::from("t_s,mean_px,median_px,p90_px,p99_px,max_px,within_1px,within_2px,top_third_px,mid_third_px,bottom_third_px,wall_px\n");
    for p in &t.points {
        s.push_str(&format!(
            "{:.4},{:.4},{:.4},{:.4},{:.4},{:.3},{:.5},{:.5},{:.4},{:.4},{:.4},{:.4}\n",
            p.t_s, p.mean, p.median, p.p90, p.p99, p.max, p.within1, p.within2, p.top, p.mid, p.bottom, p.wall
        ));
    }
    s
}

pub fn median_series(t: &Tracer) -> Vec<(f64, f64)> {
    t.points.iter().map(|p| (p.t_s, p.median)).collect()
}

fn r2(pts: &[(f64, f64)], slope: f64, icpt: f64) -> f64 {
    let m = pts.iter().map(|p| p.1).sum::<f64>() / pts.len() as f64;
    let tot: f64 = pts.iter().map(|p| (p.1 - m).powi(2)).sum();
    let res: f64 = pts.iter().map(|p| (p.1 - slope * p.0 - icpt).powi(2)).sum();
    if tot <= 0.0 { f64::NAN } else { 1.0 - res / tot }
}

fn row(name: &str, unit: &'static str, cpu: f64, gpu: f64, theory: Option<f64>, rule: Rule) -> Row {
    Row { name: name.to_string(), unit, cpu, gpu, theory, rule }
}

pub fn rows(kind: Kind, t: &Tracer) -> Vec<Row> {
    let end = t.points.last();
    let m_end = end.map_or(f64::NAN, |p| p.median);
    let judged = matches!(kind, Kind::Still | Kind::Slosh);
    let mut out = vec![if judged {
        row("tracer: median separation, end", "px", 0.0, m_end, Some(1.0), Rule::Below)
    } else {
        row("tracer: median separation, end", "px", f64::NAN, m_end, None, Rule::None)
    }];
    let n = |r: &str, v: f64, u: &'static str| row(r, u, f64::NAN, v, None, Rule::None);
    out.push(n("tracer: p90 separation, end", end.map_or(f64::NAN, |p| p.p90), "px"));
    out.push(n("tracer: within 1 px, end", end.map_or(f64::NAN, |p| p.within1), ""));
    let at1 = t.points.iter().find(|p| p.t_s >= 1.0).map_or(f64::NAN, |p| p.median);
    out.push(n("tracer: median separation at 1 s", at1, "px"));
    out.push(n("tracer: time median first passes 1 px", t.points.iter().find(|p| p.median > 1.0).map_or(f64::NAN, |p| p.t_s), "s"));
    let win: Vec<(f64, f64)> = t.points.iter().filter(|p| p.t_s > 0.0 && p.median >= 0.5 && p.median <= 20.0).map(|p| (p.t_s, p.median)).collect();
    let ln: Vec<(f64, f64)> = win.iter().map(|p| (p.0, p.1.ln())).collect();
    let (tau, r_exp, r_lin) = match (linfit(&ln), linfit(&win)) {
        (Some(e), Some(l)) => (if e.0 > 0.0 { 1.0 / e.0 } else { f64::NAN }, r2(&ln, e.0, e.1), r2(&win, l.0, l.1)),
        _ => (f64::NAN, f64::NAN, f64::NAN),
    };
    out.push(n("tracer: e-folding time, median 0.5 to 20 px", tau, "s"));
    out.push(n("tracer: fit r2 of ln(median) vs t (exponential)", r_exp, ""));
    out.push(n("tracer: fit r2 of median vs t (linear)", r_lin, ""));
    out
}

pub fn charts(t: &Tracer) -> Vec<Chart> {
    let s = |f: &dyn Fn(&Point) -> f64| -> Vec<(f64, f64)> { t.points.iter().map(|p| (p.t_s, f(p).max(1e-3))).collect() };
    #[allow(clippy::type_complexity, reason = "a closure's argument, local to the chart table")]
    let lines = |v: Vec<(&str, &'static str, &'static str, Vec<(f64, f64)>)>| v.into_iter().map(|(n, c, d, p)| Line::new(n, c, d, p)).collect();
    vec![
        Chart {
            title: "tracer: separation of the same particle, cpu vs gpu".into(),
            xlabel: "t (s)",
            ylabel: "px",
            logy: true,
            lines: lines(vec![
                ("median", CPU, "", s(&|p| p.median)),
                ("mean", GPU, "", s(&|p| p.mean)),
                ("p90", "#7fbf7f", "", s(&|p| p.p90)),
                ("p99", "#c58fd6", "", s(&|p| p.p99)),
                ("max", THEORY, "", s(&|p| p.max)),
            ]),
        },
        Chart {
            title: "tracer: fraction within 1 px and 2 px".into(),
            xlabel: "t (s)",
            ylabel: "",
            logy: false,
            lines: lines(vec![
                ("1 px", CPU, "", t.points.iter().map(|p| (p.t_s, p.within1)).collect()),
                ("2 px", GPU, "", t.points.iter().map(|p| (p.t_s, p.within2)).collect()),
            ]),
        },
        Chart {
            title: "tracer: mean separation by where the particle started".into(),
            xlabel: "t (s)",
            ylabel: "px",
            logy: true,
            lines: lines(vec![
                ("top third", CPU, "", s(&|p| p.top)),
                ("middle third", "#7fbf7f", "", s(&|p| p.mid)),
                ("bottom third", GPU, "", s(&|p| p.bottom)),
                ("within 16 px of a wall", "#c58fd6", "", s(&|p| p.wall)),
            ]),
        },
    ]
}
