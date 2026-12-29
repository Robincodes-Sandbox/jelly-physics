//! Bodies at the speed limit into walls, the floor, a thin line at rest and each other (pixel-game-4#515): nothing may
//! pass through, whatever its size or where in a pixel the tick ends.

use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SANDBOX_W, SceneId, WALL};
use jp_sim::{Command, Sim};

const S: f32 = 0.015;
/// The viewer's limit on a body's rim speed, m/s.
const LIMIT: f32 = 18.0;
/// Speck, short line, long line both ways, box, big box: width and height, px.
const SIZES: [(i32, i32); 7] = [(1, 1), (3, 3), (12, 1), (1, 40), (40, 1), (12, 12), (40, 40)];

fn sandbox() -> Sim {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, S).unwrap();
    let c: Vec<Command> = commands_at(&sc, 0);
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    sim
}

fn add(sim: &mut Sim, material: &str, x: i32, y: i32, (w, h): (i32, i32)) -> u32 {
    let m = sim.table.id(material).unwrap();
    sim.add_shape(m, x, y, w, h, &vec![true; (w * h) as usize]).unwrap()
}

fn step(sim: &mut Sim) {
    let dt = 1.0 / sim.settings.tick_hz as f32;
    sim.bodies.step(&sim.world, &sim.table, &sim.settings, dt);
    sim.bodies.limit_rim_speed(S, LIMIT);
}

/// A body's centre of mass, px.
fn at(sim: &Sim, id: u32) -> Option<[f32; 2]> {
    let (b, p) = sim.bodies.iter().find(|(b, _)| b.id == id)?;
    let (cx, cy) = (b.mass.com_m[0] as f32, b.mass.com_m[1] as f32);
    Some([(p.x_m + cx * p.cos - cy * p.sin) / S, (p.y_m + cx * p.sin + cy * p.cos) / S])
}

fn kick(sim: &mut Sim, id: u32, v: [f32; 2]) {
    let dt = 1.0 / sim.settings.tick_hz as f32;
    sim.bodies.kick(id, v, 0.0, 0.0, dt);
}

#[test]
fn a_fast_body_stays_inside_the_walls_and_floor() {
    let mut out = Vec::new();
    for size in SIZES {
        for (name, dir) in [("left", [-1.0, 0.0]), ("right", [1.0, 0.0]), ("floor", [0.0, -1.0]), ("corner", [-0.7, -0.7])] {
            for shift in 0..12 {
                let mut sim = sandbox();
                let id = add(&mut sim, "steel", WALL + 150 + shift, WALL + 60 + shift, size);
                kick(&mut sim, id, [LIMIT * dir[0], LIMIT * dir[1]]);
                let mut worst = 0.0f32;
                for _ in 0..90 {
                    step(&mut sim);
                    let Some([x, y]) = at(&sim, id) else {
                        worst = f32::INFINITY;
                        break;
                    };
                    let (l, r) = (WALL as f32, (WALL + SANDBOX_W) as f32);
                    worst = worst.max(l - x).max(x - r).max(l - y);
                }
                if worst > 0.5 || worst.is_nan() {
                    out.push(format!("{size:?} at the {name}, shift {shift}: centre {worst:.1} px inside"));
                }
            }
        }
    }
    assert!(out.is_empty(), "{} of {}:\n{}", out.len(), SIZES.len() * 48, out.join("\n"));
}

#[test]
fn a_fast_body_does_not_pass_through_a_line_at_rest() {
    let mut out = Vec::new();
    for size in SIZES {
        for shift in 0..12 {
            let mut sim = sandbox();
            // A table: a wood line one pixel thick on two posts.
            let mid = WALL + SANDBOX_W / 2;
            add(&mut sim, "steel", mid - 60, WALL, (10, 30));
            add(&mut sim, "steel", mid + 50, WALL, (10, 30));
            let line = add(&mut sim, "wood", mid - 60, WALL + 30, (120, 1));
            for _ in 0..60 {
                step(&mut sim);
            }
            let id = add(&mut sim, "wood", mid - size.0 / 2, WALL + 90 + shift, size);
            kick(&mut sim, id, [0.0, -LIMIT]);
            let mut through = false;
            for _ in 0..12 {
                step(&mut sim);
                let (Some(a), Some(b)) = (at(&sim, id), at(&sim, line)) else { panic!("lost") };
                through |= a[1] < b[1] - 1.0 && (a[0] - b[0]).abs() < 45.0;
            }
            if through {
                out.push(format!("{size:?} shift {shift}"));
            }
        }
    }
    assert!(out.is_empty(), "{} of {} went through:\n{}", out.len(), SIZES.len() * 12, out.join("\n"));
}

#[test]
fn two_fast_bodies_head_on_do_not_swap_sides() {
    let mut out = Vec::new();
    for size in SIZES {
        for shift in 0..12 {
            let mut sim = sandbox();
            let mid = WALL + SANDBOX_W / 2;
            let a = add(&mut sim, "wood", mid - 90, WALL + 100, size);
            let b = add(&mut sim, "wood", mid + 50 + shift, WALL + 100, size);
            kick(&mut sim, a, [LIMIT, 0.0]);
            kick(&mut sim, b, [-LIMIT, 0.0]);
            let mut swapped = false;
            for _ in 0..12 {
                step(&mut sim);
                swapped |= at(&sim, a).unwrap()[0] > at(&sim, b).unwrap()[0] + 1.0;
            }
            if swapped {
                out.push(format!("{size:?} shift {shift}"));
            }
        }
    }
    assert!(out.is_empty(), "{} of {} went through:\n{}", out.len(), SIZES.len() * 12, out.join("\n"));
}
