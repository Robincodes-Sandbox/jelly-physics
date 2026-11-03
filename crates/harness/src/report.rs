//! The report page: one section per run, the headline the worst of everything judged (brief 9.4).

use crate::bands::{Kind, Verdict, worst};
use crate::run::RunResult;
use std::fmt::Write;

pub struct Film {
    pub title: String,
    pub file: String,
    pub caption: String,
}

pub struct Page<'a> {
    pub commit: String,
    pub physics_version: u32,
    pub runs: &'a [RunResult],
    pub films: Vec<Film>,
    pub known: &'a [(&'a str, &'a str)],
    pub notes: Vec<String>,
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn media_name(r: &RunResult, t: f64) -> String {
    format!("{}-{:.2}m-{:05.1}s.png", r.scene.name(), r.pixel_size_m, t)
}

fn fmt(v: f64) -> String {
    if v == 0.0 {
        "0".into()
    } else if v.abs() >= 100.0 {
        format!("{v:.1}")
    } else if v.abs() >= 0.01 {
        format!("{v:.3}")
    } else {
        format!("{v:.2e}")
    }
}

pub fn html(p: &Page) -> String {
    let all: Vec<_> = p.runs.iter().flat_map(|r| r.bands.iter().cloned()).collect();
    let head = worst(&all);
    let mut h = String::new();
    let _ = write!(
        h,
        r#"<!doctype html><meta charset="utf-8"><title>jp report</title>
<style>
body{{background:#121316;color:#c9cbd0;font:13px/1.45 ui-monospace,Menlo,monospace;margin:24px;max-width:1500px}}
h1,h2,h3{{font-weight:600;color:#e6e7ea;margin:28px 0 8px}} h1{{font-size:18px;margin-top:0}} h2{{font-size:15px}} h3{{font-size:13px}}
table{{border-collapse:collapse;margin:6px 0 12px}} td,th{{border:1px solid #2a2c31;padding:3px 8px;text-align:left;vertical-align:top}} th{{color:#8b8e96;font-weight:400}}
.PASS{{color:#7fc48a}} .WRONG{{color:#ef6a5a;font-weight:600}} .UNPROBED{{color:#d9b85c}}
.sheet{{display:flex;flex-wrap:wrap;gap:6px}} .sheet figure{{margin:0}} .sheet img{{image-rendering:pixelated;display:block;border:1px solid #2a2c31}}
figcaption{{color:#8b8e96;font-size:11px}} video{{image-rendering:pixelated;border:1px solid #2a2c31;max-width:100%}}
.muted{{color:#8b8e96}} .headline{{font-size:16px;padding:8px 12px;border:1px solid #2a2c31;display:inline-block}}
</style>
<script>let b=null;setInterval(async()=>{{const r=await fetch('build.txt',{{cache:'no-store'}}).catch(()=>null);if(!r?.ok||r.headers.get('content-type')?.startsWith('text/html'))return;const t=await r.text();if(b!==null&&t!==b)location.reload();b=t;}},2000);</script>
<h1>Jelly Physics v4: harness report</h1>
<p class="muted">commit {} &middot; physics version {}</p>
<p class="headline">verdict <span class="{}">{}</span> <span class="muted">(worst of {} judgements)</span></p>
"#,
        esc(&p.commit),
        p.physics_version,
        head.label(),
        head.label(),
        all.len()
    );
    if !p.known.is_empty() {
        h.push_str("<p>Known failures, shown as WRONG, kept out of the exit code only:</p><ul>");
        for (k, why) in p.known {
            let _ = write!(h, "<li>{} &mdash; {}</li>", esc(k), esc(why));
        }
        h.push_str("</ul>");
    }
    for n in &p.notes {
        let _ = write!(h, "<p>{n}</p>");
    }
    for f in &p.films {
        let _ = write!(
            h,
            r#"<h2>{}</h2><p class="muted">{}</p><video src="media/{}" controls loop muted autoplay playsinline></video>"#,
            esc(&f.title),
            f.caption,
            f.file
        );
    }
    for r in p.runs {
        let v = worst(&r.bands);
        let _ = write!(
            h,
            r#"<h2>{} at {} m pixels <span class="{}">{}</span></h2>
<p class="muted">{} particles at the end &middot; {:.2} ms a tick on one thread (wall clock, not hashed) &middot; up to {} substeps, {} PCG iterations{} &middot; final hash {:016x}</p>
<table><tr><th>check</th><th>kind</th><th>value</th><th>band</th><th>verdict</th><th>basis</th></tr>"#,
            r.scene.name(),
            r.pixel_size_m,
            v.label(),
            v.label(),
            r.particles_end,
            r.wall_ms_per_tick,
            r.max_substeps,
            r.max_pcg_iterations,
            if r.substep_guard_hits > 0 { format!(", substep guard hit {} times", r.substep_guard_hits) } else { String::new() },
            r.hashes.last().copied().unwrap_or(0)
        );
        for b in &r.bands {
            let kind = match b.kind {
                Kind::Law => "law",
                Kind::Conservation => "conservation",
                Kind::Realism => "realism",
            };
            let band = if b.lo == b.hi { format!("= {}", fmt(b.lo)) } else { format!("{} to {}", fmt(b.lo), fmt(b.hi)) };
            let _ = write!(
                h,
                r#"<tr><td>{}</td><td>{}</td><td>{} {}</td><td>{}</td><td class="{}">{}</td><td class="muted">{}{}</td></tr>"#,
                esc(&b.name),
                kind,
                fmt(b.value),
                b.unit,
                band,
                b.verdict.label(),
                b.verdict.label(),
                esc(b.basis),
                if b.verdict == Verdict::Unprobed { format!(" (measure '{}' has no probe)", b.measure) } else { String::new() }
            );
        }
        h.push_str("</table><div class=\"sheet\">");
        for (t, _) in &r.sheet {
            let _ = write!(h, r#"<figure><img src="media/{}" loading="lazy"><figcaption>{:.1} s</figcaption></figure>"#, media_name(r, *t), t);
        }
        h.push_str("</div>");
    }
    h
}
