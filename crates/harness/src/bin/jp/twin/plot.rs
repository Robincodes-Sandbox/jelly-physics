//! Line charts as inline SVG, in the cases page's dark palette.

use std::fmt::Write as _;

pub const CPU: &str = "#6aa5d6";
pub const GPU: &str = "#e0a05a";
pub const THEORY: &str = "#8b8e96";

pub struct Line {
    pub name: String,
    pub colour: &'static str,
    /// SVG dash array, empty for solid.
    pub dash: &'static str,
    pub pts: Vec<(f64, f64)>,
}

pub struct Chart {
    pub title: String,
    pub xlabel: &'static str,
    pub ylabel: &'static str,
    pub logy: bool,
    pub lines: Vec<Line>,
}

impl Line {
    pub fn new(name: &str, colour: &'static str, dash: &'static str, pts: Vec<(f64, f64)>) -> Line {
        Line { name: name.to_string(), colour, dash, pts }
    }
}

pub fn num(v: f64) -> String {
    let a = v.abs();
    if a != 0.0 && (a < 1e-2 || a >= 1e5) {
        format!("{v:.1e}")
    } else if a >= 100.0 {
        format!("{v:.0}")
    } else if a >= 10.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}").trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// About `n` round tick values across lo..hi.
pub fn ticks(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    let span = (hi - lo).max(1e-12);
    let raw = span / n as f64;
    let mag = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0].iter().map(|m| m * mag).find(|s| *s >= raw).unwrap_or(10.0 * mag);
    let mut t = (lo / step).ceil() * step;
    let mut out = Vec::new();
    while t <= hi + step * 1e-6 {
        out.push(if t.abs() < step * 1e-9 { 0.0 } else { t });
        t += step;
    }
    out
}

pub fn svg(c: &Chart) -> String {
    let (w, h, l, r, t, b) = (520.0, 250.0, 62.0, 10.0, 34.0, 32.0);
    let all = || c.lines.iter().flat_map(|l| l.pts.iter()).filter(|p| p.0.is_finite() && p.1.is_finite());
    let tf = |v: f64| if c.logy { v.max(1e-9).log10() } else { v };
    let (mut x0, mut x1) = (f64::MAX, f64::MIN);
    let (mut y0, mut y1) = (f64::MAX, f64::MIN);
    for p in all() {
        x0 = x0.min(p.0);
        x1 = x1.max(p.0);
        y0 = y0.min(tf(p.1));
        y1 = y1.max(tf(p.1));
    }
    if x0 >= x1 {
        (x0, x1) = (0.0, 1.0);
    }
    if y0 >= y1 {
        (y0, y1) = (y0 - 1.0, y0 + 1.0);
    }
    if c.logy {
        (y0, y1) = (y0.floor(), y1.ceil().max(y0.floor() + 1.0));
    } else {
        let pad = (y1 - y0) * 0.06;
        (y0, y1) = (y0 - pad, y1 + pad);
    }
    let px = |x: f64| l + (x - x0) / (x1 - x0) * (w - l - r);
    let py = |y: f64| h - b - (tf(y) - y0) / (y1 - y0) * (h - t - b);
    let mut s = format!(
        r##"<svg class="chart" viewBox="0 0 {w} {h}" width="{w}" height="{h}" xmlns="http://www.w3.org/2000/svg" font-family="ui-monospace,Menlo,monospace" font-size="10">"##
    );
    let _ =
        write!(s, r##"<rect width="{w}" height="{h}" fill="#16171a" stroke="#2a2c31"/><text x="{l}" y="14" fill="#e6e7ea" font-size="11">{}</text>"##, c.title);
    let mut lx = l;
    for line in &c.lines {
        let _ = write!(s, r##"<text x="{lx}" y="27" fill="{}">{}</text>"##, line.colour, line.name);
        lx += 8.0 + 6.2 * line.name.len() as f64;
    }
    let yt: Vec<f64> = if c.logy { (y0 as i64..=y1 as i64).map(|e| e as f64).collect() } else { ticks(y0, y1, 5) };
    for v in yt {
        let y = h - b - (v - y0) / (y1 - y0) * (h - t - b);
        let label = if c.logy { format!("1e{v:.0}") } else { num(v) };
        let _ = write!(
            s,
            r##"<line x1="{l}" x2="{}" y1="{y:.1}" y2="{y:.1}" stroke="#2a2c31"/><text x="{}" y="{:.1}" fill="#6c6f77" text-anchor="end">{label}</text>"##,
            w - r,
            l - 4.0,
            y + 3.0
        );
    }
    for v in ticks(x0, x1, 6) {
        let x = px(v);
        let _ = write!(
            s,
            r##"<line x1="{x:.1}" x2="{x:.1}" y1="{t}" y2="{}" stroke="#222428"/><text x="{x:.1}" y="{}" fill="#6c6f77" text-anchor="middle">{}</text>"##,
            h - b,
            h - b + 12.0,
            num(v)
        );
    }
    let _ = write!(
        s,
        r##"<text x="{}" y="{}" fill="#6c6f77" text-anchor="end">{}</text><text x="{}" y="14" fill="#6c6f77" text-anchor="end">{}</text>"##,
        w - r,
        h - 4.0,
        c.xlabel,
        w - r,
        c.ylabel
    );
    for line in &c.lines {
        let mut d = String::new();
        let mut pen = false;
        for p in line.pts.iter() {
            if !(p.0.is_finite() && p.1.is_finite()) {
                pen = false;
                continue;
            }
            let _ = write!(d, "{}{:.1} {:.1}", if pen { " L" } else { "M" }, px(p.0), py(p.1));
            pen = true;
        }
        let dash = if line.dash.is_empty() { String::new() } else { format!(r##" stroke-dasharray="{}""##, line.dash) };
        let _ = write!(s, r##"<path d="{d}" fill="none" stroke="{}" stroke-width="1.4"{dash}/>"##, line.colour);
    }
    s.push_str("</svg>");
    s
}
