//! `cargo run --release -p jp-harness --features gpu --example flatsprobe [flat] [x] [material] [pour_s] [rest_s]`:
//! the 3D look's surfaces under a pour, for finding what the look makes of it (ADR 0050). The viewer's `?flats=3`
//! islands on the live GPU path at its canvas; `material` poured on `flat` at `x`, a share of the frame's width, for
//! `pour_s`, then `rest_s` at rest. Then, for that flat, every column whose heap stands over its ground's shape: the
//! surface's row, whether it is a liquid's, the bed, the ground's shape, the water's level and the heap at three depths,
//! and the frame to `target/flatsprobe/frame.png`; `CARDS=1` adds the same moment as flat cards in `cards.png`.
use jp_gpu::{Input, Live};
use jp_harness::flats;
use jp_harness::run::new_sim;
use jp_harness::scenes::SceneId;

const K: u32 = 3;

fn main() -> Result<(), String> {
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
            for (i, w) in u.chunks(12).enumerate() {
                let ours = w[3] == u32::from(material.0) || w[9] == u32::from(material.0);
                if ours && (w[2] as i32 != 0 || f(w[0]) != 0.0 || f(w[8]) != 0.0) {
                    println!(
                        "tick {n} pair {pair} unit {i} q {:+.5} acc {:+.2} want {} ea {:.1} eb {:.1} film {:.1} front {:+.3} nu {:.3e}",
                        f(w[0]), f(w[1]), w[2] as i32, f(w[5]), f(w[6]), f(w[7]), f(w[8]), f(w[10])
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
                c[0], c[1], f32w(c[2]), c[3], c[4], f32w(c[5]), f32w(c[7]), c[6], f32w(c[8]), f32w(c[9])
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
    let (fw, fh, rgba) = live.capture()?;
    let dir = std::path::Path::new("target/flatsprobe");
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    jp_harness::media::png(&dir.join("frame.png"), &jp_render::Image { w: fw as usize, h: fh as usize, rgba }, 1)?;
    // CARDS=1: the same moment as flat cards, every pixel drawn, to `cards.png`: what each flat's picture holds.
    if std::env::var_os("CARDS").is_some() {
        live.set_depth_look(false);
        live.set_hiding(false);
        let (fw, fh, rgba) = live.capture()?;
        jp_harness::media::png(&dir.join("cards.png"), &jp_render::Image { w: fw as usize, h: fh as usize, rgba }, 1)?;
    }
    Ok(())
}
