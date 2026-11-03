//! `cargo run --release -p jp-harness --example glowstrip`: the glow filmstrip for Robin (ADR 0045). Runs the
//! `look/lava-*` cases on the GPU and draws chosen frames four ways (no glow, glow over a basalt crust at
//! physical and lifted brightness, lifted glow over lava's own orange) into `public/glow/`, with a page.
use jp_harness::case::{self, run::CaseRun};
use jp_harness::media;
use jp_render::glow::{self, Glow, Hot};
use jp_render::{Image, View};
use std::fmt::Write as _;
use std::path::Path;

const SCALE: u32 = 4;
const CRUST: [u8; 3] = [44, 40, 38];

struct Variant {
    name: &'static str,
    about: &'static str,
    glow: Option<Glow>,
    crust: bool,
}

const VARIANTS: [Variant; 4] = [
    Variant { name: "none", about: "today: the material colour, no glow", glow: None, crust: false },
    Variant {
        name: "crust-physical",
        about: "basalt in place of lava's orange, glow at its physical luminance relative to 1150 C: 800 C is about 2 % as bright",
        glow: Some(Glow { full_c: 1150.0, power: 1.0 }),
        crust: true,
    },
    Variant {
        name: "crust-lifted",
        about: "basalt, glow luminance to the power 0.35: dim reds lifted as an eye adapted to the dark sees them",
        glow: Some(Glow { full_c: 1150.0, power: 0.35 }),
        crust: true,
    },
    Variant {
        name: "orange-lifted",
        about: "lava's orange kept, lifted glow added: cold lava stays orange",
        glow: Some(Glow { full_c: 1150.0, power: 0.35 }),
        crust: false,
    },
];

/// Frames side by side with a gap.
fn row(frames: &[Image], gap: usize) -> Image {
    let h = frames.iter().map(|f| f.h).max().unwrap_or(1);
    let w = frames.iter().map(|f| f.w).sum::<usize>() + gap * frames.len().saturating_sub(1);
    let mut out = Image::new(w, h);
    for px in out.rgba.as_chunks_mut::<4>().0 {
        px[..3].copy_from_slice(&[60, 62, 66]);
    }
    let mut x = 0;
    for f in frames {
        out.blit(f, x, 0);
        x += f.w + gap;
    }
    out
}

fn drawn(r: &CaseRun, i: usize, v: &Variant, lava: u16) -> Image {
    let look = &r.look[i];
    let mut img = Image { w: look.w, h: look.h, rgba: look.rgba.clone() };
    let (Some(g), Some(Some(hs))) = (v.glow, r.heat.get(i)) else { return img };
    let crusted: Vec<bool> = hs.material.iter().map(|&m| m == lava).collect();
    let view = View { x0: 0, y0: 0, w: img.w, h: img.h };
    glow::overlay(&mut img, view, &Hot { x: &hs.x, y: &hs.y, t_c: &hs.t_c, crusted: &crusted }, g, v.crust.then_some(CRUST));
    img
}

fn main() -> Result<(), String> {
    let out = Path::new("public/glow");
    std::fs::create_dir_all(out).map_err(|e| format!("{e}"))?;
    let cases = case::load(Path::new("data/cases"))?;
    let picks: [(&str, &[f64]); 2] = [("look/lava-air", &[20.0, 60.0, 120.0, 240.0, 400.0, 600.0]), ("look/lava-water", &[4.0, 8.0, 20.0, 40.0, 80.0, 120.0])];
    let mut page = String::from(
        "<!doctype html><meta charset=utf-8><title>glow filmstrip</title><style>body{background:#141518;color:#c8c8c8;font:13px/1.4 ui-monospace,monospace;margin:24px}img{image-rendering:pixelated;display:block;margin:4px 0 14px}td{padding:0 10px 0 0}h2{font-size:14px;margin:28px 0 4px}</style><h1 style=font-size:15px>glow: lava at its real heat capacity (ADR 0045)</h1><p>Drawn from each cell's mean temperature. The surface skin is not modelled yet, so lava stays bright far longer than real lava: in air its surface is below 800 C after about 58 s, under water after about 5 s. Pick a brightness and a base colour; the skin comes next.</p>",
    );
    for (id, times) in picks {
        let mut c = cases.iter().flat_map(|c| c.expand()).find(|c| c.id == id).ok_or(format!("no case {id}"))?;
        c.gpu = true;
        let r = case::run::run(&c)?;
        let lava = c.data()?.0.id("lava").map_or(0, |m| m.0);
        let idx: Vec<usize> = times.iter().filter_map(|&t| r.t.iter().position(|&s| (s - t).abs() < 1e-6)).collect();
        let col = |name: &str| r.series.iter().find(|s| s.0 == name).map(|s| s.2.clone()).unwrap_or_default();
        let coldest = if id.ends_with("air") { col("surface_c") } else { col("lava_coldest_c") };
        let _ = write!(page, "<h2>{id}</h2><p>{}</p><table><tr><td>t s</td>", c.about);
        for &i in &idx {
            let _ = write!(page, "<td>{:.0}</td>", r.t[i]);
        }
        page.push_str("</tr><tr><td>coldest lava C</td>");
        for &i in &idx {
            let _ = write!(page, "<td>{:.0}</td>", coldest.get(i).copied().unwrap_or(f64::NAN));
        }
        page.push_str("</tr></table>");
        for v in &VARIANTS {
            let frames: Vec<Image> = idx.iter().map(|&i| drawn(&r, i, v, lava)).collect();
            let file = format!("{}-{}.png", id.replace('/', "-"), v.name);
            media::png(&out.join(&file), &row(&frames, 2), SCALE)?;
            let _ = write!(page, "<div>{}: {}</div><img src=\"{file}\" alt=\"{id} {}\">", v.name, v.about, v.name);
        }
    }
    std::fs::write(out.join("index.html"), page).map_err(|e| format!("{e}"))?;
    Ok(())
}
