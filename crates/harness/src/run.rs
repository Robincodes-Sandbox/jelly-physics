//! Runs a scene headless: commands in, a series and a hash every tick, frames for the contact sheet and the film,
//! then the bands.

use crate::bands::{Band, Kind, judge};
use crate::measures as m;
use crate::scenes::{DAM, POUR, STRATA, STRATA_LIQUIDS, SceneId, WALL};
use jp_render::{Image, render};
use jp_sim::Sim;

pub struct RunConfig {
    pub scene: SceneId,
    pub pixel_size_m: f32,
    /// Keep a film frame every this many ticks; 0 keeps none.
    pub film_every: u64,
    /// Stop early at this simulated time; bands are then judged on a partial run.
    pub until_s: Option<f64>,
    /// Run the matter step on the GPU solver (ADR 0011), reading particles back every tick.
    pub gpu: bool,
}

#[derive(Default)]
pub struct Series {
    pub names: Vec<&'static str>,
    pub rows: Vec<Vec<f64>>,
}

impl Series {
    pub fn col(&self, name: &str) -> Vec<f64> {
        let Some(i) = self.names.iter().position(|n| *n == name) else { return vec![] };
        self.rows.iter().map(|r| r[i]).collect()
    }
}

pub struct RunResult {
    pub scene: SceneId,
    pub pixel_size_m: f32,
    pub series: Series,
    pub hashes: Vec<u64>,
    pub sheet: Vec<(f64, Image)>,
    pub film: Vec<Image>,
    pub bands: Vec<Band>,
    pub wall_ms_per_tick: f64,
    pub max_substeps: u32,
    pub max_pcg_iterations: u32,
    pub substep_guard_hits: u32,
    pub particles_end: u32,
}

/// Contact sheet times: the first second every 0.2 s, then every second.
pub fn sheet_ticks(duration_s: f64, hz: u32) -> Vec<u64> {
    let mut t: Vec<f64> = (0..5).map(|i| i as f64 * 0.2).collect();
    let mut s = 1.0;
    while s <= duration_s + 1e-9 {
        t.push(s);
        s += 1.0;
    }
    t.iter().map(|x| (x * f64::from(hz)).round() as u64).collect()
}

pub use jp_scene::start::{commands_at, load_state, new_sim};

pub fn run(cfg: &RunConfig) -> Result<RunResult, String> {
    let (mut sim, sc) = new_sim(cfg.scene, cfg.pixel_size_m)?;
    let hz = sim.settings.tick_hz;
    let ticks = sim.step().ticks(cfg.until_s.map_or(sc.duration_s, |u| u.min(sc.duration_s)));
    let sheet_at = sheet_ticks(sc.duration_s, hz);
    let mut out = RunResult {
        scene: cfg.scene,
        pixel_size_m: cfg.pixel_size_m,
        series: Series::default(),
        hashes: vec![],
        sheet: vec![],
        film: vec![],
        bands: vec![],
        wall_ms_per_tick: 0.0,
        max_substeps: 0,
        max_pcg_iterations: 0,
        substep_guard_hits: 0,
        particles_end: 0,
    };
    let mut sim_s = 0.0f64;
    #[cfg(feature = "gpu")]
    let mut gpu: Option<jp_gpu::GpuMatter> = None;
    for tick in 0..=ticks {
        if tick > 0 {
            let cmds = commands_at(&sc, tick - 1);
            let t0 = std::time::Instant::now();
            #[cfg(feature = "gpu")]
            let st = if cfg.gpu { sim.advance_with(&cmds, |w, t, s, dt| gpu_step(&mut gpu, w, t, s, dt, true))? } else { sim.advance(&cmds) };
            #[cfg(not(feature = "gpu"))]
            let st = if cfg.gpu { return Err("built without the gpu feature".into()) } else { sim.advance(&cmds) };
            sim_s += t0.elapsed().as_secs_f64();
            out.max_substeps = out.max_substeps.max(st.matter.substeps);
            out.max_pcg_iterations = out.max_pcg_iterations.max(st.matter.pcg_iterations_max);
            out.substep_guard_hits += u32::from(st.matter.hit_substep_guard);
        }
        out.hashes.push(sim.hash());
        let snap = sim.snapshot();
        let (names, row) = sample(cfg.scene, &loose(&sim, &snap), &sim);
        out.series.names = names;
        out.series.rows.push(row);
        let want_sheet = sheet_at.contains(&tick);
        let want_film = cfg.film_every > 0 && tick % cfg.film_every == 0;
        if want_sheet || want_film {
            let img = render(&snap, &sim.table, sc.view);
            if want_sheet {
                out.sheet.push((snap.seconds, img.clone()));
            }
            if want_film {
                out.film.push(img);
            }
        }
    }
    out.wall_ms_per_tick = 1000.0 * sim_s / ticks.max(1) as f64;
    out.particles_end = sim.world.particles.len() as u32;
    out.bands = judge_run(cfg.scene, &out, &sim);
    Ok(out)
}

#[cfg(feature = "gpu")]
/// The GPU matter step, built on first use from the world as the tick's commands left it. Particles are read back
/// every tick when `read_back`, so the CPU side can sample and judge them: a spike cost, not the GPU path's shape.
pub fn gpu_step(
    gpu: &mut Option<jp_gpu::GpuMatter>,
    world: &mut jp_world::World,
    table: &jp_materials::Table,
    settings: &jp_materials::Settings,
    dt: f32,
    read_back: bool,
) -> Result<jp_matter::StepStats, String> {
    let n = world.particles.len() as u32;
    if gpu.as_ref().is_some_and(|g| g.capacity() < n) {
        *gpu = None;
    }
    let g = match gpu {
        Some(g) => {
            if g.particles() != n {
                g.upload(world)?;
            }
            g
        }
        None => gpu.insert(jp_gpu::GpuMatter::with_room(world, table, settings, (2 * n).max(4096))?),
    };
    let st = g.step(dt)?;
    let mut air = jp_matter::AirStats::default();
    let mut salt = jp_matter::SaltStats::default();
    if read_back {
        g.read_particles(&mut world.particles)?;
        if let Some(r) = g.salt()? {
            let jp_gpu::SaltReading { grains_kg, dissolved_kg, units, max_kg_kg, densest_kg_m3, salt_y_m, tick_kg } = r;
            salt = jp_matter::SaltStats { grains_kg, dissolved_kg, units, max_kg_kg, densest_kg_m3, salt_y_m, tick_kg };
        }
        g.drop_gone(world)?;
        if g.air_on() {
            let r = g.air()?;
            air = jp_matter::AirStats {
                heat_j: r.heat_j,
                hottest_c: r.hottest_c,
                fastest_m_s: r.fastest_m_s,
                non_finite: r.non_finite as u32,
                kg: r.kg,
                out_j: r.out_j,
                out_kg: r.out_kg,
                burned_kg: r.burning_kg_s * f64::from(dt),
                boiled_kg: g.boiled_kg(),
                column_sources: g.column_sources(),
                clamped_j: r.clamped_j,
                tool_j: r.tool_j,
                radiated_j: r.radiated_j,
                gas_px: g.gas_px(),
            };
        }
    }
    Ok(jp_matter::StepStats {
        substeps: st.substeps,
        max_speed_m_s: st.max_speed_m_s,
        grid_cells: g.cells.0 * g.cells.1,
        heat_to_air_j: g.heat_to_air_j(),
        heat_clamp_j: g.heat_clamp_j(),
        heat_mass_j: g.heat_mass_j(),
        air,
        salt,
        ..Default::default()
    })
}

/// The snapshot with settled pixels added as points at rest (ADR 0019), so every band reads the same matter asleep or
/// awake. For measuring only; drawing takes the snapshot as it is.
pub fn loose(sim: &Sim, snap: &jp_sim::Snapshot) -> jp_sim::Snapshot {
    let pts = crate::case::measure::Points::of(sim);
    let n = pts.x.len();
    jp_sim::Snapshot { px: pts.x, py: pts.y, vx_m_s: pts.vx, vy_m_s: pts.vy, material: pts.material, seed: vec![0; n], moisture: vec![0.0; n], ..snap.clone() }
}

fn loose_mass_kg(sim: &Sim) -> f64 {
    crate::case::measure::Points::of(sim).mass_kg.iter().map(|&m| f64::from(m)).sum()
}

fn speeds(snap: &jp_sim::Snapshot) -> Vec<f32> {
    (0..snap.px.len()).map(|k| (snap.vx_m_s[k] * snap.vx_m_s[k] + snap.vy_m_s[k] * snap.vy_m_s[k]).sqrt()).collect()
}

fn sample(scene: SceneId, snap: &jp_sim::Snapshot, sim: &Sim) -> (Vec<&'static str>, Vec<f64>) {
    let mass = loose_mass_kg(sim);
    let n = snap.px.len() as f64;
    let sp = speeds(snap);
    let mean_speed = if sp.is_empty() { 0.0 } else { sp.iter().map(|&v| f64::from(v)).sum::<f64>() / n };
    let st = &sim.last.matter;
    let common = [snap.seconds, mass, n, mean_speed, f64::from(st.substeps), f64::from(st.pcg_iterations_max), f64::from(st.grid_cells)];
    let mut names = vec!["t_s", "mass_kg", "particles", "mean_speed_m_s", "substeps", "pcg_iterations", "grid_cells"];
    let mut row: Vec<f64> = common.to_vec();
    match scene {
        SceneId::DamBreak => {
            let gate = (WALL + DAM.column_w) as f32;
            let h = DAM.column_h as f32;
            let front = m::front(&snap.px, &snap.py, WALL as f32 + 0.25 * h, 2);
            let profile = m::heap_profile(&snap.px, &vec![0.0; snap.px.len()], WALL, WALL + DAM.tank_w, 1.0);
            let sp = m::holes(&snap.px, &snap.py, 2.0);
            names.extend(["front_from_gate_px", "gate_depth_px", "back_depth_px", "roughness_px", "holes", "area_per_particle"]);
            row.extend([
                f64::from((front - gate).max(0.0)),
                f64::from(m::column_depth(&snap.px, gate - 1.0, gate + 1.0)),
                f64::from(m::column_depth(&snap.px, WALL as f32, WALL as f32 + 2.0)),
                f64::from(m::roughness(&profile)),
                f64::from(sp.holes),
                f64::from(sp.area_per_particle),
            ]);
        }
        SceneId::SandPour => {
            let g = POUR;
            let (x0, x1) = (g.spout_x as f32, (g.spout_x + g.spout_w) as f32);
            let gap = m::stream_gap(&snap.px, &snap.py, x0, x1, g.spout_y as f32 - 30.0, g.spout_y as f32 - 10.0);
            let profile = m::heap_profile(&snap.px, &sp, WALL, g.floor_w - WALL, 1.0);
            let peak = profile.iter().fold(0.0f32, |a, &h| a.max(h));
            let vmax = sp.iter().fold(0.0f32, |a, &b| a.max(b));
            names.extend(["stream_gap_px", "heap_peak_px", "heap_aspect", "max_speed_m_s"]);
            row.extend([f64::from(gap), f64::from(peak), f64::from(m::aspect(&profile)), f64::from(vmax)]);
        }
        SceneId::Strata => {
            let layers = strata_layers(snap, sim);
            // In the order of STRATA_LIQUIDS.
            names.extend(["y_oil_px", "y_lava_px", "y_water_px", "y_crude_px", "y_brine_px", "layer_inversions"]);
            row.extend(layers.iter().map(|l| f64::from(l.1)));
            row.push(f64::from(m::layer_inversions(&layers)));
        }
        SceneId::Sandbox | SceneId::Topple => {}
    }
    (names, row)
}

/// (density, mean height) of each strata liquid.
fn strata_layers(snap: &jp_sim::Snapshot, sim: &Sim) -> Vec<(f32, f32)> {
    let ids: Vec<u16> = STRATA_LIQUIDS.iter().map(|n| sim.table.id(n).map_or(0, |m| m.0)).collect();
    let ys = m::mean_heights(&snap.py, &snap.material, &ids);
    ids.iter().zip(ys).map(|(&id, y)| (sim.table.get(jp_materials::MaterialId(id)).map_or(0.0, |m| m.density_kg_m3), y)).collect()
}

/// Index of the first sample at or after t.
fn at(t: &[f64], when: f64) -> usize {
    t.iter().position(|&x| x >= when - 1e-9).unwrap_or(t.len().saturating_sub(1))
}

fn judge_run(scene: SceneId, r: &RunResult, sim: &Sim) -> Vec<Band> {
    let s = f64::from(r.pixel_size_m);
    let g = f64::from(sim.settings.gravity_m_s2);
    let t = r.series.col("t_s");
    let mass = r.series.col("mass_kg");
    let mut bands = vec![];
    match scene {
        SceneId::DamBreak => {
            let h_px = f64::from(DAM.column_h);
            let h_m = h_px * s;
            let tstar = (h_m / g).sqrt();
            let m0 = mass[1.min(mass.len() - 1)];
            bands.push(judge(
                "mass, after the fill to end",
                Kind::Conservation,
                mass[mass.len() - 1],
                m0,
                m0,
                "kg",
                "exact: no particle is created or deleted",
                "exact",
            ));
            // Front speed between t* = 1.0 and 1.8, in units of sqrt(gH).
            let front = r.series.col("front_from_gate_px");
            let (a, b) = (at(&t, 1.0 * tstar), at(&t, 1.8 * tstar));
            let speed = (front[b] - front[a]) * s / (t[b] - t[a]) / (g * h_m).sqrt();
            bands.push(judge(
                "front speed, t* 1.0 to 1.8",
                Kind::Law,
                speed,
                1.4,
                2.05,
                "sqrt(gH)",
                "Ritter 1892: 2 sqrt(gH) frictionless; lower bound from memory of Martin and Moyce 1952, unchecked",
                "front",
            ));
            let gd = r.series.col("gate_depth_px");
            let (a, b) = (at(&t, 0.6 * tstar), at(&t, 1.6 * tstar));
            let mean = gd[a..=b].iter().sum::<f64>() / (b - a + 1) as f64 / h_px;
            bands.push(judge(
                "depth at the gate, t* 0.6 to 1.6",
                Kind::Law,
                mean,
                0.38,
                0.50,
                "H",
                "Ritter: 4H/9 = 0.444; band width from memory, unchecked",
                "column_depth",
            ));
            let back = r.series.col("back_depth_px");
            let i = at(&t, 1.566 * tstar);
            bands.push(judge(
                "height at the back wall, t* 1.57 (1 s for a 4 m column)",
                Kind::Realism,
                back[i] / h_px,
                0.0,
                0.70,
                "H",
                "brief 2.2: a released column collapses in about a second; v3 stood at 0.8",
                "column_depth",
            ));
            let rough = r.series.col("roughness_px");
            bands.push(judge(
                "surface roughness at the end",
                Kind::Realism,
                rough[rough.len() - 1] / h_px,
                0.0,
                0.05,
                "H",
                "brief 9.2: flat by 5 s for a 4 m column (t* 7.8); judged at the run's end",
                "roughness",
            ));
            // Until the front reaches the far wall: after that, spray between droplets reads as enclosed holes.
            let reach = front.iter().fold(0.0f64, |a, &v| a.max(v));
            let impact = front.iter().position(|&v| v >= reach).unwrap_or(front.len() - 1).max(1);
            let worst = |name: &str| r.series.col(name)[1..=impact].iter().fold(0.0f64, |a, &v| a.max(v));
            bands.push(judge(
                "body area per particle, worst until the far wall",
                Kind::Conservation,
                worst("area_per_particle"),
                0.95,
                1.05,
                "px",
                "incompressible: the body keeps its starting area of one pixel a particle",
                "holes",
            ));
            bands.push(judge(
                "empty cells inside the body, worst until the far wall",
                Kind::Realism,
                worst("holes"),
                0.0,
                0.005,
                "",
                "a hole inside water is a void the solver opened; the renderer draws each as a streak",
                "holes",
            ));
        }
        SceneId::SandPour => {
            let p = POUR;
            let pour_end = at(&t, f64::from(p.pour_s) + 0.1);
            let n = r.series.col("particles");
            bands.push(judge("particles, pour end to run end", Kind::Conservation, n[n.len() - 1], n[pour_end], n[pour_end], "", "exact", "exact"));
            let m_p = 1600.0 * s * s * s;
            let mass_err = (mass[mass.len() - 1] - n[n.len() - 1] * m_p).abs() / mass[mass.len() - 1].max(1e-12);
            bands.push(judge("mass against particle count", Kind::Conservation, mass_err, 0.0, 1e-6, "relative", "every particle keeps its mass", "exact"));
            let snap = loose(sim, &sim.snapshot());
            let sp = speeds(&snap);
            let counts = m::heap_profile(&snap.px, &sp, WALL, p.floor_w - WALL, 0.1);
            let profile = m::surface_profile(&snap.px, &snap.py, &sp, WALL, p.floor_w - WALL, WALL as f32, 0.1);
            let phi = 33.0;
            let (l, rr) = m::flank_angles(&profile).unwrap_or((f32::NAN, f32::NAN));
            bands.push(judge(
                "repose angle, mean of flanks",
                Kind::Law,
                f64::from(0.5 * (l + rr)),
                phi - 3.0,
                phi + 3.0,
                "deg",
                "angle of repose close to phi = 33 deg (dry sand 30 to 35, from memory); held 60 s in the granular spike",
                "flank_angle",
            ));
            let tan_phi = phi.to_radians().tan();
            bands.push(judge(
                "heap aspect (spire check)",
                Kind::Realism,
                f64::from(m::aspect(&profile)),
                0.0,
                1.2 * tan_phi,
                "",
                "brief 9.1.6: height over half-width no more than the friction angle allows, 20 percent margin",
                "aspect",
            ));
            bands.push(judge(
                "heap packing, particles per pixel under the surface",
                Kind::Realism,
                f64::from(m::packing(&counts, &profile)),
                0.9,
                1.05,
                "",
                "a pour starts at one particle per pixel; a heap at rest holds that within 10 percent, not a loose froth",
                "packing",
            ));
            let ms = r.series.col("mean_speed_m_s");
            let last_s = at(&t, t[t.len() - 1] - 1.0);
            let creep = ms[last_s..].iter().fold(0.0f64, |a, &b| a.max(b));
            bands.push(judge("mean grain speed, last second", Kind::Realism, creep, 0.0, 0.02, "m/s", "a heap at rest does not creep", "mean_speed"));
            let gap = r.series.col("stream_gap_px");
            let (a, b) = (at(&t, 1.0), at(&t, f64::from(p.pour_s) - 0.2));
            let worst_gap = gap[a..=b].iter().fold(0.0f64, |x, &y| x.max(y));
            bands.push(judge(
                "largest gap in the falling stream",
                Kind::Realism,
                worst_gap,
                0.0,
                2.0,
                "px",
                "brief 2.1: a pour is a continuous stream, not a spray of dots",
                "stream_gap",
            ));
        }
        SceneId::Strata => {
            let drop = at(&t, f64::from(STRATA.drop_s) + 0.1);
            let n = r.series.col("particles");
            bands.push(judge("particles, grain drop to run end", Kind::Conservation, n[n.len() - 1], n[drop], n[drop], "", "exact", "exact"));
            let inv = r.series.col("layer_inversions");
            let before = at(&t, f64::from(STRATA.drop_s) - 0.1);
            bands.push(judge(
                "liquid layers out of density order, before the drop",
                Kind::Law,
                inv[before],
                0.0,
                0.0,
                "pairs",
                "hydrostatics: a denser liquid lies under a lighter one (oil 830, crude 900, water 1000, brine 1100, lava 2700)",
                "layer_order",
            ));
            bands.push(judge(
                "liquid layers out of density order, at the end",
                Kind::Law,
                inv[inv.len() - 1],
                0.0,
                0.0,
                "pairs",
                "grains falling through do not unsort the liquids once they settle",
                "layer_order",
            ));
            let ms = r.series.col("mean_speed_m_s");
            let mean = |a: usize, b: usize| ms[a..b].iter().sum::<f64>() / (b - a).max(1) as f64;
            let after = mean(drop, at(&t, f64::from(STRATA.drop_s) + 1.1));
            let last = mean(at(&t, t[t.len() - 1] - 1.0), ms.len());
            bands.push(judge(
                "mean speed, last second over the second after the drop",
                Kind::Realism,
                last / after,
                0.0,
                0.5,
                "ratio",
                "nothing feeds the motion: the splash decays (a 30 m tank sloshes for longer than the run)",
                "mean_speed",
            ));
        }
        SceneId::Sandbox | SceneId::Topple => {}
    }
    bands
}
