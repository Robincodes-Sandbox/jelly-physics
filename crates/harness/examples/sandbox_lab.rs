//! #500. Replay sealed test chambers against the sandbox's Live solver on the native GPU.
//! tools/sandbox-lab/run.py supplies the orientation and reduces the binary snapshots.
#[cfg(not(feature = "gpu"))]
fn main() {}

#[cfg(feature = "gpu")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    lab::run()
}

#[cfg(feature = "gpu")]
mod lab {
    use jp_gpu::{Input, Live, Rows};
    use jp_harness::run::{commands_at, new_sim};
    use jp_harness::scenes::{SceneId, WALL};
    use jp_materials::{Family, MaterialId, Table};
    use std::fs::File;
    use std::io::{BufWriter, Write};
    use std::time::Instant;

    type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
    const SCALE: f32 = 0.0375;
    const NX: usize = 20;
    const NY: usize = 11;
    const SIDE: i32 = 20;
    const STOP_M_S: f32 = 40.0;
    const CAP: usize = NX * NY * 96;
    type Pair = (u16, u16);
    fn material(table: &Table, id: u16) -> Result<&jp_materials::Material> {
        table.get(MaterialId(id)).ok_or_else(|| "unknown material".into())
    }

    fn fill(live: &mut Live, table: &Table, pairs: &[Pair], mode: &str) -> Result<Vec<Rows>> {
        live.reset();
        let mut steam = vec![];
        let w = NX * SIDE as usize;
        let mut ground = vec![None; w * NY * SIDE as usize];
        for (i, pixel) in ground.iter_mut().enumerate() {
            if i % SIDE as usize >= 16 || i / w % SIDE as usize >= 16 {
                *pixel = Some([70, 70, 70]);
            }
        }
        let mut drops = vec![];
        for (k, &(a, b)) in pairs.iter().enumerate() {
            let vertical = mode == "down" || mode == "up";
            let reverse = mode == "right" || mode == "up";
            for (j, id) in [a, b].into_iter().enumerate() {
                let m = material(table, id)?;
                let side = i32::from((j == 1) ^ reverse);
                let x = (k % NX) as i32 * SIDE + if vertical { 4 } else { 2 + 4 * side + 4 * i32::from(reverse) };
                let y = (k / NX) as i32 * SIDE + if vertical { 4 + 4 * side } else { 4 };
                let (dx, dy) = if vertical { (8, 4) } else { (4, 8) };
                if m.name == "steam" {
                    if a != b || j == 0 {
                        steam.push(Rows { x: WALL + x, y: WALL + y + dy / 2, width: dx, rows_per_s: 60.0 });
                    }
                } else if m.family == Family::Solid {
                    for row in y..y + dy {
                        for col in x..x + dx {
                            ground[row as usize * w + col as usize] = Some(m.colour_rgb);
                        }
                    }
                } else {
                    drops.push((x + WALL, y + WALL, dx, dy, id));
                }
            }
        }
        live.set_ground(WALL, WALL, w, NY * SIDE as usize, &ground);
        for (x, y, dx, dy, id) in drops {
            live.place(x, y, x + dx, y + dy, id);
        }
        Ok(steam)
    }

    fn capture(live: &mut Live, t: u32, out: &mut impl Write, save: bool) -> Result<()> {
        if !live.request_pore(u64::from(t)) {
            return Err("readback busy".into());
        }
        live.wait()?;
        let (label, parts, state, count) = live.take_snapshot_raw().ok_or("readback unavailable")?;
        let n = count as usize;
        // GPU snapshot ABI in gpu/src/lib.rs::Part and gpu/src/heat.rs::State.
        if label != u64::from(t) || n >= CAP || parts.len() != 48 * n || state.len() != 16 * n {
            return Err("sample bounds or snapshot format".into());
        }
        for (i, (part, heat)) in parts.as_chunks::<48>().0.iter().zip(state.as_chunks::<16>().0).enumerate() {
            let mut q = [0.0; 4];
            for (value, b) in q.iter_mut().zip(part.as_chunks::<4>().0) {
                *value = f32::from_le_bytes(*b);
            }
            let h = f32::from_le_bytes(heat[..4].try_into()?);
            if !q.iter().all(|v| v.is_finite()) || !h.is_finite() || q[2].hypot(q[3]) > STOP_M_S {
                return Err(format!("unstable at tick {t}, particle {i} {q:?}, h={h}").into());
            }
        }
        if save {
            out.write_all(&t.to_le_bytes())?;
            out.write_all(&count.to_le_bytes())?;
            out.write_all(&parts)?;
            out.write_all(&state)?;
        }
        Ok(())
    }

    pub(super) fn run() -> Result<()> {
        let mut args = std::env::args().skip(1);
        let mode = args.next().ok_or("left|right|down|up|profile")?;
        let ticks: u32 = args.next().ok_or("ticks")?.parse()?;
        let output = args.next().ok_or("output folder")?;
        if !(1..=720).contains(&ticks) {
            return Err("duration out of bounds".into());
        }
        std::fs::create_dir_all(&output)?;
        let (mut sim, scene) = new_sim(SceneId::Sandbox, SCALE)?;
        sim.settings.play_pixel_m = SCALE;
        sim.advance_with(&commands_at(&scene, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
        let v = scene.view;
        let mut live = Live::headless(v.w as u32, v.h as u32, &sim.world, &sim.table, &sim.settings, CAP as u32)?;
        live.show(&jp_harness::look::gpu_look(&sim, v));
        live.set_settle_mode(sim.settings.settle_mode.enabled, &sim.settings);
        let n = sim.table.len() as u16;
        let mut mats = File::create(format!("{output}/materials.tsv"))?;
        for i in 1..=n {
            let m = material(&sim.table, i)?;
            writeln!(
                mats,
                "{i}\t{}\t{:?}\t{}\t{}\t{}\t{}\t{}",
                m.name,
                m.family,
                m.pixel_mass_kg(SCALE),
                m.spawn_enthalpy_j_kg(),
                m.friction_angle_deg,
                m.cohesion_pa,
                m.viscosity_pa_s
            )?;
        }
        let mut pairs = (0..n).flat_map(|d| (1..=n - d).map(move |a| (a, a + d))).collect::<Vec<_>>();
        if mode == "shift" {
            pairs.rotate_left(21);
        }
        let steam = sim.table.id("steam").ok_or("no steam")?.0;
        let dt = 1.0 / sim.settings.tick_hz as f32;
        let mut timing = File::create(format!("{output}/{mode}.tsv"))?;
        let profile = mode == "profile";
        let mut render_hz = 0;
        if let Some((quality, hz)) = mode.split_once('-') {
            render_hz = hz.parse::<u32>()?;
            if !matches!(render_hz, 30 | 60 | 144) || !matches!(quality, "low" | "high" | "ultra") {
                return Err("invalid mode".into());
            }
            live.set_lighting(quality != "low");
            live.set_smoothing(quality != "low");
            live.set_tonemap(if quality == "ultra" { jp_gpu::Tonemap::Agx } else { jp_gpu::Tonemap::Off });
        }

        let mut cases: Vec<Pair> = (1..=n).map(|i| (i, i)).collect();
        for (a, b) in [
            ("water", "salt"),
            ("water", "lava"),
            ("lava", "oil"),
            ("water", "ice"),
            ("water", "liquid nitrogen"),
            ("water", "sand"),
            ("water", "molten glass"),
            ("lava", "snow"),
        ] {
            cases.push((sim.table.id(a).ok_or(a)?.0, sim.table.id(b).ok_or(b)?.0));
        }
        writeln!(timing, "metadata\tunits\t{}\t{:?}\t{dt}", live.matter.mass_unit_kg(), live.pore_fluids())?;
        let batches: Vec<Vec<Pair>> =
            if profile { cases.into_iter().map(|pair| vec![pair; NX * NY]).collect() } else { pairs.chunks(NX * NY).map(|batch| batch.to_vec()).collect() };
        let groups = batches.len();
        for (group, batch) in batches.iter().enumerate() {
            if profile {
                writeln!(timing, "{group}\tcase\t{}\t{}", batch[0].0, batch[0].1)?;
            }
            let pours = fill(&mut live, &sim.table, batch, &mode)?;
            let mut out = BufWriter::new(File::create(format!("{output}/{mode}-{group}.bin"))?);
            let mut elapsed = vec![];
            let mut ledger = [0.0f64; 4];
            for t in 1..=ticks {
                let input = t.checked_sub(2).and_then(|i| pours.get(i as usize)).map_or_else(Input::default, |r| Input {
                    material: steam,
                    rows: Some(*r),
                    ..Input::default()
                });
                let now = Instant::now();
                live.tick(dt, input)?;
                live.wait()?;
                elapsed.push(now.elapsed().as_secs_f64() * 1000.0);
                let hz = sim.settings.tick_hz;
                for _ in (t - 1) * render_hz / hz..t * render_hz / hz {
                    live.capture()?;
                }
                if mode == "ledger" {
                    let gpu = &mut live.matter;
                    gpu.collect_heat()?;
                    ledger[0] += gpu.heat_to_air_j();
                    ledger[1] += gpu.heat_mass_j();
                    ledger[2] += gpu.heat_clamp_j().iter().sum::<f64>();
                    ledger[3] += gpu.boiled_kg().iter().sum::<f64>();
                }
                let save = t == 1 || t == 5 || t == 15 || t == ticks || t % 30 == 0 || t + 1 == ticks || t + 2 == ticks;
                capture(&mut live, t, &mut out, save)?;
                if save {
                    if mode == "ledger" {
                        writeln!(timing, "{group}\tledger\t{t}\t{ledger:?}")?;
                    }
                    let a = live.matter.air()?;
                    if a.non_finite > 0 {
                        return Err("non finite air".into());
                    }
                    writeln!(timing, "{group}\tair\t{t}\t{}\t{}\t{:?}", a.heat_j, a.hottest_c, a.kg)?;
                }
            }
            writeln!(timing, "{group}\ttick\t{elapsed:?}")?;
            if profile {
                let gpu = &mut live.matter;
                for (name, ms, count) in gpu.profile()?.into_iter().chain(gpu.profile_heat()?).chain(gpu.profile_sleep()?) {
                    writeln!(timing, "{group}\t{name}\t{ms}\t{count}")?;
                }
            }
            eprintln!("{mode} {}/{groups}, {:.2}ms/tick", group + 1, elapsed.iter().sum::<f64>() / ticks as f64);
        }
        Ok(())
    }
}
