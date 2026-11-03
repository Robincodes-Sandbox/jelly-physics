//! The twin of kaigen-game-1's jp_scene.c dam break: the same closed box and water column, stepped at 60 Hz, with the
//! same stats printed at the same frames, so the Kaigen port's series can be diffed against this one.
use jp_materials::{Settings, Table};
use jp_world::{Pixel, Spawn, World};

const W: i32 = 192;
const H: i32 = 128;
const WALL: i32 = 8;

fn main() -> Result<(), String> {
    let table = Table::builtin().map_err(|e| e.0)?;
    let settings = Settings::builtin().map_err(|e| e.0)?;
    let s = settings.pixel_size_m;
    let rock = table.id("rock").ok_or("no rock")?;
    let water = table.id("water").ok_or("no water")?;
    let mass = table.get(water).ok_or("no water")?.pixel_mass_kg(s);
    let mut world = World::default();
    for y in 0..H {
        for x in 0..W {
            if !(WALL..H - WALL).contains(&y) || !(WALL..W - WALL).contains(&x) {
                world.set_pixel(x, y, Pixel { material: rock, ..Pixel::default() });
            }
        }
    }
    for k in 0..64 * 80u32 {
        let (px, py) = (WALL + (k % 64) as i32, WALL + (k / 64) as i32);
        let seed = (k.wrapping_mul(2654435761) >> 24) as u8;
        world.particles.push(Spawn {
            x_m: (px as f32 + 0.5) * s,
            y_m: (py as f32 + 0.5) * s,
            vx_m_s: 0.0,
            vy_m_s: 0.0,
            mass_kg: mass,
            material: water,
            seed,
            enthalpy_j_kg: 0.0,
            moisture: 0.0,
        });
    }
    let mut gpu = jp_gpu::GpuMatter::new(&world, &table, &settings)?;
    println!("cells {:?}, {} levels, {} particles, {} dispatches a substep", gpu.grid(), gpu.levels, gpu.particles(), gpu.dispatches_per_substep());
    for frame in 1..=300u32 {
        let st = gpu.step(1.0 / 60.0)?;
        if frame == 1 || frame % 30 == 0 {
            gpu.read_particles(&mut world.particles)?;
            let p = &world.particles;
            let (mut sx, mut sy, mut lo, mut hi, mut right, mut out, mut bad) = (0.0f32, 0.0f32, 1e30f32, -1e30f32, -1e30f32, 0u32, 0u32);
            for k in 0..p.len() {
                let (x, y) = (p.x_m[k] / s, p.y_m[k] / s);
                if !x.is_finite() || !y.is_finite() {
                    bad += 1;
                    continue;
                }
                if x < WALL as f32 || x > (W - WALL) as f32 || y < WALL as f32 || y > (H - WALL) as f32 {
                    out += 1;
                }
                sx += x;
                sy += y;
                lo = lo.min(y);
                hi = hi.max(y);
                right = right.max(x);
            }
            let n = (p.len() as u32 - bad).max(1) as f32;
            println!(
                "frame {frame}: {} substeps, vmax {:.2} m/s, mean px ({:.1}, {:.1}), y {lo:.1} to {hi:.1}, front x {right:.1}, {out} outside, {bad} not finite",
                st.substeps,
                st.max_speed_m_s,
                sx / n,
                sy / n
            );
        }
    }
    Ok(())
}
