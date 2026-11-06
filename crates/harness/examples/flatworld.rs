//! `cargo run --release -p jp-harness --features gpu --example flatworld <pour|round> [run] [still.png]`: pixel-game-4#215,
//! the slab's energy against an implied depth. The viewer's sandbox at 1.5 cm with its pool start (water 400 px across,
//! 110 deep: 6 m by 1.65 m) on the live GPU path, and one strike into the middle:
//!
//! - `pour`: the viewer's 64 px (0.96 m) sand nozzle, 2.5 s, from 1.3 m over the water;
//! - `round`: an M67-sized grenade (0.4 kg, 64 mm, US Army FM 3-23.30) thrown in at 20 m/s (the 40 m an average
//!   throw reaches, sqrt(g R)) 60 degrees below level, marched through the water by `impact.rs` as a round.
//!
//! `run` 0, 1, 2 moves the strike -2, 0, +2 px so three runs differ (one run is deterministic on a device). Measured
//! over 6 s, each tick, from the particle copy: the splash (highest water above the starting level), the highest the
//! surface rises anywhere and away from the source (more than 48 px off), the wave at two gauges 1 m and 2 m either
//! side of the source (the surface over the pool's median level, its first crest within 2 s), the heave (the most
//! the surface stands over the pool's median level away from the source: the slosh, without the level the sand's
//! volume raises), the level at the end, the water's kinetic
//! energy, and its particle count first and last (mass). The surface of a 4 px column is the 99th percentile height of
//! its water. One line of `key=value` at the end. `FLAT=0` / `FLAT=1` sets `[flatworld] on` (on by default).
//! With a third argument the frame at the highest rise is written there.
use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SceneId, WALL};
use jp_materials::{Family, MaterialId};
use jp_play::{Cell, Kind, Matter, Props};
use jp_render::Image;
use jp_sim::{Command, PixelRect, Sim};
use std::fmt::Write as _;

const SCREEN: (u32, u32) = (1225, 672);
const POOL: (i32, i32) = (400, 110);
const POUR_S: f32 = 2.5;
const RUN_S: f32 = 6.0;
const BIN_PX: i32 = 4;
const GAUGES_M: [f32; 2] = [1.0, 2.0];
const OFF_SOURCE_PX: f32 = 48.0;
/// The gauges' wave is the first crest past them: within 2 s, before a wall's reflection comes back over them.
const FIRST_PASS_S: f32 = 2.0;

/// The live solver as `impact.rs`'s matter, as `webgpu/src/strike.rs` makes it: ground from the sim, loose matter
/// from the last particle copy.
struct World<'a> {
    sim: &'a mut Sim,
    live: &'a mut Live,
    w: i32,
    h: i32,
    loose: &'a mut Vec<u16>,
}

impl Matter for World<'_> {
    fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }
    fn pixel_m(&self) -> f32 {
        self.sim.settings.pixel_size_m
    }
    fn gravity_m_s2(&self) -> f32 {
        self.sim.settings.gravity_m_s2
    }
    fn at(&self, x: i32, y: i32) -> Cell {
        let ground = self.sim.world.material_at(x, y);
        if self.sim.table.family(ground) == Some(Family::Solid) {
            return Cell { kind: Kind::Ground, material: ground.0 };
        }
        let m = if x < 0 || y < 0 || x >= self.w || y >= self.h { 0 } else { self.loose[(y * self.w + x) as usize] };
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
    fn push(&mut self, x: i32, y: i32, dv: [f32; 2], level: u8) -> bool {
        self.live.impulse(x, y, x + 1, y + 1, dv[0], dv[1], level)
    }
    fn vacate(&mut self, x: i32, y: i32) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.loose[(y * self.w + x) as usize] = 0;
        }
    }
    fn break_cell(&mut self, (qx, qy): (i32, i32), pixels: &[(i32, i32)]) {
        for &(x, y) in pixels {
            self.sim.edit(&Command::Erase { rect: PixelRect { x0: x, y0: y, x1: x + 1, y1: y + 1 } });
        }
        let c = jp_harness::look::ground_colours(self.sim, qx, qy, qx + 2, qy + 2);
        self.live.set_ground(qx, qy, 2, 2, &c);
    }
    fn place(&mut self, x: f32, y: f32, v: [f32; 2], material: u16) -> bool {
        self.live.place_moving(x, y, v[0], v[1], material)
    }
}

fn median(v: &mut [f32]) -> f32 {
    v.sort_by(f32::total_cmp);
    v[v.len() / 2]
}

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let what = a.get(1).cloned().unwrap_or("pour".into());
    let run: i32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(1);
    let still = a.get(3).map(std::path::PathBuf::from);
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    if let Ok(f) = std::env::var("FLAT") {
        set_flat(&mut sim, f == "1");
    }
    let water = sim.table.id("water").ok_or("no water")?;
    let sand = sim.table.id("sand").ok_or("no sand")?;
    let mut c = commands_at(&sc, 0);
    c.push(Command::Fill { material: water, rect: PixelRect { x0: WALL, y0: WALL, x1: WALL + POOL.0, y1: WALL + POOL.1 } });
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let look = jp_harness::look::gpu_look(&sim, sc.view);
    let mut live = Live::headless(SCREEN.0, SCREEN.1, &sim.world, &sim.table, &sim.settings, 400_000)?;
    live.show(&look);
    let (ww, wh) = (sc.view.w as i32, sc.view.h as i32);
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let s = sim.settings.pixel_size_m;
    let g = sim.settings.gravity_m_s2;
    // World pixels to the canvas, as the view fits itself (aabench_stills `Map`).
    let (vw, vh) = (look.w as f32, look.h as f32);
    let scale = (SCREEN.0 as f32 / vw).min(SCREEN.1 as f32 / vh);
    let (ox, oy) = (0.5 * (SCREEN.0 as f32 - vw * scale), 0.5 * (SCREEN.1 as f32 - vh * scale));
    let screen = |wx: f32, wy: f32| (ox + (wx - look.x0 as f32) * scale, oy + (vh - (wy - look.y0 as f32)) * scale);
    let xs = (WALL + POOL.0 / 2) as f32 + 2.0 * (run - 1) as f32;
    let level0_px = (WALL + POOL.1) as f32;
    let bins = POOL.0 / BIN_PX;
    let gauge_px: Vec<f32> = GAUGES_M.iter().map(|m| m / s).collect();

    let mut loose = vec![0u16; (ww * wh) as usize];
    let mut im = jp_play::impact::Impacts::default();
    let mut draws = jp_play::Draws::new(7 + run as u64);
    let mut wet = jp_play::impact::Wet::default();
    // The grenade: from up and left of the source, aimed at it 60 degrees below level.
    let (ang, v0) = (60f32.to_radians(), 20.0f32);
    let mut nade = ((xs - 40.0 / ang.tan(), level0_px + 40.0), [v0 * ang.cos(), -v0 * ang.sin()]);
    let mut nade_on = what == "round";

    let (mut splash, mut rise, mut rise_off, mut heave, mut peak_t, mut level_end) = (0f32, 0f32, 0f32, 0f32, 0f32, 0f32);
    let mut gauge = [(0f32, 0f32); 2];
    let (mut ke_peak, mut ke_end, mut n0, mut n1) = (0f32, 0f32, 0usize, 0usize);
    let mut frame: Option<(u32, u32, Vec<u8>)> = None;
    let mut top = vec![Vec::<f32>::new(); bins as usize];
    let pm = 1000.0 * s * s * s;
    let mut ppx = 1.0f32;
    // TRACE=<csv>: per tick the surface over the starting level, px: the pool's median, the source, the gauges left
    // and right, the walls; and the water's kinetic energy.
    let mut trace = std::env::var("TRACE").ok().map(|_| String::from("t_s,mid,src,g1l,g1r,g2l,g2r,wall_l,wall_r,ke_j\n"));
    for t in 1..=(RUN_S * hz as f32) as u32 {
        let now = t as f32 * dt;
        let pour = what == "pour" && now <= POUR_S;
        let (cx, cy) = screen(xs, level0_px + 86.0);
        let input = Input { x: cx, y: cy, pour, push: false, width_px: 64, rows: None, material: if pour { sand.0 } else { 0 }, ..Input::default() };
        live.tick(dt, input)?;
        let p = live.read_particles_of()?;
        if std::env::var("FWDEBUG").is_ok() && t % 12 == 0 {
            let (across, st) = live.matter.flatworld_blocks()?;
            let (ox, oy) = live.matter.origin_px;
            let by = ((level0_px as i32 - 12 - oy) / 8) as u32;
            let mut row = format!("{now:.2} ");
            for bx in ((WALL - ox) / 8).max(0) as u32..((WALL + POOL.0 - ox) / 8) as u32 {
                let v = st.get((by * across + bx) as usize).copied().unwrap_or([-1.0; 4]);
                row.push(if v[0] < 0.0 { '.' } else if v[2] == 0.0 { 'S' } else if 0.5 * (2.0 * g * v[1].max(0.06) / std::f32::consts::PI).sqrt() * v[2] >= 1.8 { '-' } else if v[0] < v[1] { 'o' } else { char::from_digit(((v[0] / 0.3) as u32).min(9), 10).unwrap_or('#') });
            }
            let mid = st.get((by * across + ((xs as i32 - ox) / 8) as u32) as usize).copied().unwrap_or([-1.0; 4]);
            let seeds: Vec<String> = st.iter().enumerate().filter(|(_, v)| v[3] < 0.0).map(|(k, v)| format!("{:.2}@{},{}", v[1], (k as u32 % across) as i32 * 8 + ox - WALL, (k as u32 / across) as i32 * 8 + oy - WALL)).collect();
            eprintln!("{row} src r0={:.2} q={:.2} driven r0={}", mid[1], mid[2], seeds.join(","));
        }
        loose.fill(0);
        for (q, m) in &p {
            let (x, y) = ((q[0] / s).floor() as i32, (q[1] / s).floor() as i32);
            if x >= 0 && y >= 0 && x < ww && y < wh {
                loose[(y * ww + x) as usize] = *m;
            }
        }
        if nade_on {
            let mut w = World { sim: &mut sim, live: &mut live, w: ww, h: wh, loose: &mut loose };
            let st = jp_play::impact::strike_wet(&mut w, &mut im, &mut draws, nade.0, nade.1, 0.4, 0.064, dt, &mut wet);
            nade.0 = (st.end[0], st.end[1]);
            nade.1 = [st.end[2], st.end[3]];
            if wet.len_m == 0.0 {
                nade.1[1] -= g * dt;
            }
            nade_on = nade.1[0].hypot(nade.1[1]) > 0.5 && nade.0.1 > WALL as f32;
        }
        for b in &mut top {
            b.clear();
        }
        let (mut n, mut ke, mut hi) = (0usize, 0f32, 0f32);
        for (q, m) in &p {
            if *m != water.0 {
                continue;
            }
            n += 1;
            ke += q[2] * q[2] + q[3] * q[3];
            let (x, y) = (q[0] / s, q[1] / s);
            hi = hi.max(y);
            let b = ((x - WALL as f32) / BIN_PX as f32).floor() as i32;
            if (0..bins).contains(&b) {
                top[b as usize].push(y);
            }
        }
        if t == 1 {
            n0 = n;
            ppx = n as f32 / (POOL.0 * POOL.1) as f32;
        }
        n1 = n;
        let ke_j = 0.5 * pm / ppx * ke;
        ke_peak = ke_peak.max(ke_j);
        ke_end = ke_j;
        let h: Vec<f32> = top
            .iter_mut()
            .map(|v| {
                if v.is_empty() {
                    return WALL as f32;
                }
                let k = v.len() * 99 / 100;
                v.select_nth_unstable_by(k, f32::total_cmp);
                v[k]
            })
            .collect();
        let mid = median(&mut h.clone());
        level_end = mid - level0_px;
        splash = splash.max(hi - level0_px);
        let mut record = false;
        for (i, &y) in h.iter().enumerate() {
            let x = WALL as f32 + (i as f32 + 0.5) * BIN_PX as f32;
            if y - level0_px > rise {
                rise = y - level0_px;
                record = true;
                peak_t = now;
            }
            if (x - xs).abs() > OFF_SOURCE_PX {
                rise_off = rise_off.max(y - level0_px);
                heave = heave.max(y - mid);
            }
        }
        for (k, &d) in gauge_px.iter().enumerate() {
            let at = |x: f32| h[(((x - WALL as f32) / BIN_PX as f32) as usize).min(bins as usize - 1)];
            let amp = 0.5 * (at(xs - d) + at(xs + d)) - mid;
            if now <= FIRST_PASS_S && amp > gauge[k].0 {
                gauge[k] = (amp, now);
            }
        }
        if let Some(tr) = trace.as_mut() {
            let at = |x: f32| h[(((x - WALL as f32) / BIN_PX as f32) as usize).min(bins as usize - 1)] - level0_px;
            let _ = writeln!(
                tr,
                "{now:.4},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{ke_j:.4}",
                mid - level0_px,
                at(xs),
                at(xs - gauge_px[0]),
                at(xs + gauge_px[0]),
                at(xs - gauge_px[1]),
                at(xs + gauge_px[1]),
                at(WALL as f32 + 2.0),
                at((WALL + POOL.0) as f32 - 2.0)
            );
        }
        if record && still.is_some() && t % 2 == 0 {
            live.wait()?;
            frame = Some(live.capture()?);
        }
    }
    if let (Ok(path), Some(tr)) = (std::env::var("TRACE"), trace) {
        std::fs::write(path, tr).map_err(|e| e.to_string())?;
    }
    if let (Some(path), Some((w, h, rgba))) = (still, frame) {
        let mut img = Image::new(w as usize, h as usize);
        img.rgba = rgba;
        jp_harness::media::png(&path, &img, 1)?;
    }
    let speed = (gauge_px[1] - gauge_px[0]) * s / (gauge[1].1 - gauge[0].1);
    println!(
        "what={what} run={run} flat={} depth_m={:.2} splash_m={:.3} rise_m={:.3} rise_off_m={:.3} heave_m={:.3} level_end_m={:.3} peak_s={peak_t:.2} g1_m={:.4} g1_s={:.2} g2_m={:.4} g2_s={:.2} crest_m_s={speed:.2} ke_peak_j={ke_peak:.3} ke_end_j={ke_end:.4} n0={n0} n1={n1}",
        sim.settings.flatworld.on,
        sim.settings.world_depth_m(live.matter.grid().1),
        splash * s,
        rise * s,
        rise_off * s,
        heave * s,
        level_end * s,
        gauge[0].0 * s,
        gauge[0].1,
        gauge[1].0 * s,
        gauge[1].1,
    );
    Ok(())
}

/// `[flatworld] on`.
fn set_flat(sim: &mut Sim, on: bool) {
    sim.settings.flatworld.on = on;
}
