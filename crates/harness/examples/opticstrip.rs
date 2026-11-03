//! `cargo run --release -p jp-harness --example opticstrip`: the optics filmstrip for Robin. Runs the `look/honey`,
//! `look/tar-crude` and `look/oil-water` cases on the GPU and draws chosen frames four ways (today's two-colour depth
//! mix, absorption per channel with light from above, with light from the nearest air, and that with gloss) into
//! `public/optics/`, with a page. The optics are proposals here until a pick moves them into the material rows.
use jp_harness::case;
use jp_harness::media;
use jp_render::optics::{Liquid, Optics, Path as LightPath};
use jp_render::{Image, render, render_with};
use std::fmt::Write as _;
use std::path::Path;

const SCALE: u32 = 4;

/// Proposed optics by material name: absorption per channel in 1/m (red, green, blue) and gloss.
fn proposed(name: &str) -> Option<Liquid> {
    let (absorb_per_m, gloss) = match name {
        // Pure water at about 650, 550 and 450 nm (Pope and Fry 1997, from memory): clear at this scale.
        "water" | "brine" => ([0.35, 0.06, 0.015], 0.35),
        // Pale vegetable oil, blue taken by its pigments (look value).
        "oil" => ([1.5, 5.0, 60.0], 0.5),
        // Honey of middling colour: a 1 cm path keeps about 90 % of red, 60 % of green, 15 % of blue (look value).
        "honey" => ([8.0, 45.0, 180.0], 0.55),
        // Crude: brown in films under a millimetre, black past a pixel.
        "crude" => ([150.0, 300.0, 700.0], 0.3),
        // Tar: black from the first pixel; its look is its gloss.
        "tar" => ([4000.0, 4000.0, 4000.0], 0.9),
        _ => return None,
    };
    Some(Liquid { absorb_per_m, gloss })
}

const VARIANTS: [(&str, &str, Option<Optics>); 4] = [
    ("today", "today: two colours mixed by depth below the surface, a light top row", None),
    ("above", "absorbed per channel along the path straight down from the surface", Some(Optics { path: LightPath::Above, gloss: false })),
    (
        "nearest",
        "absorbed per channel along the shortest path from open air: edges and threads lit, cores dark",
        Some(Optics { path: LightPath::Nearest, gloss: false }),
    ),
    (
        "nearest-gloss",
        "nearest, plus a highlight on faces turned to a light at the upper left, strength per material",
        Some(Optics { path: LightPath::Nearest, gloss: true }),
    ),
];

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

fn main() -> Result<(), String> {
    let out = Path::new("public/optics");
    std::fs::create_dir_all(out).map_err(|e| format!("{e}"))?;
    let cases = case::load(Path::new("data/cases"))?;
    let picks: [(&str, &[f64]); 3] =
        [("look/honey", &[1.5, 3.0, 5.0, 8.0, 12.0]), ("look/tar-crude", &[1.5, 3.0, 5.0, 8.0, 12.0]), ("look/oil-water", &[1.0, 2.0, 4.0, 10.0])];
    let mut page = String::from(
        "<!doctype html><meta charset=utf-8><title>optics filmstrip</title><style>body{background:#141518;color:#c8c8c8;font:13px/1.4 ui-monospace,monospace;margin:24px}img{image-rendering:pixelated;display:block;margin:4px 0 14px}h2{font-size:14px;margin:28px 0 4px}</style><h1 style=font-size:15px>optics: liquids by absorption per colour</h1><p>Each liquid absorbs red, green and blue at its own rate along the path light takes to a pixel (Beer-Lambert), so colour shifts with thickness instead of fading between two picked colours. 5 mm pixels.</p>",
    );
    for (id, times) in picks {
        let mut c = cases.iter().flat_map(|c| c.expand()).find(|c| c.id == id).ok_or(format!("no case {id}"))?;
        c.gpu = true;
        let mut frames: Vec<Vec<Image>> = vec![Vec::new(); VARIANTS.len()];
        let mut seen = Vec::new();
        case::run::run_seeing(&c, &mut |sim, view| {
            if !times.iter().any(|&t| (sim.seconds() - t).abs() < 1e-6) {
                return;
            }
            seen.push(sim.seconds());
            let snap = sim.snapshot();
            let names: Vec<Option<Liquid>> =
                (0..=u16::MAX as usize).take(64).map(|m| sim.table.get(jp_materials::MaterialId(m as u16)).and_then(|r| proposed(&r.name))).collect();
            let liquid = |m: u16| names.get(usize::from(m)).copied().flatten();
            for (k, v) in VARIANTS.iter().enumerate() {
                frames[k].push(match v.2 {
                    None => render(&snap, &sim.table, view),
                    Some(o) => render_with(&snap, &sim.table, view, Some((o, &liquid))),
                });
            }
        })?;
        let _ = write!(page, "<h2>{id}</h2><p>{} Frames at {:?} s.</p>", c.about, seen);
        for (k, v) in VARIANTS.iter().enumerate() {
            let file = format!("{}-{}.png", id.replace('/', "-"), v.0);
            media::png(&out.join(&file), &row(&frames[k], 2), SCALE)?;
            let _ = write!(page, "<div>{}: {}</div><img src=\"{file}\" alt=\"{id} {}\">", v.0, v.1, v.0);
        }
    }
    std::fs::write(out.join("index.html"), page).map_err(|e| format!("{e}"))?;
    Ok(())
}
