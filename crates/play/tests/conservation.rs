//! Momentum and energy across hits (ADR 0066, Measures): with gravity off, what a round started with is what is still
//! flying plus everything the ledger holds, every tick; the kinetic energy handed out as motion is never more than the
//! energy lost; no grid pixel is handed a speed over `v_solver`; and ten thousand random hits stay finite.

mod common;
use common::{Grid, PIXELS_M, TICK_S, flying, projectile};
use jp_play::guns::builtin_all;
use jp_play::{Body, Draws, Flight, Handoff, Ledger};

/// Sand, water, packed sand, steel and concrete side by side under air, `w` by `h` px.
fn world(s: f32, gravity: f32) -> Grid {
    let mut g = Grid::new(240, 120, s, gravity);
    g.fill("sand", (0, 0), (60, 60));
    g.fill("water", (60, 0), (110, 60));
    g.fill("packed sand", (110, 0), (160, 60));
    g.fill("concrete", (160, 0), (200, 60));
    g.fill("steel", (200, 0), (240, 60));
    g
}

struct Run {
    worst: f64,
    over_energy: usize,
    ledger: Ledger,
}

/// `shots` of (projectile, from, velocity) fired together, ticked until nothing flies (60 ticks at most), the
/// momentum residual checked every tick.
fn run(g: &mut Grid, shots: &[(&str, (f32, f32), [f32; 2])]) -> Run {
    let mut f = Flight::default();
    let mut h = Handoff::default();
    let mut draws = Draws::new(3);
    let mut p0 = [0.0f64; 2];
    for (i, &(name, at, v)) in shots.iter().enumerate() {
        let b = Body::of(&projectile(name), i as i64 + 1, at, v);
        let q = b.momentum();
        p0[0] += f64::from(q[0]);
        p0[1] += f64::from(q[1]);
        f.bodies.push(b);
    }
    let size = p0[0].hypot(p0[1]).max(shots.iter().map(|&(n, _, v)| f64::from(projectile(n).mass_kg * v[0].hypot(v[1]))).sum());
    let mut out = Run { worst: 0.0, over_energy: 0, ledger: Ledger::default() };
    for _ in 0..60 {
        h.begin();
        f.step(g, &mut h, &mut draws, &[], TICK_S);
        h.resolve(g);
        f.lifted(&h, g.pixel_m);
        if h.ledger.moving_j > h.ledger.lost_j * (1.0 + 1e-4) + 1e-6 {
            eprintln!("energy: moving {} J against lost {} J, lifted {}", h.ledger.moving_j, h.ledger.lost_j, h.ledger.lifted);
            out.over_energy += 1;
        }
        let (fl, t) = (flying(&f), h.total.total());
        let r = (p0[0] - fl[0] - t[0]).hypot(p0[1] - fl[1] - t[1]) / size;
        out.worst = out.worst.max(r);
        if f.bodies.is_empty() {
            break;
        }
    }
    out.ledger = h.total;
    out
}

#[test]
fn momentum_is_conserved_across_every_hit_and_energy_is_never_made() {
    for s in PIXELS_M {
        for (name, speed) in [("5.56 M855", 940.0), ("7.62 M80", 845.0), ("7.62 M61", 845.0), ("00 buck", 400.0), ("fragment", 1500.0)] {
            for deg in [90.0f32, 60.0, 30.0, 8.0] {
                let a = deg.to_radians();
                let shots: Vec<_> = [30.0f32, 85.0, 135.0, 180.0, 220.0].iter().map(|&x| (name, (x - 10.0 * a.cos() / a.sin().max(0.1), 70.0), [a.cos() * speed, -a.sin() * speed])).collect();
                let mut g = world(s, 0.0);
                let r = run(&mut g, &shots);
                let l = r.ledger;
                eprintln!(
                    "{name} at {deg} deg, {s} m: residual {:.2e}, applied {:.3} ground {:.3} air {:.3} unplaced {:.4} departed {:.3} N s, lifted {} broken {} unjammed {} over {} capped {}",
                    r.worst,
                    l.applied[0].hypot(l.applied[1]),
                    l.to_ground[0].hypot(l.to_ground[1]),
                    l.to_air[0].hypot(l.to_air[1]),
                    l.unplaced[0].hypot(l.unplaced[1]),
                    l.departed[0].hypot(l.departed[1]),
                    l.lifted,
                    l.broken,
                    l.unjammed,
                    l.over_solver,
                    l.march_capped,
                );
                assert!(r.worst < 1e-4, "{name} at {deg} deg, {s} m: momentum residual {:e} of |p0|", r.worst);
                assert_eq!(r.over_energy, 0, "{name} at {deg} deg, {s} m: ticks handing out more energy than was lost");
                assert_eq!(g.over, 0, "{name} at {deg} deg, {s} m: pixels handed more than v_solver {} (fastest {})", g.vmax, g.fastest);
                assert_eq!(l.march_capped, 0, "{name} at {deg} deg, {s} m: a march met its bound");
            }
        }
    }
}

/// A small seeded generator for the hits, apart from the game's own stream.
struct Lcg(u64);

impl Lcg {
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

#[test]
fn ten_thousand_random_hits_stay_finite() {
    let all = builtin_all().unwrap();
    let mut rng = Lcg(0x5eed);
    let mut draws = Draws::new(11);
    let mut hits = 0;
    for world_n in 0..100 {
        let s = PIXELS_M[world_n % 2];
        let mut g = world(s, 9.81);
        let mut f = Flight::default();
        let mut h = Handoff::default();
        for k in 0..100 {
            let row = &all.projectiles[(rng.unit() * all.projectiles.len() as f32) as usize % all.projectiles.len()];
            let a = -std::f32::consts::PI * rng.unit();
            let v = row.speed_m_s * 1.2 * rng.unit();
            let at = (rng.unit() * 239.0, 61.0 + rng.unit() * 58.0);
            f.bodies.push(Body::of(row, (world_n * 100 + k) as i64 + 1, at, [a.cos() * v, a.sin() * v]));
            hits += 1;
            for _ in 0..3 {
                h.begin();
                f.step(&mut g, &mut h, &mut draws, &[], TICK_S);
                h.resolve(&mut g);
                f.lifted(&h, s);
            }
            for b in &f.bodies {
                assert!(b.x.is_finite() && b.y.is_finite() && b.v.iter().all(|v| v.is_finite()) && b.area_m2.is_finite(), "body {b:?}");
            }
        }
        let l = h.total;
        let rows = [l.applied, l.to_ground, l.to_air, l.unplaced, l.departed];
        assert!(rows.iter().flatten().all(|v| v.is_finite()) && l.lost_j.is_finite() && l.moving_j.is_finite(), "{l:?}");
        assert!(g.impulses.values().flatten().all(|v| v.is_finite()) && g.placed.iter().all(|(p, _)| p.iter().all(|v| v.is_finite())));
        assert_eq!(g.over, 0, "world {world_n}: pixels handed more than v_solver");
    }
    assert_eq!(hits, 10_000);
}
