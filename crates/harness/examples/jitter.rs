//! `cargo run --release -p jp-harness --features gpu --example jitter [out_dir] [settle_s] [after_s] [material] [block|pour] [pour_s]`: pixel-game-4#140.
//! A 150 px wide, 60 px tall block of sand (or the material named in the fourth argument) on the sandbox floor at 1.5 cm, on the live GPU path headless, stepped one
//! tick per capture. After `settle_s` (20) an 8 px tap drops sand for half a second on the middle of the pile (the
//! disturbance test), then it runs `after_s` (20) more. Each tick it writes:
//!   frames.bin  the picture cropped to the pile, RGB, one world pixel per picture pixel, sun on, edge smoothing off
//!   parts.bin   u32 count, then count x (x, y px; vx, vy m/s) f32, in the GPU's slot order (stable without a pour)
//!   sleep.bin   u32 count, then count bytes, 1 where the GPU has the particle asleep
//! and meta.json (crop, tick rate, pixel size, pour ticks). tools/jitter.mjs runs it and tools/jitter-analyse.py reads it.
use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SceneId, WALL};
use jp_materials::{MATERIALS_TOML, SETTINGS_TOML, Settings, Table};
use jp_sim::{Command, PixelRect};
use std::io::Write;

const CROP: (usize, usize, usize, usize) = (54, 100, 300, 120); // x0, y0 (from the top), w, h
/// The game harness's runaway stop, m/s; abort before another GPU tick rather than continue a broken probe.
const VMAX_STOP_M_S: f32 = 50.0;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let out = std::path::PathBuf::from(a.get(1).map(String::as_str).unwrap_or("/tmp/jitter"));
    let settle_s: f32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(20.0);
    let after_s: f32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(20.0);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let mname = a.get(4).map(String::as_str).unwrap_or("sand");
    // JIT_COH=<Pa>: the material's cohesion for this run; JIT_SET=<section.key=value,...>: settings sections
    // ([matter] etc.) or a material's keys by its name, the rest as data/ has them (#183).
    let coh = std::env::var("JIT_COH").ok().and_then(|v| v.parse::<f32>().ok());
    let mut sets: Vec<(String, String)> = coh.map(|c| (format!("{mname}.cohesion_pa"), format!("{c:?}"))).into_iter().collect();
    if let Ok(v) = std::env::var("JIT_SET") {
        for kv in v.split(',').filter(|kv| !kv.is_empty()) {
            let (k, x) = kv.split_once('=').ok_or(format!("JIT_SET {kv}: key=value"))?;
            sets.push((k.to_string(), x.to_string()));
        }
    }
    if !sets.is_empty() {
        let (mut st, mut mt) = (SETTINGS_TOML.to_string(), MATERIALS_TOML.to_string());
        for (k, x) in &sets {
            let (head, key) = k.split_once('.').ok_or(format!("JIT_SET {k}: section.key"))?;
            let sec = format!("[{head}]");
            if st.lines().any(|l| l.trim() == sec) {
                st = set_key(&st, "\n[", &sec, key, x).ok_or(format!("no setting {k}"))?;
            } else {
                mt = set_key(&mt, "[[material]]", &format!("name = \"{head}\""), key, x).ok_or(format!("no material key {k}"))?;
            }
        }
        sim.table = Table::parse(&mt).map_err(|e| e.to_string())?;
        // new_sim sets the scene's pixel size after loading settings; material/matter overrides must preserve it.
        let pixel_size_m = sim.settings.pixel_size_m;
        sim.settings = Settings::parse(&st).map_err(|e| e.to_string())?;
        sim.settings.pixel_size_m = pixel_size_m;
        println!("sets {sets:?}");
    }
    let sand = sim.table.id(mname).ok_or(format!("no material {mname}"))?;
    let mut c = commands_at(&sc, 0);
    let (px0, px1, ph) = (125, 275, 60);
    let poured = a.get(5).map(String::as_str) == Some("pour");
    let pour_s: f32 = if poured { a.get(6).and_then(|v| v.parse().ok()).unwrap_or(3.0) } else { 0.0 };
    if !poured {
        c.push(Command::Fill { material: sand, rect: PixelRect { x0: WALL + px0, y0: WALL, x1: WALL + px1, y1: WALL + ph } });
    }
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let (w, h) = (sc.view.w as u32, sc.view.h as u32);
    let mut live = Live::headless(w, h, &sim.world, &sim.table, &sim.settings, 400_000)?;
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    live.set_lighting(std::env::var("JIT_LIGHT").map_or(true, |v| v != "0"));
    live.set_smoothing(std::env::var("JIT_SMOOTH").is_ok_and(|v| v == "1"));
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    // Record less often for large heaps without changing simulation stepping or per-tick safety checks.
    let record_hz = std::env::var("JIT_RECORD_HZ").ok().map(|v| v.parse::<u32>().map_err(|e| e.to_string())).transpose()?.unwrap_or(hz);
    if record_hz == 0 || hz % record_hz != 0 {
        return Err("JIT_RECORD_HZ must divide the tick rate".into());
    }
    let stride = hz / record_hz;
    let mut fr = std::io::BufWriter::new(std::fs::File::create(out.join("frames.bin")).map_err(|e| e.to_string())?);
    let mut pa = std::io::BufWriter::new(std::fs::File::create(out.join("parts.bin")).map_err(|e| e.to_string())?);
    let mut sl = std::io::BufWriter::new(std::fs::File::create(out.join("sleep.bin")).map_err(|e| e.to_string())?);
    let s = sim.settings.pixel_size_m;
    let t_start = (pour_s * hz as f32) as u32;
    let (t_drop, t_stop) = (((pour_s + settle_s) * hz as f32) as u32, ((pour_s + settle_s + 0.5) * hz as f32) as u32);
    let total = ((pour_s + settle_s + 0.5 + after_s) * hz as f32) as u32;
    // The tap: above the pile's middle, in surface pixels from the top.
    let (tx, ty) = ((WALL + (px0 + px1) / 2) as f32, (h as i32 - WALL - ph - 12) as f32);
    let (nx, ny) = (tx, h as f32 * 0.2);
    for t in 0..total {
        let dig = std::env::var("JIT_DIG").is_ok_and(|v| v == "1");
        if dig && t == t_drop {
            let (cx, fy) = (WALL + (px0 + px1) / 2, WALL);
            live.erase(cx - 15, fy + 12, cx + 15, fy + 28);
        }
        let pour = t >= t_drop && t < t_stop && !dig;
        let input = if t < t_start {
            Input { x: nx, y: ny, pour: true, width_px: 32, material: sand.0, ..Input::default() }
        } else {
            Input { x: tx, y: ty, pour, width_px: 8, material: sand.0, ..Input::default() }
        };
        live.tick(dt, input)?;
        let p = live.read_particles()?;
        if live.substeps >= sim.settings.matter.max_substeps || p.iter().any(|q| q.iter().any(|v| !v.is_finite()) || q[2].hypot(q[3]) > VMAX_STOP_M_S) {
            return Err(format!("jitter: runaway or substep guard at tick {t}"));
        }
        if t % stride == 0 {
            let (cw, _, rgba) = live.capture()?;
            for y in CROP.1..CROP.1 + CROP.3 {
                for x in CROP.0..CROP.0 + CROP.2 {
                    let i = (y * cw as usize + x) * 4;
                    fr.write_all(&rgba[i..i + 3]).map_err(|e| e.to_string())?;
                }
            }
            pa.write_all(&(p.len() as u32).to_le_bytes()).map_err(|e| e.to_string())?;
            for q in &p {
                let v = [q[0] / s, q[1] / s, q[2], q[3]];
                pa.write_all(bytemuck_f32(&v)).map_err(|e| e.to_string())?;
            }
            let asleep = live.read_asleep()?;
            sl.write_all(&(asleep.len() as u32).to_le_bytes()).map_err(|e| e.to_string())?;
            sl.write_all(&asleep.iter().map(|&b| u8::from(b)).collect::<Vec<_>>()).map_err(|e| e.to_string())?;
        }
        if t % hz == 0 {
            println!("t {:5.1} s np {} sub {}", t as f32 / hz as f32, p.len(), live.substeps);
        }
    }
    let (hz, total, t_drop, t_stop, t_start) = (record_hz, total.div_ceil(stride), t_drop / stride, t_stop / stride, t_start / stride);
    let meta = format!(
        "{{\"hz\":{hz},\"pixel_m\":{s},\"w\":{w},\"h\":{h},\"crop\":[{},{},{},{}],\"ticks\":{total},\"drop\":[{t_drop},{t_stop}],\"tap\":[{tx},{ty}],\"pile\":[{},{},{}],\"wall\":{WALL},\"material\":\"{mname}\",\"start\":{t_start},\"poured\":{poured},\"cohesion_pa\":{}}}",
        CROP.0,
        CROP.1,
        CROP.2,
        CROP.3,
        px0,
        px1,
        ph,
        coh.map_or("null".to_string(), |c| c.to_string())
    );
    std::fs::write(out.join("meta.json"), meta).map_err(|e| e.to_string())
}

/// `src` with `key = value` in the block (split on `sep`) holding the line `head`; None without such a key.
fn set_key(src: &str, sep: &str, head: &str, key: &str, value: &str) -> Option<String> {
    let mut found = false;
    let out = src
        .split(sep)
        .map(|b| {
            if found || !b.lines().any(|l| l.trim() == head || format!("{sep}{l}").trim() == head) {
                return b.to_string();
            }
            b.lines()
                .map(|l| {
                    let k = l.split('=').next().unwrap_or("").trim();
                    if !found && k == key {
                        found = true;
                        format!("{key} = {value}")
                    } else {
                        l.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
                + if b.ends_with('\n') { "\n" } else { "" }
        })
        .collect::<Vec<_>>()
        .join(sep);
    found.then_some(out)
}

fn bytemuck_f32(v: &[f32; 4]) -> &[u8] {
    // SAFETY: four f32s are sixteen initialised bytes.
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast::<u8>(), 16) }
}
