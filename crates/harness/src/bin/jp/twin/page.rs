//! The HTML for one setup and for the index, plus the stdout table.

use super::analysis::{Analysis, Row};
use super::plot::{self, num};
use super::setups::{Geo, Kind};
use super::{Series, dye, figures};
use std::path::Path;

const CSS: &str = "body{background:#121316;color:#c9cbd0;font:12px/1.45 ui-monospace,Menlo,monospace;margin:20px}h1{font-size:14px;color:#e6e7ea;margin:0 0 4px}h2{font-size:12px;color:#8b8e96;margin:22px 0 6px;font-weight:600}a{color:#9fb6c8}table{border-collapse:collapse}td,th{padding:2px 14px 2px 0;text-align:left;font-weight:normal;vertical-align:top}th{color:#6c6f77}td.n{text-align:right;font-variant-numeric:tabular-nums}.ok{color:#7fbf7f}.wrong{color:#e0705a}.dim{color:#6c6f77}.row{display:flex;gap:14px;flex-wrap:wrap;align-items:flex-start}svg{display:block}";

fn cell(v: f64, unit: &str) -> String {
    if v.is_finite() { format!("{} {unit}", num(v)).trim().to_string() } else { "-".into() }
}

/// (cpu verdict, gpu verdict) as (passed, text), None where the row has no theory to judge by.
type Judged = Option<(bool, String)>;

fn verdicts(r: &Row) -> (Judged, Judged) {
    (r.verdict(r.cpu), r.verdict(r.gpu))
}

pub fn wrong_count(rows: &[Row]) -> (usize, usize) {
    let w = |v: Option<(bool, String)>| usize::from(v.is_some_and(|x| !x.0));
    rows.iter().map(verdicts).fold((0, 0), |a, v| (a.0 + w(v.0), a.1 + w(v.1)))
}

fn word(v: &Option<(bool, String)>) -> String {
    match v {
        None => String::new(),
        Some((true, t)) => format!("ok {t}"),
        Some((false, t)) => format!("WRONG {t}"),
    }
}

pub fn print_table(name: &str, rows: &[Row]) {
    println!("\n{name}");
    println!("  {:44} {:>14} {:>14} {:>14}  {:18} gpu", "metric", "cpu", "gpu", "theory", "cpu");
    for r in rows {
        let (c, g) = verdicts(r);
        println!(
            "  {:44} {:>14} {:>14} {:>14}  {:18} {}",
            r.name,
            cell(r.cpu, r.unit),
            cell(r.gpu, r.unit),
            r.theory.map_or("-".into(), |t| cell(t, r.unit)),
            word(&c),
            word(&g)
        );
    }
}

fn table(rows: &[Row]) -> String {
    let mut s = String::from("<table><tr><th>metric</th><th>cpu</th><th>gpu</th><th>theory</th><th>cpu</th><th>gpu</th></tr>");
    let class = |v: &Option<(bool, String)>| match v {
        Some((true, _)) => "ok",
        Some((false, _)) => "wrong",
        None => "",
    };
    for r in rows {
        let (c, g) = verdicts(r);
        s.push_str(&format!(
            r#"<tr><td>{}</td><td class="n">{}</td><td class="n">{}</td><td class="n">{}</td><td class="{}">{}</td><td class="{}">{}</td></tr>"#,
            r.name,
            cell(r.cpu, r.unit),
            cell(r.gpu, r.unit),
            r.theory.map_or("-".into(), |t| cell(t, r.unit)),
            class(&c),
            word(&c),
            class(&g),
            word(&g)
        ));
    }
    s + "</table>"
}

pub struct Meta<'a> {
    pub commit: &'a str,
    pub adapter: &'a str,
    pub sets: &'a str,
    pub seconds: f64,
    pub every: u32,
    pub note: &'a str,
    pub dye: &'a [(f64, String)],
}

pub fn write(dir: &Path, kind: Kind, geo: &Geo, cpu: &Series, gpu: &Series, a: &Analysis, m: &Meta) -> Result<(), String> {
    let lim = figures::eta_limit(geo, cpu, gpu);
    let mut h = format!(
        r#"<!doctype html><meta charset="utf-8"><title>twin {0}</title><style>{CSS}</style><h1>twin: {0}</h1><div class="dim">cpu (settle off) against gpu from one world, {1} s, a sample every {2} ticks. commit {3}; gpu {4}; overrides {5}. <a href="../">all setups</a>; <a href="cpu.csv">cpu.csv</a> <a href="gpu.csv">gpu.csv</a> <a href="surface_cpu.csv">surface_cpu.csv</a> <a href="surface_gpu.csv">surface_gpu.csv</a></div>"#,
        kind.name(),
        m.seconds,
        m.every,
        m.commit,
        m.adapter,
        m.sets
    );
    h.push_str("<h2>summary</h2>");
    h.push_str(&table(&a.rows));
    h.push_str("<h2>surface, space-time: eta = top of water minus its starting level; time runs down, one scale for all three</h2><div class=\"row\">");
    h.push_str(&figures::spacetime(dir, "st_cpu.png", "cpu", geo, cpu, None, lim)?);
    h.push_str(&figures::spacetime(dir, "st_gpu.png", "gpu", geo, gpu, None, lim)?);
    h.push_str(&figures::spacetime(dir, "st_diff.png", "gpu minus cpu", geo, gpu, Some(cpu), lim)?);
    h.push_str("</div>");
    h.push_str(&figures::colourbar(lim));
    h.push_str("<h2>tracer: the same particles on both paths</h2>");
    if m.note.is_empty() {
        h.push_str("<div class=\"dim\">panels left to right: cpu, gpu, separation of each pair drawn at its cpu position. Dye is the particle's starting position in 16 px blocks.</div>");
        h.push_str(&dye::legend());
    } else {
        h.push_str(&format!("<div class=\"wrong\">{}</div>", m.note));
    }
    for (t, f) in m.dye {
        h.push_str(&format!("<div class=\"dim\">t = {t:.2} s</div><img src=\"{f}\" style=\"image-rendering:pixelated;display:block;margin-bottom:6px\">"));
    }
    h.push_str("<h2>charts</h2><div class=\"row\">");
    for c in &a.charts {
        h.push_str(&plot::svg(c));
    }
    h.push_str("</div>");
    let picks = figures::quiver_times(cpu.samples.len());
    let v_ref = figures::arrow_ref(&picks, cpu, gpu);
    h.push_str(&format!(
        "<h2>velocity, mean per 8 px bin of 8 or more particles; an arrow of 12 px is {} m/s in every panel; white line is the surface</h2>",
        num(v_ref)
    ));
    for i in picks {
        h.push_str("<div class=\"row\">");
        for (s, g) in [(cpu, false), (gpu, true)] {
            let label = format!("{} t = {:.2} s", if g { "gpu" } else { "cpu" }, s.samples[i].t_s);
            h.push_str(&figures::quiver(&s.samples[i], geo, figures::path_colour(g), &label, v_ref));
        }
        h.push_str("</div>");
    }
    std::fs::write(dir.join("index.html"), h).map_err(|e| format!("index.html: {e}"))
}

#[allow(clippy::type_complexity, reason = "the rows and series one() returns, passed through unchanged")]
pub fn write_index(dir: &Path, done: &[(Kind, Vec<Row>, Vec<(f64, f64)>)]) -> Result<(), String> {
    let mut h = format!(
        r#"<!doctype html><meta charset="utf-8"><title>twin</title><style>{CSS}</style><h1>twin: cpu against gpu</h1><div class="dim">same world on both paths, judged against theory. <a href="../">sandbox</a></div><h2>setups</h2><table><tr><th>setup</th><th>cpu WRONG</th><th>gpu WRONG</th><th>surface rms gpu vs cpu, mean</th></tr>"#
    );
    for (k, rows, _) in done {
        let (c, g) = wrong_count(rows);
        let rms = rows.iter().find(|r| r.name.starts_with("surface rms gpu vs cpu, mean")).map_or(f64::NAN, |r| r.gpu);
        h.push_str(&format!(
            r#"<tr><td><a href="{0}/">{0}</a></td><td class="{1}">{c}</td><td class="{2}">{g}</td><td class="n">{3}</td></tr>"#,
            k.name(),
            if c == 0 { "ok" } else { "wrong" },
            if g == 0 { "ok" } else { "wrong" },
            cell(rms, "px")
        ));
    }
    const COLOURS: [&str; 5] = [plot::CPU, plot::GPU, "#7fbf7f", "#c58fd6", "#d6d06a"];
    let lines =
        done.iter().enumerate().map(|(i, d)| plot::Line::new(d.0.name(), COLOURS[i % 5], "", d.2.iter().map(|p| (p.0, p.1.max(1e-3))).collect())).collect();
    let chart = plot::Chart { title: "tracer: median separation of the same particle, cpu vs gpu".into(), xlabel: "t (s)", ylabel: "px", logy: true, lines };
    h.push_str("</table><h2>divergence</h2>");
    h.push_str(&plot::svg(&chart));
    std::fs::write(dir.join("index.html"), h).map_err(|e| format!("index.html: {e}"))
}
