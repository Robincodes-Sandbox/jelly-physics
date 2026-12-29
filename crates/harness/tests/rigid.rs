//! The rigid spike (brief 11.1 item 3, ADR 0017), at the 1.5 cm play pixel. Each check is a law with its number:
//! stacks at rest stay put, a block tips at the force statics gives, a stack loaded along its height falls as one,
//! a fast body does not pass through a thin one, and a run repeats bit for bit.

use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SceneId, WALL};
use jp_sim::{Command, Launch, PixelRect, Sim};

const S: f32 = 0.015;

fn sandbox() -> Sim {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, S).unwrap();
    sim.advance(&commands_at(&sc, 0));
    sim
}

fn body(sim: &Sim, name: &str, x0: i32, y0: i32, w: i32, h: i32) -> Command {
    let material = sim.table.id(name).unwrap();
    Command::Body { material, rect: PixelRect { x0, y0, x1: x0 + w, y1: y0 + h }, launch: Launch::default() }
}

/// Every body's centre of mass in pixels and its tilt as the sine of its angle, in creation order.
fn centres(sim: &Sim) -> Vec<(f32, f32, f32)> {
    sim.bodies
        .iter()
        .map(|(b, p)| {
            let (cx, cy) = (b.mass.com_m[0] as f32, b.mass.com_m[1] as f32);
            ((p.x_m + cx * p.cos - cy * p.sin) / S, (p.y_m + cx * p.sin + cy * p.cos) / S, p.sin)
        })
        .collect()
}

fn run(sim: &mut Sim, ticks: u32) {
    for _ in 0..ticks {
        sim.advance(&[]);
    }
}

/// Brief 11.1: a 20-box stack stands for 60 s. Boxes 8 px (12 cm) of rock, placed touching.
#[test]
fn a_stack_of_twenty_stands_for_a_minute() {
    let mut sim = sandbox();
    let boxes: Vec<Command> = (0..20).map(|i| body(&sim, "rock", 200, WALL + 8 * i, 8, 8)).collect();
    sim.advance(&boxes);
    let start = centres(&sim);
    run(&mut sim, 60 * 60);
    let end = centres(&sim);
    for (i, (a, b)) in start.iter().zip(&end).enumerate() {
        assert!((a.0 - b.0).abs() < 0.5, "box {i} moved {} px sideways", b.0 - a.0);
        assert!((a.1 - b.1).abs() < 0.5, "box {i} sank {} px", a.1 - b.1);
        assert!(b.2.abs() < 0.01, "box {i} tilted, sin {}", b.2);
    }
    assert!(sim.bodies.iter().all(|(_, p)| p.sleeping), "the stack is at rest, so it sleeps");
}

/// Brief 11.1: a 100-box pyramid stands. Fourteen rows (105 boxes), 1 px gaps, each row offset half a box.
#[test]
fn a_pyramid_of_a_hundred_and_five_stands() {
    let mut sim = sandbox();
    let mut boxes = Vec::new();
    for row in 0..14 {
        for i in 0..14 - row {
            boxes.push(body(&sim, "rock", 100 + row * 9 / 2 + i * 9, WALL + row * 8, 8, 8));
        }
    }
    sim.advance(&boxes);
    let start = centres(&sim);
    run(&mut sim, 20 * 60);
    let end = centres(&sim);
    let worst = start.iter().zip(&end).map(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1)).fold(0.0f32, f32::max);
    assert!(worst < 1.0, "a box moved {worst} px");
}

/// A tall block pushed at its top edge tips when the push's moment about the far bottom corner beats its weight's:
/// F h = m g w / 2. Below that it stands; above it falls without sliding (rock on rock, mu 0.65 > w / 2h).
#[test]
fn a_tall_block_tips_at_the_static_threshold() {
    for (factor, falls) in [(0.9f32, false), (1.1, true)] {
        let mut sim = sandbox();
        let (w, h) = (8, 64);
        sim.advance(&[body(&sim, "rock", 200, WALL, w, h)]);
        let m = sim.bodies.iter().next().map(|(b, _)| b.mass.mass_kg as f32).unwrap();
        let tip = m * sim.settings.gravity_m_s2 * w as f32 / (2.0 * h as f32);
        let top = ((200 * 2 + w) as f32 / 2.0 * S, (WALL + h) as f32 * S - S / 2.0);
        sim.advance(&[Command::Push { x_m: top.0, y_m: top.1, fx_n: factor * tip, fy_n: 0.0, duration_ticks: 240 }]);
        let corner0 = (200 + w) as f32;
        let mut slid = 0.0f32;
        for _ in 0..240 {
            sim.advance(&[]);
            let (_, p) = sim.bodies.iter().next().unwrap();
            // The bottom-right corner while it is still the pivot.
            if p.sin.abs() < 0.5 {
                slid = slid.max(((p.x_m + w as f32 * S * p.cos) / S - corner0).abs());
            }
        }
        let tilt = sim.bodies.iter().next().unwrap().1.sin;
        if falls {
            assert!(tilt < -0.7, "at {factor} of the threshold it should fall; sin {tilt}");
            assert!(slid < 1.0, "the pivot slid {slid} px");
        } else {
            assert!(tilt.abs() < 0.02, "at {factor} of the threshold it should stand; sin {tilt}");
        }
    }
}

/// Brief 11.1: a tall stack topples as one. Loaded evenly along its height (a board pushed against its side, or
/// wind), the bottom joint has the largest moment arm, so the stack tips there first and the joints above stay shut:
/// every block keeps the bottom block's tilt.
#[test]
fn a_stack_loaded_along_its_height_topples_as_one() {
    let mut sim = sandbox();
    let (n, w, h) = (8, 8, 16);
    let blocks: Vec<Command> = (0..n).map(|i| body(&sim, "rock", 200, WALL + h * i, w, h)).collect();
    sim.advance(&blocks);
    let m = sim.bodies.iter().next().map(|(b, _)| b.mass.mass_kg as f32).unwrap();
    // The whole stack tips at f per block = m g w / (n h); the joint k blocks from the top needs n / k times that.
    let f = 1.5 * m * sim.settings.gravity_m_s2 * w as f32 / (n * h) as f32;
    let pushes: Vec<Command> = (0..n)
        .map(|i| Command::Push {
            x_m: (200.0 + w as f32 / 2.0) * S,
            y_m: (WALL + h * i) as f32 * S + h as f32 * S / 2.0,
            fx_n: f,
            fy_n: 0.0,
            duration_ticks: 600,
        })
        .collect();
    sim.advance(&pushes);
    let mut seen = false;
    for _ in 0..600 {
        sim.advance(&[]);
        let c = centres(&sim);
        let base = c[0].2;
        if base < -0.34 {
            // 20 degrees at the base.
            let worst = c.iter().map(|b| (b.2 - base).abs()).fold(0.0f32, f32::max);
            assert!(worst < 0.035, "a joint opened: tilt differs by sin {worst} at 20 degrees");
            seen = true;
            break;
        }
    }
    assert!(seen, "the stack never reached 20 degrees");
}

/// Brief 11.1: a fast bullet does not pass through a thin plank. A 2 px rock at 100 m/s, 110 px a tick, onto a
/// 2 px wood plank on two posts.
#[test]
fn a_bullet_does_not_pass_through_a_plank() {
    let mut sim = sandbox();
    let rock = sim.table.id("rock").unwrap();
    let post = |x0| Command::Fill { material: rock, rect: PixelRect { x0, y0: WALL, x1: x0 + 4, y1: WALL + 40 } };
    sim.advance(&[post(170), post(226), body(&sim, "wood", 168, WALL + 40, 64, 2)]);
    run(&mut sim, 30);
    let wood_y = centres(&sim)[0].1;
    let bullet = Command::Body {
        material: rock,
        rect: PixelRect { x0: 199, y0: WALL + 150, x1: 201, y1: WALL + 152 },
        launch: Launch { vx_m_s: 0.0, vy_m_s: -100.0, spin_rad_s: 0.0 },
    };
    sim.advance(&[bullet]);
    let mut sank = 0.0f32;
    for t in 0..60 {
        sim.advance(&[]);
        let c = centres(&sim);
        assert!(c[1].1 > c[0].1, "tick {t}: the bullet is at {} px, the plank at {} px", c[1].1, c[0].1);
        sank = sank.max(wood_y - c[0].1);
    }
    // Struck at 4 N s, the plank leaves the posts at about 18 m/s, 20 px a tick; it must not pass into them either.
    assert!(sank < 1.0, "the plank sank {sank} px into its posts");
}

/// A run repeats bit for bit; across native and wasm, `jp hash 4` against `tools/wasm-hash.mjs 4`.
#[test]
fn a_tumbling_run_repeats() {
    let hash = || {
        let (mut sim, sc) = new_sim(SceneId::Topple, S).unwrap();
        for t in 0..300 {
            sim.advance(&commands_at(&sc, t));
        }
        sim.hash()
    };
    assert_eq!(hash(), hash());
}

/// The hand is a person's strength, 300 N: it lifts a stone held at its top, and a 60 px rock cube (33 kg, 322 N of
/// weight) does not leave the floor.
#[test]
fn the_hand_lifts_a_stone_but_not_a_boulder() {
    for (side, lifts) in [(8, true), (60, false)] {
        let mut sim = sandbox();
        sim.advance(&[body(&sim, "rock", 200, WALL, side, side)]);
        let top = ((200.0 + side as f32 / 2.0) * S, (WALL + side) as f32 * S - S / 2.0);
        sim.advance(&[Command::Grab { x_m: top.0, y_m: top.1 }, Command::Hand { x_m: top.0, y_m: top.1 + 0.3 }]);
        run(&mut sim, 60);
        let rise = (centres(&sim)[0].1 - (WALL as f32 + side as f32 / 2.0)) * S;
        if lifts {
            assert!((rise - 0.3).abs() < 0.03, "the stone should hang at the hand, 0.3 m up; it rose {rise} m");
        } else {
            assert!(rise.abs() < 0.005, "the boulder should stay down; it rose {rise} m");
        }
        sim.advance(&[Command::Release]);
        run(&mut sim, 60);
        let fell = (centres(&sim)[0].1 - (WALL as f32 + side as f32 / 2.0)) * S;
        assert!(fell.abs() < 0.01, "released, it is back on the floor; {fell} m up");
    }
}

/// A box sliding on the floor stops at v^2 / (2 mu g), rock on rock mu = tan 33 degrees, and keeps flat on the way:
/// the ground is built per chunk (64 px), and the slide crosses two chunk seams, which must not catch it.
#[test]
fn a_sliding_box_stops_where_friction_says() {
    let mut sim = sandbox();
    let v = 5.0f32;
    let rock = sim.table.id("rock").unwrap();
    sim.advance(&[Command::Body {
        material: rock,
        rect: PixelRect { x0: 40, y0: WALL, x1: 48, y1: WALL + 8 },
        launch: Launch { vx_m_s: v, vy_m_s: 0.0, spin_rad_s: 0.0 },
    }]);
    // Measured from the launch point: the body is stepped in the tick it is added.
    let (x0, y0) = (44.0, WALL as f32 + 4.0);
    let mu = (33.0f32).to_radians().tan();
    let expect = v * v / (2.0 * mu * sim.settings.gravity_m_s2) / S;
    let (mut lift, mut tilt) = (0.0f32, 0.0f32);
    for _ in 0..120 {
        sim.advance(&[]);
        let c = centres(&sim)[0];
        lift = lift.max((c.1 - y0).abs());
        tilt = tilt.max(c.2.abs());
    }
    let slid = centres(&sim)[0].0 - x0;
    assert!((slid / expect - 1.0).abs() < 0.03, "slid {slid} px, friction says {expect} px");
    assert!(lift < 0.2, "the box left the floor by {lift} px");
    assert!(tilt < 0.01, "the box tipped, sin {tilt}");
}

/// pixel-game-4#219: a push that arrives late moves the body by what it would have moved it since it was due, and
/// that move stops at the ground. The trace's grenade: at rest on the floor, two late pushes of -0.4 and -0.3 m/s six
/// frames late (4.7 px), which put it inside the 8 px floor; the solver pushed it out through the bottom and it was
/// removed as outflow. Here the box stays on the floor, a box beside the wall kicked into it late stays outside it,
/// one kicked late through open air still moves by the whole of it, v times the lateness, and so does one kicked
/// along the floor across a chunk seam (x 256 px, where two ground rectangles meet).
#[test]
fn a_late_push_into_the_ground_stops_at_the_ground() {
    let (side, dt, late) = (12, 1.0f32 / 60.0, 6.0f32 / 60.0);
    let mut sim = sandbox();
    sim.advance(&[
        body(&sim, "rock", 200, WALL, side, side),
        body(&sim, "rock", WALL + 1, WALL + 100, side, side),
        body(&sim, "rock", 300, WALL + 100, side, side),
        body(&sim, "rock", 240, WALL, side, side),
    ]);
    run(&mut sim, 60);
    let ids: Vec<u32> = sim.bodies.iter().map(|(b, _)| b.id).collect();
    // The boxes in the air are held there, so only the late moves count: the kicks below and a lift against gravity.
    let hold = |sim: &mut Sim| {
        for id in &ids[1..3] {
            let (b, p) = sim.bodies.get(*id).unwrap();
            let (m, g) = (b.mass.mass_kg as f32, sim.settings.gravity_m_s2);
            let (dvx, dvy) = (-p.vx_m_s, -p.vy_m_s);
            sim.bodies.add_wrench(*id, [m * dvx / dt, m * (g + dvy / dt)], 0.0);
        }
    };
    hold(&mut sim);
    sim.advance(&[]);
    let before = centres(&sim);
    sim.bodies.kick(ids[0], [0.0, -0.4], 0.0, late, dt);
    sim.bodies.kick(ids[0], [0.0, -0.3], 0.0, late, dt);
    sim.bodies.kick(ids[1], [-1.0, 0.0], 0.0, late, dt);
    sim.bodies.kick(ids[2], [-1.0, 0.0], 0.0, late, dt);
    sim.bodies.kick(ids[3], [1.0, 0.0], 0.0, late, dt);
    let moved = (centres(&sim)[2].0 - before[2].0) * S;
    assert!((moved + 1.0 * late).abs() < 1e-4, "through open air the late move is whole: {moved} m against {}", -late);
    let slid = (centres(&sim)[3].0 - before[3].0) * S;
    assert!((slid - 1.0 * late).abs() < 1e-4, "along the floor across a seam the late move is whole: {slid} m against {late}");
    for t in 0..30 {
        sim.advance(&[]);
        assert_eq!(sim.bodies.len(), 4, "tick {t}: a box was lost");
        let c = centres(&sim);
        let low = WALL as f32 + side as f32 / 2.0 - 0.5;
        assert!(c[0].1 > low, "tick {t}: the floor box is at {} px, the floor's top {WALL}", c[0].1);
        let left = WALL as f32 + side as f32 / 2.0 - 0.5;
        assert!(c[1].0 > left, "tick {t}: the wall box is at {} px, the wall's face {WALL}", c[1].0);
    }
}

/// Pixel centres of one body inside another, over all pairs.
fn shared_px(sim: &Sim) -> usize {
    let all: Vec<_> = sim.bodies.iter().collect();
    let mut n = 0;
    for (i, (a, p)) in all.iter().enumerate() {
        for (_, (b, q)) in all.iter().enumerate().filter(|(j, _)| *j != i) {
            for (u, v) in (0..a.mask.h).flat_map(|v| (0..a.mask.w).map(move |u| (u, v))).filter(|&(u, v)| a.mask.at(u, v) != 0) {
                let (lx, ly) = ((u as f32 + 0.5) * S, (v as f32 + 0.5) * S);
                let (dx, dy) = (p.x_m + lx * p.cos - ly * p.sin - q.x_m, p.y_m + lx * p.sin + ly * p.cos - q.y_m);
                let (x, y) = ((dx * q.cos + dy * q.sin) / S, (-dx * q.sin + dy * q.cos) / S);
                n += usize::from(b.mask.at(x.floor() as i32, y.floor() as i32) != 0);
            }
        }
    }
    n
}

/// ADR 0170: boxes with a ragged side fall 2 m on each other and come to rest beside each other, not inside. Their
/// contact shape is slabs a pixel thick, so a box that is a pixel deep before its contact is found is held there.
#[test]
fn ragged_boxes_that_fall_together_do_not_end_inside_each_other() {
    let (w, h) = (12, 12);
    let on: Vec<bool> = (0..w * h).map(|i| i % w != w - 1 || (i / w) % 2 == 0).collect();
    let shared = |ahead: Option<f32>| {
        let mut sim = sandbox();
        if let Some(px) = ahead {
            sim.settings.bodies.contact_ahead_px = px;
        }
        let wood = sim.table.id("wood").unwrap();
        for i in 0..5 {
            sim.add_shape(wood, 300, WALL + 4 + i * 45, w, h, &on).unwrap();
        }
        run(&mut sim, 5 * 60);
        assert_eq!(sim.bodies.len(), 5);
        shared_px(&sim)
    };
    let (without, with) = (shared(Some(0.0)), shared(None));
    println!("pixels shared: {without} without looking ahead, {with} with");
    assert!(without > 0, "the drop no longer shows the fault");
    assert_eq!(with, 0);
}
