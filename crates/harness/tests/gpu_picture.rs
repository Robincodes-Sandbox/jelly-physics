//! ADR 0032: the GPU view draws the particles as `jp_render::render` draws them, pixel for pixel. Each start runs a
//! second on the GPU, half of it pouring by the CPU's rule; the particles are read back and drawn on the CPU, and the
//! GPU's own picture must match. Ties at the surface threshold may round apart: the fixed-point sum against the
//! CPU's float one.

#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live, Rows};
use jp_harness::twin;
use jp_render::render;
use jp_world::{Particles, Spawn};

/// Pixels of the view that differ, pixels the CPU drew as liquid, the view's size and the particles poured, pouring
/// `material` (zero for water); None without a GPU.
fn mismatch(i: u32, ticks: u32, material: u16) -> Option<(usize, usize, usize, usize)> {
    let (mut sim, scene) = twin::start(i, false).unwrap();
    let v = scene.view;
    let mut live = match Live::headless(v.w as u32, v.h as u32, &sim.world, &sim.table, &sim.settings, 200_000) {
        Ok(l) => l,
        Err(_) => return None,
    };
    live.show(&jp_harness::look::gpu_look(&sim, v));
    let dt = 1.0 / sim.settings.tick_hz as f32;
    let rows = Rows { x: v.x0 + v.w as i32 / 3, y: v.y0 + v.h as i32 * 3 / 4, width: 24, rows_per_s: 60.0 };
    for t in 0..ticks {
        let input = Input { rows: (t < ticks / 2).then_some(rows), material, ..Input::default() };
        live.tick(dt, input).unwrap();
    }
    live.request_particles(0);
    let (parts, words) = loop {
        if let Some((_, p, w)) = live.take_particles() {
            break (p, w);
        }
        std::thread::yield_now();
    };
    let held = live.read_heat().unwrap();
    let (w, h, gpu) = live.capture().unwrap();
    assert_eq!((w as usize, h as usize), (v.w, v.h));
    let water = sim.table.id("water").unwrap();
    let poured = words.iter().filter(|w| w.0 == material).count();
    sim.world.particles = Particles::default();
    for (k, (p, (m, seed))) in parts.into_iter().zip(words).enumerate() {
        let moisture = held.get(k).map_or(0.0, |s| jp_gpu::pore::theta(s.1));
        let material = jp_materials::MaterialId(m);
        let mass = sim.table.get(material).unwrap().pixel_mass_kg(sim.settings.pixel_size_m);
        let e = Spawn { x_m: p[0], y_m: p[1], vx_m_s: p[2], vy_m_s: p[3], mass_kg: mass, material, seed, enthalpy_j_kg: 0.0, moisture };
        sim.world.particles.push(e);
    }
    let cpu = render(&sim.snapshot(), &sim.table, v).rgba;
    let bad = cpu.as_chunks::<4>().0.iter().zip(gpu.as_chunks::<4>().0).filter(|(a, b)| a[..3] != b[..3]).count();
    let liquid = sim.table.get(water).unwrap();
    let ramp: Vec<[u8; 3]> = (0..v.h).map(|d| jp_render::liquid_rgb(liquid, d, sim.settings.pixel_size_m)).collect();
    let wet = cpu.as_chunks::<4>().0.iter().filter(|a| ramp.iter().any(|c| a[..3] == c[..])).count();
    Some((bad, wet, v.w * v.h, poured))
}

#[test]
fn gpu_picture_matches_cpu_renderer() {
    for (i, name) in twin::STARTS.iter().enumerate() {
        let Some((bad, wet, n, _)) = mismatch(i as u32, 60, 0) else { return };
        eprintln!("{name}: {bad} of {n} pixels differ, {wet} liquid");
        assert!(wet * 200 > n, "{name}: only {wet} of {n} pixels are liquid, too few to judge");
        assert!(bad * 2000 <= n, "{name}: {bad} of {n} pixels differ from the CPU renderer");
    }
}

/// ADR 0038: grains poured into still water are drawn one pixel each in their seeded colour, over the liquid, as the
/// CPU draws them.
#[test]
fn gpu_grains_match_cpu_renderer() {
    let (sim, _) = twin::start(0, false).unwrap();
    for name in ["sand", "gravel"] {
        let id = sim.table.id(name).unwrap().0;
        let Some((bad, wet, n, poured)) = mismatch(0, 60, id) else { return };
        eprintln!("{name} into {}: {poured} grains, {bad} of {n} pixels differ, {wet} liquid", twin::STARTS[0]);
        assert!(poured >= 200, "{name}: only {poured} grains poured");
        assert!(bad * 2000 <= n, "{name}: {bad} of {n} pixels differ from the CPU renderer");
    }
}

#[test]
fn sealed_liquid_borrows_colour_through_the_full_seam_reach() {
    use jp_materials::Table;
    use jp_scene::start::{commands_at, new_sandbox_with};
    use jp_sim::{Command, PixelRect};

    // A binary-exact pixel size puts the outboard horizontal splats at exactly zero weight.
    let s = 0.015625;
    let (mut sim, sc) = new_sandbox_with(120, 120, s, s, Table::builtin().unwrap()).unwrap();
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    let rock = sim.table.id("rock").unwrap();
    let water = sim.table.id("water").unwrap();
    sim.edit(&Command::Fill { material: rock, rect: PixelRect { x0: 17, x1: 31, y0: 14, y1: 15 } });
    for y in 8..=10 {
        for x in 17..31 {
            sim.world.particles.push(Spawn {
                x_m: (x as f32 + 0.5) * s,
                y_m: (y as f32 + 0.25) * s,
                vx_m_s: 0.0,
                vy_m_s: 0.0,
                mass_kg: sim.table.get(water).unwrap().pixel_mass_kg(s),
                material: water,
                seed: 0,
                enthalpy_j_kg: 0.0,
                moisture: 0.0,
            });
        }
    }
    let v = sc.view;
    let Ok(mut live) = Live::headless(v.w as u32, v.h as u32, &sim.world, &sim.table, &sim.settings, 1024) else {
        return;
    };
    live.show(&jp_harness::look::gpu_look(&sim, v));
    let pic = live.read_view().unwrap();
    let c = 13 * pic.w as usize + 24;
    assert_ne!(pic.flags[c] & 2, 0, "fixture has a sealed seam");
    assert_eq!(pic.liquid[10 * pic.w as usize + 31], 0, "zero-weight splats do not name a material");
    assert_eq!((pic.flags[c] >> 14) & 63, u32::from(water.0), "the seam draws as water");
    assert_ne!(pic.img[c] & 0xff_ffff, live.view_origin().2 & 0xff_ffff);

    let cpu = render(&sim.snapshot(), &sim.table, v).rgba;
    let sample = ((v.h - 1 - 13) * v.w + 24) * 4;
    assert_eq!(cpu[sample..sample + 3], pic.img[c].to_le_bytes()[..3]);
}
