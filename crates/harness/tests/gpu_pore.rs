//! ADR 0109: the pore pass hands out each cell's budgets in an order of its own, not the order the GPU's threads run
//! in, so one start gives the same world twice. A pond is placed on a dry sand bed in a box and soaks in for 3 s; both
//! runs' particles (position, velocity, material and the pore word) and the units held per 2 px cell must match bit
//! for bit, and the water in liquid particles plus the units the grains hold must be what was placed. The particles
//! are compared as sorted lists: the leavers compact the buffer in thread order, so the index is not the same twice.
//! Before ADR 0109 the first-come claims gave the gpu_sleep island 251 regions asleep one run and 236 the next.

#![cfg(feature = "gpu")]

use jp_gpu::pore::UNITS_PER_PIXEL;
use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::SceneId;
use std::collections::BTreeMap;

const ROCK: Option<[u8; 3]> = Some([96, 92, 86]);

type Particle = (u32, u32, u32, u32, u16, u32);

struct Run {
    parts: Vec<Particle>,
    cells: BTreeMap<(i32, i32), u64>,
    /// Water in liquid particles plus the units held, in units, at placing and at the end.
    books: (u64, u64),
}

fn water_in(parts: &[([f32; 4], u16)], words: &[(f32, u32)], water: u16) -> u64 {
    let liquid = parts.iter().filter(|p| p.1 == water).count() as u64;
    let held: u64 = words.iter().map(|w| u64::from(w.1 & 0x00ff_ffff)).sum();
    liquid * UNITS_PER_PIXEL as u64 + held
}

/// The world after the soak; None without a GPU.
fn soak() -> Option<Run> {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015).unwrap();
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    let sand = sim.table.id("sand").unwrap().0;
    let water = sim.table.id("water").unwrap().0;
    let mut live = match Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 400_000) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("no GPU here: {e}");
            return None;
        }
    };
    live.dry_start();
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let (x0, x1, floor, top) = (104, 224, 4, 44);
    for wall in [x0 - 4, x1] {
        live.set_ground(wall, floor, 4, 100, &vec![ROCK; 4 * 100]);
    }
    live.place(x0, floor, x1, top, sand);
    for _ in 0..hz / 2 {
        live.tick(dt, Input::default()).unwrap();
    }
    live.place(x0, top, x1, top + 20, water);
    live.tick(dt, Input::default()).unwrap();
    live.wait().unwrap();
    let start = water_in(&live.read_particles_of().unwrap(), &live.read_heat().unwrap(), water);
    for _ in 0..3 * hz {
        live.tick(dt, Input::default()).unwrap();
    }
    live.wait().unwrap();
    let (ps, ws) = (live.read_particles_of().unwrap(), live.read_heat().unwrap());
    assert_eq!(ps.len(), ws.len());
    let end = water_in(&ps, &ws, water);
    let s = sim.settings.pixel_size_m;
    let mut cells = BTreeMap::new();
    let mut parts: Vec<Particle> = ps
        .iter()
        .zip(&ws)
        .map(|((q, m), w)| {
            if *m == sand {
                let c = ((q[0] / (2.0 * s)).floor() as i32, (q[1] / (2.0 * s)).floor() as i32);
                *cells.entry(c).or_insert(0u64) += u64::from(w.1 & 0x00ff_ffff);
            }
            (q[0].to_bits(), q[1].to_bits(), q[2].to_bits(), q[3].to_bits(), *m, w.1)
        })
        .collect();
    parts.sort_unstable();
    Some(Run { parts, cells, books: (start, end) })
}

#[test]
fn the_pore_pass_gives_the_same_world_twice() {
    let Some(a) = soak() else { return };
    let Some(b) = soak() else { return };
    let wet = a.parts.iter().filter(|p| p.5 & 0x00ff_ffff != 0).count();
    let soaked = a.cells.values().sum::<u64>() as f64 / f64::from(UNITS_PER_PIXEL);
    eprintln!("{} particles, {wet} grains holding water, {soaked:.1} px of water held, books {:?}", a.parts.len(), a.books);
    assert!(wet > 100, "the pond soaks in: {wet} grains wet");
    assert_eq!(a.books.0, a.books.1, "water placed and water at the end, in units");
    assert_eq!(a.cells, b.cells, "units held per cell, run against run");
    let differ = a.parts.iter().zip(&b.parts).filter(|(x, y)| x != y).count();
    assert_eq!((a.parts.len(), differ), (b.parts.len(), 0), "particles, run against run");
}
