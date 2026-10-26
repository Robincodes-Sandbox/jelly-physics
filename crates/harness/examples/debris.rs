//! `cargo run --release -p jp-harness --features gpu --example debris [seconds] [out_dir]`: pixel-game-4#10, debris
//! that never settles. The blast demo's level (packed ground, the plaster and concrete bunker) at 1.5 cm on the live
//! GPU path, its breaks as `strike` makes them (ADR 0064): ground erased a grid cell at a time, its debris placed moving
//! with ejecta up to 6 m/s. A rifle burst into the bunker's face at 1 s, another into the ground at 3.2 s, a grenade by
//! the bunker at 4.5 s; `PLAN=settle`, the game harness's `settle` instead. Each quarter second per material: mean and
//! max speed, kinetic energy, the fastest few, to `<out_dir>` (default `target/debris/`) as `series.csv` and
//! `fastest.csv`; each second a line. `TRACE=<s>-<s>`: every tick in that window, the fastest particle, any that sped up
//! by 5 m/s, the pressure solve's breakdowns and potential, and the pockets of matter no air reaches (ADR 0060's
//! revision). `REHIT=<s>` (with `PLAN=settle`): a rifle burst into the settled rubble then. `BX=<px>` moves the bunker; `ANCHOR=<share>` sets `gpu.pressure_anchor`. The check, non-zero when it
//! fails: no particle past twice the ejecta's cap (the crater's sealed pocket threw grains at 36 m/s and water at 82),
//! none lost, and the debris asleep `SETTLE_BY` s after the last break (default 3).
use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::SceneId;
use jp_materials::{Family, MaterialId};
use jp_sim::{Command, PixelRect, Sim};
use std::collections::HashMap;
use std::fmt::Write as _;

const EJECT_MAX_M_S: f32 = 6.0;
const EJECT_SHARE: f32 = 0.15;
/// A round: the tick it lands, where from, aimed at, its mass in kg.
type Shot = (u32, (f32, f32), (f32, f32), f32);

struct World {
    sim: Sim,
    live: Live,
    draws: u64,
    damage: HashMap<(i32, i32), f32>,
}

/// public/demo/level.js: rectangles of material bottom up ("" erases), the spawn, the ground's top, the bunker.
struct Level {
    rects: Vec<(&'static str, i32, i32, i32, i32)>,
    spawn: (i32, i32),
    top: Box<dyn Fn(i32) -> i32>,
    bunker: (i32, i32, i32, i32),
}

fn level(wd: i32, ht: i32) -> Level {
    const STRIP: i32 = 3;
    let (w, h) = (wd as f64, ht as f64);
    let pool = ((w * 0.56).round(), (w * 0.72).round());
    let top = move |x: i32| -> i32 {
        let x = x as f64;
        let mut t = h * 0.3 + (x * 0.021).sin() * h * 0.04 + (x * 0.057 + 1.3).sin() * h * 0.018;
        if x > pool.0 && x < pool.1 {
            t -= h * 0.11 * (std::f64::consts::PI * (x - pool.0) / (pool.1 - pool.0)).sin();
        }
        t.round() as i32
    };
    let mut r: Vec<(&'static str, i32, i32, i32, i32)> = Vec::new();
    let mut put = |m: &'static str, x0: i32, y0: i32, x1: i32, y1: i32| {
        if x1 > x0 && y1 > y0 {
            r.push((m, x0, y0, x1, y1));
        }
    };
    let rd = |v: f64| v.round() as i32;
    let mut x = 0;
    while x < wd {
        let t = top(x + STRIP / 2);
        let x1 = wd.min(x + STRIP);
        let lens = rd(h * 0.07 + (x as f64 * 0.033).sin() * h * 0.03);
        put("rock", x, 0, x1, rd(h * 0.06));
        put("packed gravel", x, rd(h * 0.06), x1, t - 22);
        put("packed sand", x, t - 22, x1, t - 22 + (lens - 8).max(0));
        put("packed soil", x, (t - 22 + lens - 8).max(t - 22), x1, t - 3);
        let pooled = (x as f64) > pool.0 - 4.0 && (x as f64) < pool.1 + 4.0;
        put(if pooled { "packed sand" } else { "sod" }, x, t - 3, x1, t);
        x += STRIP;
    }
    let bxs: i32 = std::env::var("BX").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let (bx, bw, bh) = (rd(w * 0.14) + bxs, 58, 34);
    let by = top(bx + bw / 2) - 2;
    put("plaster", bx, by, bx + bw, by + bh);
    put("concrete", bx + 2, by, bx + bw - 2, by + bh - 2);
    put("steel", bx + 9, by, bx + bw - 9, by + bh - 9);
    put("", bx + 12, by, bx + bw - 12, by + bh - 12);
    put("concrete", bx + 12, by, bx + bw - 12, by + 3);
    let (px, py) = (rd(w * 0.38), rd(h * 0.62));
    put("plaster", px, py, px + 70, py + 9);
    put("concrete", px + 1, py + 1, px + 69, py + 8);
    put("steel", px + 4, py + 3, px + 66, py + 6);
    put("plaster", rd(w * 0.78), rd(h * 0.55), rd(w * 0.78) + 44, rd(h * 0.55) + 6);
    let wx = rd(w * 0.86);
    put("brick", wx, top(wx) - 2, wx + 10, top(wx) + 40);
    put("wood", wx - 24, top(wx - 24) - 2, wx - 20, top(wx - 24) + 30);
    let (p0, p1) = (pool.0 as i32, pool.1 as i32);
    let rim = top(p0).min(top(p1)) - 2;
    let mut x = p0;
    while x < p1 {
        put("water", x, top(x + STRIP / 2), p1.min(x + STRIP), rim);
        x += STRIP;
    }
    let sx = rd(w * 0.48);
    put("sand", sx, top(sx + 8), sx + 16, top(sx + 8) + 10);
    let spawn = (rd(w * 0.3), top(rd(w * 0.3)) + 2);
    Level { rects: r, spawn, top: Box::new(top), bunker: (bx, by, bw, bh) }
}

impl World {
    fn unit(&mut self) -> f32 {
        self.draws += 1;
        (jp_base::rng::random_u64(0, self.draws, 0, 64) >> 40) as f32 / (1u64 << 24) as f32
    }

    fn paint(&mut self, name: &str, x0: i32, y0: i32, x1: i32, y1: i32) -> Result<(), String> {
        let m = self.sim.table.id(name).ok_or(format!("no {name}"))?;
        match self.sim.table.family(m) {
            Some(Family::Solid) => {
                self.sim.edit(&Command::Fill { material: m, rect: PixelRect { x0, y0, x1, y1 } });
                self.ground(x0, y0, x1, y1);
            }
            _ => self.live.place(x0, y0, x1, y1, m.0),
        }
        Ok(())
    }

    fn ground(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let c = jp_harness::look::ground_colours(&self.sim, x0, y0, x1, y1);
        self.live.set_ground(x0, y0, (x1 - x0).max(0) as usize, (y1 - y0).max(0) as usize, &c);
    }

    fn solid(&self, x: i32, y: i32) -> Option<MaterialId> {
        let m = self.sim.world.material_at(x, y);
        (self.sim.table.family(m) == Some(Family::Solid)).then_some(m)
    }

    /// strike.rs `strike` on ground only: a round of `mass` marched in half-pixel steps, ground breaking by cell once
    /// its damage reaches the cell's `impact_pa` worth, stopped by what nothing breaks. Returns the particles placed.
    fn strike(&mut self, (mut x, mut y): (f32, f32), (vx, vy): (f32, f32), mass: f32) -> usize {
        let s = self.sim.settings.pixel_size_m;
        let cell = s * s * s;
        let speed = vx.hypot(vy);
        let (dx, dy) = (vx / speed, vy / speed);
        let mut energy = 0.5 * mass * speed * speed;
        let mut placed = 0;
        for _ in 0..4000 {
            x += dx * 0.5;
            y += dy * 0.5;
            let (cx, cy) = (x.floor() as i32, y.floor() as i32);
            let Some(m) = self.solid(cx, cy) else { continue };
            let pa = self.sim.table.get(m).map_or(0.0, |t| t.impact_pa);
            if pa <= 0.0 {
                break;
            }
            let (mut nx, mut ny) = (0.0f32, 0.0f32);
            for j in -2..=2 {
                for i in -2..=2 {
                    if self.solid(cx + i, cy + j).is_none() {
                        nx += i as f32;
                        ny += j as f32;
                    }
                }
            }
            let nl = nx.hypot(ny);
            let n = if nl > 0.0 { (nx / nl, ny / nl) } else { (-dx, -dy) };
            let q = self.live.cell_px(cx, cy);
            let cost: f32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                .iter()
                .filter_map(|&(i, j)| self.solid(q.0 + i, q.1 + j))
                .filter_map(|m| self.sim.table.get(m))
                .map(|t| t.impact_pa.max(0.0) * cell)
                .sum();
            let taken = self.damage.get(&q).copied().unwrap_or(0.0);
            if taken + energy < cost {
                self.damage.insert(q, taken + energy);
                break;
            }
            self.damage.remove(&q);
            energy -= cost - taken;
            placed += self.break_cell(cx, cy, n, (dx, dy));
            if energy <= 0.0 {
                break;
            }
        }
        placed
    }

    /// strike.rs `eject`: between the normal and the round's reflection, spread, from a share of the break energy.
    fn eject(&mut self, m: MaterialId, n: (f32, f32), d: (f32, f32)) -> (f32, f32) {
        let s = self.sim.settings.pixel_size_m;
        let cell = s * s * s;
        let Some(mat) = self.sim.table.get(m) else { return (0.0, 0.0) };
        let v = (2.0 * EJECT_SHARE * mat.impact_pa * cell / (mat.density_kg_m3 * cell).max(1e-6)).sqrt().min(EJECT_MAX_M_S);
        let dot = d.0 * n.0 + d.1 * n.1;
        let (rx, ry) = (d.0 - 2.0 * dot * n.0, d.1 - 2.0 * dot * n.1);
        let a = (self.unit() - 0.5) * 1.4;
        let (bx, by) = (0.5 * rx + n.0, 0.5 * ry + n.1);
        let (ex, ey) = (bx * a.cos() - by * a.sin(), bx * a.sin() + by * a.cos());
        let e = (ex * ex + ey * ey).sqrt().max(1e-6);
        let k = v * (0.5 + 0.5 * self.unit()) / e;
        (ex * k, ey * k)
    }

    /// strike.rs `hit` on ground: the grid cell holding (x, y) erased, its debris placed moving in the pixels it
    /// broke from. Returns the particles placed.
    fn break_cell(&mut self, x: i32, y: i32, n: (f32, f32), d: (f32, f32)) -> usize {
        let (qx, qy) = self.live.cell_px(x, y);
        let px: Vec<(i32, i32, MaterialId)> = [(0, 0), (1, 0), (0, 1), (1, 1)]
            .iter()
            .filter_map(|&(i, j)| self.solid(qx + i, qy + j).filter(|m| self.sim.table.get(*m).is_some_and(|t| t.impact_pa > 0.0)).map(|m| (qx + i, qy + j, m)))
            .collect();
        if px.is_empty() {
            return 0;
        }
        for &(a, b, _) in &px {
            self.sim.edit(&Command::Erase { rect: PixelRect { x0: a, y0: b, x1: a + 1, y1: b + 1 } });
        }
        self.ground(qx, qy, qx + 2, qy + 2);
        let left = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().filter(|&&(i, j)| self.solid(qx + i, qy + j).is_some()).count();
        let mut placed = 0;
        if left < 2 {
            for (a, b, m) in px {
                let Some(into) = self.sim.table.get(m).and_then(|t| t.debris.as_deref()).and_then(|d| self.sim.table.id(d)) else { continue };
                let (vx, vy) = self.eject(m, n, d);
                placed += usize::from(self.live.place_moving(a as f32 + 0.5, b as f32 + 0.5, vx, vy, into.0));
            }
        }
        placed
    }
}

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let seconds: f32 = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(10.0);
    let out = std::path::PathBuf::from(a.get(2).cloned().unwrap_or("target/debris".into()));
    let trace: (f32, f32) = std::env::var("TRACE").ok().and_then(|v| v.split_once('-').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))).unwrap_or((f32::MAX, 0.0));
    let creep: Vec<f32> = std::env::var("CREEP").ok().map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
    let settle_by: f32 =std::env::var("SETTLE_BY").ok().and_then(|v| v.parse().ok()).unwrap_or(3.0);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
    if let Some(a) = std::env::var("ANCHOR").ok().and_then(|v| v.parse().ok()) {
        sim.settings.gpu.pressure_anchor = a;
    }
    let mut live = Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 200_000)?;
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    let mut w = World { sim, live, draws: 0, damage: HashMap::new() };
    let hz = w.sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let s = w.sim.settings.pixel_size_m;

    // The blast demo's level (public/demo/level.js), painted bottom up in the same order.
    let (lw, lh) = (sc.view.w as i32, sc.view.h as i32);
    let lv = level(lw, lh);
    for (m, a0, b0, a1, b1) in &lv.rects {
        if m.is_empty() {
            w.sim.edit(&Command::Erase { rect: PixelRect { x0: *a0, y0: *b0, x1: *a1, y1: *b1 } });
            w.ground(*a0, *b0, *a1, *b1);
            w.live.erase(*a0, *b0, *a1, *b1);
        } else {
            w.paint(m, *a0, *b0, *a1, *b1)?;
        }
    }
    // The rounds: the rifle from the spawn into the bunker's face, then into the ground before it, then a grenade on
    // the ground by the bunker. Real masses and speeds, as demo.js fires them.
    let (bx, by, bw, bh) = lv.bunker;
    let gun = (lv.spawn.0 as f32, lv.spawn.1 as f32 + 14.0);
    let mut shots: Vec<Shot> = Vec::new();
    let rate = hz / 11;
    // A grenade's 48 fragments at tick t from p.
    let nade = |t: u32, p: (f32, f32)| (0..48).map(|k| k as f32 / 48.0 * std::f32::consts::TAU).map(move |a| (t, p, (p.0 + a.cos() * 100.0, p.1 + a.sin() * 100.0), 0.0005));
    if std::env::var("PLAN").is_ok_and(|p| p == "settle") {
        // tools/game/blasts.mjs `settle`: the rifle 2 s into the face's middle, then three grenades 3 px off it.
        let mid = ((bx + bw) as f32, (by + bh / 2) as f32);
        shots.extend((0..24u32).map(|k| (10 + k * rate, gun, mid, 0.004)));
        shots.extend([131, 151, 171].into_iter().flat_map(|t| nade(t, (mid.0 + 3.0, mid.1))));
        // `REHIT=<s>`: a rifle burst into the rubble at the bunker's foot then, once it has slept: it has to wake.
        if let Some(r) = std::env::var("REHIT").ok().and_then(|v| v.parse::<f32>().ok()) {
            let foot = ((bx + bw + 6) as f32, (lv.top)(bx + bw + 6) as f32 + 3.0);
            shots.extend((0..6u32).map(|k| ((r * hz as f32) as u32 + k * rate, gun, foot, 0.004)));
        }
    } else {
        for k in 0..22u32 {
            let aim = ((bx + bw) as f32, (by + 4 + (k as i32 * 7) % (bh - 6)) as f32);
            shots.push(((1.0 * hz as f32) as u32 + k * rate, gun, aim, 0.004));
        }
        for k in 0..11u32 {
            let aim = (gun.0 - 30.0 - k as f32 * 4.0, (lv.top)(gun.0 as i32 - 30 - k as i32 * 4) as f32 - 2.0);
            shots.push(((3.2 * hz as f32) as u32 + k * rate, gun, aim, 0.004));
        }
        shots.extend(nade((4.5 * hz as f32) as u32, ((bx + bw + 12) as f32, (lv.top)(bx + bw + 12) as f32 + 2.0)));
    }
    let mut series = String::from("t_s,material,n,awake,mean_m_s,max_m_s,ke_j\n");
    let mut fastest = String::from("t_s,rank,material,x_px,y_px,vx_m_s,vy_m_s,asleep\n");
    let ticks = (seconds * hz as f32) as u32;
    let mut placed = 0usize;
    let mut last_break = 0.0f32;
    let (mut late_awake, mut peak, mut most) = (0usize, (0.0f32, 0.0f32), 0usize);
    let mut prev: Vec<([f32; 4], u16)> = Vec::new();
    for t in 1..=ticks {
        let now = t as f32 * dt;
        for &(at, from, to, mass) in &shots {
            if at == t {
                let (dx, dy) = (to.0 - from.0, to.1 - from.1);
                let l = dx.hypot(dy).max(1e-6);
                let v = if mass < 0.001 { 700.0 } else { 900.0 };
                placed += w.strike(from, (dx / l * v, dy / l * v), mass);
                last_break = now;
            }
        }
        w.live.tick(dt, Input::default())?;
        if w.live.vmax > peak.0 {
            peak = (w.live.vmax, now);
        }
        if trace.0 <= now && now <= trace.1 {
            prev = trace_tick(&w, t, &prev)?;
        }
        if creep.iter().any(|&c| (c * hz as f32).round() as u32 == t) {
            creep_tick(&w, now)?;
            drift_tick(&w, now)?;
        }
        if t % (hz / 4) != 0 {
            continue;
        }
        let parts = w.live.read_particles_of()?;
        let asleep = w.live.read_asleep()?;
        let tbl = &w.sim.table;
        most = most.max(parts.len());
        // Per material: count, awake, speed sum, max, energy.
        let mut by: HashMap<u16, (usize, usize, f64, f32, f64)> = HashMap::new();
        for ((q, m), &z) in parts.iter().zip(&asleep) {
            let v = q[2].hypot(q[3]);
            let e = by.entry(*m).or_default();
            let mass = tbl.get(MaterialId(*m)).map_or(0.0, |t| t.pixel_mass_kg(s));
            *e = (e.0 + 1, e.1 + usize::from(!z), e.2 + f64::from(v), e.3.max(v), e.4 + 0.5 * f64::from(mass * v * v));
        }
        let mut keys: Vec<_> = by.keys().copied().collect();
        keys.sort();
        let awake_total: usize = asleep.iter().filter(|z| !**z).count();
        let debris_awake: usize = parts.iter().zip(&asleep).filter(|((_, m), z)| !**z && *m != 0 && tbl.get(MaterialId(*m)).is_some_and(|t| t.family == Family::Granular)).count();
        for k in &keys {
            let (n, aw, sum, mx, ke) = by[k];
            let name = tbl.get(MaterialId(*k)).map_or("?".into(), |t| t.name.clone());
            let _ = writeln!(series, "{now:.2},{name},{n},{aw},{:.4},{:.3},{:.6}", sum / n as f64, mx, ke);
        }
        let mut order: Vec<usize> = (0..parts.len()).collect();
        order.sort_by(|&i, &j| parts[j].0[2].hypot(parts[j].0[3]).total_cmp(&parts[i].0[2].hypot(parts[i].0[3])));
        for (rank, &i) in order.iter().take(5).enumerate() {
            let (q, m) = parts[i];
            let name = tbl.get(MaterialId(m)).map_or("?".into(), |t| t.name.clone());
            let _ = writeln!(fastest, "{now:.2},{rank},{name},{:.1},{:.1},{:.3},{:.3},{}", q[0] / s, q[1] / s, q[2], q[3], asleep[i]);
        }
        if t % hz == 0 {
            let vmax = parts.iter().map(|(q, _)| q[2].hypot(q[3])).fold(0.0f32, f32::max);
            let sr = w.live.matter.sleep_reading()?;
            println!(
                "{now:5.1} s np {:6} awake {awake_total:6} debris awake {debris_awake:5} regions asleep {:5} cells {:5} sub {} vmax {vmax:6.2}",
                parts.len(),
                sr.regions,
                sr.cells,
                w.live.substeps,
            );
            if now >= last_break + settle_by {
                late_awake = late_awake.max(debris_awake);
            }
        }
    }
    for (f, body) in [("series.csv", &series), ("fastest.csv", &fastest)] {
        std::fs::write(out.join(f), body).map_err(|e| e.to_string())?;
    }
    let lost = most - w.live.read_particles_of()?.len().min(most);
    println!("placed {placed}; fastest {:.2} m/s at {:.2} s; lost {lost}; debris awake {settle_by} s after the last break {late_awake}; series in {}", peak.0, peak.1, out.display());
    let mut fail = Vec::new();
    if peak.0 > 2.0 * EJECT_MAX_M_S {
        fail.push(format!("a particle at {:.1} m/s, past twice the ejecta's {EJECT_MAX_M_S}", peak.0));
    }
    if lost > 0 {
        fail.push(format!("{lost} particles lost"));
    }
    if late_awake > 0 {
        fail.push(format!("{late_awake} debris particles awake {settle_by} s after the last break"));
    }
    if fail.is_empty() { Ok(()) } else { Err(fail.join("; ")) }
}

/// One tick of `TRACE`: the fastest particle, any that sped up by 5 m/s since the last, and the pressure solve. Returns
/// the particles for the next.
fn trace_tick(w: &World, t: u32, prev: &[([f32; 4], u16)]) -> Result<Vec<([f32; 4], u16)>, String> {
    let s = w.sim.settings.pixel_size_m;
    let name = |m: u16| w.sim.table.get(MaterialId(m)).map_or("?".into(), |t| t.name.clone());
    let parts = w.live.read_particles_of()?;
    if prev.len() == parts.len() {
        for (i, ((q, m), (o, _))) in parts.iter().zip(prev).enumerate() {
            if q[2].hypot(q[3]) > o[2].hypot(o[3]) + 5.0 {
                println!("  jump #{i} {} {:.1},{:.1} v {:.2},{:.2} -> {:.1},{:.1} v {:.2},{:.2}", name(*m), o[0] / s, o[1] / s, o[2], o[3], q[0] / s, q[1] / s, q[2], q[3]);
            }
        }
    }
    let sc = w.live.matter.solver_scalars()?;
    w.live.matter.reset_solver_scalars();
    let (phi, kind) = (w.live.matter.potential()?, w.live.matter.kinds()?);
    let pm = phi.iter().zip(&kind).filter(|(_, k)| **k == 1).map(|(p, _)| p.abs()).fold(0.0f32, f32::max);
    println!("  solver breakdowns {} b2 {} alpha {:.2e} beta {:.2e} |phi| max {pm:.3e}", sc[4], sc[7], sc[5], sc[6]);
    if sc[4] > 0.0 || sc[7] > 0.0 {
        let (nx, ny) = w.live.matter.grid();
        let (ox, oy) = w.live.matter.origin_px;
        for (n, b) in jp_harness::case::solver_log::pockets(&kind, nx as usize, ny as usize) {
            println!("  pocket {n} cells, px x {}..{} y {}..{}", ox + 2 * b[0] as i32, ox + 2 * b[1] as i32 + 2, oy + 2 * b[2] as i32, oy + 2 * b[3] as i32 + 2);
        }
    }
    if let Some((q, m)) = parts.iter().max_by(|a, b| a.0[2].hypot(a.0[3]).total_cmp(&b.0[2].hypot(b.0[3]))) {
        println!("tick {t} np {} sub {} fastest {} at {:.1},{:.1} v {:.2},{:.2}", parts.len(), w.live.substeps, name(*m), q[0] / s, q[1] / s, q[2], q[3]);
    }
    Ok(parts)
}

/// With `CREEP`, sleep's view (ADR 0071): per 8 px region holding awake matter, its count, its mean drift as
/// sleep.wgsl sums it (tau 6 ticks at 60 Hz, the defaults), the largest single drift and mean |v|, px/s.
fn drift_tick(w: &World, now: f32) -> Result<(), String> {
    let s = w.sim.settings.pixel_size_m;
    let (ox, oy) = w.live.matter.origin_px;
    let parts = w.live.read_particles_of()?;
    let asleep = w.live.read_asleep()?;
    let track = w.live.read_sleep_track()?;
    let (tau, hz) = (6.0f32, w.sim.settings.tick_hz as f32);
    let mut reg: std::collections::BTreeMap<(i32, i32), (u32, f32, f32, f32, f32)> = Default::default();
    for (((q, _), &z), tr) in parts.iter().zip(&asleep).zip(&track) {
        if z {
            continue;
        }
        let (dx, dy) = ((tr[0] - tr[2]) * hz / (tau - 1.0) / s, (tr[1] - tr[3]) * hz / (tau - 1.0) / s);
        let k = (((q[0] / s - ox as f32) / 8.0).floor() as i32, ((q[1] / s - oy as f32) / 8.0).floor() as i32);
        let e = reg.entry(k).or_default();
        *e = (e.0 + 1, e.1 + dx, e.2 + dy, e.3.max(dx.hypot(dy)), e.4 + q[2].hypot(q[3]) / s);
    }
    println!("DRIFT {now:.2} s, regions with awake matter: {}", reg.len());
    for ((i, j), (n, sx, sy, mx, sv)) in reg {
        let n = n as f32;
        println!("  region {i},{j} n {n} drift {:.2} ({:.2},{:.2}) max {mx:.2} |v| {:.2}", (sx / n).hypot(sy / n), sx / n, sy / n, sv / n);
        if (sx / n).hypot(sy / n) > w.sim.settings.settle.still_px_s {
            for (((q, mt), &z), tr) in parts.iter().zip(&asleep).zip(&track) {
                let k = (((q[0] / s - ox as f32) / 8.0).floor() as i32, ((q[1] / s - oy as f32) / 8.0).floor() as i32);
                if z || k != (i, j) {
                    continue;
                }
                let d = ((tr[0] - tr[2]) * hz / (tau - 1.0) / s, (tr[1] - tr[3]) * hz / (tau - 1.0) / s);
                println!("    part m{mt} px {:.3},{:.3} v {:.3},{:.3} s1 {:.3},{:.3} s2 {:.3},{:.3} drift {:.2},{:.2}", q[0] / s, q[1] / s, q[2] / s, q[3] / s, tr[0] / s, tr[1] / s, tr[2] / s, tr[3] / s, d.0, d.1);
            }
        }
    }
    Ok(())
}

/// One tick of `CREEP`: every awake grain moving past 0.02 m/s, then for each cell holding one its neighbourhood's
/// kinds, the pressure, its face velocities after the sweeps, and its cell row and four corner rows: bound, impulse
/// (both as stress, Pa) and the strain rate the sweeps left.
fn creep_tick(w: &World, now: f32) -> Result<(), String> {
    const FX: f32 = 1_048_576.0;
    let s = w.sim.settings.pixel_size_m;
    let h = 2.0 * s;
    let tbl = &w.sim.table;
    let m = &w.live.matter;
    let (nx, ny) = m.grid();
    let (nx, ny) = (nx as usize, ny as usize);
    let (ox, oy) = m.origin_px;
    let (nc, nn, nu) = (nx * ny, (nx + 1) * (ny + 1), (nx + 1) * ny);
    let parts = w.live.read_particles_of()?;
    let asleep = w.live.read_asleep()?;
    let kind = m.kinds()?;
    let phi = m.potential()?;
    let [gsum, fr, acc, vel] = m.friction_rows()?;
    let corr = m.correction_faces()?;
    // A staggered field at a point in cells as g2p gathers it, quadratic B-spline: u faces sit at (i, j + 1/2), v faces at (i + 1/2, j).
    let at = |f: &[f32], gx: f32, gy: f32| -> (f32, f32) {
        let bs = |f: f32| {
            let b = (f - 0.5).floor();
            let d = f - b;
            (b as i64, [0.5 * (1.5 - d) * (1.5 - d), 0.75 - (d - 1.0) * (d - 1.0), 0.5 * (d - 0.5) * (d - 0.5)])
        };
        let (gx, gy) = (gx.clamp(1.5, nx as f32 - 2.5), gy.clamp(1.5, ny as f32 - 2.5));
        let g = |off: usize, w: usize, x: f32, y: f32| {
            let ((bx, wx), (by, wy)) = (bs(x), bs(y));
            let mut o = 0.0;
            for (b, wyb) in wy.iter().enumerate() {
                for (a, wxa) in wx.iter().enumerate() {
                    o += wxa * wyb * f[off + (by as usize + b) * w + bx as usize + a];
                }
            }
            o
        };
        (g(0, nx + 1, gx, gy - 0.5), g((nx + 1) * ny, nx, gx - 0.5, gy))
    };
    let dt = acc[nc + nn];
    let pa = |imp: f32| imp * h / dt.max(1e-9);
    // friction.wgsl `law`, in Pa: the cell's or corner's bound from its law and the normal deviator s there.
    let lo = 3 * nc + nn + nu + nx * (ny + 1);
    let cell_bound = |c: usize, s: f32| {
        let l = &fr[lo + 4 * c..lo + 4 * c + 4];
        (l[0] * l[2].max(l[3] - s) + l[1]).max(0.0)
    };
    let corner_bound = |k: usize, s: f32| {
        let o = lo + 4 * nc + 5 * k;
        let (l, share) = (&fr[o..o + 4], fr[o + 4]);
        let sm = l[2].max(l[3] - s);
        if share < 0.0 {
            return (l[0] * sm + l[1]).max(0.0);
        }
        let sn = share * (sm + s) + (1.0 - share) * (sm - s).max(0.0);
        ((l[0] * sn + l[1]) / (1.0 - l[0] * l[0]).max(0.01).sqrt()).max(0.0)
    };
    let k_at = |i: i64, j: i64| -> char {
        if i < 0 || j < 0 || i >= nx as i64 || j >= ny as i64 {
            return '#';
        }
        ['.', 'm', '#'][kind[j as usize * nx + i as usize].min(2) as usize]
    };
    let u = |i: usize, j: usize| vel[j * (nx + 1) + i];
    let v = |i: usize, j: usize| vel[nu + j * nx + i];
    let mut cells: Vec<(usize, usize)> = Vec::new();
    println!("CREEP {now:.2} s, substep {dt:.5} s");
    for ((q, mt), &z) in parts.iter().zip(&asleep) {
        let sp = q[2].hypot(q[3]);
        if z || sp < 0.02 || tbl.get(MaterialId(*mt)).is_none_or(|t| t.family != Family::Granular) {
            continue;
        }
        let (ci, cj) = (((q[0] / s - ox as f32) / 2.0).floor() as usize, ((q[1] / s - oy as f32) / 2.0).floor() as usize);
        let name = tbl.get(MaterialId(*mt)).map_or("?".into(), |t| t.name.clone());
        let (gx, gy) = ((q[0] / s - ox as f32) / 2.0, (q[1] / s - oy as f32) / 2.0);
        let (cu, cv) = at(&corr, gx, gy);
        println!("  grain {name} px {:.2},{:.2} v {:.4},{:.4} corr {cu:.4},{cv:.4} cell {ci},{cj} {}{}{}/{}{}{}/{}{}{}", q[0] / s, q[1] / s, q[2], q[3],
            k_at(ci as i64 - 1, cj as i64 + 1), k_at(ci as i64, cj as i64 + 1), k_at(ci as i64 + 1, cj as i64 + 1),
            k_at(ci as i64 - 1, cj as i64), k_at(ci as i64, cj as i64), k_at(ci as i64 + 1, cj as i64),
            k_at(ci as i64 - 1, cj as i64 - 1), k_at(ci as i64, cj as i64 - 1), k_at(ci as i64 + 1, cj as i64 - 1));
        if !cells.contains(&(ci, cj)) {
            cells.push((ci, cj));
        }
    }
    // The neighbourhood of the moving cells, top row first: '#' terrain or sleep, '.' air, then per matter cell its
    // grains' mean speed in mm/s ('0' under 5, then one digit per 10 mm/s, '+' past 90).
    if let (Some(i0), Some(i1), Some(j0), Some(j1)) =
        (cells.iter().map(|c| c.0).min(), cells.iter().map(|c| c.0).max(), cells.iter().map(|c| c.1).min(), cells.iter().map(|c| c.1).max())
    {
        let mut sum = vec![(0.0f32, 0u32); nc];
        for ((q, _), &z) in parts.iter().zip(&asleep) {
            let (ci, cj) = (((q[0] / s - ox as f32) / 2.0).floor() as usize, ((q[1] / s - oy as f32) / 2.0).floor() as usize);
            if !z && ci < nx && cj < ny {
                let e = &mut sum[cj * nx + ci];
                *e = (e.0 + q[2].hypot(q[3]), e.1 + 1);
            }
        }
        for j in (j0.saturating_sub(4)..=(j1 + 4).min(ny - 1)).rev() {
            let row: String = (i0.saturating_sub(6)..=(i1 + 6).min(nx - 1))
                .map(|i| match k_at(i as i64, j as i64) {
                    'm' => {
                        let (t, n) = sum[j * nx + i];
                        let mm = if n > 0 { 1000.0 * t / n as f32 } else { 0.0 };
                        if mm < 5.0 { '0' } else if mm >= 90.0 { '+' } else { char::from(b'0' + (mm / 10.0) as u8) }
                    }
                    k => k,
                })
                .collect();
            println!("  map {j:3} {row}");
        }
        println!("  map cols from {}", i0.saturating_sub(6));
    }
    for &(i, j) in &cells {
        if i == 0 || j == 0 || i + 1 >= nx || j + 1 >= ny {
            continue;
        }
        let c = j * nx + i;
        let (ii, jj) = (i as i64, j as i64);
        let rows: Vec<String> = (-1..=1).rev().map(|b| (-1..=1).map(|a| k_at(ii + a, jj + b)).collect()).collect();
        let p = phi[c] * 1000.0 * h / dt.max(1e-9);
        let srate = u(i + 1, j) - u(i, j) - v(i, j + 1) + v(i, j);
        println!(
            "  cell {i},{j} [{}] grains {:.2} sin {:.3} p {p:.1} Pa W {:.1} Pa | u {:.4} {:.4} v {:.4} {:.4} | s bound {:.2} imp {:.2} rate {srate:.5}",
            rows.join("/"),
            gsum[c] / FX,
            if gsum[c] > 0.0 { gsum[nc + c] / gsum[c] } else { 0.0 },
            fr[c],
            u(i, j),
            u(i + 1, j),
            v(i, j),
            v(i, j + 1),
            cell_bound(c, pa(acc[c])),
            pa(acc[c]),
        );
        for (a, b) in [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)] {
            let k = b * (nx + 1) + a;
            let tr = u(a, b) - u(a, b - 1) + v(a, b) - v(a - 1, b);
            let ot: f32 = {
                let mut t = 0.0;
                let mut n = 0.0;
                for (da, db) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (x, y) = (a + da - 1, b + db - 1);
                    if kind[y * nx + x] == 1 {
                        t += acc[y * nx + x];
                        n += 1.0;
                    }
                }
                t / f32::max(n, 1.0)
            };
            let bound = if fr[3 * nc + k] > 0.0 { corner_bound(k, pa(ot)) } else { 0.0 };
            let disc = pa(acc[nc + k]).hypot(pa(ot));
            println!("    corner {a},{b} bound {bound:.2} tau {:.2} s~ {:.2} disc/bound {:.3} rate {tr:.5}", pa(acc[nc + k]), pa(ot), if bound > 0.0 { disc / bound } else { 0.0 });
        }
    }
    Ok(())
}
