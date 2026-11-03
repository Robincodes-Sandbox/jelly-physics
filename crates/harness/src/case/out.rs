//! What a case run leaves behind, for the cases page and for comparing runs:
//! - `public/cases/data/<slug>.json`: the case, its series, verdicts, frame layout and its recent history;
//! - `<slug>-look.png` and `<slug>-speed.png`: every frame in a grid, one image each;
//! - `public/cases/data/index.json`: every case with its category and verdict;
//! - `tests/history/cases.jsonl`: one line per case per run, kept in git, so a change is seen against the last run.

use super::run::CaseRun;
use jp_render::Image;
use std::fmt::Write as _;
use std::path::Path;

pub fn slug(id: &str) -> String {
    id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '.' { c } else { '_' }).collect()
}

fn s(v: &str) -> String {
    let mut o = String::from("\"");
    for c in v.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => {
                let _ = write!(o, "\\u{:04x}", c as u32);
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn n(v: f64) -> String {
    if v.is_finite() { format!("{}", (v * 1e6).round() / 1e6) } else { "null".into() }
}

fn arr(v: &[f64]) -> String {
    format!("[{}]", v.iter().map(|x| n(*x)).collect::<Vec<_>>().join(","))
}

/// The frames side by side in rows, at most 4096 pixels wide.
fn sprite(frames: &[Image]) -> (Image, usize) {
    let Some(f) = frames.first() else { return (Image::new(1, 1), 1) };
    let cols = (4096 / f.w).clamp(1, frames.len());
    let rows = frames.len().div_ceil(cols);
    let mut out = Image::new(f.w * cols, f.h * rows);
    for (i, img) in frames.iter().enumerate() {
        out.blit(img, (i % cols) * f.w, (i / cols) * f.h);
    }
    (out, cols)
}

pub struct HistoryLine {
    pub commit: String,
    pub id: String,
    pub pass: bool,
    pub ms_tick: f64,
    pub work: f64,
    pub hash: u64,
    pub values: Vec<(String, f64)>,
}

/// A label for an expectation, stable across runs: series, reduction and window.
pub fn label(e: &super::Expect) -> String {
    let mut l = format!("{} {}", e.series, e.reduce);
    if e.from.is_some() || e.to.is_some() {
        let _ = write!(l, " {}..{}", e.from.map_or(String::new(), |v| v.to_string()), e.to.map_or(String::new(), |v| v.to_string()));
    }
    l
}

pub fn history_line(r: &CaseRun, commit: &str) -> String {
    let values: Vec<String> = r.judged.iter().map(|j| format!("{}:{}", s(&label(&j.expect)), n(j.value))).collect();
    format!(
        "{{\"commit\":{},\"id\":{},\"pass\":{},\"ms_tick\":{},\"work\":{},\"hash\":\"{:016x}\",\"values\":{{{}}}}}",
        s(commit),
        s(&r.case.id),
        r.pass(),
        n(r.ms_tick),
        n(r.work),
        r.hash,
        values.join(",")
    )
}

/// The last history lines for a case, newest last; a light parse of lines this module wrote.
pub fn history_for(lines: &[String], id: &str, keep: usize) -> Vec<String> {
    let key = format!("\"id\":{},", s(id));
    let mine: Vec<&String> = lines.iter().filter(|l| l.contains(&key)).collect();
    mine[mine.len().saturating_sub(keep)..].iter().map(|l| l.to_string()).collect()
}

/// Reads one number field from a history line.
pub fn field(line: &str, name: &str) -> Option<f64> {
    let key = format!("{}:", s(name));
    let at = line.find(&key)? + key.len();
    let rest = &line[at..];
    let end = rest.find([',', '}']).unwrap_or(rest.len());
    rest[..end].trim_matches('"').parse().ok()
}

pub fn write_case(dir: &Path, r: &CaseRun, history: &[String]) -> Result<(), String> {
    let c = &r.case;
    let sl = slug(&c.id);
    let (look, cols) = sprite(&r.look);
    let (speed, _) = sprite(&r.speed);
    crate::media::png(&dir.join(format!("{sl}-look.png")), &look, 1)?;
    crate::media::png(&dir.join(format!("{sl}-speed.png")), &speed, 1)?;
    if let Some(csv) = &r.columns {
        std::fs::write(dir.join(format!("{sl}-columns.csv")), csv).map_err(|e| e.to_string())?;
    }
    if let Some(raw) = &r.raw {
        std::fs::write(dir.join(format!("{sl}.raw")), raw).map_err(|e| e.to_string())?;
    }
    let fw = r.look.first().map_or(1, |i| i.w);
    let fh = r.look.first().map_or(1, |i| i.h);
    let mut j = String::new();
    let _ = write!(j, "{{\"id\":{},\"slug\":{},\"category\":{},\"title\":{},\"about\":{},", s(&c.id), s(&sl), s(&c.category), s(&c.title), s(&c.about));
    let _ = write!(
        j,
        "\"pixel_m\":{},\"world\":[{},{}],\"seconds\":{},\"sample_hz\":{},",
        n(f64::from(c.pixel_m)),
        c.world[0],
        c.world[1],
        n(c.seconds),
        n(c.sample_hz)
    );
    let set: Vec<String> = c.set.iter().map(|(k, v)| format!("{}:{}", s(k), s(&super::toml_text(v)))).collect();
    let _ = write!(j, "\"set\":{{{}}},", set.join(","));
    let _ = write!(j, "\"pass\":{},\"ms_tick\":{},\"work\":{},\"hash\":\"{:016x}\",", r.pass(), n(r.ms_tick), n(r.work), r.hash);
    let _ = write!(j, "\"frames\":{{\"n\":{},\"w\":{},\"h\":{},\"cols\":{}}},", r.look.len(), fw, fh, cols);
    // A flats case films the 3D look and the same moment as flat cards in the two sheets (ADR 0059).
    if let Some(k) = c.flats {
        let image = c.series.iter().any(|sp| sp.measure.starts_with(super::flats_measure::LOOK));
        let second = if image { "blamed by the image measures" } else { "flat cards" };
        let _ = write!(j, "\"films\":{{\"look\":\"3D look\",\"speed\":{}}},\"flats\":{k},\"setup\":{},", s(second), s(&c.setup));
    }
    let _ = write!(j, "\"t\":{},\"series\":[", arr(&r.t));
    let ser: Vec<String> = r.series.iter().map(|(name, unit, v)| format!("{{\"name\":{},\"unit\":{},\"v\":{}}}", s(name), s(unit), arr(v))).collect();
    j.push_str(&ser.join(","));
    j.push_str("],\"expect\":[");
    let ex: Vec<String> = r
        .judged
        .iter()
        .map(|x| {
            let e = &x.expect;
            format!(
                "{{\"label\":{},\"series\":{},\"reduce\":{},\"from\":{},\"to\":{},\"below\":{},\"lo\":{},\"hi\":{},\"kind\":{},\"basis\":{},\"value\":{},\"pass\":{}}}",
                s(&label(e)),
                s(&e.series),
                s(&e.reduce),
                n(e.from.unwrap_or(0.0)),
                n(e.to.unwrap_or(c.seconds)),
                e.below.map_or("null".into(), n),
                n(e.range[0]),
                n(e.range[1]),
                s(&e.kind),
                s(&e.basis),
                n(x.value),
                x.pass
            )
        })
        .collect();
    j.push_str(&ex.join(","));
    let _ = write!(j, "],\"history\":[{}]}}", history.join(","));
    std::fs::write(dir.join(format!("{sl}.json")), j).map_err(|e| e.to_string())
}

pub struct IndexEntry {
    pub id: String,
    pub category: String,
    pub title: String,
    pub pass: bool,
    pub ms_tick: f64,
}

pub fn write_index(dir: &Path, entries: &[IndexEntry], commit: &str) -> Result<(), String> {
    let items: Vec<String> = entries
        .iter()
        .map(|e| {
            format!(
                "{{\"id\":{},\"slug\":{},\"category\":{},\"title\":{},\"pass\":{},\"ms_tick\":{}}}",
                s(&e.id),
                s(&slug(&e.id)),
                s(&e.category),
                s(&e.title),
                e.pass,
                n(e.ms_tick)
            )
        })
        .collect();
    std::fs::write(dir.join("index.json"), format!("{{\"commit\":{},\"cases\":[{}]}}", s(commit), items.join(","))).map_err(|e| e.to_string())
}
