//! Matter fired from a weapon on the GPU (pixel-game-4#265, #266): a blob's and a stream's particles are the ones the
//! books count, of the mass and momentum they say, so the host's recoil (-p, jp-play `mounts::recoil_matter`) is the
//! momentum that went out; and a blob flies the preview's arc (jp-play `matter_arc`) and lands where it ends.

#![cfg(feature = "gpu")]

use jp_gpu::{Emitted, Input, Live, Nozzle};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SANDBOX_W, SceneId, WALL};
use jp_materials::{MaterialId, Table};
use jp_play::preview::{Band, matter_arc};
use jp_play::{Cell, Kind, Matter, Props};
use jp_sim::Sim;

const PIXEL_M: f32 = 0.015;

/// The sandbox at 1.5 cm with gravity `g`, and its live solver; None without a GPU.
fn sandbox(g: f32) -> Option<(Sim, Live, f32)> {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, PIXEL_M).unwrap();
    sim.settings.gravity_m_s2 = g;
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    let live = match Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 50_000) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("no GPU solver here: {e}");
            return None;
        }
    };
    let dt = 1.0 / sim.settings.tick_hz as f32;
    Some((sim, live, dt))
}

/// The particles of `material` read back: their count, and the sum of m v with `kg` each, N s; and their centre and
/// lowest point, world pixels.
fn books(live: &Live, material: u16, kg: f64) -> (u32, [f64; 2], [f64; 2], f64) {
    live.wait().unwrap();
    let parts = live.read_particles_of().unwrap();
    let (mut n, mut p, mut c, mut low) = (0u32, [0.0f64; 2], [0.0f64; 2], f64::MAX);
    for (q, _) in parts.iter().filter(|(_, m)| *m == material) {
        n += 1;
        p = [p[0] + kg * f64::from(q[2]), p[1] + kg * f64::from(q[3])];
        let (x, y) = (f64::from(q[0] / PIXEL_M), f64::from(q[1] / PIXEL_M));
        c = [c[0] + x, c[1] + y];
        low = low.min(y);
    }
    let k = f64::from(n.max(1));
    (n, p, [c[0] / k, c[1] / k], low)
}

fn rel(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]) / b[0].hypot(b[1]).max(1e-12)
}

/// A blob of water and then a stream held for half a second, fired at 45 degrees in zero gravity: in the world are
/// exactly the particles the books count, their mass the books' to the last bit of f64 rounding, and their Σ m v the
/// books' momentum to 1e-3 after the solver has moved them.
#[test]
fn what_is_fired_is_what_is_in_the_world() {
    let Some((sim, mut live, dt)) = sandbox(0.0) else { return };
    let water = sim.table.id("water").unwrap().0;
    let (kg, _) = live.particle_kg(water).unwrap();
    let dir = [std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2];
    let at_m = [(WALL + 60) as f32 * PIXEL_M, (WALL + 40) as f32 * PIXEL_M];
    let n = Nozzle { at_m, dir, speed_m_s: 3.0, material: water };
    let none = |_: [f32; 2]| false;
    let blob = live.blob(&n, 118, dt, &none);
    assert_eq!((blob.count, blob.refused), (118, 0));
    live.tick(dt, Input::default()).unwrap();
    live.tick(dt, Input::default()).unwrap();
    let (count, p, _, _) = books(&live, water, kg);
    println!("blob: {count} particles, {:.6} kg, p {p:?} against the books' {:?}: {:.2e}", blob.mass_kg, blob.momentum_ns, rel(p, blob.momentum_ns));
    assert_eq!(count, blob.count, "the blob's particles in the world");
    assert!((blob.mass_kg - f64::from(count) * kg).abs() <= 1e-12 * blob.mass_kg, "the blob's mass");
    assert!(rel(p, blob.momentum_ns) < 1e-3, "the blob's momentum");

    let mut total = Emitted { count: blob.count, mass_kg: blob.mass_kg, momentum_ns: blob.momentum_ns, ..Emitted::default() };
    let low = Nozzle { at_m: [at_m[0], (WALL + 10) as f32 * PIXEL_M], dir: [1.0, 0.0], speed_m_s: 2.0, material: water };
    for _ in 0..sim.settings.tick_hz / 2 {
        let e = live.stream(7, &low, 3, dt, &none);
        total.count += e.count;
        total.mass_kg += e.mass_kg;
        total.momentum_ns = [total.momentum_ns[0] + e.momentum_ns[0], total.momentum_ns[1] + e.momentum_ns[1]];
        total.refused += e.refused;
        live.tick(dt, Input::default()).unwrap();
    }
    live.stream_off(7);
    live.tick(dt, Input::default()).unwrap();
    let (count, p, _, _) = books(&live, water, kg);
    println!("blob and stream: {count} particles ({} refused), p {p:?} against {:?}: {:.2e}", total.refused, total.momentum_ns, rel(p, total.momentum_ns));
    assert!(total.count > blob.count + 30, "the stream put out {}", total.count - blob.count);
    assert_eq!(count, total.count, "the particles in the world");
    assert!((total.mass_kg - f64::from(count) * kg).abs() <= 1e-9 * total.mass_kg, "the mass");
    assert!(rel(p, total.momentum_ns) < 1e-3, "the momentum");
}

/// The sandbox's fixed ground as jp-play sees it, for the arc: walls and floor, nothing loose.
struct Walls<'a> {
    sim: &'a Sim,
    table: &'a Table,
    h: i32,
}

impl Matter for Walls<'_> {
    fn table(&self) -> &Table {
        self.table
    }
    fn size(&self) -> (i32, i32) {
        (SANDBOX_W + 2 * WALL, self.h)
    }
    fn pixel_m(&self) -> f32 {
        PIXEL_M
    }
    fn gravity_m_s2(&self) -> f32 {
        self.sim.settings.gravity_m_s2
    }
    fn at(&self, x: i32, y: i32) -> Cell {
        let m = self.sim.world.material_at(x, y);
        if m == MaterialId::EMPTY { Cell { kind: Kind::Empty, material: 0 } } else { Cell { kind: Kind::Ground, material: m.0 } }
    }
    fn props(&self, material: u16) -> Option<Props> {
        Props::of(self.table, material)
    }
    fn cell_of(&self, x: i32, y: i32) -> (i32, i32) {
        (x, y)
    }
    fn room(&self) -> bool {
        false
    }
    fn kick(&mut self, _: i32, _: i32, _: [f32; 2]) -> bool {
        false
    }
    fn vacate(&mut self, _: i32, _: i32) {}
    fn break_cell(&mut self, _: (i32, i32), _: &[(i32, i32)]) {}
    fn place(&mut self, _: f32, _: f32, _: [f32; 2], _: u16) -> bool {
        false
    }
}

/// A blob of water lobbed across the sandbox at 9.81 m/s2, at two angles: its centre each tick in flight is the
/// preview's arc at that tick, and where and when its first particle meets the floor is where and when the arc ends,
/// within 2 px or 2% of the range.
#[test]
fn a_blob_flies_the_preview_arc() {
    for (deg, speed) in [(45.0f32, 4.0f32), (20.0, 5.0)] {
        let Some((sim, mut live, dt)) = sandbox(9.81) else { return };
        let water = sim.table.id("water").unwrap().0;
        let (kg, d) = live.particle_kg(water).unwrap();
        let count = 118u32;
        let r = (count as f32 / std::f32::consts::PI).sqrt();
        let dir = [deg.to_radians().cos(), deg.to_radians().sin()];
        let muzzle = [(WALL + 30) as f32, (WALL + 30) as f32];
        let n = Nozzle { at_m: [muzzle[0] * PIXEL_M, muzzle[1] * PIXEL_M], dir, speed_m_s: speed, material: water };
        let e = live.blob(&n, count, dt, &|_| false);
        assert_eq!(e.count, count);
        let from = [muzzle[0] + (r + 1.0) * dir[0], muzzle[1] + (r + 1.0) * dir[1]];
        let [top, ceil, kd] = live.matter.band_m();
        let band = Band { top_px: top / PIXEL_M, ceil_px: ceil / PIXEL_M, kd_per_m: kd / (1.0 + d) };
        let walls = Walls { sim: &sim, table: &sim.table, h: (ceil / PIXEL_M) as i32 + 1 };
        let floor = WALL as f64;
        // The tick the blob is offered moves it: after tick i it is where the arc is after i ticks.
        let mut track = Vec::new();
        let mut landed = None;
        for i in 1..=(3 * sim.settings.tick_hz) {
            live.tick(dt, Input::default()).unwrap();
            let (got, _, c, low) = books(&live, water, kg);
            assert_eq!(got, count, "particles at tick {i}");
            track.push(c);
            if low < floor + 0.75 {
                landed = Some((i, c));
                break;
            }
        }
        let arc = matter_arc(&walls, from, [speed * dir[0], speed * dir[1]], dt, live.substeps.max(1), r, Some(band));
        let (ticks, at) = landed.expect("the blob never landed");
        let range = (arc.end[0] - from[0]).abs();
        let tol = 2.0f32.max(0.02 * range);
        let mut worst = 0.0f32;
        for (i, c) in track.iter().enumerate().take(ticks as usize - 1) {
            let a = arc.points[(i + 1).min(arc.points.len() - 1)];
            worst = worst.max((c[0] as f32 - a[0]).hypot(c[1] as f32 - a[1]));
        }
        let off = (at[0] as f32 - arc.end[0]).hypot(at[1] as f32 - arc.end[1]);
        let t = ticks as f32 * dt;
        println!(
            "{deg} deg at {speed} m/s: in flight the centre within {worst:.3} px of the arc; landed at {:.2} s at ({:.1}, {:.1}), the arc ends at {:.2} s at ({:.1}, {:.1}): {off:.2} px over a range of {range:.0} px (tolerance {tol:.1})",
            t, at[0], at[1], arc.t_s, arc.end[0], arc.end[1]
        );
        assert!(arc.hit, "the arc did not land");
        assert!(worst <= tol, "{deg} deg: the centre strayed {worst} px from the arc");
        assert!(off <= tol, "{deg} deg: landed {off} px from the arc's end");
        assert!((t - arc.t_s).abs() <= 2.0 * dt, "{deg} deg: landed at {t} s, the arc at {} s", arc.t_s);
    }
}

/// A stream held for half a second in zero gravity from a nozzle on the sandbox's left wall, as a muzzle is on its
/// barrel's end (pixel-game-4#191): its particles leave at the speed it was fired at. Started a pixel out, against the
/// wall's faces at rest, the projection pulled them back to under two-thirds of it; the nearest row starts clear of
/// them (`stream_clear_m`). The mean speed across within 2% of the nozzle's, for lava and water.
#[test]
fn a_stream_leaves_a_wall_at_its_speed() {
    for name in ["lava", "water"] {
        let Some((sim, mut live, dt)) = sandbox(0.0) else { return };
        let m = sim.table.id(name).unwrap().0;
        let (kg, _) = live.particle_kg(m).unwrap();
        let speed = 3.0f32;
        let n = Nozzle { at_m: [WALL as f32 * PIXEL_M, (WALL + 40) as f32 * PIXEL_M], dir: [1.0, 0.0], speed_m_s: speed, material: m };
        let mut put = 0u32;
        for _ in 0..sim.settings.tick_hz / 2 {
            let e = live.stream(3, &n, 3, dt, &|_| false);
            assert_eq!(e.refused, 0, "{name}: refused");
            put += e.count;
            live.tick(dt, Input::default()).unwrap();
        }
        live.stream_off(3);
        live.tick(dt, Input::default()).unwrap();
        let (count, p, _, _) = books(&live, m, kg);
        let vx = p[0] / (f64::from(count) * kg);
        println!("{name}: {count} particles of {put}, mean vx {vx:.3} m/s from a {speed} m/s nozzle on the wall");
        assert_eq!(count, put, "{name}: the particles in the world");
        assert!((vx / f64::from(speed) - 1.0).abs() < 0.02, "{name}: mean vx {vx} m/s, fired at {speed}");
    }
}
