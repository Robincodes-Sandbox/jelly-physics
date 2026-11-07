//! `cargo run --release -p jp-harness --example heaptrace -- [case] [early]`: a granular case on the GPU, with
//! `matter.bearing_early` on (1) or off (0), its sand binned by distance from the heap's centre every half second: the
//! count, the top, the mean outward speed and how many move, to see where a heap's outflow starts (#240).
//! `UNDER=1` sets `matter.bearing_early_under` too, `LOCK=1` `matter.bearing_lock`; `HASH=1` prints instead a hash of every particle's state, bit for
//! bit, at each half second, to compare two settings that should not differ.
use jp_harness::case;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let id = a.get(1).cloned().unwrap_or_else(|| "granular/sand-repose".into());
    let early = a.get(2).is_some_and(|v| v == "1");
    let all = case::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/cases"))?;
    let mut c = all.into_iter().find(|c| c.id == id).ok_or(format!("no case {id}"))?;
    c.gpu = true;
    c.set.insert("matter.bearing_early".into(), toml::Value::Boolean(early));
    if std::env::var("UNDER").is_ok_and(|v| v == "1") {
        c.set.insert("matter.bearing_early_under".into(), toml::Value::Boolean(true));
    }
    if std::env::var("LOCK").is_ok_and(|v| v == "1") {
        c.set.insert("matter.bearing_lock".into(), toml::Value::Boolean(true));
    }
    let hash = std::env::var("HASH").is_ok_and(|v| v == "1");
    for kv in a.iter().skip(3) {
        let (k, v) = kv.split_once('=').ok_or("key=value")?;
        let v: f64 = v.parse().map_err(|_| "a number")?;
        c.set.insert(k.into(), toml::Value::Float(v));
    }
    let centre = c.world[0] as f32 * 0.5;
    let (bin, bins) = (6.0f32, 12usize);
    let every = (c.sample_hz / 2.0).round().max(1.0) as u32;
    let mut k = 0u32;
    println!("# {id} early {early}: per {bin} px band out from x {centre}: n, top px, mean outward vx mm/s, moving (>2 cm/s)");
    case::run::run_seeing(&c, &mut |sim, _| {
        k += 1;
        if !k.is_multiple_of(every) {
            return;
        }
        let p = &sim.world.particles;
        if hash {
            let mut h = DefaultHasher::new();
            for f in [&p.x_m, &p.y_m, &p.vx_m_s, &p.vy_m_s, &p.cux, &p.cuy, &p.cvx, &p.cvy, &p.dilation] {
                f.iter().for_each(|v| v.to_bits().hash(&mut h));
            }
            p.material.hash(&mut h);
            println!("{:4.1} n {} hash {:016x}", f64::from(k) / c.sample_hz, p.x_m.len(), h.finish());
            return;
        }
        let s = sim.settings.pixel_size_m;
        let w = jp_harness::scenes::WALL as f32;
        let (mut n, mut top, mut out, mut mov) = (vec![0u32; bins], vec![0f32; bins], vec![0f64; bins], vec![0u32; bins]);
        for i in 0..p.x_m.len() {
            let (x, y) = (p.x_m[i] / s - w, p.y_m[i] / s - w);
            let d = x - centre;
            let b = (d.abs() / bin) as usize;
            if b >= bins {
                continue;
            }
            n[b] += 1;
            top[b] = top[b].max(y);
            out[b] += f64::from(d.signum() * p.vx_m_s[i]);
            if p.vx_m_s[i].hypot(p.vy_m_s[i]) > 0.02 {
                mov[b] += 1;
            }
        }
        let row: Vec<String> = (0..bins).map(|b| format!("{:4} {:5.1} {:+6.1} {:4}", n[b], top[b], 1e3 * out[b] / f64::from(n[b].max(1)), mov[b])).collect();
        println!("{:4.1} | {}", f64::from(k) / c.sample_hz, row.join(" | "));
    })?;
    Ok(())
}
