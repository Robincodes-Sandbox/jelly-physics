//! ADR 0138. Matched sand impacts in one plane, with every grain and pore unit counted.
#![cfg(feature = "gpu")]

use jp_gpu::pore::UNITS_PER_PIXEL;
use jp_gpu::{Input, Live};
use jp_materials::Table;
use jp_scene::start::{commands_at, new_sandbox_with};

struct Impact {
    far: [f64; 2],
    crest: f32,
    radius: f32,
}

fn impact(depth: bool) -> Option<Impact> {
    const S: f32 = 0.0375;
    let (mut sim, sc) = new_sandbox_with(280, 208, S, S, Table::builtin().unwrap()).unwrap();
    sim.settings.flatworld.on = depth;
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    let water = sim.table.id("water").unwrap().0;
    let sand = sim.table.id("sand").unwrap().0;
    let mut live = match Live::headless(288, 212, &sim.world, &sim.table, &sim.settings, 115_000) {
        Ok(v) => v,
        Err(e) if e.contains("adapter") => return None,
        Err(e) => panic!("{e}"),
    };
    live.dry_start();
    live.place(4, 4, 284, 84, water);
    let dt = 1. / sim.settings.tick_hz as f32;
    let mut out = Impact { far: [0.; 2], crest: 0., radius: 0. };
    for t in -20..=180 {
        if t == 0 {
            live.place(134, 108, 154, 128, sand);
        }
        live.tick(dt, Input::default()).unwrap();
        live.wait().unwrap();
        assert!(live.vmax < 30. && live.substeps < sim.settings.matter.max_substeps);
        if t < 0 || t % 3 != 0 {
            continue;
        }
        let samples = live.read_particles_of().unwrap();
        let held = live.read_heat().unwrap();
        let mut units = held.iter().map(|w| u64::from(w.1 & 0x00ff_ffff)).sum::<u64>();
        let mut grains = 0;
        for (q, m) in samples {
            assert!(q.iter().all(|v| v.is_finite()));
            if m == sand {
                grains += 1;
            } else {
                assert_eq!(m, water);
                units += UNITS_PER_PIXEL as u64;
                let x = q[0] / S - 144.;
                out.crest = out.crest.max(q[1] / S - 84.);
                if t >= 90 && x.abs() >= 45. {
                    out.far[usize::from(x > 0.)] += f64::from(q[2] * q[2] + q[3] * q[3]);
                }
            }
        }
        assert_eq!(grains, 400);
        assert_eq!(units, 22400 * UNITS_PER_PIXEL as u64);
        if depth {
            let (_, blocks) = live.matter.flatworld_blocks().unwrap();
            for [r, r0, _, _] in blocks {
                if r0 > 0. && r < sim.settings.world_depth_m(live.matter.cells.1) * 0.5 {
                    out.radius = out.radius.max(r / r0);
                }
            }
        }
    }
    Some(out)
}

#[test]
fn a_local_strike_spreads_both_ways_and_loses_energy_without_losing_matter() {
    let Some(plane) = impact(false) else { return };
    let deep = impact(true).unwrap();
    eprintln!("late sum v² {:?} -> {:?}, crest {} -> {} px, radius {} source radii", plane.far, deep.far, plane.crest, deep.crest, deep.radius);
    assert!(deep.radius > 2.);
    assert!(deep.crest > 2. && deep.crest < plane.crest);
    for side in 0..2 {
        assert!(deep.far[side] > 0. && deep.far[side] < 0.95 * plane.far[side]);
    }
}

#[test]
fn only_the_wet_part_of_a_mask_and_a_sample_of_the_grain_are_hidden() {
    use jp_gpu::BodyStamp;
    use jp_sim::{Command, PixelRect};
    const S: f32 = 0.015625;
    for liquid in ["water", "lava", "sand"] {
        let (mut sim, sc) = new_sandbox_with(128, 100, S, S, Table::builtin().unwrap()).unwrap();
        sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
        for (name, x0, x1, y0, y1) in [
            (liquid, 4, 120, 4, 14),
            (liquid, 4, 24, 14, 54),
            (liquid, 40, 60, 14, 54),
            ("sand", 60, 80, 14, 62),
            (liquid, 80, 96, 14, 54),
            ("rock", 96, 100, 14, 62),
            (liquid, 112, 120, 14, 54),
        ] {
            sim.edit(&Command::Fill { material: sim.table.id(name).unwrap(), rect: PixelRect { x0, y0, x1, y1 } });
        }
        let v = sc.view;
        let mut live = match Live::headless(v.w as u32, v.h as u32, &sim.world, &sim.table, &sim.settings, 12_000) {
            Ok(v) => v,
            Err(e) if e.contains("adapter") => return,
            Err(e) => panic!("{e}"),
        };
        live.show(&jp_scene::look::gpu_look(&sim, v));
        live.locate_under_liquid(Some(1));
        live.set_bodies(&[BodyStamp {
            id: 1,
            revision: 0,
            fixed: false,
            pivot_m: None,
            grain_grip: false,
            depth: jp_materials::BodyDepth::HalfWide,
            gelatin_slot: None,
            w: 16,
            h: 48,
            colours: &[Some([0, 255, 0]); 16 * 48],
            origin_m: [24. * S, 14. * S],
            cos: 1.,
            sin: 0.,
            com_m: [32. * S, 38. * S],
            v_m_s: [0., 0.],
            spin_rad_s: 0.,
            mass_kg: 1.,
            inertia_kg_m2: 1.,
        }]);
        let before = live.read_particles_of().unwrap();
        let pic = live.read_view().unwrap();
        assert_eq!(before, live.read_particles_of().unwrap());
        let rgb = |x: usize, y: usize| pic.img[y * pic.w as usize + x] & 0xffffff;
        assert_eq!(rgb(32, 58), 0x00ff00);
        assert_eq!(rgb(106, 26), live.view_origin().2 & 0xffffff);
        if liquid == "sand" {
            // ADR 0139. A dry helmet, a thin crest and a buried centre. Compare the green
            // silhouette against sand by the red channel, independent of its colour seed.
            let red = |y| rgb(32, y) & 255;
            eprintln!("sand cover, red at depth 0, 5 and 24 = {}, {}, {}", red(53), red(49), red(30));
            assert_eq!(red(53), 0);
            assert!((15..160).contains(&red(49)));
            assert!(red(30) > 160);
            assert!((5..20).contains(&(20..44).filter(|&y| rgb(24, y) & 255 < 90).count()));
            continue;
        }
        let pool = rgb(47, 30);
        let through = (60..80).filter(|&x| rgb(x, 30) != pool).count();
        eprintln!("{liquid} visible grains {through}, pool {pool:x}, sprite {:x}", rgb(32, 30));
        assert_ne!(rgb(32, 30), 0x00ff00);
        if liquid == "lava" {
            assert_eq!(rgb(32, 30), pool);
            assert!((1..16).contains(&through));
            let dashes = (20..44).filter(|&y| rgb(24, y) != rgb(32, y)).count();
            assert!((5..20).contains(&dashes));
        } else {
            assert_ne!(rgb(32, 30), pool);
            assert_eq!(through, 20);
        }
    }
}

// Interleave two sources while the GPU compacts the packed array. Count each
// material independently so a stale route on a reused slot cannot hide a swap.
#[test]
fn depth_flux_accounts_for_each_pour_and_excludes_the_existing_bed() {
    const S: f32 = 0.015;
    let (mut sim, sc) = new_sandbox_with(152, 136, S, S, Table::builtin().unwrap()).unwrap();
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    let water = sim.table.id("water").unwrap().0;
    let honey = sim.table.id("honey").unwrap().0;
    let mut live = match Live::headless(160, 140, &sim.world, &sim.table, &sim.settings, 20_000) {
        Ok(v) => v,
        Err(e) if e.contains("adapter") => return,
        Err(e) => panic!("{e}"),
    };
    live.dry_start();
    live.place(4, 4, 156, 14, water);
    let dt = 1. / sim.settings.tick_hz as f32;
    for t in 0..348 {
        let (x, material) = if t % 24 < 12 { (55., water) } else { (105., honey) };
        let input = Input { x, y: 32., pour: t < 96, width_px: 24, material, ..Input::default() };
        live.tick(dt, input).unwrap();
        live.wait().unwrap();
        assert!(live.vmax < 30. && live.substeps < sim.settings.matter.max_substeps);
        if t == 12 {
            assert_eq!(live.depth_outflow(water), 0);
        }
    }
    let particles = live.read_particles_of().unwrap();
    for (material, initial, limit) in [(water, 1520, 576), (honey, 0, 384)] {
        let left = particles.iter().filter(|(_, m)| *m == material).count() as u32;
        let depth = live.depth_outflow(material);
        assert!((limit / 2..=limit).contains(&depth), "material {material} in depth {depth}");
        assert_eq!(left + depth, initial + 1152);
    }
    live.reset();
    assert_eq!(live.depth_outflow(water) + live.depth_outflow(honey), 0);
}
