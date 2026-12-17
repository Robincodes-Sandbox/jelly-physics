//! #504. The 64 px pool and ports from tools/settling-lab/scene.mjs, sampled without presentation.
#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live};
use jp_materials::{MATERIALS_TOML, Table};
use jp_scene::start::{commands_at, new_sandbox_with};
const S: f32 = 0.0375;
fn trial(mode: &str) -> Option<[f32; 5]> {
    let mut data = MATERIALS_TOML.to_owned();
    let a = data.find("name = \"lava\"").unwrap();
    let b = a + data[a..].find("[[material]]").unwrap();
    let spec = match mode {
        "no-expansion" => data[a..b].replace("expansion_per_k = 1.0e-4", "expansion_per_k = 0.0"),
        "fixed-viscosity" => data[a..b].replace("viscosity_cold_pa_s = 1.9e3", "viscosity_cold_pa_s = 300.0"),
        "thin" => data[a..b].replace("viscosity_pa_s = 300.0", "viscosity_pa_s = 0.001").replace("viscosity_cold_pa_s = 1.9e3", "viscosity_cold_pa_s = 0.001"),
        _ => data[a..b].to_owned(),
    };
    data.replace_range(a..b, &spec);
    let (mut sim, sc) = new_sandbox_with(152, 120, S, S, Table::parse(&data).unwrap()).unwrap();
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    let mat = sim.table.id("lava").unwrap();
    let row = sim.table.get(mat).unwrap();
    let mut live = match Live::headless(160, 124, &sim.world, &sim.table, &sim.settings, 12000) {
        Ok(v) => v,
        Err(e) if e.contains("no GPU adapter") => return None,
        Err(e) => panic!("{e}"),
    };
    live.set_heat_rate(if mode == "native" { 1.0 } else { 25.0 });
    live.show(&jp_scene::look::gpu_look(&sim, sc.view));
    for x in [40, 112] {
        live.set_ground(x, 4, 8, 41, &[Some([70, 70, 70]); 328]);
    }
    live.place(48, 4, 112, 22, mat.0);
    let mut prev = [0f32; 16];
    let mut earlier = [0f32; 2];
    let mut res = [0f32; 5];
    let mut closed = 0;
    let mut dens = vec![];
    for t in 1..=660 {
        if mode != "still" && t <= 180 && t % 2 == 0 {
            assert!(live.queue_fragment([62.5, 50.5], [0., 0.], mat.0, false));
            let x = 50 + ((t / 2) * 17) % 60;
            assert!(live.erase_material(x, 5, x + 1, 6, mat.0));
            live.wake_rect_px([x, 5, x + 1, 6]);
        }
        live.tick(1.0 / 60.0, Input::default()).unwrap();
        assert!(live.request_pore(t as u64));
        live.wait().unwrap();
        let (_, raw, heat, n) = live.take_snapshot_raw().unwrap();
        assert!((1..12000).contains(&n));
        if t == 180 {
            closed = n
        }
        if t > 180 {
            assert_eq!(n, closed)
        }
        let mut h = [0f32; 16];
        let (mut cx, mut cy, mut v2, mut sleeping, mut min_temp, mut changed, mut basalt) = (0f64, 0f64, 0f32, 0f32, 2000f32, 0, 0);
        dens.resize(n as usize, 0.);
        for (i, (p, z)) in raw.as_chunks::<48>().0.iter().zip(heat.as_chunks::<16>().0).enumerate() {
            let read = |i: usize| f32::from_le_bytes(p[i..i + 4].try_into().unwrap());
            let (x, y) = (read(0) / S, read(4) / S);
            let tag = u32::from_le_bytes(p[32..36].try_into().unwrap());
            let temp = row.temperature_at(f32::from_le_bytes(z[..4].try_into().unwrap()));
            if tag & 65535 != u32::from(mat.0) {
                basalt += 1;
            }
            if read(36) != dens[i] {
                changed += 1;
            }
            dens[i] = read(36);
            min_temp = min_temp.min(temp);
            cx += x as f64;
            cy += y as f64;
            assert!(read(8).hypot(read(12)) < 40.0 && x.is_finite() && y.is_finite() && temp.is_finite());
            if tag >> 31 == 1 {
                sleeping += 1.;
            } else {
                v2 += read(8).powi(2) + read(12).powi(2);
            }
            if (48.0..112.).contains(&x) {
                let b = ((x - 48.) / 4.) as usize;
                h[b] = h[b].max(y - 3.5);
            }
        }
        let (x, y) = ((cx / n as f64) as f32, (cy / n as f64) as f32);
        let spread = h.iter().copied().fold(f32::MIN, f32::max) - h.iter().copied().fold(f32::MAX, f32::min);
        let rms = (v2 / n as f32).sqrt();
        let sleep = sleeping / n as f32;
        if t == 600 {
            prev = h;
            earlier = [x, y];
        }
        if t >= 600 && t % 4 == 0 {
            res[0] = res[0].max(spread);
            res[1] = res[1].max(rms);
            res[2] = sleep;
            res[3] = (earlier[0] - x).hypot(earlier[1] - y);
            res[4] = h.iter().zip(prev).map(|(a, b)| (a - b).abs()).fold(0., f32::max);
        }
        if t % 60 == 0 {
            println!("row {mode} {t} {n} {spread:.4} {rms:.6} {sleep:.4} {x:.4} {y:.4} {min_temp:.2} {changed} {basalt}");
        }
    }
    if mode == "ports" {
        // Reopen the source. The pool must be free to move again below the old surface.
        let mut fastest = 0f32;
        let mut awake = 0usize;
        // Free fall from the nozzle to the surface takes about 28 ticks.
        // Allow another half second for the disturbance to spread below the surface.
        for _ in 0..60 {
            assert!(live.queue_fragment([62.5, 50.5], [0., 0.], mat.0, false));
            live.tick(1.0 / 60.0, Input::default()).unwrap();
            let p = live.read_particles().unwrap();
            assert!(p.iter().all(|q| q[2].hypot(q[3]) < 40.0));
            let sleeping = live.read_asleep().unwrap();
            let mut count = 0;
            for (q, asleep) in p.iter().zip(sleeping) {
                if !asleep && q[1] < 18. * S {
                    fastest = fastest.max(q[2].hypot(q[3]));
                    count += 1;
                }
            }
            awake = awake.max(count);
        }
        println!("restart {awake} {fastest}");
        assert!(awake > closed as usize / 3 && fastest > 0.05);
    }
    println!("summary {mode} {res:?}");
    Some(res)
}
#[test]
fn lava_rests_after_shutting_both_ports() {
    let Some([spread, rms, sleep, drift, creep]) = trial("ports") else { return };
    assert!(spread <= 2.0 && rms <= 0.025 && sleep >= 0.5 && drift <= 0.05 && creep <= 0.5);
}
#[test]
#[ignore = "Diagnostic controls for #504"]
fn lava_controls() {
    for mode in ["still", "native", "no-expansion", "fixed-viscosity", "thin"] {
        trial(mode);
    }
}
