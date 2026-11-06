//! `cargo run --release -p jp-harness --features gpu --example aabench_blast [scenario] [seconds] [out_dir]`: the blast
//! (Named under `aabench` so the shared GPU wait sees it running.)
//! cost (pixel-game-4#89) and its look. The sandbox on high (0.75 cm, the viewer's canvas) on the live GPU path, the
//! game's rules (jp-play) driving launcher grenades into it as the viewer's weapons tool does: fired straight down a
//! short way above the surface, seated, gone off 1.5 s later with their 48 fragments. Each tick: substeps, dispatches,
//! the tick's wall time waited on the GPU, the fastest speed the substep rule saw, the speed distribution of the
//! particle copy (p50, p99, max, how many over the speed at which the substeps rise past the floor), regions awake,
//! and the blasts that went off; to `<out_dir>/<scenario>.csv` (default `target/aabench_blast/`), and a line each half
//! second. `KERNELS=<ticks>` also times one substep kernel by kernel every that many ticks (it runs the substep
//! twice more, so the series is perturbed: use it for the ms a substep, not for the look). `STILLS=<dir>` writes the
//! view before the first blast and at 0.1, 0.3, 0.6 and 2 s after each. `SCALE=k` runs it at world scale k
//! (pixel-game-4#218: the pixel and the play pixel k times the metres, the weapons by jp-play's `at_scale`), `CHARGE_G`
//! sets the charge every fused round carries (g TNT equivalent, as the page's slider), `GUN` fires that row instead of
//! the launcher (a round's strike), `SPEED` times its muzzle speed.
//!
//! Scenarios: `barrage` (eight grenades over soil, a concrete wall and sand under water, 0.4 s apart), `layers` (one
//! in 10 cm of packed soil over rock), `wall` (one seated against a concrete wall's face), `sandwater` (one on a sand
//! bed under water).
use jp_gpu::{Input, Live};
use jp_harness::run::commands_at;
use jp_harness::scenes::SceneId;
use jp_materials::{Family, MaterialId};
use jp_play::{Cell, Flown, Kind, Matter, Play, Props};
use jp_render::Image;
use jp_sim::{Command, PixelRect, Sim};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Instant;

/// The viewer's high quality: the sandbox pixel, m, and the canvas, as `jp budget --pixel 0.0075`.
const PIXEL_M: f32 = 0.0075;
const CANVAS: (u32, u32) = (1225, 672);
/// Particles the solver is built with room for, as `jp budget`.
const EXTRA: u32 = 400_000;
/// The play pixel's walls, in play pixels (scenes.rs WALL).
const WALL_PLAY: i32 = 4;
/// Height over the surface the launcher is fired down from, play pixels.
const FIRE_ABOVE_PLAY: i32 = 12;

/// A scenario: rectangles (material, x0, y0, x1, y1 in play pixels inside the box, "" erases), then shots (tick
/// fired, x in play pixels, y the surface it is fired down at, aim rad from +x).
struct Scenario {
    rects: Vec<(&'static str, i32, i32, i32, i32)>,
    shots: Vec<(u32, i32, i32, f32)>,
}

const DOWN: f32 = -std::f32::consts::FRAC_PI_2;

fn scenario(name: &str) -> Result<Scenario, String> {
    let r = |m, x0, y0, x1, y1| (m, x0, y0, x1, y1);
    Ok(match name {
        "barrage" => Scenario {
            rects: vec![
                r("rock", 0, 0, 180, 20),
                r("packed soil", 0, 20, 180, 50),
                r("concrete", 180, 0, 200, 90),
                r("sand", 200, 0, 400, 30),
                r("water", 200, 30, 400, 80),
            ],
            shots: [(60, 50), (84, 120), (108, 300), (132, 90), (156, 360), (180, 150), (204, 250), (228, 30)]
                .iter()
                .map(|&(t, x)| (t, x, if x < 180 { 50 } else { 30 }, DOWN))
                .collect(),
        },
        "layers" => Scenario { rects: vec![r("rock", 0, 0, 400, 40), r("packed soil", 0, 40, 400, 47)], shots: vec![(30, 200, 47, DOWN)] },
        // The grenade fired level into the wall's left face a little over the floor.
        "wall" => Scenario { rects: vec![r("rock", 0, 0, 400, 20), r("concrete", 220, 20, 250, 120)], shots: vec![(30, 180, 30, 0.0)] },
        "sandwater" => Scenario { rects: vec![r("sand", 0, 0, 400, 40), r("water", 0, 40, 400, 90)], shots: vec![(30, 200, 40, DOWN)] },
        _ => return Err(format!("no scenario {name}: barrage, layers, wall, sandwater")),
    })
}

/// The live solver as the game's matter, as `jp-webgpu`'s strike.rs `World`, with the loose map read every tick.
struct World {
    sim: Sim,
    live: Live,
    w: i32,
    h: i32,
    loose: Vec<u16>,
}

impl World {
    fn ground(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let c = jp_harness::look::ground_colours(&self.sim, x0, y0, x1, y1);
        self.live.set_ground(x0, y0, (x1 - x0).max(0) as usize, (y1 - y0).max(0) as usize, &c);
    }

    /// The particle copy: the loose map, and every particle's speed, m/s.
    fn sense(&mut self) -> Result<Vec<f32>, String> {
        let s = self.sim.settings.pixel_size_m;
        let parts = self.live.read_particles_of()?;
        self.loose.fill(0);
        let mut speeds = Vec::with_capacity(parts.len());
        for (p, m) in parts {
            let (x, y) = ((p[0] / s).floor() as i32, (p[1] / s).floor() as i32);
            if x >= 0 && y >= 0 && x < self.w && y < self.h {
                self.loose[(y * self.w + x) as usize] = m;
            }
            speeds.push(p[2].hypot(p[3]));
        }
        Ok(speeds)
    }
}

impl Matter for World {
    fn table(&self) -> &jp_materials::Table {
        &self.sim.table
    }
    fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }
    fn pixel_m(&self) -> f32 {
        self.sim.settings.pixel_size_m
    }
    fn world_scale(&self) -> f32 {
        self.sim.settings.play_pixel_m / 0.015
    }
    fn gravity_m_s2(&self) -> f32 {
        self.sim.settings.gravity_m_s2
    }
    fn at(&self, x: i32, y: i32) -> Cell {
        let ground = self.sim.world.material_at(x, y);
        if self.sim.table.family(ground) == Some(Family::Solid) {
            return Cell { kind: Kind::Ground, material: ground.0 };
        }
        let m = self.loose.get((y * self.w + x) as usize).copied().unwrap_or(0);
        let kind = match self.sim.table.family(MaterialId(m)) {
            Some(Family::Granular) => Kind::Grains,
            Some(Family::Liquid) => Kind::Liquid,
            _ => Kind::Empty,
        };
        Cell { kind, material: m }
    }
    fn props(&self, material: u16) -> Option<Props> {
        Props::of(&self.sim.table, material)
    }
    fn cell_of(&self, x: i32, y: i32) -> (i32, i32) {
        self.live.cell_px(x, y)
    }
    fn room(&self) -> bool {
        self.live.erase_room()
    }
    fn kick(&mut self, x: i32, y: i32, v: [f32; 2]) -> bool {
        self.live.kick(x, y, x + 1, y + 1, v[0], v[1])
    }
    fn kick_scorched(&mut self, x: i32, y: i32, v: [f32; 2], level: u8) -> bool {
        self.live.kick_scorched(x, y, x + 1, y + 1, v[0], v[1], level)
    }
    fn push(&mut self, x: i32, y: i32, dv: [f32; 2], level: u8) -> bool {
        self.live.impulse(x, y, x + 1, y + 1, dv[0], dv[1], level)
    }
    fn scorch(&mut self, x: i32, y: i32, level: u8) -> bool {
        self.live.scorch(x, y, x + 1, y + 1, level)
    }
    fn vacate(&mut self, x: i32, y: i32) {
        if let Some(m) = self.loose.get_mut((y * self.w + x) as usize) {
            *m = 0;
        }
    }
    fn break_cell(&mut self, (qx, qy): (i32, i32), pixels: &[(i32, i32)]) {
        for &(x, y) in pixels {
            self.sim.edit(&Command::Erase { rect: PixelRect { x0: x, y0: y, x1: x + 1, y1: y + 1 } });
        }
        self.ground(qx, qy, qx + 2, qy + 2);
    }
    fn place(&mut self, x: f32, y: f32, v: [f32; 2], material: u16) -> bool {
        self.live.place_moving(x, y, v[0], v[1], material)
    }
    fn calm_m_s(&self) -> f32 {
        self.live.matter.calm_m_s(1.0 / self.sim.settings.tick_hz as f32)
    }
}

/// What runs once a tick rather than a substep, as `jp budget` counts it: the view, the heat with the air inside
/// it, the sleep. Their ms, their dispatches, and each as (name, ms, dispatches).
type Once = (f64, usize, Vec<(String, f64, usize)>);
fn once_a_tick(live: &Live) -> Result<Once, String> {
    let view = live.profile_view()?;
    let heat = live.matter.profile_heat()?;
    let sleep = live.matter.profile_sleep()?;
    let mut out: Vec<(String, f64, usize)> = view.first().cloned().into_iter().collect();
    out.extend(heat.iter().take_while(|e| e.0 == "heat" || e.0 == "air").cloned());
    out.extend(sleep.first().cloned());
    Ok((out.iter().map(|e| e.1).sum(), out.iter().map(|e| e.2).sum(), out))
}

/// The q quantile of sorted `v`.
fn quantile(v: &[f32], q: f32) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    v[((v.len() - 1) as f32 * q).round() as usize]
}

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let name = a.first().map_or("barrage", String::as_str);
    let seconds: f32 = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(8.0);
    let out = PathBuf::from(a.get(2).map_or("target/aabench_blast", String::as_str));
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let kernels_every: u32 = std::env::var("KERNELS").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let stills = std::env::var("STILLS").ok().map(PathBuf::from);
    let sc = scenario(name)?;

    let env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f32>().ok());
    let k = env("SCALE").unwrap_or(1.0);
    let pixel_m = PIXEL_M * k;
    let (mut sim, scene) = jp_scene::start::new_sim_scaled(SceneId::Sandbox, pixel_m, 0.015 * k)?;
    let d = jp_harness::scenes::sandbox_density_at(pixel_m, 0.015 * k);
    sim.advance_with(&commands_at(&scene, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let look = jp_harness::look::gpu_look(&sim, scene.view);
    let mut live = Live::headless(CANVAS.0, CANVAS.1, &sim.world, &sim.table, &sim.settings, EXTRA)?;
    live.show(&look);
    live.set_lighting(true);
    let (w, h) = (scene.view.w as i32, scene.view.h as i32);
    let mut world = World { sim, live, w, h, loose: vec![0; (w * h) as usize] };
    let wall = WALL_PLAY * d;
    for &(m, x0, y0, x1, y1) in &sc.rects {
        let (x0, y0, x1, y1) = (wall + x0 * d, wall + y0 * d, wall + x1 * d, wall + y1 * d);
        let id = world.sim.table.id(m).ok_or(format!("no {m}"))?;
        match world.sim.table.family(id) {
            Some(Family::Solid) => {
                world.sim.edit(&Command::Fill { material: id, rect: PixelRect { x0, y0, x1, y1 } });
                world.ground(x0, y0, x1, y1);
            }
            _ => world.live.place(x0, y0, x1, y1, id.0),
        }
    }
    let mut play = Play::new(1)?;
    if k != 1.0 {
        play.at_scale(k)?;
    }
    let gun = std::env::var("GUN").unwrap_or_else(|_| "launcher".into());
    let launcher = play.guns.iter().position(|g| g.name == gun).ok_or(format!("no {gun} in guns.toml"))?;
    if let Some(x) = env("SPEED") {
        play.guns[launcher].speed_m_s *= x;
    }
    play.charge_g = env("CHARGE_G");
    let g = &play.guns[launcher];
    println!("{} ({}): {} kg at {} m/s, charge {} g, scale x{k}", g.name, g.label, g.mass_kg, g.speed_m_s, play.charge_g.unwrap_or(g.charge_g));
    let hz = world.sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    // The substep rule's floor, and the speed past which a particle raises the substeps above it.
    let ms = &world.sim.settings.matter;
    let floor = ((dt / ms.max_substep_s).ceil() as u32).max(1);
    let h_m = 2.0 * pixel_m;
    let v_floor = floor as f32 * ms.cfl * h_m / dt;
    world.live.matter.profile()?;
    let dps = world.live.matter.dispatches_per_substep();
    let per_tick = once_a_tick(&world.live)?.1;
    let mut csv = String::from("tick,s,particles,substeps,dispatches,wall_ms,vmax,p50,p99,max,over_floor,asleep_regions,blasts,substep_ms,tick_gpu_ms\n");
    let mut blast_ticks: Vec<u32> = Vec::new();
    let mut last_substep_ms = f64::NAN;
    let mut last_tick_ms = f64::NAN;
    let mut phases = String::from("tick,phase,ms,dispatches\n");
    let mut half = (0u32, 0f64, 0u32, 0f32);
    // Per tick for the summary: substeps, dispatches, wall ms, the 99th percentile speed, how many over the floor.
    let mut rows: Vec<(u32, usize, f64, f32, usize)> = Vec::new();
    println!("{name}: {w} x {h} px at {pixel_m} m, floor {floor} substeps (over {v_floor:.1} m/s rises), {dps} dispatches a substep, {per_tick} a tick");
    println!("   s  particles  sub/tick  disp/tick  wall ms  vmax  blasts");
    let ticks = (seconds * hz as f32) as u32;
    for t in 0..ticks {
        let mut speeds = world.sense()?;
        for &(at, x, y, aim) in &sc.shots {
            if at == t {
                let (fx, fy) = if aim == 0.0 { (wall + x * d, wall + (y + 2) * d) } else { (wall + x * d, wall + (y + FIRE_ABOVE_PLAY) * d) };
                play.fire(launcher, fx as f32, fy as f32, aim);
            }
        }
        let mut blasts = 0;
        for f in play.fly(&mut world, dt) {
            let s = world.sim.settings.pixel_size_m;
            match f {
                Flown::Blast { blast: b, .. } => {
                    blasts += 1;
                    blast_ticks.push(t);
                    if b.puff[2] > 0.0 {
                        world.live.puff(b.puff[0] * s, b.puff[1] * s, b.puff[2], b.puff[3], b.puff[4]);
                    }
                    println!("  blast at tick {t}: cells {} loose {} throw {:.1} m/s reach {:.3} m", b.cells, b.loose, b.throw_m_s, b.reach_m);
                }
                Flown::Round { strike, .. } | Flown::Muzzle { strike, .. } => {
                    for e in strike.events.as_chunks::<6>().0.iter().filter(|e| e[0] == jp_play::impact::PUFF) {
                        world.live.puff(e[1] * s, e[2] * s, e[3] * s, e[4], e[5]);
                    }
                }
                Flown::Exhaust { puffs } => {
                    for p in puffs {
                        world.live.puff(p[0] * s, p[1] * s, p[2], p[3], p[4]);
                    }
                }
            }
        }
        let c = Instant::now();
        world.live.tick(dt, Input::default())?;
        world.live.wait()?;
        let wall_ms = c.elapsed().as_secs_f64() * 1e3;
        play.place(&mut world);
        let sub = world.live.substeps;
        let awake = world.live.matter.sleep_reading().map(|r| r.regions).unwrap_or(0);
        if kernels_every > 0 && t % kernels_every == 0 {
            let p = world.live.matter.profile()?;
            let names = world.live.matter.phase_names();
            let (once_ms, _, once) = once_a_tick(&world.live)?;
            last_substep_ms = names.iter().map(|n| p.iter().find(|e| e.0 == *n).map_or(0.0, |e| e.1)).sum();
            last_tick_ms = f64::from(world.live.substeps) * last_substep_ms + once_ms;
            for n in &names {
                if let Some(e) = p.iter().find(|e| e.0 == *n) {
                    let _ = writeln!(phases, "{t},{n},{:.4},{}", e.1, e.2);
                }
            }
            for (n, ms, k) in once {
                let _ = writeln!(phases, "{t},{n}(tick),{ms:.4},{k}");
            }
            for e in p.iter().skip(names.len()).take(8) {
                let _ = writeln!(phases, "{t},kernel {},{:.4},{}", e.0, e.1, e.2);
            }
        }
        speeds.sort_by(f32::total_cmp);
        let over = speeds.len() - speeds.partition_point(|&v| v <= v_floor);
        let disp = sub as usize * dps + per_tick;
        let _ = writeln!(
            csv,
            "{t},{:.4},{},{sub},{disp},{wall_ms:.3},{:.2},{:.3},{:.3},{:.3},{over},{awake},{blasts},{last_substep_ms:.3},{last_tick_ms:.3}",
            t as f32 * dt,
            world.live.particles(),
            world.live.vmax,
            quantile(&speeds, 0.5),
            quantile(&speeds, 0.99),
            speeds.last().copied().unwrap_or(0.0),
        );
        rows.push((sub, disp, wall_ms, quantile(&speeds, 0.99), over));
        half = (half.0 + sub, half.1 + wall_ms, half.2 + blasts, half.3.max(world.live.vmax));
        if (t + 1) % (hz / 2) == 0 {
            let k = (hz / 2) as f64;
            println!(
                "{:>4.1}  {:>9}  {:>8.2}  {:>9.0}  {:>7.2}  {:>4.1}  {}",
                (t + 1) as f32 * dt,
                world.live.particles(),
                f64::from(half.0) / k,
                f64::from(half.0) / k * dps as f64 + per_tick as f64,
                half.1 / k,
                half.3,
                half.2
            );
            half = (0, 0.0, 0, 0.0);
        }
        if let Some(dir) = &stills {
            let first = sc.shots.first().map_or(0, |s| s.0);
            let after = [6u32, 18, 36, 120];
            let tag = if t == first {
                Some("before".to_string())
            } else {
                // A round that carries no charge has no blast: its stills follow the shot instead.
                let (mark, ticks) = if blast_ticks.is_empty() { ("s", sc.shots.iter().map(|s| s.0).collect()) } else { ("b", blast_ticks.clone()) };
                ticks.iter().enumerate().find_map(|(i, &b)| after.iter().find(|&&k| t == b + k).map(|k| format!("{mark}{i}-{:03}ms", k * 1000 / hz)))
            };
            if let Some(tag) = tag {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                let (cw, ch, rgba) = world.live.capture()?;
                let mut img = Image::new(cw as usize, ch as usize);
                img.rgba = rgba;
                jp_harness::media::png(&dir.join(format!("{name}-{tag}.png")), &img, 1)?;
            }
        }
    }
    // At rest: the ticks before the first shot, past the first half second's settling. During: the second after each
    // blast.
    let first = sc.shots.first().map_or(ticks, |s| s.0) as usize;
    let rest: Vec<usize> = (hz as usize / 2..first.min(rows.len())).collect();
    let during: Vec<usize> = (0..rows.len()).filter(|&t| blast_ticks.iter().any(|&b| t >= b as usize && t < (b + hz) as usize)).collect();
    println!("| {name} | ticks | substeps mean / max | dispatches mean / max | wall ms mean / max | p99 m/s max | over floor max |");
    for (label, set) in [("at rest", &rest), ("during blasts", &during)] {
        if set.is_empty() {
            continue;
        }
        let n = set.len() as f64;
        let mean = |f: &dyn Fn(usize) -> f64| set.iter().map(|&t| f(t)).sum::<f64>() / n;
        let most = |f: &dyn Fn(usize) -> f64| set.iter().map(|&t| f(t)).fold(0.0, f64::max);
        println!(
            "| {label} | {} | {:.2} / {:.0} | {:.0} / {:.0} | {:.2} / {:.2} | {:.1} | {:.0} |",
            set.len(),
            mean(&|t| f64::from(rows[t].0)),
            most(&|t| f64::from(rows[t].0)),
            mean(&|t| rows[t].1 as f64),
            most(&|t| rows[t].1 as f64),
            mean(&|t| rows[t].2),
            most(&|t| rows[t].2),
            most(&|t| f64::from(rows[t].3)),
            most(&|t| rows[t].4 as f64),
        );
    }
    let path = out.join(format!("{name}.csv"));
    std::fs::write(&path, csv).map_err(|e| format!("{}: {e}", path.display()))?;
    if kernels_every > 0 {
        let pp = out.join(format!("{name}-phases.csv"));
        std::fs::write(&pp, phases).map_err(|e| format!("{}: {e}", pp.display()))?;
    }
    println!("series to {}", path.display());
    Ok(())
}
