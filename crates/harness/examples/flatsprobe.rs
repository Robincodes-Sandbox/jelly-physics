//! `cargo run --release -p jp-harness --features gpu --example flatsprobe [flat] [x] [material] [pour_s] [rest_s]`:
//! the 3D look's surfaces under a pour, for finding what the look makes of it (ADR 0050). The viewer's `?flats=3`
//! islands on the live GPU path at its canvas; `material` poured on `flat` at `x`, a share of the frame's width, for
//! `pour_s`, then `rest_s` at rest. Then, for that flat, every column whose heap stands over its ground's shape: the
//! surface's row, whether it is a liquid's, the bed, the ground's shape, the water's level and the heap at three depths,
//! and the frame to `target/flatsprobe/frame.png`; `CARDS=1` adds the same moment as flat cards in `cards.png`.
//! `PROV=1` adds the look's provenance (ADR 0059) for the frame: `prov.png`, a colour by kind, brighter the nearer, and
//! the pixels of each kind (and as cards in `cards-prov.png` with `CARDS=1`).
use jp_gpu::{Input, Kind, Live, Prov};
use jp_harness::flats;
use jp_harness::run::new_sim;
use jp_harness::scenes::SceneId;

const K: u32 = 3;

fn main() -> Result<(), String> {
    // FRAME=dir: no run, the measures again on `dir`'s saved frames.
    if let Some(d) = std::env::var_os("FRAME") {
        return measure(std::path::Path::new(&d));
    }
    let a: Vec<String> = std::env::args().collect();
    let flat: u32 = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(1).min(K - 1);
    let at: f32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(0.8);
    let name = a.get(3).map_or("gravel", String::as_str);
    let pour_s: f32 = a.get(4).and_then(|v| v.parse().ok()).unwrap_or(3.0);
    let rest_s: f32 = a.get(5).and_then(|v| v.parse().ok()).unwrap_or(2.0);
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let material = sim.table.id(name).ok_or(format!("no material {name}"))?;
    let d = jp_harness::scenes::sandbox_density(0.015);
    let (c, view) = flats::island(K, d, &sim.table, &sc);
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let (w, h) = (1225u32, 672u32);
    let mut live = Live::headless(w, h, &sim.world, &sim.table, &sim.settings, 400_000)?;
    let mut look = jp_harness::look::gpu_look(&sim, view);
    flats::look(&mut look, K, d, sc.view);
    live.show(&look);
    if let Some(e) = live.failed() {
        return Err(e);
    }
    live.set_flat(flat);
    // OFF=1: liquid keeps to its flat.
    live.set_crossing(std::env::var("OFF").is_err());
    let dt = 1.0 / sim.settings.tick_hz as f32;
    let (vw, fh) = (look.w as f32, look.flat_h as f32);
    let pour = Input { x: vw * at, y: fh * 0.85, pour: true, width_px: 40, material: material.0, ..Input::default() };
    let ticks = |s: f32| (s / dt).round() as u32;
    for n in 0..ticks(pour_s) + ticks(rest_s) {
        live.tick(dt, if n < ticks(pour_s) { pour } else { Input::default() })?;
        live.capture()?;
        // TRADES=1: every unit trading the poured material this tick, or whose film of it has a front: pair, unit, q,
        // accumulator, trade, sides' levels, the film's depth, its front across dz in metres and its viscosity.
        if std::env::var_os("TRADES").is_some() {
            let (pair, _, u) = live.crossing()?;
            let f = f32::from_bits;
            for (i, w) in u.chunks(16).enumerate() {
                let ours = w[3] == u32::from(material.0) || w[9] == u32::from(material.0);
                if ours && w[11] == 1 || f(w[13]) != 0.0 {
                    println!(
                        "tick {n} pair {pair} unit {i} grains q {:+.5} acc {:+.2} want {} excess {:.3} m",
                        f(w[13]),
                        f(w[12]),
                        if w[11] == 1 { w[2] as i32 } else { 0 },
                        f(w[14])
                    );
                } else if ours && (w[2] as i32 != 0 || f(w[0]) != 0.0 || f(w[8]) != 0.0) {
                    println!(
                        "tick {n} pair {pair} unit {i} q {:+.5} acc {:+.2} want {} ea {:.1} eb {:.1} film {:.1} front {:+.3} nu {:.3e}",
                        f(w[0]),
                        f(w[1]),
                        w[2] as i32,
                        f(w[5]),
                        f(w[6]),
                        f(w[7]),
                        f(w[8]),
                        f(w[10])
                    );
                }
            }
        }
        if !live.vmax.is_finite() || live.vmax > 60.0 {
            return Err(format!("vmax {} m/s: stopping", live.vmax));
        }
        // COUNT=1: each second, the poured material's particles in each flat, in that flat's particles, and the look
        // columns it spans there.
        if std::env::var_os("COUNT").is_some() && (n + 1) % sim.settings.tick_hz == 0 {
            let s = sim.settings.pixel_size_m;
            let mut per = [(0u32, i32::MAX, i32::MIN); K as usize];
            for (p, m) in live.read_particles_of()? {
                let (px, py) = ((p[0] / s).floor() as i32 - view.x0, (p[1] / s).floor() as i32 - view.y0);
                let f = py.div_euclid(flats::STRIDE * d);
                if m == material.0 && (0..K as i32).contains(&f) {
                    let c = &mut per[f as usize];
                    *c = (c.0 + 1, c.1.min(px), c.2.max(px));
                }
            }
            let spans: Vec<String> = per.iter().map(|c| if c.0 > 0 { format!("{} in {}..{}", c.0, c.1, c.2) } else { "0".into() }).collect();
            println!("t {:5.1} s {name} per flat [{}] vmax {:.2}", (n + 1) as f32 * dt, spans.join(", "), live.vmax);
        }
    }
    let s = live.surfaces()?;
    // SHOW=f: the words of flat f rather than the one poured on.
    let flat = std::env::var("SHOW").ok().and_then(|v| v.parse().ok()).map_or(flat, |f: u32| f.min(K - 1));
    let cols = s.len() / 5;
    let f32w = |v: u32| f32::from_bits(v);
    println!("flat {flat} of {cols} columns: x  h  liquid  bed  median  shape  level  heap 0, 1/2, 1 flat  from");
    // DUMP=a-b: every word of columns a to b of the flat, colours as hex.
    if let Some((a, b)) = std::env::var("DUMP").ok().and_then(|v| v.split_once('-').map(|(a, b)| (a.parse().unwrap_or(0), b.parse().unwrap_or(0)))) {
        for x in a..=b.min(cols - 1) {
            let c = &s[flat as usize * cols + x];
            println!(
                "{x:4} h {:4} col {:08x} lvl {:6.1} bed {:4} bcol {:08x} open {:6.1} soft {:6.1} wcol {:08x} med {:6.1} slope {:4.2}",
                c[0],
                c[1],
                f32w(c[2]),
                c[3],
                c[4],
                f32w(c[5]),
                f32w(c[7]),
                c[6],
                f32w(c[8]),
                f32w(c[9])
            );
        }
    }
    for x in 0..cols {
        let c = &s[flat as usize * cols + x];
        let heap = [f32w(c[10]), f32w(c[18]), f32w(c[26])];
        if heap[0] > 4.0 || c[3] as f32 > f32w(c[7]) + 8.0 {
            println!(
                "{x:4} {:4} {:>5} {:4} {:6.1} {:7.1} {:7.1}  {:6.1} {:6.1} {:6.1}  {}",
                c[0],
                c[1] & 0x100_0000 != 0,
                c[3],
                f32w(c[8]),
                f32w(c[7]),
                f32w(c[2]),
                heap[0],
                heap[1],
                heap[2],
                c[11] as usize % cols
            );
        }
    }
    // MEASURE=1: the image measures (ADR 0059) on the last frame and the one a tick after it, printed, and the frame
    // with what each blames over it in `measures.png`. Turns PROV on.
    let measuring = std::env::var_os("MEASURE").is_some();
    let prov = measuring || std::env::var_os("PROV").is_some();
    live.set_provenance(prov);
    let (fw, fh, rgba) = live.capture()?;
    // OUT=dir: where the pictures go, `target/flatsprobe` otherwise.
    let out = std::env::var("OUT").unwrap_or_else(|_| "target/flatsprobe".into());
    let dir = std::path::Path::new(&out);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    jp_harness::media::png(&dir.join("frame.png"), &jp_render::Image { w: fw as usize, h: fh as usize, rgba: rgba.clone() }, 1)?;
    if prov {
        let words = provenance(&live, &dir.join("prov.png"))?;
        // The frame and its words as they came, for measuring again without the GPU.
        std::fs::write(dir.join("frame.raw"), jp_harness::flatlook::raw_frame(fw, fh, &rgba, &words)).map_err(|e| e.to_string())?;
        if measuring {
            // A tick later, for the flicker at rest.
            live.tick(dt, Input::default())?;
            let (_, _, rgba) = live.capture()?;
            let (_, _, words) = live.provenance()?;
            std::fs::write(dir.join("frame2.raw"), jp_harness::flatlook::raw_frame(fw, fh, &rgba, &words)).map_err(|e| e.to_string())?;
            measure(dir)?;
        }
    }
    // CARDS=1: the same moment as flat cards, every pixel drawn, to `cards.png`: what each flat's picture holds.
    if std::env::var_os("CARDS").is_some() {
        live.set_depth_look(false);
        live.set_hiding(false);
        let (fw, fh, rgba) = live.capture()?;
        jp_harness::media::png(&dir.join("cards.png"), &jp_render::Image { w: fw as usize, h: fh as usize, rgba }, 1)?;
        if prov {
            provenance(&live, &dir.join("cards-prov.png"))?;
        }
    }
    Ok(())
}

/// A kind's false colour.
fn hue(k: Kind) -> [f32; 3] {
    match k {
        Kind::None => [255.0, 0.0, 255.0],
        Kind::Sky => [90.0, 140.0, 230.0],
        Kind::Background => [45.0, 45.0, 45.0],
        Kind::Front => [235.0, 125.0, 40.0],
        Kind::FrontWater => [40.0, 110.0, 255.0],
        Kind::Ground => [150.0, 105.0, 60.0],
        Kind::Heap => [245.0, 225.0, 60.0],
        Kind::Sea => [40.0, 210.0, 225.0],
        Kind::Seabed => [60.0, 170.0, 90.0],
        Kind::Spray => [255.0, 255.0, 255.0],
        Kind::Meniscus => [255.0, 50.0, 50.0],
        Kind::Card => [185.0, 90.0, 225.0],
        Kind::Through => [25.0, 55.0, 150.0],
        Kind::Crack => [130.0, 0.0, 0.0],
        Kind::Other => [0.0, 255.0, 0.0],
    }
}

/// The provenance as it stands to `out`, a colour by kind, darker with depth (the glass full, the last flat 40 %), and
/// the pixels of each kind printed.
fn provenance(live: &Live, out: &std::path::Path) -> Result<Vec<u32>, String> {
    let (w, h, words) = live.provenance()?;
    let mut count = std::collections::BTreeMap::new();
    let mut rgba = Vec::with_capacity(words.len() * 4);
    for &v in &words {
        let p = Prov::decode(v);
        *count.entry(p.kind).or_insert(0u32) += 1;
        let b = p.depth.map_or(1.0, |d| 1.0 - 0.6 * ((d + 0.5) / (K as f32 - 0.5)).clamp(0.0, 1.0));
        let c = hue(p.kind);
        rgba.extend([(c[0] * b) as u8, (c[1] * b) as u8, (c[2] * b) as u8, 255]);
    }
    let n = words.len() as f32;
    let line: Vec<String> = count.iter().map(|(k, c)| format!("{} {c} ({:.1} %)", k.name(), 100.0 * *c as f32 / n)).collect();
    println!("{}: {}", out.display(), line.join(", "));
    // The water seen through is one colour at a depth: neighbours in a row, both seen through at the same depth, whose
    // colours differ by more than 24 summed over the channels are the edges of a bar.
    let (_, _, frame) = live.capture()?;
    let (mut pairs, mut jumps) = (0u32, 0u32);
    for y in 0..h {
        for x in 1..w {
            let (i, j) = ((y * w + x) as usize, (y * w + x - 1) as usize);
            let (p, q) = (Prov::decode(words[i]), Prov::decode(words[j]));
            if p.kind == Kind::Through && q.kind == Kind::Through && p.depth == q.depth {
                pairs += 1;
                let d: i32 = (0..3).map(|c| (i32::from(frame[i * 4 + c]) - i32::from(frame[j * 4 + c])).abs()).sum();
                jumps += u32::from(d > 24);
            }
        }
    }
    println!("through: {pairs} neighbour pairs, {jumps} colour jumps over 24");
    // Water stands against sky across its top, and down a slope a step a row: a sea or seen-through pixel with sky
    // left or right of it for more than WALL rows of one column is a wall.
    const WALL: u32 = 9;
    let wet = |k: Kind| matches!(k, Kind::Sea | Kind::Through | Kind::FrontWater);
    let kind = |x: u32, y: u32| Prov::decode(words[(y * w + x) as usize]).kind;
    let (mut walls, mut tallest) = (0u32, 0u32);
    for x in 1..w {
        let mut run = 0u32;
        for y in 0..=h {
            let (p, q) = if y < h { (kind(x, y), kind(x - 1, y)) } else { (Kind::None, Kind::None) };
            if (wet(p) && q == Kind::Sky) || (wet(q) && p == Kind::Sky) {
                run += 1;
            } else {
                walls += if run > WALL { run } else { 0 };
                tallest = tallest.max(run);
                run = 0;
            }
        }
    }
    println!("walls: {walls} rows of water against sky in runs over {WALL}, the tallest {tallest}");
    provat(w, h, &frame, &words);
    jp_harness::media::png(out, &jp_render::Image { w: w as usize, h: h as usize, rgba }, 1)?;
    Ok(words)
}

/// The image measures on `dir`'s `frame.raw` (and `frame2.raw` a tick later, for flicker), printed, with the frame and
/// what each blames in its colour to `measures.png`. `dir` may be one raw file instead, a look case's last frame
/// (`public/cases/data/<slug>.raw`); the overlay then goes beside it. PROVAT as for a run.
fn measure(dir: &std::path::Path) -> Result<(), String> {
    use jp_harness::flatlook::{self, read_frame};
    let (file, dir) = if dir.is_file() { (dir.to_path_buf(), dir.parent().unwrap_or(dir)) } else { (dir.join("frame.raw"), dir) };
    let (w, h, rgba, words) = read_frame(&file)?;
    provat(w as u32, h as u32, &rgba, &words);
    let f = flatlook::Frame::new(w, h, &rgba, &words)?;
    let mut all = flatlook::all(&f);
    if let Ok((w2, h2, rgba2, words2)) = read_frame(&dir.join("frame2.raw")) {
        // First, so the overlay paints the single-frame measures over it.
        all.insert(0, flatlook::flicker(&f, &flatlook::Frame::new(w2, h2, &rgba2, &words2)?)?);
    }
    println!("measures of {} ({w} x {h}; overlay colour, blamed px, numbers):", dir.display());
    for m in &all {
        let c = flatlook::colour(m.name);
        println!("  #{:02x}{:02x}{:02x} {:7}  {m}", c[0], c[1], c[2], m.blamed());
    }
    let out = flatlook::overlay(&f, &rgba, &all);
    jp_harness::media::png(&dir.join("measures.png"), &jp_render::Image { w, h, rgba: out }, 1)
}

/// PROVAT=y:x0-x1: each pixel of that row, what drew it, and the frame's colour there.
fn provat(w: u32, h: u32, frame: &[u8], words: &[u32]) {
    let Some((y, xs)) = std::env::var("PROVAT").ok().and_then(|v| v.split_once(':').map(|(a, b)| (a.to_string(), b.to_string()))) else { return };
    let y: u32 = y.parse().unwrap_or(0);
    let (a, b) = xs.split_once('-').unwrap_or((&xs, &xs));
    for x in a.parse().unwrap_or(0)..=b.parse::<u32>().unwrap_or(0).min(w - 1) {
        let i = (y.min(h - 1) * w + x) as usize;
        let p = Prov::decode(words[i]);
        let c = &frame[i * 4..i * 4 + 3];
        println!("{x:5} {:10} depth {:5.2} flat {} col {:4}  rgb {:3} {:3} {:3}", p.kind.name(), p.depth.unwrap_or(-9.0), p.flat, p.col, c[0], c[1], c[2]);
    }
}
